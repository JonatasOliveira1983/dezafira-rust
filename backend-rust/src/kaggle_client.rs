use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use uuid::Uuid;

use crate::config::Settings;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KaggleVideoRequest {
    pub prompt: String,
    #[serde(default = "default_video_model")]
    pub model: String,
    #[serde(default = "default_num_frames")]
    pub num_frames: u32,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
}

fn default_video_model() -> String { "wan2.1".to_string() }
fn default_num_frames() -> u32 { 33 }
fn default_width() -> u32 { 480 }
fn default_height() -> u32 { 832 }

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KaggleLlmRequest {
    pub prompt: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_max_tokens() -> u32 { 1024 }

pub async fn check_kaggle_health(settings: &Settings) -> Value {
    if settings.kaggle_worker_url.is_empty() {
        return json!({
            "configured": false,
            "reachable": false,
            "message": "KAGGLE_WORKER_URL não configurada no .env"
        });
    }

    let client = match Client::builder().timeout(std::time::Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return json!({"configured": true, "reachable": false, "error": e.to_string()}),
    };

    match client.get(format!("{}/health", settings.kaggle_worker_url)).send().await {
        Ok(resp) if resp.status().is_success() => {
            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            json!({"configured": true, "reachable": true, "worker": body})
        }
        Ok(resp) => json!({
            "configured": true,
            "reachable": false,
            "status_code": resp.status().as_u16()
        }),
        Err(e) => json!({
            "configured": true,
            "reachable": false,
            "error": e.to_string()
        }),
    }
}

pub async fn generate_video_kaggle(
    settings: &Settings,
    req: &KaggleVideoRequest,
) -> Result<(PathBuf, String), String> {
    generate_video_kaggle_with_progress(settings, req, |_| {}).await
}

pub async fn generate_video_kaggle_with_progress<F>(
    settings: &Settings,
    req: &KaggleVideoRequest,
    mut on_progress: F,
) -> Result<(PathBuf, String), String>
where
    F: FnMut(String) + Send,
{
    if settings.kaggle_worker_url.is_empty() {
        return Err("KAGGLE_WORKER_URL não configurada no .env.".to_string());
    }

    let base = settings.kaggle_worker_url.trim_end_matches('/');
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let start_resp = client
        .post(format!("{base}/video"))
        .json(req)
        .send()
        .await
        .map_err(|e| format!("Erro ao iniciar Kaggle Worker /video: {e}"))?;

    if !start_resp.status().is_success() {
        let st = start_resp.status();
        let txt = start_resp.text().await.unwrap_or_default();
        return Err(format!("Kaggle Worker /video retornou {st}: {txt}"));
    }

    let ctype = start_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    // Compatibility if an older synchronous worker returns video/mp4 directly
    let bytes = if ctype.contains("video/") {
        start_resp.bytes().await.map_err(|e| e.to_string())?
    } else {
        let job_info: Value = start_resp.json().await.map_err(|e| e.to_string())?;
        let job_id = job_info["job_id"]
            .as_str()
            .ok_or_else(|| format!("Resposta inesperada do /video: {job_info}"))?
            .to_string();

        on_progress("Na fila da GPU Kaggle...".to_string());

        // Poll short-lived status requests (avoids Cloudflare 100s 524 timeout)
        let mut ready = false;
        for _ in 0..225 {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            let st_resp = match client.get(format!("{base}/video/status/{job_id}")).send().await {
                Ok(r) => r,
                Err(_) => continue,
            };
            if !st_resp.status().is_success() {
                continue;
            }
            let st_val: Value = match st_resp.json().await {
                Ok(v) => v,
                Err(_) => continue,
            };
            let status = st_val["status"].as_str().unwrap_or("queued");
            let progress = st_val["progress"].as_str().unwrap_or("");
            let elapsed = st_val["elapsed_s"].as_f64().unwrap_or(0.0);

            if status == "done" {
                on_progress(format!("Baixando MP4 ({elapsed:.0}s)..."));
                ready = true;
                break;
            } else if status == "error" {
                let err_msg = st_val["error"].as_str().unwrap_or("Erro desconhecido na GPU");
                return Err(format!("Kaggle GPU falhou ({elapsed:.0}s): {err_msg}"));
            } else {
                on_progress(format!("{progress} ({elapsed:.0}s)"));
            }
        }

        if !ready {
            return Err("Timeout aguardando renderização no Kaggle (15 min).".to_string());
        }

        let dl_resp = client
            .get(format!("{base}/video/result/{job_id}"))
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar vídeo do Kaggle: {e}"))?;
        if !dl_resp.status().is_success() {
            let st = dl_resp.status();
            let txt = dl_resp.text().await.unwrap_or_default();
            return Err(format!("Kaggle /video/result retornou {st}: {txt}"));
        }
        dl_resp.bytes().await.map_err(|e| e.to_string())?
    };

    let short_id = &Uuid::new_v4().simple().to_string()[..8];
    let fname = format!("kaggle_{}_{short_id}.mp4", req.model.replace('.', "_"));
    let out_path = settings.storage_dir.join("renders").join(&fname);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
    Ok((out_path, format!("/media/renders/{fname}")))
}

pub async fn generate_llm_kaggle(settings: &Settings, req: &KaggleLlmRequest) -> Result<Value, String> {
    if settings.kaggle_worker_url.is_empty() {
        return Err("KAGGLE_WORKER_URL não configurada no .env.".to_string());
    }
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(format!("{}/llm", settings.kaggle_worker_url))
        .json(req)
        .send()
        .await
        .map_err(|e| format!("Erro ao chamar Kaggle Worker /llm: {e}"))?;

    if !resp.status().is_success() {
        let st = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Kaggle Worker /llm retornou {st}: {txt}"));
    }

    resp.json::<Value>().await.map_err(|e| e.to_string())
}
