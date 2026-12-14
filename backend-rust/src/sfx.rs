use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use uuid::Uuid;

use crate::config::Settings;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SfxGenerateRequest {
    pub prompt: String,
    #[serde(default = "default_sfx_duration")]
    pub duration_seconds: f64,
}

fn default_sfx_duration() -> f64 {
    1.5
}

#[derive(Clone, Debug, Serialize)]
pub struct SfxGenerateResult {
    pub sfx_path: String,
    pub sfx_url: String,
    pub prompt: String,
    pub summary: String,
}

pub fn is_earshot_available() -> bool {
    Command::new("python")
        .args(["-c", "import earshot"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn generate_sfx_earshot(
    settings: &Settings,
    prompt: &str,
    duration_seconds: f64,
) -> Result<SfxGenerateResult, String> {
    let clean_prompt = prompt.trim();
    if clean_prompt.is_empty() {
        return Err("Prompt de efeito sonoro vazio.".to_string());
    }

    let audio_dir = settings.storage_dir.join("audio");
    std::fs::create_dir_all(&audio_dir).map_err(|e| e.to_string())?;

    let short_id = Uuid::new_v4().to_string().chars().take(8).collect::<String>();
    let filename = format!("sfx_{short_id}.wav");
    let out_path: PathBuf = audio_dir.join(&filename);

    let dur = duration_seconds.clamp(0.2, 30.0);
    let mut cmd = Command::new("python");
    cmd.args([
        "-m",
        "earshot",
        "make",
        clean_prompt,
        "-o",
        &out_path.to_string_lossy(),
        "--dur",
        &format!("{dur:.2}"),
    ]);

    let output = cmd
        .output()
        .map_err(|e| format!("Falha ao executar earshot (Python CPU): {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("earshot falhou: {}", stderr.trim()));
    }

    if !out_path.exists() {
        return Err("earshot concluiu, mas não gerou o arquivo .wav.".to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(SfxGenerateResult {
        sfx_path: out_path.to_string_lossy().to_string(),
        sfx_url: format!("/media/audio/{filename}"),
        prompt: clean_prompt.to_string(),
        summary: if stdout.is_empty() {
            format!("SFX gerado via earshot: {clean_prompt}")
        } else {
            stdout
        },
    })
}
