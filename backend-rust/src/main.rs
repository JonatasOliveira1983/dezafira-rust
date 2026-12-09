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
mod traffic;
mod tts;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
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
use db::{CustomCurveRecord, DbPool, ProductContextRecord, SceneInput};
use ffmpeg::{assemble_mp4, concat_wav_files, resolve_ffmpeg_executable};
use hermes::{run_hermes_chat, HermesChatRequest};
use kaggle_client::{check_kaggle_health, generate_llm_kaggle, generate_video_kaggle, KaggleLlmRequest, KaggleVideoRequest};
use library::{ensure_storage_dirs, get_library_manifest, resolve_bgm_path, stickman_audio_dir, EXPRESSIONS_LIST, SCENES_3D_META};
use mcp::handle_mcp_jsonrpc;
use render::render_project_frames;
use traffic::{generate_seo_metadata, TrafficOptimizeRequest};
use tts::{generate_viral_script, generate_voice_audio, GEMINI_VOICES};

#[derive(Clone)]
struct AppState {
    settings: Settings,
    db: DbPool,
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

    let state = AppState {
        settings: settings.clone(),
        db,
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
        .route("/kaggle/health", get(kaggle_health))
        .route("/kaggle/register", post(kaggle_register))
        .route("/kaggle/video", post(kaggle_video))
        .route("/kaggle/llm", post(kaggle_llm))
        .route("/traffic/optimize", post(optimize_traffic))
        .route("/traffic/campaigns", get(list_traffic_campaigns).post(create_traffic_campaign))
        .route("/hermes/chat", post(hermes_chat))
        .route("/hermes/history", get(hermes_history).delete(hermes_clear))
        .route("/products", get(list_products).post(upsert_product))
        .route("/admin/overview", get(admin_overview));

    let mut app = Router::new()
        .route("/", get(studio_home))
        .route("/health", get(healthcheck))
        .route("/mcp", post(mcp_endpoint))
        .nest("/api/v1", api_v1)
        .nest_service("/static", ServeDir::new(&settings.static_dir))
        .nest_service("/media", ServeDir::new(&settings.storage_dir));

    let stickman_audio = stickman_audio_dir(&settings);
    if stickman_audio.exists() {
        app = app.nest_service("/media/stickman-audio", ServeDir::new(stickman_audio));
    }

    let app = app.layer(CorsLayer::permissive()).with_state(state);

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
    let blender_ok = std::path::Path::new(&eff.blender_path).exists();
    let ffmpeg_ok = resolve_ffmpeg_executable(&eff).is_ok();
    Json(json!({
        "status": "healthy",
        "engine": "rust-axum",
        "project": eff.project_name,
        "blender_available": blender_ok,
        "ffmpeg_available": ffmpeg_ok,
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
    Json(body): Json<TtsGenerateRequest>,
) -> ApiResult<Json<Value>> {
    let eff = state.effective_settings().await;
    let res = generate_voice_audio(
        &eff,
        &body.text,
        &body.voice_name,
        &body.voice_style,
        "preview",
        body.use_kaggle,
    )
    .await
    .map_err(|e| api_err(StatusCode::BAD_GATEWAY, e))?;
    let svc = if res.voice_name.contains("Kaggle") { "kaggle_tts" } else { "gemini_tts" };
    let _ = state.db.log_usage(svc, res.duration_seconds, 0.0).await;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn build_script(
    State(state): State<AppState>,
    Json(body): Json<ScriptGenerateRequest>,
) -> ApiResult<Json<Value>> {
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
    scenes: Vec<SceneInput>,
}
fn default_style() -> String { "rick-clips-2d3d".to_string() }
fn default_bgm() -> String { "bgm-carefree".to_string() }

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
    if body.scenes.is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "O projeto precisa de pelo menos 1 cena."));
    }
    let project = state
        .db
        .create_project(
            &body.title,
            &body.style,
            &body.voice_name,
            &body.voice_style,
            &body.bgm_id,
            &body.scenes,
        )
        .await
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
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
        tokio::task::spawn_blocking(move || {
            render_project_frames(&settings_clone, &scenes_clone, &frames_clone, project_id)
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
    Json(body): Json<KaggleVideoRequest>,
) -> ApiResult<Json<Value>> {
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
    Json(body): Json<KaggleLlmRequest>,
) -> ApiResult<Json<Value>> {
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

async fn mcp_endpoint(State(state): State<AppState>, Json(body): Json<Value>) -> Json<Value> {
    let eff = state.effective_settings().await;
    Json(handle_mcp_jsonrpc(&eff, &state.db, &body).await)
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
