use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::DbPool;
use crate::laya::classify_intent;
use crate::mcp::{execute_mcp_tool, openai_tools_schema};

#[derive(Clone, Debug, Deserialize)]
pub struct HermesChatRequest {
    pub message: String,
    #[serde(default = "default_session")]
    pub session_id: String,
}
fn default_session() -> String {
    "default".to_string()
}

#[derive(Clone, Debug, Serialize)]
pub struct HermesToolTrace {
    pub tool: String,
    pub result: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct HermesChatResponse {
    pub reply: String,
    pub intent: String,
    pub laya_engine: String,
    pub llm_engine: String,
    pub tools_executed: Vec<HermesToolTrace>,
}

pub async fn run_hermes_chat(
    settings: &Settings,
    db: &DbPool,
    req: &HermesChatRequest,
) -> Result<HermesChatResponse, String> {
    let user_msg = req.message.trim();
    if user_msg.is_empty() {
        return Err("Mensagem vazia.".to_string());
    }

    let laya = classify_intent(settings, user_msg).await;
    db.append_hermes_message(&req.session_id, "user", user_msg, "")
        .await?;

    // Fast-path deterministic greeting without burning DeepSeek tokens
    if laya.intent == "saudacao" {
        let reply = "Olá! Sou o Hermes, orquestrador do Desafira. Posso consultar seus produtos, criar roteiros virais 9:16, gerar clipes no Kaggle GPU (Wan2.1/LTX), gerar narração em PT-BR e otimizar SEO/tráfego. O que vamos produzir agora?".to_string();
        db.append_hermes_message(&req.session_id, "assistant", &reply, "")
            .await?;
        return Ok(HermesChatResponse {
            reply,
            intent: laya.intent,
            laya_engine: laya.engine,
            llm_engine: "hermes-fast-path".to_string(),
            tools_executed: Vec::new(),
        });
    }

    let products = db.list_products().await.unwrap_or_default();
    let products_ctx = if products.is_empty() {
        "Nenhum produto cadastrado ainda.".to_string()
    } else {
        products
            .iter()
            .map(|p| format!("- {} ({}): {} | Público: {} | Tom: {}", p.name, p.slug, p.summary, p.target_audience, p.tone))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let system_prompt = format!(
        "Você é o HERMES, diretor criativo e orquestrador central de mídia e tráfego do Desafira Studio.\n\
        Personas disponíveis (inspiradas no agency-agents):\n\
        - Roteirista Viral (9:16 Reels/TikTok/Shorts): ganchos fortes nos primeiros 3s, cortes de 1.5s-3.0s.\n\
        - Diretor de Documentário YouTube (16:9 Horizontal / Longo): estrutura em atos (Gancho -> Contexto -> Desenvolvimento -> Virada -> Fechamento), ritmo de 4s-8s por cena.\n\
        - Designer de Som (Earshot CPU): adiciona whooshes nas transições, impactos nos momentos-chave e ambiência.\n\
        Diretrizes:\n\
        - Responda em português do Brasil de forma direta, técnica e sem emojis.\n\
        - Intenção detectada pela Laya: {} (is_write={}).\n\
        - Worker GPU Kaggle configurado: {}.\n\
        - Motores ativos: DeepSeek (roteiros/SEO), Kaggle GPU (Wan2.1, LTX-Video, Kokoro-ONNX PT-BR), Earshot (SFX em CPU local), Openverse (imagens/áudios CC0/CC-BY gratuitos) e FFmpeg CPU (Timeline multi-faixa 9:16 e 16:9).\n\
        - Fluxo recomendado para criar vídeos na Timeline:\n\
          1) `create_project` definindo `aspect_ratio` ('9:16' ou '16:9') e `pipeline_mode` ('short' ou 'long').\n\
          2) Buscar visuais/músicas em `openverse_search_media` ou gerar clipes no Kaggle (`kaggle_generate_video`).\n\
          3) Gerar narração em `generate_voice` e efeitos sonoros em `generate_sfx_earshot`.\n\
          4) Posicionar tudo nas faixas (`video`, `tts`, `sfx`, `music`, `captions`) com `timeline_add_clip`.\n\
          5) Renderizar o MP4 final com `render_timeline`.\n\
        - Sempre que o usuário perguntar sobre status, chame `get_projects_status` ou `timeline_get`.\n\
        - Produtos cadastrados (RAG):\n{}\n\
        Use as ferramentas MCP sempre que o usuário pedir para produzir, editar ou verificar mídias.",
        laya.intent,
        laya.is_write,
        !settings.kaggle_worker_url.is_empty(),
        products_ctx
    );

    let history = db.list_hermes_messages(&req.session_id, 14).await.unwrap_or_default();
    let mut messages = vec![json!({ "role": "system", "content": system_prompt })];
    for h in history {
        if h.role == "user" || h.role == "assistant" {
            messages.push(json!({ "role": h.role, "content": h.content }));
        }
    }

    let mut tools_executed: Vec<HermesToolTrace> = Vec::new();
    let tools = openai_tools_schema();

    if !settings.deepseek_api_key.is_empty() {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(90))
            .build()
            .map_err(|e| e.to_string())?;

        for _round in 0..6 {
            let payload = json!({
                "model": settings.deepseek_model,
                "messages": messages,
                "tools": tools,
                "temperature": 0.4,
                "max_tokens": 1200
            });

            let resp = client
                .post(&settings.deepseek_api_url)
                .bearer_auth(&settings.deepseek_api_key)
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("Erro ao chamar DeepSeek API: {e}"))?;

            let status = resp.status();
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(format!("DeepSeek retornou {status}: {body}"));
            }

            let total_tokens = body["usage"]["total_tokens"].as_f64().unwrap_or(450.0);
            let cost_usd = (total_tokens / 1000.0) * 0.00028;
            let _ = db.log_usage("deepseek_chat", total_tokens, cost_usd).await;

            let msg = &body["choices"][0]["message"];
            let tool_calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();

            if tool_calls.is_empty() {
                let reply = msg["content"]
                    .as_str()
                    .unwrap_or("Operação concluída.")
                    .to_string();
                let trace_json = serde_json::to_string(&tools_executed).unwrap_or_default();
                db.append_hermes_message(&req.session_id, "assistant", &reply, &trace_json)
                    .await?;
                return Ok(HermesChatResponse {
                    reply,
                    intent: laya.intent,
                    laya_engine: laya.engine,
                    llm_engine: settings.deepseek_model.clone(),
                    tools_executed,
                });
            }

            messages.push(msg.clone());
            for tc in tool_calls {
                let tc_id = tc["id"].as_str().unwrap_or("call_1");
                let fn_name = tc["function"]["name"].as_str().unwrap_or("");
                let args_str = tc["function"]["arguments"].as_str().unwrap_or("{}");
                let args_val: Value = serde_json::from_str(args_str).unwrap_or_else(|_| json!({}));

                let tool_res = match execute_mcp_tool(settings, db, fn_name, &args_val).await {
                    Ok(v) => v,
                    Err(e) => json!({ "error": e }),
                };
                tools_executed.push(HermesToolTrace {
                    tool: fn_name.to_string(),
                    result: tool_res.clone(),
                });
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": tc_id,
                    "content": serde_json::to_string(&tool_res).unwrap_or_default()
                }));
            }
        }
        let summary_tools: Vec<String> = tools_executed.iter().map(|t| t.tool.clone()).collect();
        let reply = if summary_tools.is_empty() {
            "Operação concluída.".to_string()
        } else {
            format!(
                "Executei {} ferramenta(s) MCP ({}). Acompanhe o andamento na aba Resultados.",
                summary_tools.len(),
                summary_tools.join(", ")
            )
        };
        let trace_json = serde_json::to_string(&tools_executed).unwrap_or_default();
        db.append_hermes_message(&req.session_id, "assistant", &reply, &trace_json)
            .await?;
        return Ok(HermesChatResponse {
            reply,
            intent: laya.intent,
            laya_engine: laya.engine,
            llm_engine: settings.deepseek_model.clone(),
            tools_executed,
        });
    }

    // Fallback when DEEPSEEK_API_KEY is not set
    let fallback_reply = "DEEPSEEK_API_KEY não está configurada neste ambiente. Configure a chave para o Hermes orquestrar as ferramentas MCP.".to_string();
    db.append_hermes_message(&req.session_id, "assistant", &fallback_reply, "")
        .await?;
    Ok(HermesChatResponse {
        reply: fallback_reply,
        intent: laya.intent,
        laya_engine: laya.engine,
        llm_engine: "none".to_string(),
        tools_executed,
    })
}
