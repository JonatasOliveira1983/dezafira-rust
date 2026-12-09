use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::Settings;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TrafficOptimizeRequest {
    pub title: String,
    #[serde(default)]
    pub niche: String,
    #[serde(default = "default_platforms")]
    pub platforms: Vec<String>,
}

fn default_platforms() -> Vec<String> {
    vec![
        "youtube_shorts".to_string(),
        "tiktok".to_string(),
        "instagram_reels".to_string(),
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrafficMetadata {
    pub seo_title: String,
    pub description: String,
    pub hashtags: Vec<String>,
    pub hook_cta: String,
    pub platforms: Vec<String>,
}

pub fn build_default_seo(req: &TrafficOptimizeRequest) -> TrafficMetadata {
    let clean_niche = if req.niche.trim().is_empty() {
        "curiosidades".to_string()
    } else {
        req.niche.trim().to_lowercase().replace(' ', "")
    };
    let seo_title = format!("{} | História Real Surpreendente", req.title.trim());
    let hashtags = vec![
        format!("#{clean_niche}"),
        "#shorts".to_string(),
        "#curiosidades".to_string(),
        "#historiasreais".to_string(),
        "#desafira".to_string(),
    ];
    let description = format!(
        "{}\n\nVocê já conhecia essa história? Comenta aqui embaixo!\n\n{}",
        req.title.trim(),
        hashtags.join(" ")
    );
    TrafficMetadata {
        seo_title,
        description,
        hashtags,
        hook_cta: "Salva esse vídeo e manda para quem precisa ver isso!".to_string(),
        platforms: req.platforms.clone(),
    }
}

pub async fn generate_seo_metadata(
    settings: &Settings,
    req: &TrafficOptimizeRequest,
) -> TrafficMetadata {
    let prompt = format!(
        "Gere metadados virais de SEO em português do Brasil para vídeo curto vertical 9:16.\n\
        Título base: {}\nNicho: {}\nPlataformas: {}\n\
        Retorne APENAS JSON válido: {{\"seo_title\": \"...\", \"description\": \"...\", \"hashtags\": [\"#...\"], \"hook_cta\": \"...\"}}",
        req.title,
        req.niche,
        req.platforms.join(", ")
    );

    if !settings.deepseek_api_key.is_empty() {
        if let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build() {
            if let Ok(r) = client
                .post(&settings.deepseek_api_url)
                .bearer_auth(&settings.deepseek_api_key)
                .json(&json!({
                    "model": settings.deepseek_model,
                    "messages": [{"role": "user", "content": prompt}],
                    "response_format": {"type": "json_object"}
                }))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(data) = r.json::<Value>().await {
                        if let Some(raw) = data["choices"][0]["message"]["content"].as_str() {
                            if let Ok(parsed) = serde_json::from_str::<Value>(raw) {
                                return TrafficMetadata {
                                    seo_title: parsed["seo_title"].as_str().unwrap_or(&req.title).to_string(),
                                    description: parsed["description"].as_str().unwrap_or(&req.title).to_string(),
                                    hashtags: parsed["hashtags"]
                                        .as_array()
                                        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                                        .unwrap_or_else(|| vec!["#shorts".to_string(), "#desafira".to_string()]),
                                    hook_cta: parsed["hook_cta"].as_str().unwrap_or("Comente o que achou!").to_string(),
                                    platforms: req.platforms.clone(),
                                };
                            }
                        }
                    }
                }
            }
        }
    }

    if settings.google_api_key.is_empty() {
        return build_default_seo(req);
    }

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        settings.gemini_text_model
    );
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
    {
        Ok(c) => c,
        Err(_) => return build_default_seo(req),
    };

    let resp = client
        .post(&url)
        .query(&[("key", &settings.google_api_key)])
        .json(&json!({
            "contents": [{"parts": [{"text": prompt}]}],
            "generationConfig": {"responseMimeType": "application/json"}
        }))
        .send()
        .await;

    if let Ok(r) = resp {
        if r.status().is_success() {
            if let Ok(data) = r.json::<Value>().await {
                if let Some(raw) = data["candidates"][0]["content"]["parts"][0]["text"].as_str() {
                    if let Ok(parsed) = serde_json::from_str::<Value>(raw) {
                        return TrafficMetadata {
                            seo_title: parsed["seo_title"]
                                .as_str()
                                .unwrap_or(&req.title)
                                .to_string(),
                            description: parsed["description"]
                                .as_str()
                                .unwrap_or(&req.title)
                                .to_string(),
                            hashtags: parsed["hashtags"]
                                .as_array()
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|v| v.as_str().map(str::to_string))
                                        .collect()
                                })
                                .unwrap_or_else(|| vec!["#shorts".to_string(), "#desafira".to_string()]),
                            hook_cta: parsed["hook_cta"]
                                .as_str()
                                .unwrap_or("Comente o que achou!")
                                .to_string(),
                            platforms: req.platforms.clone(),
                        };
                    }
                }
            }
        }
    }

    build_default_seo(req)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_seo_generates_hashtags() {
        let req = TrafficOptimizeRequest {
            title: "O Segredo do Convite VIP".to_string(),
            niche: "Tech".to_string(),
            platforms: vec!["youtube_shorts".to_string()],
        };
        let meta = build_default_seo(&req);
        assert!(meta.hashtags.iter().any(|h| h == "#tech"));
        assert!(meta.seo_title.contains("O Segredo do Convite VIP"));
    }
}
