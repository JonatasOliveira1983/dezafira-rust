use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::Settings;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayaIntent {
    Saudacao,
    StatusSistema,
    ConsultarProduto,
    CriarRoteiro,
    GerarVideoKaggle,
    GerarVoz,
    GerarSfx,
    EditarTimeline,
    RenderizarProjeto,
    OtimizarTrafego,
    ConversaLivre,
}

impl LayaIntent {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Saudacao => "saudacao",
            Self::StatusSistema => "status_sistema",
            Self::ConsultarProduto => "consultar_produto",
            Self::CriarRoteiro => "criar_roteiro",
            Self::GerarVideoKaggle => "gerar_video_kaggle",
            Self::GerarVoz => "gerar_voz",
            Self::GerarSfx => "gerar_sfx",
            Self::EditarTimeline => "editar_timeline",
            Self::RenderizarProjeto => "renderizar_projeto",
            Self::OtimizarTrafego => "otimizar_trafego",
            Self::ConversaLivre => "conversa_livre",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct LayaClassification {
    pub intent: String,
    pub is_write: bool,
    pub engine: String,
}

pub fn classify_local_fast(message: &str) -> LayaClassification {
    let lower = message.trim().to_lowercase();
    let clean: String = lower
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let trimmed = clean.trim();

    if matches!(
        trimmed,
        "oi" | "ola" | "olá" | "e ai" | "e aí" | "fala" | "opa" | "salve" | "bom dia" | "boa tarde" | "boa noite"
    ) {
        return LayaClassification {
            intent: LayaIntent::Saudacao.as_str().to_string(),
            is_write: false,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("status") || lower.contains("kaggle") && (lower.contains("online") || lower.contains("gpu")) {
        return LayaClassification {
            intent: LayaIntent::StatusSistema.as_str().to_string(),
            is_write: false,
            engine: "laya-fast-path".to_string(),
        };
    }

    if (lower.contains("gera") || lower.contains("cria") || lower.contains("faz"))
        && (lower.contains("vídeo") || lower.contains("video") || lower.contains("clipe") || lower.contains("wan") || lower.contains("ltx"))
    {
        return LayaClassification {
            intent: LayaIntent::GerarVideoKaggle.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if (lower.contains("voz") || lower.contains("áudio") || lower.contains("audio") || lower.contains("narra"))
        && (lower.contains("gera") || lower.contains("cria") || lower.contains("fala"))
    {
        return LayaClassification {
            intent: LayaIntent::GerarVoz.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("sfx") || lower.contains("efeito sonoro") || lower.contains("earshot") || lower.contains("whoosh") {
        return LayaClassification {
            intent: LayaIntent::GerarSfx.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("timeline") || lower.contains("faixa") || lower.contains("16:9") || lower.contains("youtube") {
        return LayaClassification {
            intent: LayaIntent::EditarTimeline.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("roteiro") || lower.contains("cenas") || lower.contains("script") {
        return LayaClassification {
            intent: LayaIntent::CriarRoteiro.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("seo") || lower.contains("hashtag") || lower.contains("tráfego") || lower.contains("trafego") || lower.contains("publica") {
        return LayaClassification {
            intent: LayaIntent::OtimizarTrafego.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("render") {
        return LayaClassification {
            intent: LayaIntent::RenderizarProjeto.as_str().to_string(),
            is_write: true,
            engine: "laya-fast-path".to_string(),
        };
    }

    if lower.contains("produto") || lower.contains("1convite") || lower.contains("desafira") {
        return LayaClassification {
            intent: LayaIntent::ConsultarProduto.as_str().to_string(),
            is_write: false,
            engine: "laya-fast-path".to_string(),
        };
    }

    LayaClassification {
        intent: LayaIntent::ConversaLivre.as_str().to_string(),
        is_write: false,
        engine: "laya-fast-path".to_string(),
    }
}

pub async fn classify_intent(settings: &Settings, message: &str) -> LayaClassification {
    let fast = classify_local_fast(message);
    if fast.intent != LayaIntent::ConversaLivre.as_str() || settings.kaggle_worker_url.is_empty() {
        return fast;
    }

    // Optional remote Laya-322M classification on Kaggle when available
    if let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
    {
        if let Ok(resp) = client
            .post(format!("{}/intent", settings.kaggle_worker_url))
            .json(&json!({ "text": message }))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(intent) = val["intent"].as_str() {
                        return LayaClassification {
                            intent: intent.to_string(),
                            is_write: val["is_write"].as_bool().unwrap_or(false),
                            engine: "laya-322m-kaggle".to_string(),
                        };
                    }
                }
            }
        }
    }

    fast
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_laya_fast_paths() {
        assert_eq!(classify_local_fast("oi").intent, "saudacao");
        assert_eq!(classify_local_fast("Gera um vídeo para o 1Convite").intent, "gerar_video_kaggle");
        assert_eq!(classify_local_fast("cria um roteiro viral").intent, "criar_roteiro");
        assert_eq!(classify_local_fast("otimiza o SEO e hashtags").intent, "otimizar_trafego");
    }
}
