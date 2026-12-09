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
    if settings.kaggle_worker_url.is_empty() {
        return Err("KAGGLE_WORKER_URL não configurada no .env.".to_string());
    }

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(format!("{}/video", settings.kaggle_worker_url))
        .json(req)
        .send()
        .await
        .map_err(|e| format!("Erro ao chamar Kaggle Worker /video: {e}"))?;

    if !resp.status().is_success() {
        let st = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Kaggle Worker /video retornou {st}: {txt}"));
    }

    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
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
