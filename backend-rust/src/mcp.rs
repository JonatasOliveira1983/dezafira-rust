use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{DbPool, SceneInput};
use crate::kaggle_client::{check_kaggle_health, generate_video_kaggle_with_progress, KaggleVideoRequest};
use crate::library::{EXPRESSIONS_LIST, SCENES_3D_META};
use crate::traffic::{generate_seo_metadata, TrafficOptimizeRequest};
use crate::tts::{generate_viral_script, generate_voice_audio};

pub fn mcp_tools_list() -> Value {
    json!([
        {
            "name": "get_product_context",
            "description": "Busca o contexto RAG de um produto cadastrado (ex: 1convite, desafira) para alinhar roteiros, vídeos e SEO.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string", "description": "Slug ou nome do produto (opcional; vazio lista todos)." }
                }
            }
        },
        {
            "name": "generate_viral_script",
            "description": "Gera um roteiro viral em português dividido em cenas curtas de 1.0s-1.5s.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": { "type": "string", "description": "Tema, história ou produto para o roteiro." },
                    "target_scenes": { "type": "integer", "description": "Quantidade de cenas (padrão 8)." }
                },
                "required": ["topic"]
            }
        },
        {
            "name": "kaggle_generate_video",
            "description": "Aciona a GPU gratuita do Kaggle (Wan2.1-T2V-1.3B ou LTX-Video) para gerar um clipe MP4 vertical 9:16.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": { "type": "string", "description": "Prompt visual detalhado em inglês." },
                    "model": { "type": "string", "enum": ["wan2.1", "ltx"], "description": "Modelo de vídeo no Kaggle." }
                },
                "required": ["prompt"]
            }
        },
        {
            "name": "generate_voice",
            "description": "Gera narração em português do Brasil (.wav) usando Kokoro-ONNX / VoiceStudio no Kaggle GPU (padrão) ou Edge-TTS.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "Texto da narração em PT-BR." },
                    "voice_name": { "type": "string", "description": "Voz Kokoro PT-BR (pf_dora, pm_alex, pm_santa) ou Edge-TTS (pt-BR-AntonioNeural)." },
                    "use_kaggle": { "type": "boolean", "description": "Padrão true (usa Kaggle Kokoro-ONNX/Edge-TTS sem depender do Gemini)." }
                },
                "required": ["text"]
            }
        },
        {
            "name": "create_project",
            "description": "Cria um projeto de vídeo 9:16 no banco (Turso/SQLite) pronto para renderização.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "narration_lines": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Lista de falas por cena."
                    }
                },
                "required": ["title", "narration_lines"]
            }
        },
        {
            "name": "optimize_and_schedule_traffic",
            "description": "Gera título SEO, descrição, hashtags e agenda uma campanha de tráfego multiplataforma no Turso.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "niche": { "type": "string" }
                },
                "required": ["title"]
            }
        },
        {
            "name": "check_kaggle_gpu",
            "description": "Verifica se o Worker GPU do Kaggle está online e quantas GPUs estão disponíveis.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "openverse_search_media",
            "description": "Busca imagens ou áudios gratuitos Creative Commons na API do Openverse para usar como B-roll ou trilha.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Termo de busca (em inglês retorna mais resultados)." },
                    "media_type": { "type": "string", "enum": ["images", "audio"], "description": "Tipo de mídia: images ou audio." }
                },
                "required": ["query"]
            }
        },
        {
            "name": "get_projects_status",
            "description": "Lista os projetos/clipes mais recentes no Turso/SQLite com status real (rendering, completed, failed), progresso e URL do MP4.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "description": "Quantidade máxima de projetos recentes (padrão 8)." }
                }
            }
        }
    ])
}

pub fn openai_tools_schema() -> Value {
    let tools = mcp_tools_list();
    let arr = tools.as_array().cloned().unwrap_or_default();
    Value::Array(
        arr.into_iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t["name"],
                        "description": t["description"],
                        "parameters": t["inputSchema"]
                    }
                })
            })
            .collect(),
    )
}

pub async fn execute_mcp_tool(
    settings: &Settings,
    db: &DbPool,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "get_product_context" => {
            let products = db.list_products().await?;
            let slug = args["slug"].as_str().unwrap_or("").trim().to_lowercase();
            if slug.is_empty() {
                Ok(json!({ "products": products }))
            } else {
                let filtered: Vec<_> = products
                    .into_iter()
                    .filter(|p| p.slug.to_lowercase().contains(&slug) || p.name.to_lowercase().contains(&slug))
                    .collect();
                Ok(json!({ "products": filtered }))
            }
        }
        "generate_viral_script" => {
            let topic = args["topic"].as_str().unwrap_or("Curiosidade viral");
            let target_scenes = args["target_scenes"].as_u64().unwrap_or(8).clamp(3, 20) as usize;
            let scene_ids: Vec<&str> = SCENES_3D_META.iter().map(|(id, _, _, _)| *id).collect();
            generate_viral_script(settings, topic, EXPRESSIONS_LIST, &scene_ids, target_scenes).await
        }
        "kaggle_generate_video" => {
            let prompt = args["prompt"]
                .as_str()
                .ok_or_else(|| "Campo 'prompt' obrigatório".to_string())?
                .to_string();
            let model = args["model"].as_str().unwrap_or("wan2.1").to_string();
            let title = format!("Kaggle {model}: {}", prompt.chars().take(48).collect::<String>());
            let scenes = vec![SceneInput {
                narration_text: prompt.clone(),
                duration_seconds: 2.2,
                scene_3d_id: "office_coffee_3d".to_string(),
                char_head: "head_cream".to_string(),
                char_expression: "surprised".to_string(),
                char_hair: "dark_swoop".to_string(),
                char_pose: "holding_item".to_string(),
                char_outfit: "office_shirt".to_string(),
                char_prop: "none".to_string(),
                curve_preset: "pico".to_string(),
                camera_motion: "zoom_in".to_string(),
            }];
            let proj = db
                .create_project(&title, "kaggle-gpu-video", "Charon", "", "none", &scenes)
                .await?;
            db.update_project_status(proj.id, "rendering", "").await?;

            let bg_settings = settings.clone();
            let bg_db = db.clone();
            let proj_id = proj.id;
            let req = KaggleVideoRequest {
                prompt,
                model: model.clone(),
                num_frames: 25,
                width: 480,
                height: 832,
            };
            tokio::spawn(async move {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
                let prog_db = bg_db.clone();
                let prog_task = tokio::spawn(async move {
                    while let Some(msg) = rx.recv().await {
                        let _ = prog_db.update_project_status(proj_id, "rendering", &msg).await;
                    }
                });

                let res = generate_video_kaggle_with_progress(&bg_settings, &req, move |msg| {
                    let _ = tx.send(msg);
                })
                .await;
                let _ = prog_task.await;

                match res {
                    Ok((path, _url)) => {
                        let _ = bg_db.log_usage("kaggle_video", 1.0, 0.0).await;
                        let _ = bg_db
                            .complete_project_render(proj_id, &path.to_string_lossy(), 2.2)
                            .await;
                    }
                    Err(err) => {
                        let _ = bg_db.update_project_status(proj_id, "failed", &err).await;
                    }
                }
            });

            Ok(json!({
                "status": "rendering",
                "project_id": proj.id,
                "model": model,
                "message": "Geração iniciada em segundo plano na GPU do Kaggle. Acompanhe o resultado na aba Resultados."
            }))
        }
        "generate_voice" => {
            let text = args["text"]
                .as_str()
                .ok_or_else(|| "Campo 'text' obrigatório".to_string())?;
            let voice = args["voice_name"].as_str().unwrap_or("pf_dora");
            let use_kaggle = args["use_kaggle"].as_bool().unwrap_or(true);
            let res = generate_voice_audio(
                settings,
                text,
                voice,
                "Narrador rápido e envolvente em português do Brasil",
                "hermes",
                use_kaggle,
            )
            .await?;
            Ok(serde_json::to_value(res).unwrap())
        }
        "create_project" => {
            let title = args["title"].as_str().unwrap_or("Vídeo Desafira");
            let lines: Vec<String> = args["narration_lines"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            if lines.is_empty() {
                return Err("narration_lines precisa de ao menos 1 fala".to_string());
            }
            let scenes: Vec<SceneInput> = lines
                .into_iter()
                .map(|line| SceneInput {
                    narration_text: line,
                    duration_seconds: 1.4,
                    scene_3d_id: "office_coffee_3d".to_string(),
                    char_head: "head_cream".to_string(),
                    char_expression: "surprised".to_string(),
                    char_hair: "dark_swoop".to_string(),
                    char_pose: "holding_item".to_string(),
                    char_outfit: "office_shirt".to_string(),
                    char_prop: "none".to_string(),
                    curve_preset: "pico".to_string(),
                    camera_motion: "zoom_in".to_string(),
                })
                .collect();
            let proj = db
                .create_project(
                    title,
                    "rick-clips-2d3d",
                    "Charon",
                    "Narrador rápido de storytelling",
                    "bgm-carefree",
                    &scenes,
                )
                .await?;
            Ok(json!({ "project_id": proj.id, "title": proj.title, "scenes_count": proj.scenes.len() }))
        }
        "optimize_and_schedule_traffic" => {
            let title = args["title"].as_str().unwrap_or("Vídeo Desafira");
            let niche = args["niche"].as_str().unwrap_or("curiosidades");
            let req = TrafficOptimizeRequest {
                title: title.to_string(),
                niche: niche.to_string(),
                platforms: vec![
                    "youtube_shorts".to_string(),
                    "tiktok".to_string(),
                    "instagram_reels".to_string(),
                ],
            };
            let meta = generate_seo_metadata(settings, &req).await;
            let id = db
                .insert_traffic_campaign(
                    None,
                    &meta.seo_title,
                    &meta.description,
                    &meta.hashtags.join(" "),
                    &meta.platforms.join(","),
                    "",
                )
                .await?;
            Ok(json!({ "campaign_id": id, "metadata": meta }))
        }
        "check_kaggle_gpu" => Ok(check_kaggle_health(settings).await),
        "openverse_search_media" => {
            let query = args["query"]
                .as_str()
                .ok_or_else(|| "Campo 'query' obrigatório".to_string())?;
            let media_type = if args["media_type"].as_str() == Some("audio") {
                "audio"
            } else {
                "images"
            };
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .user_agent("DesafiraRust/2.0")
                .build()
                .map_err(|e| e.to_string())?;
            let resp = client
                .get(format!("https://api.openverse.org/v1/{media_type}/"))
                .query(&[("q", query), ("page_size", "6")])
                .send()
                .await
                .map_err(|e| format!("Erro ao consultar Openverse: {e}"))?;
            let val: Value = resp.json().await.map_err(|e| e.to_string())?;
            let items: Vec<Value> = val["results"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .take(6)
                        .map(|r| {
                            json!({
                                "title": r["title"],
                                "url": r["url"],
                                "license": r["license"],
                                "creator": r["creator"]
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(json!({ "media_type": media_type, "query": query, "results": items }))
        }
        "get_projects_status" => {
            let limit = args["limit"].as_u64().unwrap_or(8).clamp(1, 30) as usize;
            let projects = db.list_projects().await?;
            let summary: Vec<Value> = projects
                .into_iter()
                .take(limit)
                .map(|p| {
                    let video_url = if p.output_video_path.is_empty() {
                        Value::Null
                    } else {
                        let fname = std::path::Path::new(&p.output_video_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("");
                        if fname.is_empty() {
                            Value::Null
                        } else {
                            Value::String(format!("/media/renders/{fname}"))
                        }
                    };
                    json!({
                        "id": p.id,
                        "title": p.title,
                        "status": p.status,
                        "progress_or_error": p.error_message,
                        "video_url": video_url,
                        "created_at": p.created_at
                    })
                })
                .collect();
            Ok(json!({ "projects": summary }))
        }
        _ => Err(format!("Ferramenta MCP desconhecida: {name}")),
    }
}

pub async fn handle_mcp_jsonrpc(settings: &Settings, db: &DbPool, body: &Value) -> Value {
    let id = body.get("id").cloned().unwrap_or(Value::Null);
    let method = body["method"].as_str().unwrap_or("");

    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": { "name": "desafira-mcp", "version": "2.0.0" },
                "capabilities": { "tools": {} }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": mcp_tools_list() }
        }),
        "tools/call" => {
            let name = body["params"]["name"].as_str().unwrap_or("");
            let args = &body["params"]["arguments"];
            match execute_mcp_tool(settings, db, name, args).await {
                Ok(out) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": serde_json::to_string_pretty(&out).unwrap_or_default() }]
                    }
                }),
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32000, "message": err }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Método MCP não suportado: {method}") }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_tools_schema_valid() {
        let tools = mcp_tools_list();
        assert!(tools.as_array().unwrap().len() >= 6);
        let openai = openai_tools_schema();
        assert_eq!(openai.as_array().unwrap().len(), tools.as_array().unwrap().len());
    }
}
