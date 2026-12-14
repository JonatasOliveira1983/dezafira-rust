use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use uuid::Uuid;

use crate::config::Settings;

#[derive(Clone, Debug, Serialize)]
pub struct VoiceInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub gender: &'static str,
}

pub const GEMINI_VOICES: &[VoiceInfo] = &[
    VoiceInfo { id: "Charon", label: "Charon (Grave / Storytelling)", gender: "M" },
    VoiceInfo { id: "Kore", label: "Kore (Clara / Dinâmica)", gender: "F" },
    VoiceInfo { id: "Fenrir", label: "Fenrir (Energético / Viral)", gender: "M" },
    VoiceInfo { id: "Aoede", label: "Aoede (Expressiva / Natural)", gender: "F" },
    VoiceInfo { id: "Puck", label: "Puck (Jovem / Ágil)", gender: "M" },
    VoiceInfo { id: "Zephyr", label: "Zephyr (Leve / Narrativa)", gender: "F" },
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct KaggleVoiceOptions {
    pub engine: Option<String>,
    pub reference_audio_path: Option<String>,
    pub reference_text: Option<String>,
    pub style_prompt: Option<String>,
    pub output_path: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TtsResult {
    pub audio_path: String,
    pub audio_url: String,
    pub duration_seconds: f64,
    pub voice_name: String,
}

fn parse_pcm_rate(mime_type: &str) -> u32 {
    let re = Regex::new(r"rate=(\d+)").unwrap();
    re.captures(mime_type)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok())
        .unwrap_or(24000)
}

fn write_pcm_wav(pcm_bytes: &[u8], output_path: &PathBuf, sample_rate: u32) -> Result<f64, String> {
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(output_path, spec).map_err(|e| e.to_string())?;
    for chunk in pcm_bytes.chunks_exact(2) {
        let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
        writer.write_sample(sample).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    let num_frames = pcm_bytes.len() / 2;
    Ok(((num_frames as f64 / sample_rate as f64) * 1000.0).round() / 1000.0)
}

fn wav_duration_seconds(path: &PathBuf) -> Result<f64, String> {
    let reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let frames = reader.duration() as f64;
    Ok(((frames / spec.sample_rate.max(1) as f64) * 1000.0).round() / 1000.0)
}

pub async fn generate_voice_audio(
    settings: &Settings,
    text: &str,
    voice_name: &str,
    voice_style: &str,
    filename_prefix: &str,
    prefer_kaggle: bool,
) -> Result<TtsResult, String> {
    // Prioridade 1: Worker GPU do Kaggle (Kokoro-ONNX / VoiceStudio / Edge-TTS) sempre que configurado
    if !settings.kaggle_worker_url.is_empty() && (prefer_kaggle || settings.google_api_key.is_empty() || true) {
        if let Ok(res) = generate_voice_via_kaggle(settings, text, voice_name, filename_prefix).await {
            return Ok(res);
        }
        if !prefer_kaggle && settings.google_api_key.is_empty() {
            return Err("Kaggle Worker TTS indisponível e GOOGLE_API_KEY não configurada.".to_string());
        }
    }

    if settings.google_api_key.is_empty() {
        return Err("KAGGLE_WORKER_URL offline/não configurada e GOOGLE_API_KEY ausente.".to_string());
    }

    let prompt_text = format!(
        "Instrução de estilo: {voice_style}\n\nFale exatamente em português do Brasil:\n{}",
        text.trim()
    );
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        settings.gemini_tts_model
    );
    let payload = json!({
        "contents": [{"parts": [{"text": prompt_text}]}],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "voiceConfig": {
                    "prebuiltVoiceConfig": {"voiceName": voice_name}
                }
            }
        }
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(&url)
        .query(&[("key", &settings.google_api_key)])
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Erro de conexão com Gemini TTS API: {e}"))?;

    let status = resp.status();
    let body_text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        // Fallback to Kaggle worker automatically if Gemini quota is exhausted and Kaggle is configured
        if status.as_u16() == 429 && !settings.kaggle_worker_url.is_empty() {
            return generate_voice_via_kaggle(settings, text, voice_name, filename_prefix).await;
        }
        let snippet: String = body_text.chars().take(400).collect();
        return Err(format!("Erro na Gemini TTS API ({status}): {snippet}"));
    }

    let data: Value = serde_json::from_str(&body_text).map_err(|e| e.to_string())?;
    let inline = &data["candidates"][0]["content"]["parts"][0]["inlineData"];
    let b64 = inline["data"]
        .as_str()
        .ok_or_else(|| format!("Resposta inesperada da Gemini TTS API: {}", &body_text.chars().take(300).collect::<String>()))?;
    let mime_type = inline["mimeType"].as_str().unwrap_or("audio/L16;rate=24000");
    let audio_bytes = BASE64.decode(b64).map_err(|e| e.to_string())?;

    let short_id = &Uuid::new_v4().simple().to_string()[..8];
    let file_name = format!("{filename_prefix}_{short_id}.wav");
    let out_path = settings.storage_dir.join("audio").join(&file_name);

    let duration = if mime_type.to_lowercase().contains("wav") {
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&out_path, &audio_bytes).map_err(|e| e.to_string())?;
        wav_duration_seconds(&out_path)?
    } else {
        let rate = parse_pcm_rate(mime_type);
        write_pcm_wav(&audio_bytes, &out_path, rate)?
    };

    Ok(TtsResult {
        audio_path: out_path.to_string_lossy().to_string(),
        audio_url: format!("/media/audio/{file_name}"),
        duration_seconds: duration,
        voice_name: voice_name.to_string(),
    })
}

pub async fn generate_voice_via_kaggle_ext(
    settings: &Settings,
    text: &str,
    voice_name: &str,
    filename_prefix: &str,
    opts: &KaggleVoiceOptions,
) -> Result<TtsResult, String> {
    if settings.kaggle_worker_url.is_empty() {
        return Err("KAGGLE_WORKER_URL não configurada.".to_string());
    }
    let url = format!("{}/tts", settings.kaggle_worker_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    let mut payload = json!({
        "text": text.trim(),
        "voice": voice_name,
        "language": "pt",
        "engine": opts.engine.as_deref().unwrap_or("auto")
    });

    if let Some(ref ref_path_str) = opts.reference_audio_path {
        let p = PathBuf::from(ref_path_str);
        let bytes = std::fs::read(&p)
            .map_err(|e| format!("Falha ao ler áudio de referência '{}': {e}", p.display()))?;
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("wav")
            .to_lowercase();
        payload["reference_audio_b64"] = json!(BASE64.encode(&bytes));
        payload["reference_audio_ext"] = json!(ext);
    }
    if let Some(ref rt) = opts.reference_text {
        if !rt.trim().is_empty() {
            payload["reference_text"] = json!(rt.trim());
        }
    }
    if let Some(ref sp) = opts.style_prompt {
        if !sp.trim().is_empty() {
            payload["style_prompt"] = json!(sp.trim());
        }
    }

    let resp = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Erro ao chamar Kaggle Worker TTS: {e}"))?;

    if !resp.status().is_success() {
        let st = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(format!("Kaggle Worker TTS retornou {st}: {err_txt}"));
    }

    let wav_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let short_id = &Uuid::new_v4().simple().to_string()[..8];
    let file_name = format!("{filename_prefix}_kaggle_{short_id}.wav");
    let out_path = settings.storage_dir.join("audio").join(&file_name);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&out_path, &wav_bytes).map_err(|e| e.to_string())?;

    let mut final_path = out_path.clone();
    if let Some(ref custom_out) = opts.output_path {
        if !custom_out.trim().is_empty() {
            let custom_p = PathBuf::from(custom_out.trim());
            if let Some(parent) = custom_p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&custom_p, &wav_bytes).map_err(|e| e.to_string())?;
            final_path = custom_p;
        }
    }

    let duration = wav_duration_seconds(&final_path).unwrap_or(1.5);
    let eng_label = opts.engine.as_deref().unwrap_or("Kaggle");

    Ok(TtsResult {
        audio_path: final_path.to_string_lossy().to_string(),
        audio_url: format!("/media/audio/{file_name}"),
        duration_seconds: duration,
        voice_name: format!("{voice_name} ({eng_label} / Kaggle)"),
    })
}

async fn generate_voice_via_kaggle(
    settings: &Settings,
    text: &str,
    voice_name: &str,
    filename_prefix: &str,
) -> Result<TtsResult, String> {
    generate_voice_via_kaggle_ext(
        settings,
        text,
        voice_name,
        filename_prefix,
        &KaggleVoiceOptions::default(),
    )
    .await
}

pub async fn generate_viral_script(
    settings: &Settings,
    topic: &str,
    available_expressions: &[&str],
    available_scenes_3d: &[&str],
    target_scenes: usize,
) -> Result<Value, String> {
    let system_prompt = format!(
        "Você é um roteirista especialista em Shorts/TikTok/Reels virais no estilo storytelling \
        (história real absurda, gancho imediato com ano/lugar, escalada rápida e virada final).\n\
        Divida o roteiro em exatamente {target_scenes} cenas curtas (1.0s a 1.5s cada, 4 a 9 palavras por cena).\n\
        Expressões disponíveis: {}.\n\
        Cenários 3D disponíveis: {}.\n\
        Curvas disponíveis: pico, pico_suave, arranque_tardio, freio_longo, geo_all_day, easy_ease.\n\
        Movimentos de câmera: zoom_in, zoom_out, pan_left, pan_right, pop_center.\n\
        Retorne APENAS JSON válido no formato:\n\
        {{\"title\": \"...\", \"scenes\": [{{\"narration_text\": \"...\", \"char_expression\": \"...\", \"scene_3d_id\": \"...\", \"curve_preset\": \"...\", \"camera_motion\": \"...\"}}]}}",
        available_expressions.join(", "),
        available_scenes_3d.join(", ")
    );

    if !settings.deepseek_api_key.is_empty() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(45))
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .post(&settings.deepseek_api_url)
            .bearer_auth(&settings.deepseek_api_key)
            .json(&json!({
                "model": settings.deepseek_model,
                "messages": [{"role": "user", "content": format!("{system_prompt}\n\nTema/Ideia: {topic}")}],
                "response_format": {"type": "json_object"},
                "temperature": 0.6,
                "max_tokens": 1400
            }))
            .send()
            .await;
        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(val) = r.json::<Value>().await {
                    if let Some(txt) = val["choices"][0]["message"]["content"].as_str() {
                        if let Ok(parsed) = serde_json::from_str::<Value>(txt) {
                            return Ok(parsed);
                        }
                    }
                }
            }
        }
    }

    if !settings.kaggle_worker_url.is_empty() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .post(format!("{}/llm", settings.kaggle_worker_url))
            .json(&json!({
                "prompt": format!("{system_prompt}\n\nTema/Ideia: {topic}"),
                "max_tokens": 1400
            }))
            .send()
            .await
            .map_err(|e| format!("Erro ao chamar Kaggle Worker LLM: {e}"))?;
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(txt) = val["text"].as_str() {
            return serde_json::from_str(txt).map_err(|e| format!("JSON inválido do Kaggle LLM: {e}"));
        }
        return Ok(val);
    }

    if settings.google_api_key.is_empty() {
        return Err("GOOGLE_API_KEY não configurada no .env.".to_string());
    }

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        settings.gemini_text_model
    );
    let payload = json!({
        "contents": [{"parts": [{"text": format!("{system_prompt}\n\nTema/Ideia: {topic}")}]}],
        "generationConfig": {"responseMimeType": "application/json"}
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(&url)
        .query(&[("key", &settings.google_api_key)])
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Erro na Gemini Text API: {e}"))?;

    let status = resp.status();
    let body_text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let snippet: String = body_text.chars().take(400).collect();
        return Err(format!("Erro na Gemini Text API ({status}): {snippet}"));
    }

    let data: Value = serde_json::from_str(&body_text).map_err(|e| e.to_string())?;
    let raw_text = data["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "Resposta vazia da Gemini Text API".to_string())?;
    serde_json::from_str(raw_text).map_err(|e| format!("JSON inválido da Gemini Text API: {e}"))
}
