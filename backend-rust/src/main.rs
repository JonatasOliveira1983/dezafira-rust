mod config;
mod curves;
mod db;
mod ffmpeg;
mod hermes;
mod kaggle_client;
mod laya;
mod library;
mod mcp;
mod render;
mod security;
mod sfx;
mod traffic;
mod tts;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Json, Router,
};
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::{cors::CorsLayer, services::ServeDir};

use config::Settings;
use curves::{builtin_presets, sample_curve};
use db::{CustomCurveRecord, DbPool, ProductContextRecord, SceneInput, TimelineClipInput};
use ffmpeg::{assemble_mp4, concat_wav_files, render_timeline_mp4, resolve_ffmpeg_executable};
use hermes::{run_hermes_chat, HermesChatRequest};
use kaggle_client::{check_kaggle_health, generate_llm_kaggle, generate_video_kaggle, KaggleLlmRequest, KaggleVideoRequest};
use library::{ensure_storage_dirs, get_library_manifest, resolve_bgm_path, stickman_audio_dir, EXPRESSIONS_LIST, SCENES_3D_META};
use mcp::handle_mcp_jsonrpc;
use render::render_project_frames;
use security::{append_audit_log, read_recent_audit_logs, AuditRecord, SecurityState};
use sfx::{generate_sfx_earshot, is_earshot_available, SfxGenerateRequest};
use traffic::{generate_seo_metadata, TrafficOptimizeRequest};
use tts::{generate_viral_script, generate_voice_audio, generate_voice_via_kaggle_ext, KaggleVoiceOptions, GEMINI_VOICES};

#[derive(Clone)]
struct AppState {
    settings: Settings,
    db: DbPool,
    security: SecurityState,
    kaggle_url: Arc<RwLock<String>>,
    started_at: chrono::DateTime<chrono::Utc>,
}

impl AppState {
    async fn effective_settings(&self) -> Settings {
        let mut s = self.settings.clone();
        let url = self.kaggle_url.read().await.clone();
        if !url.is_empty() {
            s.kaggle_worker_url = url;
        }
        s
    }
}

type ApiResult<T> = Result<T, (StatusCode, Json<Value>)>;

fn api_err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "detail": msg.into() })))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let settings = Settings::load();
    ensure_storage_dirs(&settings);

    let db = DbPool::connect(&settings)
        .await
        .expect("Falha ao conectar ao banco (SQLite/Turso)");
    if db.is_turso() {
        println!("Banco de dados conectado ao Turso (libSQL).");
    }

    let db_kaggle_url = db
        .get_setting("kaggle_worker_url")
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let initial_kaggle_url = if !db_kaggle_url.is_empty() {
        db_kaggle_url
    } else {
        settings.kaggle_worker_url.clone()
    };

    if db.list_products().await.map(|v| v.is_empty()).unwrap_or(false) {
        let _ = db
            .upsert_product(&ProductContextRecord {
                slug: "1convite".to_string(),
                name: "1Convite".to_string(),
                summary: "Super App cristão com convites VIP, devocionais, comunidade e mentor 24h.".to_string(),
                target_audience: "Jovens e adultos cristãos em redes sociais (Shorts, TikTok, Reels)".to_string(),
                tone: "Storytelling envolvente, ritmo rápido, curiosidade e inspiração".to_string(),
                cta_url: "https://1convite.com.br".to_string(),
                updated_at: String::new(),
            })
            .await;
        let _ = db
            .upsert_product(&ProductContextRecord {
                slug: "desafira".to_string(),
                name: "Desafira".to_string(),
                summary: "Estúdio Rust de criação de mídia 9:16 e distribuição automatizada de tráfego.".to_string(),
                target_audience: "Criadores digitais, infoprodutores e gestores de tráfego".to_string(),
                tone: "Direto, técnico, orientado a escala e automação".to_string(),
                cta_url: "https://dezafira.com.br".to_string(),
                updated_at: String::new(),
            })
            .await;
    }

    let security = SecurityState::from_settings(&settings);
    let state = AppState {
        settings: settings.clone(),
        db,
        security,
        kaggle_url: Arc::new(RwLock::new(initial_kaggle_url)),
        started_at: chrono::Utc::now(),
    };

    let api_v1 = Router::new()
        .route("/library", get(list_library))
        .route("/library/render-3d/{scene_id}", post(render_3d_backdrop))
        .route("/curves", get(list_curves).post(create_curve))
        .route("/curves/sample", post(sample_custom_curve))
        .route("/tts/voices", get(list_voices))
        .route("/tts/generate", post(synthesize_voice))
        .route("/tts/script", post(build_script))
        .route("/projects", get(list_projects).post(create_project))
        .route("/projects/{project_id}/render", post(render_project))
        .route("/projects/{project_id}", delete(delete_project))
        .route("/projects/{project_id}/timeline", get(get_project_timeline))
        .route("/projects/{project_id}/timeline/clips", post(add_project_timeline_clip))
        .route("/projects/{project_id}/timeline/render", post(render_project_timeline))
        .route("/timeline/clips/{clip_id}", patch(patch_timeline_clip).delete(remove_timeline_clip))
        .route("/sfx/generate", post(generate_sfx))
        .route("/media/openverse", get(search_openverse))
        .route("/kaggle/health", get(kaggle_health))
        .route("/kaggle/register", post(kaggle_register))
        .route("/kaggle/video", post(kaggle_video))
        .route("/kaggle/llm", post(kaggle_llm))
        .route("/traffic/optimize", post(optimize_traffic))
        .route("/traffic/campaigns", get(list_traffic_campaigns).post(create_traffic_campaign))
        .route("/hermes/chat", post(hermes_chat))
        .route("/hermes/history", get(hermes_history).delete(hermes_clear))
        .route("/products", get(list_products).post(upsert_product))
        .route("/admin/overview", get(admin_overview))
        .route("/admin/mcp-audit", get(admin_mcp_audit));

    let mut app = Router::new()
        .route("/", get(studio_home))
        .route("/health", get(healthcheck))
        .route("/mcp", post(mcp_post).get(mcp_get).delete(mcp_delete))
        .nest("/api/v1", api_v1)
        .nest_service("/static", ServeDir::new(&settings.static_dir))
        .nest_service("/media", ServeDir::new(&settings.storage_dir));

    let stickman_audio = stickman_audio_dir(&settings);
    if stickman_audio.exists() {
        app = app.nest_service("/media/stickman-audio", ServeDir::new(stickman_audio));
    }

    let cors = CorsLayer::permissive()
        .expose_headers([HeaderName::from_static("mcp-session-id")]);
    let app = app.layer(cors).with_state(state);

    let addr = format!("{}:{}", settings.host, settings.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Falha ao bindar porta do servidor");
    println!("InstaTikYou Rust Server rodando em http://{addr}");
    axum::serve(listener, app).await.expect("Erro no servidor HTTP");
}

async fn studio_home(State(state): State<AppState>) -> impl IntoResponse {
    let index_path = state.settings.static_dir.join("index.html");
    match tokio::fs::read(&index_path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
            bytes,
        )
            .into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "index.html não encontrado").into_response(),
    }
}

async fn healthcheck(State(state): State<AppState>) -> Json<Value> {
    let eff = state.effective_settings().await;
    let ffmpeg_ok = resolve_ffmpeg_executable(&eff).is_ok();
    let earshot_ok = is_earshot_available();
    Json(json!({
        "status": "healthy",
        "engine": "rust-axum",
        "project": eff.project_name,
        "ffmpeg_available": ffmpeg_ok,
        "earshot_available": earshot_ok,
        "google_api_configured": !eff.google_api_key.is_empty(),
        "deepseek_configured": !eff.deepseek_api_key.is_empty(),
        "kaggle_worker_configured": !eff.kaggle_worker_url.is_empty(),
        "turso_configured": state.db.is_turso(),
        "r2_configured": !eff.r2_endpoint.is_empty(),
        "postiz_configured": !eff.postiz_api_url.is_empty(),
    }))
}

async fn list_library(State(state): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(get_library_manifest(&state.settings)).unwrap())
}

async fn render_3d_backdrop(
    State(state): State<AppState>,
    Path(scene_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let valid = SCENES_3D_META.iter().any(|(id, _, _, _)| *id == scene_id);
    if !valid {
        return Err(api_err(StatusCode::NOT_FOUND, "Cenário 3D não encontrado."));
    }
    let out_png = state
        .settings
        .storage_dir
        .join("assets")
        .join("scenes_3d")
        .join(format!("{scene_id}.png"));
    Ok(Json(json!({
        "scene_id": scene_id,
        "url": format!("/media/assets/scenes_3d/{}", out_png.file_name().unwrap().to_string_lossy()),
    })))
}

#[derive(Deserialize)]
struct CurveSampleRequest {
    p1x: f64,
    p1y: f64,
    p2x: f64,
    p2y: f64,
    #[serde(default = "default_steps")]
    steps: usize,
}
fn default_steps() -> usize { 60 }

#[derive(Deserialize)]
struct CurveCreateRequest {
    name: String,
    #[serde(default)]
    description: String,
    p1x: f64,
    p1y: f64,
    p2x: f64,
    p2y: f64,
    #[serde(default = "default_graph_mode")]
    graph_mode: String,
}
fn default_graph_mode() -> String { "speed".to_string() }

async fn list_curves(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let mut items: Vec<Value> = builtin_presets()
        .into_iter()
        .map(|p| {
            let samples = sample_curve(p.p1x, p.p1y, p.p2x, p.p2y, 40);
            json!({
                "slug": p.slug,
                "name": p.name,
                "description": p.description,
                "p1x": p.p1x,
                "p1y": p.p1y,
                "p2x": p.p2x,
                "p2y": p.p2y,
                "graph_mode": p.graph_mode,
                "builtin": true,
                "samples": samples,
            })
        })
        .collect();

    let custom = state
        .db
        .list_custom_curves()
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    for c in custom {
        let samples = sample_curve(c.p1x, c.p1y, c.p2x, c.p2y, 40);
        items.push(json!({
            "slug": c.slug,
            "name": c.name,
            "description": c.description,
            "p1x": c.p1x,
            "p1y": c.p1y,
            "p2x": c.p2x,
            "p2y": c.p2y,
            "graph_mode": c.graph_mode,
            "builtin": false,
            "samples": samples,
        }));
    }

    Ok(Json(json!({ "presets": items })))
}

async fn sample_custom_curve(Json(body): Json<CurveSampleRequest>) -> Json<Value> {
    let steps = body.steps.clamp(10, 120);
    Json(json!({
        "samples": sample_curve(body.p1x, body.p1y, body.p2x, body.p2y, steps)
    }))
}

async fn create_curve(
    State(state): State<AppState>,
    Json(body): Json<CurveCreateRequest>,
) -> ApiResult<Json<Value>> {
    let re = Regex::new(r"[^a-z0-9]+").unwrap();
    let lower = body.name.to_lowercase();
    let slug_raw = re.replace_all(&lower, "_");
    let slug = slug_raw.trim_matches('_').to_string();
    let slug = if slug.is_empty() { "custom_curve".to_string() } else { slug };

    let is_builtin = builtin_presets().iter().any(|p| p.slug == slug);
    let exists = state
        .db
        .custom_curve_exists(&slug)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if is_builtin || exists {
        return Err(api_err(StatusCode::CONFLICT, "Já existe uma curva com esse nome."));
    }

    let rec = CustomCurveRecord {
        slug: slug.clone(),
        name: body.name.clone(),
        description: body.description,
        p1x: body.p1x,
        p1y: body.p1y,
        p2x: body.p2x,
        p2y: body.p2y,
        graph_mode: body.graph_mode,
    };
    state
        .db
        .insert_custom_curve(&rec)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({ "slug": slug, "name": body.name })))
}

async fn list_voices() -> Json<Value> {
    Json(json!({ "voices": GEMINI_VOICES }))
}

#[derive(Deserialize)]
struct TtsGenerateRequest {
    text: String,
    #[serde(default = "default_voice")]
    voice_name: String,
    #[serde(default = "default_voice_style")]
    voice_style: String,
    #[serde(default)]
    use_kaggle: bool,
    #[serde(default)]
    engine: Option<String>,
    #[serde(default)]
    reference_audio_path: Option<String>,
    #[serde(default)]
    reference_text: Option<String>,
    #[serde(default)]
    style_prompt: Option<String>,
    #[serde(default)]
    output_path: Option<String>,
}
fn default_voice() -> String { "Charon".to_string() }
fn default_voice_style() -> String {
    "Narrador de curiosidades e histórias reais virais em português do Brasil, ritmo dinâmico".to_string()
}

#[derive(Deserialize)]
struct ScriptGenerateRequest {
    topic: String,
    #[serde(default = "default_target_scenes")]
    target_scenes: usize,
}
fn default_target_scenes() -> usize { 10 }

async fn synthesize_voice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TtsGenerateRequest>,
) -> ApiResult<Json<Value>> {
    let client = state
        .security
        .authenticate_sensitive_api(&headers)
        .map_err(|(code, msg)| api_err(StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED), msg))?;
    if let Err(retry) = state.security.check_rate_limit(&client.name).await {
        return Err(api_err(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Limite de taxa excedido. Tente novamente em {retry}s."),
        ));
    }
    let eff = state.effective_settings().await;
    let has_clone_opts = body.engine.is_some()
        || body.reference_audio_path.is_some()
        || body.output_path.is_some();
    let res = if has_clone_opts {
        let opts = KaggleVoiceOptions {
            engine: body.engine.clone(),
            reference_audio_path: body.reference_audio_path.clone(),
            reference_text: body.reference_text.clone(),
            style_prompt: body.style_prompt.clone(),
            output_path: body.output_path.clone(),
        };
        generate_voice_via_kaggle_ext(&eff, &body.text, &body.voice_name, "preview", &opts)
            .await
            .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?
    } else {
        generate_voice_audio(
            &eff,
            &body.text,
            &body.voice_name,
            &body.voice_style,
            "preview",
            body.use_kaggle,
        )
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?
    };
    let svc = if res.voice_name.contains("Kaggle") { "kaggle_tts" } else { "gemini_tts" };
    let _ = state.db.log_usage(svc, res.duration_seconds, 0.0).await;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn build_script(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ScriptGenerateRequest>,
) -> ApiResult<Json<Value>> {
    let client = state
        .security
        .authenticate_sensitive_api(&headers)
        .map_err(|(code, msg)| api_err(StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED), msg))?;
    if let Err(retry) = state.security.check_rate_limit(&client.name).await {
        return Err(api_err(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Limite de taxa excedido. Tente novamente em {retry}s."),
        ));
    }
    let eff = state.effective_settings().await;
    let scene_ids: Vec<&str> = SCENES_3D_META.iter().map(|(id, _, _, _)| *id).collect();
    let res = generate_viral_script(
        &eff,
        &body.topic,
        EXPRESSIONS_LIST,
        &scene_ids,
        body.target_scenes.clamp(3, 30),
    )
    .await
    .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?;
    let _ = state.db.log_usage("gemini_text", 1.0, 0.0).await;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct ProjectCreateRequest {
    title: String,
    #[serde(default = "default_style")]
    style: String,
    #[serde(default = "default_voice")]
    voice_name: String,
    #[serde(default = "default_voice_style")]
    voice_style: String,
    #[serde(default = "default_bgm")]
    bgm_id: String,
    #[serde(default = "default_aspect_ratio_req")]
    aspect_ratio: String,
    #[serde(default = "default_pipeline_mode_req")]
    pipeline_mode: String,
    #[serde(default)]
    scenes: Vec<SceneInput>,
}
fn default_style() -> String { "rick-clips-2d3d".to_string() }
fn default_bgm() -> String { "bgm-carefree".to_string() }
fn default_aspect_ratio_req() -> String { "9:16".to_string() }
fn default_pipeline_mode_req() -> String { "short".to_string() }

async fn list_projects(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let projects = state
        .db
        .list_projects()
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "projects": projects })))
}

async fn create_project(
    State(state): State<AppState>,
    Json(body): Json<ProjectCreateRequest>,
) -> ApiResult<Json<Value>> {
    let scenes = if body.scenes.is_empty() {
        vec![SceneInput {
            narration_text: body.title.clone(),
            duration_seconds: 3.0,
            scene_3d_id: "office_coffee_3d".to_string(),
            char_head: "head_cream".to_string(),
            char_expression: "surprised".to_string(),
            char_hair: "dark_swoop".to_string(),
            char_pose: "holding_item".to_string(),
            char_outfit: "office_shirt".to_string(),
            char_prop: "none".to_string(),
            curve_preset: "pico".to_string(),
            camera_motion: "zoom_in".to_string(),
        }]
    } else {
        body.scenes.clone()
    };
    let aspect = if body.aspect_ratio.trim() == "16:9" { "16:9" } else { "9:16" };
    let mode = if body.pipeline_mode.trim() == "long" { "long" } else { "short" };
    let project = state
        .db
        .create_project_with_format(
            &body.title,
            &body.style,
            &body.voice_name,
            &body.voice_style,
            &body.bgm_id,
            aspect,
            mode,
            &scenes,
        )
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    // Seed initial timeline_clips from scenes so CapCut-style editor shows them immediately
    let mut cursor_ms: i64 = 0;
    for (idx, sc) in project.scenes.iter().enumerate() {
        let dur_ms = ((sc.duration_seconds.max(0.8)) * 1000.0).round() as i64;
        let bg_url = format!("/media/assets/scenes_3d/{}.png", sc.scene_3d_id);
        let _ = state
            .db
            .add_timeline_clip(
                project.id,
                &TimelineClipInput {
                    track: "video".to_string(),
                    label: format!("Cena {}: {}", idx + 1, sc.scene_3d_id),
                    source_path: String::new(),
                    source_url: bg_url,
                    start_ms: cursor_ms,
                    duration_ms: dur_ms,
                    trim_start_ms: 0,
                    volume: 1.0,
                    meta_json: "{}".to_string(),
                },
            )
            .await;
        if !sc.narration_text.trim().is_empty() {
            let _ = state
                .db
                .add_timeline_clip(
                    project.id,
                    &TimelineClipInput {
                        track: "captions".to_string(),
                        label: sc.narration_text.clone(),
                        source_path: String::new(),
                        source_url: String::new(),
                        start_ms: cursor_ms,
                        duration_ms: dur_ms,
                        trim_start_ms: 0,
                        volume: 1.0,
                        meta_json: "{}".to_string(),
                    },
                )
                .await;
        }
        cursor_ms += dur_ms;
    }

    Ok(Json(serde_json::to_value(project).unwrap()))
}

async fn render_project(
    State(state): State<AppState>,
    Path(project_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let project = state
        .db
        .get_project(project_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "Projeto não encontrado."))?;

    state
        .db
        .update_project_status(project.id, "rendering", "")
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let bg_state = state.clone();
    tokio::spawn(async move {
        execute_render_job(bg_state, project_id).await;
    });

    Ok(Json(json!({ "status": "rendering", "project_id": project_id })))
}

async fn execute_render_job(state: AppState, project_id: i64) {
    let temp_frames_dir = state
        .settings
        .storage_dir
        .join("temp")
        .join(format!("project_{project_id}"));

    let res: Result<(), String> = async {
        ensure_storage_dirs(&state.settings);
        let mut project = state
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| "Projeto não encontrado".to_string())?;

        if temp_frames_dir.exists() {
            let _ = std::fs::remove_dir_all(&temp_frames_dir);
        }
        std::fs::create_dir_all(&temp_frames_dir).map_err(|e| e.to_string())?;

        let scenes_needing_audio: Vec<_> = project
            .scenes
            .iter()
            .filter(|s| {
                !s.narration_text.trim().is_empty()
                    && (s.audio_path.is_empty() || !std::path::Path::new(&s.audio_path).exists())
            })
            .collect();

        let has_all_individual = project
            .scenes
            .iter()
            .filter(|s| !s.narration_text.trim().is_empty())
            .all(|s| !s.audio_path.is_empty() && std::path::Path::new(&s.audio_path).exists());

        let mut master_wav_direct: Option<PathBuf> = None;

        if !scenes_needing_audio.is_empty() && !has_all_individual {
            let full_text: String = project
                .scenes
                .iter()
                .map(|s| s.narration_text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");

            let eff = state.effective_settings().await;
            let tts_res = generate_voice_audio(
                &eff,
                &full_text,
                &project.voice_name,
                &project.voice_style,
                &format!("p{}_master", project.id),
                false,
            )
            .await?;

            master_wav_direct = Some(PathBuf::from(&tts_res.audio_path));
            let total_audio_dur = (project.scenes.len() as f64 * 1.2).max(tts_res.duration_seconds);
            let total_chars: usize = project
                .scenes
                .iter()
                .map(|s| s.narration_text.trim().chars().count().max(1))
                .sum::<usize>()
                .max(1);

            for sc in &mut project.scenes {
                let weight = sc.narration_text.trim().chars().count().max(1) as f64 / total_chars as f64;
                let dur = ((total_audio_dur * weight) * 100.0).round() / 100.0;
                sc.duration_seconds = dur.max(1.0);
                let _ = state.db.update_scene_duration(sc.id, sc.duration_seconds).await;
            }
        }

        let wav_files: Vec<PathBuf> = project
            .scenes
            .iter()
            .filter(|s| !s.audio_path.is_empty() && std::path::Path::new(&s.audio_path).exists())
            .map(|s| PathBuf::from(&s.audio_path))
            .collect();

        let total_duration: f64 = project.scenes.iter().map(|s| s.duration_seconds).sum();
        let scene_durations: Vec<f64> = project.scenes.iter().map(|s| s.duration_seconds).collect();

        let settings_clone = state.settings.clone();
        let scenes_clone = project.scenes.clone();
        let frames_clone = temp_frames_dir.clone();
        let (w, h) = if project.aspect_ratio.trim() == "16:9" {
            (1920u32, 1080u32)
        } else {
            (1080u32, 1920u32)
        };
        tokio::task::spawn_blocking(move || {
            render_project_frames(&settings_clone, &scenes_clone, &frames_clone, project_id, w, h)
        })
        .await
        .map_err(|e| e.to_string())??;

        let master_wav = master_wav_direct
            .clone()
            .unwrap_or_else(|| temp_frames_dir.join("master.wav"));
        let has_audio = if master_wav_direct.is_some() {
            master_wav.exists()
        } else {
            concat_wav_files(&wav_files, &master_wav)? > 0.0
        };

        let bgm_path = resolve_bgm_path(&state.settings, &project.bgm_id);
        let output_mp4 = state
            .settings
            .storage_dir
            .join("renders")
            .join(format!("instatikyou_{}.mp4", project.id));

        let settings_ff = state.settings.clone();
        let frames_ff = temp_frames_dir.clone();
        let wav_opt = if has_audio { Some(master_wav) } else { None };
        let out_clone = output_mp4.clone();
        tokio::task::spawn_blocking(move || {
            assemble_mp4(
                &settings_ff,
                &frames_ff,
                wav_opt.as_deref(),
                &out_clone,
                30,
                bgm_path.as_deref(),
                &scene_durations,
            )
        })
        .await
        .map_err(|e| e.to_string())??;

        let dur_rounded = (total_duration * 100.0).round() / 100.0;
        state
            .db
            .complete_project_render(project.id, &output_mp4.to_string_lossy(), dur_rounded)
            .await?;
        Ok(())
    }
    .await;

    if let Err(err) = res {
        let _ = state.db.update_project_status(project_id, "failed", &err).await;
    }
    let _ = std::fs::remove_dir_all(&temp_frames_dir);
}

async fn delete_project(
    State(state): State<AppState>,
    Path(project_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let deleted = state
        .db
        .delete_project(project_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    match deleted {
        None => Err(api_err(StatusCode::NOT_FOUND, "Projeto não encontrado.")),
        Some(path) => {
            if !path.is_empty() {
                let _ = std::fs::remove_file(path);
            }
            Ok(Json(json!({ "deleted": true, "project_id": project_id })))
        }
    }
}

async fn kaggle_health(State(state): State<AppState>) -> Json<Value> {
    let eff = state.effective_settings().await;
    Json(check_kaggle_health(&eff).await)
}

#[derive(Deserialize)]
struct KaggleRegisterRequest {
    url: String,
}

async fn kaggle_register(
    State(state): State<AppState>,
    Json(body): Json<KaggleRegisterRequest>,
) -> ApiResult<Json<Value>> {
    let clean = body.url.trim().trim_end_matches('/').to_string();
    if !(clean.starts_with("https://") || clean.starts_with("http://")) {
        return Err(api_err(StatusCode::BAD_REQUEST, "URL inválida para o Kaggle Worker."));
    }
    state
        .db
        .set_setting("kaggle_worker_url", &clean)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let _ = state
        .db
        .set_setting("kaggle_registered_at", &chrono::Utc::now().to_rfc3339())
        .await;
    {
        let mut guard = state.kaggle_url.write().await;
        *guard = clean.clone();
    }
    Ok(Json(json!({ "ok": true, "kaggle_worker_url": clean })))
}

async fn kaggle_video(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<KaggleVideoRequest>,
) -> ApiResult<Json<Value>> {
    let client = state
        .security
        .authenticate_sensitive_api(&headers)
        .map_err(|(code, msg)| api_err(StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED), msg))?;
    if let Err(retry) = state.security.check_rate_limit(&client.name).await {
        return Err(api_err(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Limite de taxa excedido. Tente novamente em {retry}s."),
        ));
    }
    let eff = state.effective_settings().await;
    let (path, url) = generate_video_kaggle(&eff, &body)
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?;
    let _ = state.db.log_usage("kaggle_video", 1.0, 0.0).await;
    Ok(Json(json!({
        "video_path": path.to_string_lossy(),
        "video_url": url,
        "model": body.model
    })))
}

async fn kaggle_llm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<KaggleLlmRequest>,
) -> ApiResult<Json<Value>> {
    let client = state
        .security
        .authenticate_sensitive_api(&headers)
        .map_err(|(code, msg)| api_err(StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED), msg))?;
    if let Err(retry) = state.security.check_rate_limit(&client.name).await {
        return Err(api_err(
            StatusCode::TOO_MANY_REQUESTS,
            format!("Limite de taxa excedido. Tente novamente em {retry}s."),
        ));
    }
    let eff = state.effective_settings().await;
    let res = generate_llm_kaggle(&eff, &body)
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?;
    let _ = state.db.log_usage("kaggle_llm", 1.0, 0.0).await;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct TrafficCampaignCreateRequest {
    project_id: Option<i64>,
    seo_title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    hashtags: Vec<String>,
    #[serde(default)]
    platforms: Vec<String>,
    #[serde(default)]
    scheduled_at: String,
}

async fn optimize_traffic(
    State(state): State<AppState>,
    Json(body): Json<TrafficOptimizeRequest>,
) -> Json<Value> {
    let meta = generate_seo_metadata(&state.settings, &body).await;
    Json(serde_json::to_value(meta).unwrap())
}

async fn list_traffic_campaigns(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let items = state
        .db
        .list_traffic_campaigns()
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "campaigns": items })))
}

async fn create_traffic_campaign(
    State(state): State<AppState>,
    Json(body): Json<TrafficCampaignCreateRequest>,
) -> ApiResult<Json<Value>> {
    let hashtags_str = body.hashtags.join(" ");
    let platforms_str = if body.platforms.is_empty() {
        "youtube_shorts,tiktok,instagram_reels".to_string()
    } else {
        body.platforms.join(",")
    };
    let id = state
        .db
        .insert_traffic_campaign(
            body.project_id,
            &body.seo_title,
            &body.description,
            &hashtags_str,
            &platforms_str,
            &body.scheduled_at,
        )
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "id": id, "status": "queued" })))
}

async fn mcp_get() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(axum::http::header::ALLOW, "POST, DELETE")],
        Json(json!({ "error": "Use POST /mcp para requisições MCP Streamable HTTP ou DELETE /mcp para encerrar sessão." })),
    )
}

async fn mcp_delete(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let client = match state.security.authenticate_mcp(&headers) {
        Ok(c) => c,
        Err((code, msg)) => {
            return (
                StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED),
                Json(json!({ "error": msg })),
            )
                .into_response();
        }
    };
    let sid = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !sid.is_empty() {
        let _ = state.security.delete_session(sid, &client.name).await;
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn mcp_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let started = std::time::Instant::now();
    let client = match state.security.authenticate_mcp(&headers) {
        Ok(c) => c,
        Err((code, msg)) => {
            append_audit_log(
                &state.settings.storage_dir,
                &AuditRecord {
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    client: "unauthorized".to_string(),
                    session_id: None,
                    endpoint: "/mcp".to_string(),
                    method: body["method"].as_str().unwrap_or("").to_string(),
                    tool: body["params"]["name"].as_str().map(str::to_string),
                    status: format!("auth_error_{code}"),
                    latency_ms: started.elapsed().as_millis(),
                },
            );
            return (
                StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED),
                [(axum::http::header::WWW_AUTHENTICATE, "Bearer realm=\"dezafira-mcp\"")],
                Json(json!({
                    "jsonrpc": "2.0",
                    "id": body.get("id").cloned().unwrap_or(Value::Null),
                    "error": { "code": -32001, "message": msg }
                })),
            )
                .into_response();
        }
    };

    if let Err(retry_after) = state.security.check_rate_limit(&client.name).await {
        append_audit_log(
            &state.settings.storage_dir,
            &AuditRecord {
                timestamp: chrono::Utc::now().to_rfc3339(),
                client: client.name.clone(),
                session_id: headers
                    .get("mcp-session-id")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string),
                endpoint: "/mcp".to_string(),
                method: body["method"].as_str().unwrap_or("").to_string(),
                tool: body["params"]["name"].as_str().map(str::to_string),
                status: "rate_limited_429".to_string(),
                latency_ms: started.elapsed().as_millis(),
            },
        );
        let mut resp_headers = HeaderMap::new();
        if let Ok(hv) = HeaderValue::from_str(&retry_after.to_string()) {
            resp_headers.insert(axum::http::header::RETRY_AFTER, hv);
        }
        return (
            StatusCode::TOO_MANY_REQUESTS,
            resp_headers,
            Json(json!({
                "jsonrpc": "2.0",
                "id": body.get("id").cloned().unwrap_or(Value::Null),
                "error": { "code": -32029, "message": format!("Rate limit excedido. Tente novamente em {retry_after}s.") }
            })),
        )
            .into_response();
    }

    let incoming_sid = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let method_name = body["method"].as_str().unwrap_or("");
    if method_name != "initialize" {
        if let Some(ref sid) = incoming_sid {
            if !state.security.validate_session(sid, &client.name).await {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": body.get("id").cloned().unwrap_or(Value::Null),
                        "error": { "code": -32002, "message": "Sessão MCP inválida ou expirada. Execute initialize novamente." }
                    })),
                )
                    .into_response();
            }
        }
    }

    let eff = state.effective_settings().await;
    let dispatch = handle_mcp_jsonrpc(&eff, &state.db, &body).await;

    let mut resp_headers = HeaderMap::new();
    let mut active_sid = incoming_sid;
    if let Some(ref proto) = dispatch.protocol_version {
        let sess = state.security.create_session(&client.name, proto).await;
        if let Ok(hv) = HeaderValue::from_str(&sess.id) {
            resp_headers.insert(HeaderName::from_static("mcp-session-id"), hv);
        }
        active_sid = Some(sess.id);
    }

    let svc_tag = match &dispatch.tool_name {
        Some(t) => format!("mcp:{}:{t}", client.name),
        None => format!("mcp:{}:{}", client.name, dispatch.method),
    };
    let _ = state.db.log_usage(&svc_tag, 1.0, 0.0).await;
    append_audit_log(
        &state.settings.storage_dir,
        &AuditRecord {
            timestamp: chrono::Utc::now().to_rfc3339(),
            client: client.name,
            session_id: active_sid,
            endpoint: "/mcp".to_string(),
            method: dispatch.method,
            tool: dispatch.tool_name,
            status: if dispatch.ok { "ok".to_string() } else { "error".to_string() },
            latency_ms: started.elapsed().as_millis(),
        },
    );

    match dispatch.response {
        Some(payload) => (StatusCode::OK, resp_headers, Json(payload)).into_response(),
        None => (StatusCode::ACCEPTED, resp_headers).into_response(),
    }
}

async fn admin_mcp_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let _client = state
        .security
        .authenticate_sensitive_api(&headers)
        .map_err(|(code, msg)| api_err(StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED), msg))?;
    let logs = read_recent_audit_logs(&state.settings.storage_dir, 50);
    Ok(Json(json!({
        "mcp_auth_configured": state.security.has_tokens_configured(),
        "recent_calls": logs
    })))
}

async fn hermes_chat(
    State(state): State<AppState>,
    Json(body): Json<HermesChatRequest>,
) -> ApiResult<Json<Value>> {
    let eff = state.effective_settings().await;
    let res = run_hermes_chat(&eff, &state.db, &body)
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn hermes_history(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let msgs = state
        .db
        .list_hermes_messages("default", 40)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "messages": msgs })))
}

async fn hermes_clear(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    state
        .db
        .clear_hermes_messages("default")
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "cleared": true })))
}

#[derive(Deserialize)]
struct ProductUpsertRequest {
    slug: String,
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    target_audience: String,
    #[serde(default)]
    tone: String,
    #[serde(default)]
    cta_url: String,
}

async fn list_products(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let products = state
        .db
        .list_products()
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "products": products })))
}

async fn upsert_product(
    State(state): State<AppState>,
    Json(body): Json<ProductUpsertRequest>,
) -> ApiResult<Json<Value>> {
    let slug = body.slug.trim().to_lowercase().replace(' ', "-");
    if slug.is_empty() || body.name.trim().is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "Slug e nome do produto são obrigatórios."));
    }
    let rec = ProductContextRecord {
        slug: slug.clone(),
        name: body.name.trim().to_string(),
        summary: body.summary,
        target_audience: body.target_audience,
        tone: body.tone,
        cta_url: body.cta_url,
        updated_at: String::new(),
    };
    state
        .db
        .upsert_product(&rec)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true, "slug": slug })))
}

async fn admin_overview(State(state): State<AppState>) -> Json<Value> {
    let eff = state.effective_settings().await;
    let uptime_secs = (chrono::Utc::now() - state.started_at).num_seconds().max(0);

    let db_t0 = std::time::Instant::now();
    let usage = state.db.list_usage_stats().await.unwrap_or_default();
    let db_latency_ms = db_t0.elapsed().as_millis() as u64;

    let kaggle_health = check_kaggle_health(&eff).await;
    let registered_at = state
        .db
        .get_setting("kaggle_registered_at")
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let kaggle_online_mins = chrono::DateTime::parse_from_rfc3339(&registered_at)
        .ok()
        .map(|dt| (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_minutes().max(0))
        .unwrap_or(0);

    let total_cost_usd: f64 = usage.iter().map(|u| u.estimated_cost_usd).sum();
    let gemini_tts_today: i64 = usage
        .iter()
        .find(|u| u.service == "gemini_tts")
        .map(|u| u.calls_today)
        .unwrap_or(0);

    Json(json!({
        "server": {
            "engine": "rust-axum",
            "started_at": state.started_at.to_rfc3339(),
            "uptime_seconds": uptime_secs,
            "render_free_sleep_minutes": 15,
            "ffmpeg_available": resolve_ffmpeg_executable(&eff).is_ok()
        },
        "turso": {
            "configured": state.db.is_turso(),
            "status": if state.db.is_turso() { "Online (Turso libSQL)" } else { "Local (SQLite)" },
            "latency_ms": db_latency_ms
        },
        "deepseek": {
            "configured": !eff.deepseek_api_key.is_empty(),
            "model": eff.deepseek_model
        },
        "gemini": {
            "configured": !eff.google_api_key.is_empty(),
            "tts_model": eff.gemini_tts_model,
            "text_model": eff.gemini_text_model,
            "tts_calls_today": gemini_tts_today,
            "free_tts_daily_limit": 10
        },
        "kaggle": {
            "configured": !eff.kaggle_worker_url.is_empty(),
            "reachable": kaggle_health["reachable"].as_bool().unwrap_or(false),
            "worker": kaggle_health["worker"],
            "error": kaggle_health["error"],
            "registered_at": registered_at,
            "session_online_minutes": kaggle_online_mins,
            "max_session_hours": 9,
            "weekly_quota_hours": 30
        },
        "usage": usage,
        "costs": {
            "total_usd": (total_cost_usd * 10000.0).round() / 10000.0,
            "total_brl": (total_cost_usd * 5.8 * 100.0).round() / 100.0
        }
    }))
}

#[derive(Deserialize)]
struct TimelineClipPatchRequest {
    start_ms: Option<i64>,
    duration_ms: Option<i64>,
    volume: Option<f64>,
    label: Option<String>,
}

#[derive(Deserialize)]
struct OpenverseQuery {
    q: String,
    #[serde(default = "default_ov_type")]
    media_type: String,
}
fn default_ov_type() -> String { "images".to_string() }

async fn generate_sfx(
    State(state): State<AppState>,
    Json(body): Json<SfxGenerateRequest>,
) -> ApiResult<Json<Value>> {
    let settings = state.settings.clone();
    let res = tokio::task::spawn_blocking(move || {
        generate_sfx_earshot(&settings, &body.prompt, body.duration_seconds)
    })
    .await
    .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn search_openverse(Query(q): Query<OpenverseQuery>) -> ApiResult<Json<Value>> {
    let media_type = if q.media_type == "audio" { "audio" } else { "images" };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("DesafiraRust/2.1")
        .build()
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let resp = client
        .get(format!("https://api.openverse.org/v1/{media_type}/"))
        .query(&[("q", q.q.as_str()), ("page_size", "8")])
        .send()
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, format!("Erro Openverse: {e}")))?;
    let val: Value = resp
        .json()
        .await
        .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e.to_string()))?;
    let items: Vec<Value> = val["results"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(8)
                .map(|r| {
                    json!({
                        "title": r["title"],
                        "url": r["url"],
                        "thumbnail": r["thumbnail"],
                        "license": r["license"],
                        "creator": r["creator"]
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Json(json!({ "media_type": media_type, "query": q.q, "results": items })))
}

async fn get_project_timeline(
    State(state): State<AppState>,
    Path(project_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let project = state
        .db
        .get_project(project_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "Projeto não encontrado."))?;
    let clips = state
        .db
        .list_timeline_clips(project_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "project": project, "clips": clips })))
}

async fn add_project_timeline_clip(
    State(state): State<AppState>,
    Path(project_id): Path<i64>,
    Json(body): Json<TimelineClipInput>,
) -> ApiResult<Json<Value>> {
    let clip = state
        .db
        .add_timeline_clip(project_id, &body)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::to_value(clip).unwrap()))
}

async fn patch_timeline_clip(
    State(state): State<AppState>,
    Path(clip_id): Path<i64>,
    Json(body): Json<TimelineClipPatchRequest>,
) -> ApiResult<Json<Value>> {
    state
        .db
        .update_timeline_clip(
            clip_id,
            body.start_ms,
            body.duration_ms,
            body.volume,
            body.label.as_deref(),
        )
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true, "clip_id": clip_id })))
}

async fn remove_timeline_clip(
    State(state): State<AppState>,
    Path(clip_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    state
        .db
        .delete_timeline_clip(clip_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "deleted": true, "clip_id": clip_id })))
}

async fn render_project_timeline(
    State(state): State<AppState>,
    Path(project_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let project = state
        .db
        .get_project(project_id)
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .ok_or_else(|| api_err(StatusCode::NOT_FOUND, "Projeto não encontrado."))?;

    state
        .db
        .update_project_status(project.id, "rendering", "Preparando faixas da timeline...")
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let bg_state = state.clone();
    tokio::spawn(async move {
        execute_timeline_render_job(bg_state, project_id).await;
    });

    Ok(Json(json!({ "status": "rendering", "project_id": project_id })))
}

async fn execute_timeline_render_job(state: AppState, project_id: i64) {
    let res: Result<(), String> = async {
        ensure_storage_dirs(&state.settings);
        let project = state
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| "Projeto não encontrado".to_string())?;
        let mut clips = state.db.list_timeline_clips(project_id).await?;

        // Download remote http(s) assets (e.g. Openverse images/audio) to local temp cache if needed
        let dl_dir = state
            .settings
            .storage_dir
            .join("temp")
            .join(format!("timeline_dl_{project_id}"));
        let _ = std::fs::create_dir_all(&dl_dir);
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("DesafiraRust/2.1")
            .build()
            .map_err(|e| e.to_string())?;

        for c in &mut clips {
            if c.source_path.trim().is_empty() && c.source_url.starts_with("http") {
                if let Ok(resp) = http.get(&c.source_url).send().await {
                    if resp.status().is_success() {
                        let ct = resp
                            .headers()
                            .get(reqwest::header::CONTENT_TYPE)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_lowercase();
                        let ext = if ct.contains("png") {
                            "png"
                        } else if ct.contains("webp") {
                            "webp"
                        } else if ct.contains("mpeg") || ct.contains("mp3") {
                            "mp3"
                        } else if ct.contains("wav") {
                            "wav"
                        } else if ct.contains("mp4") {
                            "mp4"
                        } else if c.track == "music" || c.track == "sfx" || c.track == "tts" {
                            "mp3"
                        } else {
                            "jpg"
                        };
                        if let Ok(bytes) = resp.bytes().await {
                            let local_file = dl_dir.join(format!("clip_{}.{ext}", c.id));
                            if std::fs::write(&local_file, &bytes).is_ok() {
                                c.source_path = local_file.to_string_lossy().to_string();
                            }
                        }
                    }
                }
            }
        }

        let output_mp4 = state
            .settings
            .storage_dir
            .join("renders")
            .join(format!("timeline_{project_id}.mp4"));

        let settings_clone = state.settings.clone();
        let proj_clone = project.clone();
        let out_clone = output_mp4.clone();
        let (final_path, dur_s) = tokio::task::spawn_blocking(move || {
            render_timeline_mp4(&settings_clone, &proj_clone, &clips, &out_clone)
        })
        .await
        .map_err(|e| e.to_string())??;

        let _ = std::fs::remove_dir_all(&dl_dir);
        state
            .db
            .complete_project_render(project_id, &final_path.to_string_lossy(), dur_s)
            .await?;
        Ok(())
    }
    .await;

    if let Err(err) = res {
        let _ = state.db.update_project_status(project_id, "failed", &err).await;
    }
}
