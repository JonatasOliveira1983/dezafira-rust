use serde_json::{json, Value};

use crate::config::Settings;
use crate::db::{DbPool, SceneInput, TimelineClipInput};
use crate::ffmpeg::render_timeline_mp4;
use crate::kaggle_client::{check_kaggle_health, generate_video_kaggle_with_progress, KaggleVideoRequest};
use crate::library::{EXPRESSIONS_LIST, SCENES_3D_META};
use crate::sfx::generate_sfx_earshot;
use crate::traffic::{generate_seo_metadata, TrafficOptimizeRequest};
use crate::tts::{generate_viral_script, generate_voice_audio, generate_voice_via_kaggle_ext, KaggleVoiceOptions};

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
            "description": "Gera narração em português do Brasil (.wav) usando VoxCPM2 (clonagem de voz Apache-2.0 48kHz) ou Kokoro-ONNX no Kaggle GPU, ou Edge-TTS.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "Texto da narração em PT-BR." },
                    "voice_name": { "type": "string", "description": "Nome do perfil salvo no Kaggle (ex: jonatas), voz Kokoro (pf_dora, pm_alex) ou Edge-TTS." },
                    "engine": { "type": "string", "enum": ["auto", "voxcpm2", "kokoro"], "description": "Motor de voz no Kaggle GPU (use 'voxcpm2' para voz clonada Apache-2.0)." },
                    "reference_audio_path": { "type": "string", "description": "Caminho local do áudio de referência (.wav/.m4a/.mp3) para clonar a voz no VoxCPM2." },
                    "reference_text": { "type": "string", "description": "Transcrição exata do áudio de referência (melhora fidelidade do clone)." },
                    "style_prompt": { "type": "string", "description": "Instrução opcional de estilo/emoção em inglês para VoxCPM2." },
                    "output_path": { "type": "string", "description": "Caminho opcional onde salvar uma cópia do WAV gerado (ex: tiktok-shop/audios/audio-01.wav)." },
                    "use_kaggle": { "type": "boolean", "description": "Padrão true (usa Kaggle GPU)." }
                },
                "required": ["text"]
            }
        },
        {
            "name": "create_project",
            "description": "Cria um projeto de vídeo (9:16 vertical ou 16:9 horizontal, curto ou longo) no banco (Turso/SQLite) pronto para timeline e renderização.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "aspect_ratio": { "type": "string", "enum": ["9:16", "16:9"], "description": "9:16 para Reels/TikTok/Shorts ou 16:9 para YouTube horizontal." },
                    "pipeline_mode": { "type": "string", "enum": ["short", "long"], "description": "short para vídeo curto ou long para vídeo longo." },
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
            "name": "generate_sfx_earshot",
            "description": "Gera um efeito sonoro (.wav) em CPU local usando earshot (whoosh, impacto, ambiência, clique, transição).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": { "type": "string", "description": "Descrição do som em inglês (ex: 'cinematic whoosh transition', 'warm ambient pad', 'soft impact')." },
                    "duration_seconds": { "type": "number", "description": "Duração em segundos (0.2 a 30.0)." }
                },
                "required": ["prompt"]
            }
        },
        {
            "name": "timeline_add_clip",
            "description": "Adiciona um clipe em uma faixa da timeline do projeto (video, tts, sfx, music, captions) para aparecer no estúdio estilo CapCut.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "integer" },
                    "track": { "type": "string", "enum": ["video", "tts", "sfx", "music", "captions"] },
                    "label": { "type": "string" },
                    "source_path": { "type": "string" },
                    "source_url": { "type": "string" },
                    "start_ms": { "type": "integer" },
                    "duration_ms": { "type": "integer" },
                    "volume": { "type": "number" }
                },
                "required": ["project_id", "track", "label"]
            }
        },
        {
            "name": "timeline_get",
            "description": "Lê o projeto e todas as faixas/clipes atuais da timeline.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "integer" }
                },
                "required": ["project_id"]
            }
        },
        {
            "name": "render_timeline",
            "description": "Renderiza todas as faixas da timeline (vídeo, narração TTS, SFX earshot, música e legendas) em MP4 final via FFmpeg CPU.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "integer" }
                },
                "required": ["project_id"]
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
        },
        {
            "name": "list_media_files",
            "description": "Lista os arquivos de mídia disponíveis no Dezafira (audio, renders, sfx ou all) com public_url HTTPS, além do mapa oficial de pastas no Google Drive (Meu Drive/Dezafira/).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "category": { "type": "string", "enum": ["all", "audio", "renders", "sfx"], "description": "Categoria de mídia para listar (padrão 'all')." },
                    "limit": { "type": "integer", "description": "Máximo de arquivos por categoria (padrão 20)." }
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
            let opts = KaggleVoiceOptions {
                engine: args["engine"].as_str().map(str::to_string),
                reference_audio_path: args["reference_audio_path"].as_str().map(str::to_string),
                reference_text: args["reference_text"].as_str().map(str::to_string),
                style_prompt: args["style_prompt"].as_str().map(str::to_string),
                output_path: args["output_path"].as_str().map(str::to_string),
            };
            let has_ext = opts.engine.is_some()
                || opts.reference_audio_path.is_some()
                || opts.output_path.is_some();
            let res = if has_ext {
                generate_voice_via_kaggle_ext(settings, text, voice, "hermes", &opts).await?
            } else {
                generate_voice_audio(
                    settings,
                    text,
                    voice,
                    "Narrador rápido e envolvente em português do Brasil",
                    "hermes",
                    use_kaggle,
                )
                .await?
            };
            let mut val = serde_json::to_value(res).unwrap();
            if !settings.public_base_url.is_empty() {
                if let Some(rel) = val["audio_url"].as_str() {
                    if rel.starts_with('/') {
                        val["public_audio_url"] = json!(format!("{}{}", settings.public_base_url, rel));
                    }
                }
            }
            Ok(val)
        }
        "create_project" => {
            let title = args["title"].as_str().unwrap_or("Vídeo Desafira");
            let aspect_ratio = if args["aspect_ratio"].as_str() == Some("16:9") { "16:9" } else { "9:16" };
            let pipeline_mode = if args["pipeline_mode"].as_str() == Some("long") { "long" } else { "short" };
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
            let scene_dur = if pipeline_mode == "long" { 5.0 } else { 2.5 };
            let scenes: Vec<SceneInput> = lines
                .into_iter()
                .map(|line| SceneInput {
                    narration_text: line,
                    duration_seconds: scene_dur,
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
                .create_project_with_format(
                    title,
                    "timeline-studio",
                    "pm_alex",
                    "Narrador envolvente de storytelling",
                    "bgm-carefree",
                    aspect_ratio,
                    pipeline_mode,
                    &scenes,
                )
                .await?;
            Ok(json!({
                "project_id": proj.id,
                "title": proj.title,
                "aspect_ratio": proj.aspect_ratio,
                "pipeline_mode": proj.pipeline_mode,
                "scenes_count": proj.scenes.len()
            }))
        }
        "generate_sfx_earshot" => {
            let prompt = args["prompt"]
                .as_str()
                .ok_or_else(|| "Campo 'prompt' obrigatório".to_string())?
                .to_string();
            let dur = args["duration_seconds"].as_f64().unwrap_or(1.5);
            let s = settings.clone();
            let res = tokio::task::spawn_blocking(move || generate_sfx_earshot(&s, &prompt, dur))
                .await
                .map_err(|e| e.to_string())??;
            let mut val = serde_json::to_value(res).unwrap();
            if !settings.public_base_url.is_empty() {
                if let Some(rel) = val["audio_url"].as_str() {
                    if rel.starts_with('/') {
                        val["public_audio_url"] = json!(format!("{}{}", settings.public_base_url, rel));
                    }
                }
            }
            Ok(val)
        }
        "timeline_add_clip" => {
            let project_id = args["project_id"]
                .as_i64()
                .ok_or_else(|| "Campo 'project_id' obrigatório".to_string())?;
            let track = args["track"].as_str().unwrap_or("video").to_string();
            let label = args["label"].as_str().unwrap_or("Clipe").to_string();
            let input = TimelineClipInput {
                track,
                label,
                source_path: args["source_path"].as_str().unwrap_or("").to_string(),
                source_url: args["source_url"].as_str().unwrap_or("").to_string(),
                start_ms: args["start_ms"].as_i64().unwrap_or(0),
                duration_ms: args["duration_ms"].as_i64().unwrap_or(3000),
                trim_start_ms: 0,
                volume: args["volume"].as_f64().unwrap_or(1.0),
                meta_json: "{}".to_string(),
            };
            let clip = db.add_timeline_clip(project_id, &input).await?;
            Ok(serde_json::to_value(clip).unwrap())
        }
        "timeline_get" => {
            let project_id = args["project_id"]
                .as_i64()
                .ok_or_else(|| "Campo 'project_id' obrigatório".to_string())?;
            let proj = db
                .get_project(project_id)
                .await?
                .ok_or_else(|| "Projeto não encontrado".to_string())?;
            let clips = db.list_timeline_clips(project_id).await?;
            Ok(json!({ "project": proj, "clips": clips }))
        }
        "render_timeline" => {
            let project_id = args["project_id"]
                .as_i64()
                .ok_or_else(|| "Campo 'project_id' obrigatório".to_string())?;
            let proj = db
                .get_project(project_id)
                .await?
                .ok_or_else(|| "Projeto não encontrado".to_string())?;
            let clips = db.list_timeline_clips(project_id).await?;
            let out_mp4 = settings
                .storage_dir
                .join("renders")
                .join(format!("timeline_{project_id}.mp4"));
            let s = settings.clone();
            let p_clone = proj.clone();
            let out_clone = out_mp4.clone();
            let (final_path, dur_s) = tokio::task::spawn_blocking(move || {
                render_timeline_mp4(&s, &p_clone, &clips, &out_clone)
            })
            .await
            .map_err(|e| e.to_string())??;
            db.complete_project_render(project_id, &final_path.to_string_lossy(), dur_s)
                .await?;
            Ok(json!({
                "project_id": project_id,
                "status": "completed",
                "duration_seconds": dur_s,
                "video_url": format!("/media/renders/timeline_{project_id}.mp4")
            }))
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
        "list_media_files" => {
            let category = args["category"].as_str().unwrap_or("all");
            let limit = args["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
            let cats: Vec<&str> = match category {
                "audio" => vec!["audio"],
                "renders" => vec!["renders"],
                "sfx" => vec!["sfx"],
                _ => vec!["audio", "renders", "sfx"],
            };
            let base = settings.public_base_url.trim_end_matches('/');
            let mut files = Vec::new();
            for cat in cats {
                let dir = settings.storage_dir.join(cat);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    let mut cat_files: Vec<_> = entries
                        .filter_map(|e| e.ok())
                        .filter(|e| e.path().is_file())
                        .filter(|e| {
                            e.file_name()
                                .to_str()
                                .map(|n| !n.starts_with('.'))
                                .unwrap_or(false)
                        })
                        .collect();
                    cat_files.sort_by_key(|e| {
                        std::cmp::Reverse(
                            e.metadata()
                                .and_then(|m| m.modified())
                                .ok(),
                        )
                    });
                    for entry in cat_files.into_iter().take(limit) {
                        let fname = entry.file_name().to_string_lossy().to_string();
                        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        let rel = format!("/media/{cat}/{fname}");
                        let pub_url = if base.is_empty() {
                            rel.clone()
                        } else {
                            format!("{base}{rel}")
                        };
                        files.push(json!({
                            "category": cat,
                            "filename": fname,
                            "size_bytes": size,
                            "url": rel,
                            "public_url": pub_url
                        }));
                    }
                }
            }
            let drive_root_url = if settings.gdrive_root_folder_id.is_empty() {
                String::new()
            } else {
                format!("https://drive.google.com/drive/folders/{}", settings.gdrive_root_folder_id)
            };
            Ok(json!({
                "files": files,
                "google_drive": {
                    "root_folder_name": "Meu Drive/Dezafira",
                    "root_folder_id": settings.gdrive_root_folder_id,
                    "root_url": drive_root_url,
                    "layout": {
                        "vozes_referencia": "Meu Drive/Dezafira/vozes_referencia/",
                        "produtos": "Meu Drive/Dezafira/produtos/<slug>/{roteiros, audios, videos, fotos, sfx}",
                        "biblioteca": "Meu Drive/Dezafira/biblioteca/"
                    }
                }
            }))
        }
        _ => Err(format!("Ferramenta MCP desconhecida: {name}")),
    }
}

pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

pub fn negotiate_protocol_version(requested: Option<&str>) -> String {
    if let Some(req) = requested {
        if SUPPORTED_PROTOCOL_VERSIONS.contains(&req) {
            return req.to_string();
        }
    }
    "2025-03-26".to_string()
}

pub struct McpDispatchResult {
    /// `None` para notificações JSON-RPC sem `id` (HTTP 202 Accepted sem corpo).
    pub response: Option<Value>,
    pub protocol_version: Option<String>,
    pub method: String,
    pub tool_name: Option<String>,
    pub ok: bool,
}

pub async fn handle_mcp_jsonrpc(settings: &Settings, db: &DbPool, body: &Value) -> McpDispatchResult {
    let has_id = body.get("id").is_some() && !body.get("id").unwrap().is_null();
    let id = body.get("id").cloned().unwrap_or(Value::Null);
    let method = body["method"].as_str().unwrap_or("").to_string();

    // Notificações JSON-RPC (sem id): Streamable HTTP exige 202 Accepted sem corpo
    if !has_id && method.starts_with("notifications/") {
        return McpDispatchResult {
            response: None,
            protocol_version: None,
            method,
            tool_name: None,
            ok: true,
        };
    }

    match method.as_str() {
        "initialize" => {
            let requested = body["params"]["protocolVersion"].as_str();
            let negotiated = negotiate_protocol_version(requested);
            let drive_hint = if settings.gdrive_root_folder_id.is_empty() {
                "Meu Drive/Dezafira/".to_string()
            } else {
                format!(
                    "Meu Drive/Dezafira/ (https://drive.google.com/drive/folders/{})",
                    settings.gdrive_root_folder_id
                )
            };
            let instructions = format!(
                "Dezafira Studio MCP (v2.2.0). \
                Armazenamento oficial compartilhado no Google Drive: {drive_hint}. \
                Estrutura padrão de pastas: \
                - Vozes de referência: Dezafira/vozes_referencia/ \
                - Por produto/campanha: Dezafira/produtos/<slug>/ com subpastas roteiros/, audios/, videos/, fotos/, sfx/ (ex: Dezafira/produtos/camera-lampada/audios/). \
                - Assets reutilizáveis: Dezafira/biblioteca/. \
                Mídias geradas nesta sessão também ficam disponíveis via HTTPS em /media/{{audio,renders,sfx}}/ (use a tool list_media_files para consultar). \
                Antes de chamar generate_voice ou kaggle_generate_video, consulte check_kaggle_gpu; se o worker estiver offline, o operador pode iniciar o notebook Dezafira-Rust GPU Worker no Kaggle sob demanda."
            );
            McpDispatchResult {
                response: Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": negotiated,
                        "serverInfo": { "name": "desafira-mcp", "version": "2.2.0" },
                        "capabilities": { "tools": { "listChanged": false } },
                        "instructions": instructions
                    }
                })),
                protocol_version: Some(negotiated),
                method,
                tool_name: None,
                ok: true,
            }
        }
        "ping" => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            })),
            protocol_version: None,
            method,
            tool_name: None,
            ok: true,
        },
        "tools/list" => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": mcp_tools_list() }
            })),
            protocol_version: None,
            method,
            tool_name: None,
            ok: true,
        },
        "tools/call" => {
            let name = body["params"]["name"].as_str().unwrap_or("").to_string();
            let args = &body["params"]["arguments"];
            match execute_mcp_tool(settings, db, &name, args).await {
                Ok(out) => McpDispatchResult {
                    response: Some(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&out).unwrap_or_default() }]
                        }
                    })),
                    protocol_version: None,
                    method,
                    tool_name: Some(name),
                    ok: true,
                },
                Err(err) => McpDispatchResult {
                    response: Some(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32000, "message": err }
                    })),
                    protocol_version: None,
                    method,
                    tool_name: Some(name),
                    ok: false,
                },
            }
        }
        _ => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Método MCP não suportado: {method}") }
            })),
            protocol_version: None,
            method,
            tool_name: None,
            ok: false,
        },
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

    #[test]
    fn test_protocol_negotiation() {
        assert_eq!(negotiate_protocol_version(Some("2025-06-18")), "2025-06-18");
        assert_eq!(negotiate_protocol_version(Some("2025-03-26")), "2025-03-26");
        assert_eq!(negotiate_protocol_version(Some("2024-11-05")), "2024-11-05");
        assert_eq!(negotiate_protocol_version(Some("2099-01-01")), "2025-03-26");
    }
}
