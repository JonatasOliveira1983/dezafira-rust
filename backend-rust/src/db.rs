use chrono::Utc;
use reqwest::Client;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::config::Settings;

#[derive(Clone)]
pub struct TursoClient {
    pipeline_url: String,
    auth_token: String,
    http: Client,
}

#[derive(Clone)]
pub struct DbPool {
    local: Option<Arc<Mutex<Connection>>>,
    turso: Option<TursoClient>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneRecord {
    pub id: i64,
    pub order_index: i64,
    pub narration_text: String,
    pub duration_seconds: f64,
    pub scene_3d_id: String,
    pub char_head: String,
    pub char_expression: String,
    pub char_hair: String,
    pub char_pose: String,
    pub char_outfit: String,
    pub char_prop: String,
    pub curve_preset: String,
    pub camera_motion: String,
    pub audio_url: String,
    #[serde(skip_serializing)]
    pub audio_path: String,
}

fn default_aspect_ratio() -> String { "9:16".to_string() }
fn default_pipeline_mode() -> String { "short".to_string() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: i64,
    pub title: String,
    pub style: String,
    pub status: String,
    pub voice_name: String,
    pub voice_style: String,
    pub bgm_id: String,
    pub duration_seconds: f64,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_pipeline_mode")]
    pub pipeline_mode: String,
    pub video_url: String,
    pub output_video_path: String,
    pub error_message: String,
    pub created_at: String,
    pub scenes: Vec<SceneRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineClipRecord {
    pub id: i64,
    pub project_id: i64,
    pub track: String,
    pub label: String,
    pub source_path: String,
    pub source_url: String,
    pub start_ms: i64,
    pub duration_ms: i64,
    pub trim_start_ms: i64,
    pub volume: f64,
    pub meta_json: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TimelineClipInput {
    pub track: String,
    pub label: String,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub start_ms: i64,
    #[serde(default = "default_clip_duration_ms")]
    pub duration_ms: i64,
    #[serde(default)]
    pub trim_start_ms: i64,
    #[serde(default = "default_clip_volume")]
    pub volume: f64,
    #[serde(default = "default_meta_json")]
    pub meta_json: String,
}

fn default_clip_duration_ms() -> i64 { 3000 }
fn default_clip_volume() -> f64 { 1.0 }
fn default_meta_json() -> String { "{}".to_string() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomCurveRecord {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub p1x: f64,
    pub p1y: f64,
    pub p2x: f64,
    pub p2y: f64,
    pub graph_mode: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrafficCampaignRecord {
    pub id: i64,
    pub project_id: Option<i64>,
    pub seo_title: String,
    pub description: String,
    pub hashtags: String,
    pub platforms: String,
    pub status: String,
    pub scheduled_at: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HermesMessageRecord {
    pub id: i64,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub tool_calls_json: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductContextRecord {
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub target_audience: String,
    pub tone: String,
    pub cta_url: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UsageStatRecord {
    pub service: String,
    pub calls_today: i64,
    pub total_calls: i64,
    pub units_total: f64,
    pub estimated_cost_usd: f64,
    pub last_used: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SceneInput {
    #[serde(default)]
    pub narration_text: String,
    #[serde(default = "default_duration")]
    pub duration_seconds: f64,
    #[serde(default = "default_scene_3d")]
    pub scene_3d_id: String,
    #[serde(default = "default_head")]
    pub char_head: String,
    #[serde(default = "default_expression")]
    pub char_expression: String,
    #[serde(default = "default_hair")]
    pub char_hair: String,
    #[serde(default = "default_pose")]
    pub char_pose: String,
    #[serde(default = "default_outfit")]
    pub char_outfit: String,
    #[serde(default = "default_prop")]
    pub char_prop: String,
    #[serde(default = "default_curve")]
    pub curve_preset: String,
    #[serde(default = "default_camera")]
    pub camera_motion: String,
}

fn default_duration() -> f64 { 1.4 }
fn default_scene_3d() -> String { "office_coffee_3d".to_string() }
fn default_head() -> String { "head_cream".to_string() }
fn default_expression() -> String { "surprised".to_string() }
fn default_hair() -> String { "dark_swoop".to_string() }
fn default_pose() -> String { "holding_item".to_string() }
fn default_outfit() -> String { "office_shirt".to_string() }
fn default_prop() -> String { "none".to_string() }
fn default_curve() -> String { "pico".to_string() }
fn default_camera() -> String { "zoom_in".to_string() }

const SCHEMA_STATEMENTS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS video_projects (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title VARCHAR(200) NOT NULL,
        style VARCHAR(80) DEFAULT 'rick-clips-2d3d',
        status VARCHAR(40) DEFAULT 'draft',
        voice_name VARCHAR(60) DEFAULT 'Charon',
        voice_style VARCHAR(200) DEFAULT 'Narrador rápido de suspense, tom envolvente de storytelling',
        bgm_id VARCHAR(80) DEFAULT 'bgm-carefree',
        script_text TEXT DEFAULT '',
        output_video_path VARCHAR(500) DEFAULT '',
        duration_seconds FLOAT DEFAULT 0.0,
        error_message TEXT DEFAULT '',
        created_at DATETIME,
        updated_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS video_scenes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER REFERENCES video_projects(id) ON DELETE CASCADE,
        order_index INTEGER DEFAULT 0,
        narration_text TEXT DEFAULT '',
        duration_seconds FLOAT DEFAULT 1.4,
        scene_3d_id VARCHAR(100) DEFAULT 'office_coffee_3d',
        char_head VARCHAR(100) DEFAULT 'head_cream',
        char_expression VARCHAR(100) DEFAULT 'surprised',
        char_hair VARCHAR(100) DEFAULT 'dark_swoop',
        char_pose VARCHAR(100) DEFAULT 'holding_item',
        char_outfit VARCHAR(100) DEFAULT 'office_shirt',
        char_prop VARCHAR(100) DEFAULT 'none',
        curve_preset VARCHAR(80) DEFAULT 'pico',
        camera_motion VARCHAR(60) DEFAULT 'zoom_in',
        audio_path VARCHAR(500) DEFAULT ''
    )",
    "CREATE TABLE IF NOT EXISTS curve_presets (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        slug VARCHAR(80) UNIQUE,
        name VARCHAR(120) NOT NULL,
        description VARCHAR(300) DEFAULT '',
        p1x FLOAT DEFAULT 0.16,
        p1y FLOAT DEFAULT 1.0,
        p2x FLOAT DEFAULT 0.3,
        p2y FLOAT DEFAULT 1.0,
        graph_mode VARCHAR(20) DEFAULT 'speed',
        created_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS traffic_campaigns (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER,
        seo_title VARCHAR(250) NOT NULL,
        description TEXT DEFAULT '',
        hashtags TEXT DEFAULT '',
        platforms VARCHAR(200) DEFAULT 'youtube_shorts,tiktok,instagram_reels',
        status VARCHAR(40) DEFAULT 'queued',
        scheduled_at VARCHAR(60) DEFAULT '',
        created_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS app_settings (
        key VARCHAR(120) PRIMARY KEY,
        value TEXT DEFAULT '',
        updated_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS hermes_messages (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id VARCHAR(120) NOT NULL,
        role VARCHAR(30) NOT NULL,
        content TEXT NOT NULL,
        tool_calls_json TEXT DEFAULT '',
        created_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS product_contexts (
        slug VARCHAR(100) PRIMARY KEY,
        name VARCHAR(200) NOT NULL,
        summary TEXT DEFAULT '',
        target_audience VARCHAR(300) DEFAULT '',
        tone VARCHAR(200) DEFAULT '',
        cta_url VARCHAR(300) DEFAULT '',
        updated_at DATETIME
    )",
    "CREATE TABLE IF NOT EXISTS usage_stats (
        service VARCHAR(80) PRIMARY KEY,
        calls_today INTEGER DEFAULT 0,
        total_calls INTEGER DEFAULT 0,
        units_total FLOAT DEFAULT 0.0,
        estimated_cost_usd FLOAT DEFAULT 0.0,
        last_used VARCHAR(40) DEFAULT ''
    )",
    "CREATE TABLE IF NOT EXISTS timeline_clips (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES video_projects(id) ON DELETE CASCADE,
        track VARCHAR(30) NOT NULL,
        label VARCHAR(240) NOT NULL,
        source_path VARCHAR(500) DEFAULT '',
        source_url VARCHAR(500) DEFAULT '',
        start_ms INTEGER DEFAULT 0,
        duration_ms INTEGER DEFAULT 3000,
        trim_start_ms INTEGER DEFAULT 0,
        volume FLOAT DEFAULT 1.0,
        meta_json TEXT DEFAULT '{}',
        created_at DATETIME
    )",
];

fn hrana_text(s: &str) -> Value {
    json!({ "type": "text", "value": s })
}
fn hrana_int(i: i64) -> Value {
    json!({ "type": "integer", "value": i.to_string() })
}
fn hrana_float(f: f64) -> Value {
    json!({ "type": "float", "value": f })
}
fn hrana_opt_int(opt: Option<i64>) -> Value {
    match opt {
        Some(i) => hrana_int(i),
        None => json!({ "type": "null" }),
    }
}

fn cell_str(cell: &Value) -> String {
    match cell["type"].as_str() {
        Some("null") | None => String::new(),
        Some("integer") => cell["value"].as_str().unwrap_or("").to_string(),
        Some("float") => cell["value"].as_f64().map(|v| v.to_string()).unwrap_or_default(),
        _ => cell["value"].as_str().unwrap_or("").to_string(),
    }
}

fn cell_i64(cell: &Value) -> i64 {
    if let Some(s) = cell["value"].as_str() {
        s.parse::<i64>().unwrap_or(0)
    } else {
        cell["value"].as_i64().unwrap_or(0)
    }
}

fn cell_opt_i64(cell: &Value) -> Option<i64> {
    if cell["type"].as_str() == Some("null") {
        None
    } else {
        Some(cell_i64(cell))
    }
}

fn cell_f64(cell: &Value) -> f64 {
    if let Some(f) = cell["value"].as_f64() {
        f
    } else if let Some(s) = cell["value"].as_str() {
        s.parse::<f64>().unwrap_or(0.0)
    } else {
        0.0
    }
}

impl TursoClient {
    fn from_settings(settings: &Settings) -> Option<Self> {
        if settings.turso_database_url.is_empty() || settings.turso_auth_token.is_empty() {
            return None;
        }
        let base = settings
            .turso_database_url
            .trim()
            .trim_end_matches('/')
            .replacen("libsql://", "https://", 1);
        let pipeline_url = format!("{base}/v2/pipeline");
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .ok()?;
        Some(Self {
            pipeline_url,
            auth_token: settings.turso_auth_token.clone(),
            http,
        })
    }

    async fn exec(&self, sql: &str, args: Vec<Value>) -> Result<Value, String> {
        let body = json!({
            "requests": [
                { "type": "execute", "stmt": { "sql": sql, "args": args } },
                { "type": "close" }
            ]
        });
        let resp = self
            .http
            .post(&self.pipeline_url)
            .bearer_auth(&self.auth_token)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Erro de conexão com Turso: {e}"))?;

        let status = resp.status();
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Turso HTTP {status}: {val}"));
        }
        let first = &val["results"][0];
        if first["type"].as_str() != Some("ok") {
            return Err(format!("Erro SQL no Turso: {}", first["error"]));
        }
        Ok(first["response"]["result"].clone())
    }
}

impl DbPool {
    pub async fn connect(settings: &Settings) -> Result<Self, String> {
        if let Some(turso) = TursoClient::from_settings(settings) {
            let pool = Self {
                local: None,
                turso: Some(turso),
            };
            pool.init_schema().await?;
            return Ok(pool);
        }

        if let Some(parent) = settings.db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(&settings.db_path).map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| e.to_string())?;
        let pool = Self {
            local: Some(Arc::new(Mutex::new(conn))),
            turso: None,
        };
        pool.init_schema().await?;
        Ok(pool)
    }

    pub fn is_turso(&self) -> bool {
        self.turso.is_some()
    }

    async fn init_schema(&self) -> Result<(), String> {
        let migrations = [
            "ALTER TABLE video_projects ADD COLUMN aspect_ratio VARCHAR(16) DEFAULT '9:16'",
            "ALTER TABLE video_projects ADD COLUMN pipeline_mode VARCHAR(24) DEFAULT 'short'",
        ];
        if let Some(ref turso) = self.turso {
            for stmt in SCHEMA_STATEMENTS {
                turso.exec(stmt, vec![]).await?;
            }
            for mig in migrations {
                let _ = turso.exec(mig, vec![]).await;
            }
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        for stmt in SCHEMA_STATEMENTS {
            conn.execute_batch(stmt).map_err(|e| e.to_string())?;
        }
        for mig in migrations {
            let _ = conn.execute_batch(mig);
        }
        Ok(())
    }

    pub async fn list_custom_curves(&self) -> Result<Vec<CustomCurveRecord>, String> {
        let sql = "SELECT slug, name, COALESCE(description, ''), p1x, p1y, p2x, p2y, COALESCE(graph_mode, 'speed')
                   FROM curve_presets ORDER BY created_at DESC";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows
                .into_iter()
                .map(|r| CustomCurveRecord {
                    slug: cell_str(&r[0]),
                    name: cell_str(&r[1]),
                    description: cell_str(&r[2]),
                    p1x: cell_f64(&r[3]),
                    p1y: cell_f64(&r[4]),
                    p2x: cell_f64(&r[5]),
                    p2y: cell_f64(&r[6]),
                    graph_mode: cell_str(&r[7]),
                })
                .collect());
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(CustomCurveRecord {
                    slug: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    p1x: row.get(3)?,
                    p1y: row.get(4)?,
                    p2x: row.get(5)?,
                    p2y: row.get(6)?,
                    graph_mode: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn custom_curve_exists(&self, slug: &str) -> Result<bool, String> {
        let sql = "SELECT id FROM curve_presets WHERE slug = ?1";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![hrana_text(slug)]).await?;
            let empty = res["rows"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            return Ok(!empty);
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let found: Option<i64> = conn
            .query_row(sql, params![slug], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(found.is_some())
    }

    pub async fn insert_custom_curve(&self, curve: &CustomCurveRecord) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "INSERT INTO curve_presets (slug, name, description, p1x, p1y, p2x, p2y, graph_mode, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        hrana_text(&curve.slug),
                        hrana_text(&curve.name),
                        hrana_text(&curve.description),
                        hrana_float(curve.p1x),
                        hrana_float(curve.p1y),
                        hrana_float(curve.p2x),
                        hrana_float(curve.p2y),
                        hrana_text(&curve.graph_mode),
                        hrana_text(&now),
                    ],
                )
                .await?;
            return Ok(());
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            sql,
            params![
                curve.slug,
                curve.name,
                curve.description,
                curve.p1x,
                curve.p1y,
                curve.p2x,
                curve.p2y,
                curve.graph_mode,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn load_scenes_turso(turso: &TursoClient, project_id: i64) -> Result<Vec<SceneRecord>, String> {
        let sql = "SELECT id, COALESCE(order_index, 0), COALESCE(narration_text, ''), COALESCE(duration_seconds, 1.4),
                          COALESCE(scene_3d_id, 'office_coffee_3d'), COALESCE(char_head, 'head_cream'),
                          COALESCE(char_expression, 'surprised'), COALESCE(char_hair, 'dark_swoop'),
                          COALESCE(char_pose, 'holding_item'), COALESCE(char_outfit, 'office_shirt'),
                          COALESCE(char_prop, 'none'), COALESCE(curve_preset, 'pico'),
                          COALESCE(camera_motion, 'zoom_in'), COALESCE(audio_path, '')
                   FROM video_scenes WHERE project_id = ?1 ORDER BY order_index ASC";
        let res = turso.exec(sql, vec![hrana_int(project_id)]).await?;
        let rows = res["rows"].as_array().cloned().unwrap_or_default();
        Ok(rows
            .into_iter()
            .map(|r| {
                let audio_path = cell_str(&r[13]);
                let audio_url = if audio_path.is_empty() {
                    String::new()
                } else {
                    let name = Path::new(&audio_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    format!("/media/audio/{name}")
                };
                SceneRecord {
                    id: cell_i64(&r[0]),
                    order_index: cell_i64(&r[1]),
                    narration_text: cell_str(&r[2]),
                    duration_seconds: cell_f64(&r[3]),
                    scene_3d_id: cell_str(&r[4]),
                    char_head: cell_str(&r[5]),
                    char_expression: cell_str(&r[6]),
                    char_hair: cell_str(&r[7]),
                    char_pose: cell_str(&r[8]),
                    char_outfit: cell_str(&r[9]),
                    char_prop: cell_str(&r[10]),
                    curve_preset: cell_str(&r[11]),
                    camera_motion: cell_str(&r[12]),
                    audio_url,
                    audio_path,
                }
            })
            .collect())
    }

    fn load_scenes_local(conn: &Connection, project_id: i64) -> Result<Vec<SceneRecord>, String> {
        let mut stmt = conn
            .prepare(
                "SELECT id, COALESCE(order_index, 0), COALESCE(narration_text, ''), COALESCE(duration_seconds, 1.4),
                        COALESCE(scene_3d_id, 'office_coffee_3d'), COALESCE(char_head, 'head_cream'),
                        COALESCE(char_expression, 'surprised'), COALESCE(char_hair, 'dark_swoop'),
                        COALESCE(char_pose, 'holding_item'), COALESCE(char_outfit, 'office_shirt'),
                        COALESCE(char_prop, 'none'), COALESCE(curve_preset, 'pico'),
                        COALESCE(camera_motion, 'zoom_in'), COALESCE(audio_path, '')
                 FROM video_scenes WHERE project_id = ?1 ORDER BY order_index ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                let audio_path: String = row.get(13)?;
                let audio_url = if audio_path.is_empty() {
                    String::new()
                } else {
                    let name = Path::new(&audio_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    format!("/media/audio/{name}")
                };
                Ok(SceneRecord {
                    id: row.get(0)?,
                    order_index: row.get(1)?,
                    narration_text: row.get(2)?,
                    duration_seconds: row.get(3)?,
                    scene_3d_id: row.get(4)?,
                    char_head: row.get(5)?,
                    char_expression: row.get(6)?,
                    char_hair: row.get(7)?,
                    char_pose: row.get(8)?,
                    char_outfit: row.get(9)?,
                    char_prop: row.get(10)?,
                    curve_preset: row.get(11)?,
                    camera_motion: row.get(12)?,
                    audio_url,
                    audio_path,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn list_projects(&self) -> Result<Vec<ProjectRecord>, String> {
        let sql = "SELECT id, title, COALESCE(style, 'rick-clips-2d3d'), COALESCE(status, 'draft'),
                          COALESCE(voice_name, 'Charon'), COALESCE(voice_style, ''), COALESCE(bgm_id, 'bgm-carefree'),
                          COALESCE(duration_seconds, 0.0), COALESCE(output_video_path, ''),
                          COALESCE(error_message, ''), COALESCE(created_at, ''),
                          COALESCE(aspect_ratio, '9:16'), COALESCE(pipeline_mode, 'short')
                   FROM video_projects ORDER BY created_at DESC, id DESC";

        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            let mut projects = Vec::with_capacity(rows.len());
            for r in rows {
                let pid = cell_i64(&r[0]);
                let output_video_path = cell_str(&r[8]);
                let video_url = if output_video_path.is_empty() {
                    String::new()
                } else {
                    let name = Path::new(&output_video_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    format!("/media/renders/{name}")
                };
                let scenes = Self::load_scenes_turso(turso, pid).await?;
                projects.push(ProjectRecord {
                    id: pid,
                    title: cell_str(&r[1]),
                    style: cell_str(&r[2]),
                    status: cell_str(&r[3]),
                    voice_name: cell_str(&r[4]),
                    voice_style: cell_str(&r[5]),
                    bgm_id: cell_str(&r[6]),
                    duration_seconds: cell_f64(&r[7]),
                    aspect_ratio: cell_str(&r[11]),
                    pipeline_mode: cell_str(&r[12]),
                    video_url,
                    output_video_path,
                    error_message: cell_str(&r[9]),
                    created_at: cell_str(&r[10]),
                    scenes,
                });
            }
            return Ok(projects);
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let output_video_path: String = row.get(8)?;
                let video_url = if output_video_path.is_empty() {
                    String::new()
                } else {
                    let name = Path::new(&output_video_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    format!("/media/renders/{name}")
                };
                Ok(ProjectRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    style: row.get(2)?,
                    status: row.get(3)?,
                    voice_name: row.get(4)?,
                    voice_style: row.get(5)?,
                    bgm_id: row.get(6)?,
                    duration_seconds: row.get(7)?,
                    aspect_ratio: row.get(11)?,
                    pipeline_mode: row.get(12)?,
                    video_url,
                    output_video_path,
                    error_message: row.get(9)?,
                    created_at: row.get(10)?,
                    scenes: Vec::new(),
                })
            })
            .map_err(|e| e.to_string())?;
        let mut projects: Vec<ProjectRecord> = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        for p in &mut projects {
            p.scenes = Self::load_scenes_local(&conn, p.id)?;
        }
        Ok(projects)
    }

    pub async fn get_project(&self, project_id: i64) -> Result<Option<ProjectRecord>, String> {
        let sql = "SELECT id, title, COALESCE(style, 'rick-clips-2d3d'), COALESCE(status, 'draft'),
                          COALESCE(voice_name, 'Charon'), COALESCE(voice_style, ''), COALESCE(bgm_id, 'bgm-carefree'),
                          COALESCE(duration_seconds, 0.0), COALESCE(output_video_path, ''),
                          COALESCE(error_message, ''), COALESCE(created_at, ''),
                          COALESCE(aspect_ratio, '9:16'), COALESCE(pipeline_mode, 'short')
                   FROM video_projects WHERE id = ?1";

        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![hrana_int(project_id)]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            let Some(r) = rows.into_iter().next() else {
                return Ok(None);
            };
            let output_video_path = cell_str(&r[8]);
            let video_url = if output_video_path.is_empty() {
                String::new()
            } else {
                let name = Path::new(&output_video_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                format!("/media/renders/{name}")
            };
            let scenes = Self::load_scenes_turso(turso, project_id).await?;
            return Ok(Some(ProjectRecord {
                id: cell_i64(&r[0]),
                title: cell_str(&r[1]),
                style: cell_str(&r[2]),
                status: cell_str(&r[3]),
                voice_name: cell_str(&r[4]),
                voice_style: cell_str(&r[5]),
                bgm_id: cell_str(&r[6]),
                duration_seconds: cell_f64(&r[7]),
                aspect_ratio: cell_str(&r[11]),
                pipeline_mode: cell_str(&r[12]),
                video_url,
                output_video_path,
                error_message: cell_str(&r[9]),
                created_at: cell_str(&r[10]),
                scenes,
            }));
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let mut project = stmt
            .query_row(params![project_id], |row| {
                let output_video_path: String = row.get(8)?;
                let video_url = if output_video_path.is_empty() {
                    String::new()
                } else {
                    let name = Path::new(&output_video_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    format!("/media/renders/{name}")
                };
                Ok(ProjectRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    style: row.get(2)?,
                    status: row.get(3)?,
                    voice_name: row.get(4)?,
                    voice_style: row.get(5)?,
                    bgm_id: row.get(6)?,
                    duration_seconds: row.get(7)?,
                    aspect_ratio: row.get(11)?,
                    pipeline_mode: row.get(12)?,
                    video_url,
                    output_video_path,
                    error_message: row.get(9)?,
                    created_at: row.get(10)?,
                    scenes: Vec::new(),
                })
            })
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(ref mut p) = project {
            p.scenes = Self::load_scenes_local(&conn, p.id)?;
        }
        Ok(project)
    }

    pub async fn create_project(
        &self,
        title: &str,
        style: &str,
        voice_name: &str,
        voice_style: &str,
        bgm_id: &str,
        scenes: &[SceneInput],
    ) -> Result<ProjectRecord, String> {
        self.create_project_with_format(
            title,
            style,
            voice_name,
            voice_style,
            bgm_id,
            "9:16",
            "short",
            scenes,
        )
        .await
    }

    pub async fn create_project_with_format(
        &self,
        title: &str,
        style: &str,
        voice_name: &str,
        voice_style: &str,
        bgm_id: &str,
        aspect_ratio: &str,
        pipeline_mode: &str,
        scenes: &[SceneInput],
    ) -> Result<ProjectRecord, String> {
        let now = Utc::now().to_rfc3339();
        let script_text: String = scenes
            .iter()
            .filter(|s| !s.narration_text.trim().is_empty())
            .map(|s| s.narration_text.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        if let Some(ref turso) = self.turso {
            let res = turso
                .exec(
                    "INSERT INTO video_projects (title, style, status, voice_name, voice_style, bgm_id, script_text, output_video_path, duration_seconds, error_message, created_at, updated_at, aspect_ratio, pipeline_mode)
                     VALUES (?1, ?2, 'draft', ?3, ?4, ?5, ?6, '', 0.0, '', ?7, ?7, ?8, ?9)",
                    vec![
                        hrana_text(title),
                        hrana_text(style),
                        hrana_text(voice_name),
                        hrana_text(voice_style),
                        hrana_text(bgm_id),
                        hrana_text(&script_text),
                        hrana_text(&now),
                        hrana_text(aspect_ratio),
                        hrana_text(pipeline_mode),
                    ],
                )
                .await?;
            let project_id = res["last_insert_rowid"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| res["last_insert_rowid"].as_i64())
                .ok_or_else(|| "Falha ao obter project_id no Turso".to_string())?;

            for (idx, sc) in scenes.iter().enumerate() {
                turso
                    .exec(
                        "INSERT INTO video_scenes (project_id, order_index, narration_text, duration_seconds, scene_3d_id, char_head, char_expression, char_hair, char_pose, char_outfit, char_prop, curve_preset, camera_motion, audio_path)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '')",
                        vec![
                            hrana_int(project_id),
                            hrana_int(idx as i64),
                            hrana_text(&sc.narration_text),
                            hrana_float(sc.duration_seconds),
                            hrana_text(&sc.scene_3d_id),
                            hrana_text(&sc.char_head),
                            hrana_text(&sc.char_expression),
                            hrana_text(&sc.char_hair),
                            hrana_text(&sc.char_pose),
                            hrana_text(&sc.char_outfit),
                            hrana_text(&sc.char_prop),
                            hrana_text(&sc.curve_preset),
                            hrana_text(&sc.camera_motion),
                        ],
                    )
                    .await?;
            }
            return self
                .get_project(project_id)
                .await?
                .ok_or_else(|| "Projeto recém-criado não encontrado".to_string());
        }

        let project_id = {
            let mut conn = self.local.as_ref().unwrap().lock().unwrap();
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO video_projects (title, style, status, voice_name, voice_style, bgm_id, script_text, output_video_path, duration_seconds, error_message, created_at, updated_at, aspect_ratio, pipeline_mode)
                 VALUES (?1, ?2, 'draft', ?3, ?4, ?5, ?6, '', 0.0, '', ?7, ?7, ?8, ?9)",
                params![title, style, voice_name, voice_style, bgm_id, script_text, now, aspect_ratio, pipeline_mode],
            )
            .map_err(|e| e.to_string())?;
            let pid = tx.last_insert_rowid();
            for (idx, sc) in scenes.iter().enumerate() {
                tx.execute(
                    "INSERT INTO video_scenes (project_id, order_index, narration_text, duration_seconds, scene_3d_id, char_head, char_expression, char_hair, char_pose, char_outfit, char_prop, curve_preset, camera_motion, audio_path)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '')",
                    params![
                        pid,
                        idx as i64,
                        sc.narration_text,
                        sc.duration_seconds,
                        sc.scene_3d_id,
                        sc.char_head,
                        sc.char_expression,
                        sc.char_hair,
                        sc.char_pose,
                        sc.char_outfit,
                        sc.char_prop,
                        sc.curve_preset,
                        sc.camera_motion
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            pid
        };
        self.get_project(project_id)
            .await?
            .ok_or_else(|| "Projeto recém-criado não encontrado".to_string())
    }

    pub async fn update_project_status(&self, project_id: i64, status: &str, error_message: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "UPDATE video_projects SET status = ?1, error_message = ?2, updated_at = ?3 WHERE id = ?4";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        hrana_text(status),
                        hrana_text(error_message),
                        hrana_text(&now),
                        hrana_int(project_id),
                    ],
                )
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![status, error_message, now, project_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn update_scene_duration(&self, scene_id: i64, duration_seconds: f64) -> Result<(), String> {
        let sql = "UPDATE video_scenes SET duration_seconds = ?1 WHERE id = ?2";
        if let Some(ref turso) = self.turso {
            turso
                .exec(sql, vec![hrana_float(duration_seconds), hrana_int(scene_id)])
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![duration_seconds, scene_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn complete_project_render(&self, project_id: i64, output_video_path: &str, duration_seconds: f64) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "UPDATE video_projects SET output_video_path = ?1, duration_seconds = ?2, status = 'completed', error_message = '', updated_at = ?3 WHERE id = ?4";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        hrana_text(output_video_path),
                        hrana_float(duration_seconds),
                        hrana_text(&now),
                        hrana_int(project_id),
                    ],
                )
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            sql,
            params![output_video_path, duration_seconds, now, project_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn delete_project(&self, project_id: i64) -> Result<Option<String>, String> {
        if let Some(ref turso) = self.turso {
            let res = turso
                .exec(
                    "SELECT COALESCE(output_video_path, '') FROM video_projects WHERE id = ?1",
                    vec![hrana_int(project_id)],
                )
                .await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            let Some(r) = rows.into_iter().next() else {
                return Ok(None);
            };
            let path = cell_str(&r[0]);
            turso
                .exec("DELETE FROM video_scenes WHERE project_id = ?1", vec![hrana_int(project_id)])
                .await?;
            turso
                .exec("DELETE FROM video_projects WHERE id = ?1", vec![hrana_int(project_id)])
                .await?;
            return Ok(Some(path));
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let output_path: Option<String> = conn
            .query_row(
                "SELECT COALESCE(output_video_path, '') FROM video_projects WHERE id = ?1",
                params![project_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if output_path.is_some() {
            conn.execute("DELETE FROM video_projects WHERE id = ?1", params![project_id])
                .map_err(|e| e.to_string())?;
        }
        Ok(output_path)
    }

    pub async fn list_traffic_campaigns(&self) -> Result<Vec<TrafficCampaignRecord>, String> {
        let sql = "SELECT id, project_id, seo_title, COALESCE(description, ''), COALESCE(hashtags, ''),
                          COALESCE(platforms, ''), COALESCE(status, 'queued'), COALESCE(scheduled_at, ''),
                          COALESCE(created_at, '')
                   FROM traffic_campaigns ORDER BY id DESC";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows
                .into_iter()
                .map(|r| TrafficCampaignRecord {
                    id: cell_i64(&r[0]),
                    project_id: cell_opt_i64(&r[1]),
                    seo_title: cell_str(&r[2]),
                    description: cell_str(&r[3]),
                    hashtags: cell_str(&r[4]),
                    platforms: cell_str(&r[5]),
                    status: cell_str(&r[6]),
                    scheduled_at: cell_str(&r[7]),
                    created_at: cell_str(&r[8]),
                })
                .collect());
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(TrafficCampaignRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    seo_title: row.get(2)?,
                    description: row.get(3)?,
                    hashtags: row.get(4)?,
                    platforms: row.get(5)?,
                    status: row.get(6)?,
                    scheduled_at: row.get(7)?,
                    created_at: row.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn insert_traffic_campaign(
        &self,
        project_id: Option<i64>,
        seo_title: &str,
        description: &str,
        hashtags: &str,
        platforms: &str,
        scheduled_at: &str,
    ) -> Result<i64, String> {
        let now = Utc::now().to_rfc3339();
        let sql = "INSERT INTO traffic_campaigns (project_id, seo_title, description, hashtags, platforms, status, scheduled_at, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, 'queued', ?6, ?7)";
        if let Some(ref turso) = self.turso {
            let res = turso
                .exec(
                    sql,
                    vec![
                        hrana_opt_int(project_id),
                        hrana_text(seo_title),
                        hrana_text(description),
                        hrana_text(hashtags),
                        hrana_text(platforms),
                        hrana_text(scheduled_at),
                        hrana_text(&now),
                    ],
                )
                .await?;
            return Ok(res["last_insert_rowid"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| res["last_insert_rowid"].as_i64())
                .unwrap_or(1));
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            sql,
            params![
                project_id,
                seo_title,
                description,
                hashtags,
                platforms,
                scheduled_at,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let sql = "SELECT value FROM app_settings WHERE key = ?1";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![hrana_text(key)]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows.into_iter().next().map(|r| cell_str(&r[0])));
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.query_row(sql, params![key], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                   ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at";
        if let Some(ref turso) = self.turso {
            turso
                .exec(sql, vec![hrana_text(key), hrana_text(value), hrana_text(&now)])
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![key, value, now])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn list_hermes_messages(&self, session_id: &str, limit: usize) -> Result<Vec<HermesMessageRecord>, String> {
        let sql = "SELECT id, session_id, role, content, COALESCE(tool_calls_json, ''), COALESCE(created_at, '')
                   FROM hermes_messages WHERE session_id = ?1 ORDER BY id DESC LIMIT ?2";
        let mut items = if let Some(ref turso) = self.turso {
            let res = turso
                .exec(sql, vec![hrana_text(session_id), hrana_int(limit as i64)])
                .await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            rows.into_iter()
                .map(|r| HermesMessageRecord {
                    id: cell_i64(&r[0]),
                    session_id: cell_str(&r[1]),
                    role: cell_str(&r[2]),
                    content: cell_str(&r[3]),
                    tool_calls_json: cell_str(&r[4]),
                    created_at: cell_str(&r[5]),
                })
                .collect::<Vec<_>>()
        } else {
            let conn = self.local.as_ref().unwrap().lock().unwrap();
            let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![session_id, limit as i64], |row| {
                    Ok(HermesMessageRecord {
                        id: row.get(0)?,
                        session_id: row.get(1)?,
                        role: row.get(2)?,
                        content: row.get(3)?,
                        tool_calls_json: row.get(4)?,
                        created_at: row.get(5)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        items.reverse();
        Ok(items)
    }

    pub async fn append_hermes_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        tool_calls_json: &str,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "INSERT INTO hermes_messages (session_id, role, content, tool_calls_json, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5)";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        hrana_text(session_id),
                        hrana_text(role),
                        hrana_text(content),
                        hrana_text(tool_calls_json),
                        hrana_text(&now),
                    ],
                )
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![session_id, role, content, tool_calls_json, now])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn clear_hermes_messages(&self, session_id: &str) -> Result<(), String> {
        let sql = "DELETE FROM hermes_messages WHERE session_id = ?1";
        if let Some(ref turso) = self.turso {
            turso.exec(sql, vec![hrana_text(session_id)]).await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![session_id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn list_products(&self) -> Result<Vec<ProductContextRecord>, String> {
        let sql = "SELECT slug, name, COALESCE(summary, ''), COALESCE(target_audience, ''),
                          COALESCE(tone, ''), COALESCE(cta_url, ''), COALESCE(updated_at, '')
                   FROM product_contexts ORDER BY updated_at DESC";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows
                .into_iter()
                .map(|r| ProductContextRecord {
                    slug: cell_str(&r[0]),
                    name: cell_str(&r[1]),
                    summary: cell_str(&r[2]),
                    target_audience: cell_str(&r[3]),
                    tone: cell_str(&r[4]),
                    cta_url: cell_str(&r[5]),
                    updated_at: cell_str(&r[6]),
                })
                .collect());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(ProductContextRecord {
                    slug: row.get(0)?,
                    name: row.get(1)?,
                    summary: row.get(2)?,
                    target_audience: row.get(3)?,
                    tone: row.get(4)?,
                    cta_url: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn upsert_product(&self, prod: &ProductContextRecord) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let sql = "INSERT INTO product_contexts (slug, name, summary, target_audience, tone, cta_url, updated_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                   ON CONFLICT(slug) DO UPDATE SET
                     name = excluded.name,
                     summary = excluded.summary,
                     target_audience = excluded.target_audience,
                     tone = excluded.tone,
                     cta_url = excluded.cta_url,
                     updated_at = excluded.updated_at";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        hrana_text(&prod.slug),
                        hrana_text(&prod.name),
                        hrana_text(&prod.summary),
                        hrana_text(&prod.target_audience),
                        hrana_text(&prod.tone),
                        hrana_text(&prod.cta_url),
                        hrana_text(&now),
                    ],
                )
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            sql,
            params![
                prod.slug,
                prod.name,
                prod.summary,
                prod.target_audience,
                prod.tone,
                prod.cta_url,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn log_usage(&self, service: &str, units_delta: f64, cost_usd_delta: f64) -> Result<(), String> {
        let now = Utc::now();
        let today = now.format("%Y-%m-%d").to_string();
        let ts = now.format("%Y-%m-%d %H:%M:%S").to_string();

        if let Some(ref turso) = self.turso {
            let res = turso
                .exec(
                    "SELECT calls_today, total_calls, COALESCE(units_total, 0.0), COALESCE(estimated_cost_usd, 0.0), COALESCE(last_used, '')
                     FROM usage_stats WHERE service = ?1",
                    vec![hrana_text(service)],
                )
                .await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            if let Some(r) = rows.into_iter().next() {
                let prev_today = cell_i64(&r[0]);
                let prev_total = cell_i64(&r[1]);
                let prev_units = cell_f64(&r[2]);
                let prev_cost = cell_f64(&r[3]);
                let last_used = cell_str(&r[4]);
                let calls_today = if last_used.starts_with(&today) { prev_today + 1 } else { 1 };
                turso
                    .exec(
                        "UPDATE usage_stats SET calls_today = ?1, total_calls = ?2, units_total = ?3, estimated_cost_usd = ?4, last_used = ?5 WHERE service = ?6",
                        vec![
                            hrana_int(calls_today),
                            hrana_int(prev_total + 1),
                            hrana_float(prev_units + units_delta),
                            hrana_float(prev_cost + cost_usd_delta),
                            hrana_text(&ts),
                            hrana_text(service),
                        ],
                    )
                    .await?;
            } else {
                turso
                    .exec(
                        "INSERT INTO usage_stats (service, calls_today, total_calls, units_total, estimated_cost_usd, last_used) VALUES (?1, 1, 1, ?2, ?3, ?4)",
                        vec![
                            hrana_text(service),
                            hrana_float(units_delta),
                            hrana_float(cost_usd_delta),
                            hrana_text(&ts),
                        ],
                    )
                    .await?;
            }
            return Ok(());
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let existing: Option<(i64, i64, f64, f64, String)> = conn
            .query_row(
                "SELECT calls_today, total_calls, COALESCE(units_total, 0.0), COALESCE(estimated_cost_usd, 0.0), COALESCE(last_used, '') FROM usage_stats WHERE service = ?1",
                params![service],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if let Some((prev_today, prev_total, prev_units, prev_cost, last_used)) = existing {
            let calls_today = if last_used.starts_with(&today) { prev_today + 1 } else { 1 };
            conn.execute(
                "UPDATE usage_stats SET calls_today = ?1, total_calls = ?2, units_total = ?3, estimated_cost_usd = ?4, last_used = ?5 WHERE service = ?6",
                params![calls_today, prev_total + 1, prev_units + units_delta, prev_cost + cost_usd_delta, ts, service],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "INSERT INTO usage_stats (service, calls_today, total_calls, units_total, estimated_cost_usd, last_used) VALUES (?1, 1, 1, ?2, ?3, ?4)",
                params![service, units_delta, cost_usd_delta, ts],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub async fn list_usage_stats(&self) -> Result<Vec<UsageStatRecord>, String> {
        let sql = "SELECT service, calls_today, total_calls, COALESCE(units_total, 0.0), COALESCE(estimated_cost_usd, 0.0), COALESCE(last_used, '')
                   FROM usage_stats ORDER BY total_calls DESC";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows
                .into_iter()
                .map(|r| UsageStatRecord {
                    service: cell_str(&r[0]),
                    calls_today: cell_i64(&r[1]),
                    total_calls: cell_i64(&r[2]),
                    units_total: cell_f64(&r[3]),
                    estimated_cost_usd: cell_f64(&r[4]),
                    last_used: cell_str(&r[5]),
                })
                .collect());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(UsageStatRecord {
                    service: row.get(0)?,
                    calls_today: row.get(1)?,
                    total_calls: row.get(2)?,
                    units_total: row.get(3)?,
                    estimated_cost_usd: row.get(4)?,
                    last_used: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn list_timeline_clips(&self, project_id: i64) -> Result<Vec<TimelineClipRecord>, String> {
        let sql = "SELECT id, project_id, track, label, COALESCE(source_path, ''), COALESCE(source_url, ''),
                          start_ms, duration_ms, trim_start_ms, volume, COALESCE(meta_json, '{}'), COALESCE(created_at, '')
                   FROM timeline_clips WHERE project_id = ?1 ORDER BY start_ms ASC, id ASC";
        if let Some(ref turso) = self.turso {
            let res = turso.exec(sql, vec![hrana_int(project_id)]).await?;
            let rows = res["rows"].as_array().cloned().unwrap_or_default();
            return Ok(rows
                .into_iter()
                .map(|r| TimelineClipRecord {
                    id: cell_i64(&r[0]),
                    project_id: cell_i64(&r[1]),
                    track: cell_str(&r[2]),
                    label: cell_str(&r[3]),
                    source_path: cell_str(&r[4]),
                    source_url: cell_str(&r[5]),
                    start_ms: cell_i64(&r[6]),
                    duration_ms: cell_i64(&r[7]),
                    trim_start_ms: cell_i64(&r[8]),
                    volume: cell_f64(&r[9]),
                    meta_json: cell_str(&r[10]),
                    created_at: cell_str(&r[11]),
                })
                .collect());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                Ok(TimelineClipRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    track: row.get(2)?,
                    label: row.get(3)?,
                    source_path: row.get(4)?,
                    source_url: row.get(5)?,
                    start_ms: row.get(6)?,
                    duration_ms: row.get(7)?,
                    trim_start_ms: row.get(8)?,
                    volume: row.get(9)?,
                    meta_json: row.get(10)?,
                    created_at: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub async fn add_timeline_clip(
        &self,
        project_id: i64,
        input: &TimelineClipInput,
    ) -> Result<TimelineClipRecord, String> {
        let now = Utc::now().to_rfc3339();
        if let Some(ref turso) = self.turso {
            let res = turso
                .exec(
                    "INSERT INTO timeline_clips (project_id, track, label, source_path, source_url, start_ms, duration_ms, trim_start_ms, volume, meta_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    vec![
                        hrana_int(project_id),
                        hrana_text(&input.track),
                        hrana_text(&input.label),
                        hrana_text(&input.source_path),
                        hrana_text(&input.source_url),
                        hrana_int(input.start_ms),
                        hrana_int(input.duration_ms.max(100)),
                        hrana_int(input.trim_start_ms.max(0)),
                        hrana_float(input.volume.clamp(0.0, 2.0)),
                        hrana_text(&input.meta_json),
                        hrana_text(&now),
                    ],
                )
                .await?;
            let clip_id = res["last_insert_rowid"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| res["last_insert_rowid"].as_i64())
                .unwrap_or(0);
            return Ok(TimelineClipRecord {
                id: clip_id,
                project_id,
                track: input.track.clone(),
                label: input.label.clone(),
                source_path: input.source_path.clone(),
                source_url: input.source_url.clone(),
                start_ms: input.start_ms,
                duration_ms: input.duration_ms.max(100),
                trim_start_ms: input.trim_start_ms.max(0),
                volume: input.volume.clamp(0.0, 2.0),
                meta_json: input.meta_json.clone(),
                created_at: now,
            });
        }

        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            "INSERT INTO timeline_clips (project_id, track, label, source_path, source_url, start_ms, duration_ms, trim_start_ms, volume, meta_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                project_id,
                input.track,
                input.label,
                input.source_path,
                input.source_url,
                input.start_ms,
                input.duration_ms.max(100),
                input.trim_start_ms.max(0),
                input.volume.clamp(0.0, 2.0),
                input.meta_json,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        let clip_id = conn.last_insert_rowid();
        Ok(TimelineClipRecord {
            id: clip_id,
            project_id,
            track: input.track.clone(),
            label: input.label.clone(),
            source_path: input.source_path.clone(),
            source_url: input.source_url.clone(),
            start_ms: input.start_ms,
            duration_ms: input.duration_ms.max(100),
            trim_start_ms: input.trim_start_ms.max(0),
            volume: input.volume.clamp(0.0, 2.0),
            meta_json: input.meta_json.clone(),
            created_at: now,
        })
    }

    pub async fn update_timeline_clip(
        &self,
        clip_id: i64,
        start_ms: Option<i64>,
        duration_ms: Option<i64>,
        volume: Option<f64>,
        label: Option<&str>,
    ) -> Result<(), String> {
        let sql = "UPDATE timeline_clips
                   SET start_ms = COALESCE(?1, start_ms),
                       duration_ms = COALESCE(?2, duration_ms),
                       volume = COALESCE(?3, volume),
                       label = COALESCE(?4, label)
                   WHERE id = ?5";
        if let Some(ref turso) = self.turso {
            turso
                .exec(
                    sql,
                    vec![
                        start_ms.map(hrana_int).unwrap_or_else(|| json!({"type":"null"})),
                        duration_ms.map(|d| hrana_int(d.max(100))).unwrap_or_else(|| json!({"type":"null"})),
                        volume.map(|v| hrana_float(v.clamp(0.0, 2.0))).unwrap_or_else(|| json!({"type":"null"})),
                        label.map(hrana_text).unwrap_or_else(|| json!({"type":"null"})),
                        hrana_int(clip_id),
                    ],
                )
                .await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(
            sql,
            params![
                start_ms,
                duration_ms.map(|d| d.max(100)),
                volume.map(|v| v.clamp(0.0, 2.0)),
                label,
                clip_id
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn delete_timeline_clip(&self, clip_id: i64) -> Result<(), String> {
        let sql = "DELETE FROM timeline_clips WHERE id = ?1";
        if let Some(ref turso) = self.turso {
            turso.exec(sql, vec![hrana_int(clip_id)]).await?;
            return Ok(());
        }
        let conn = self.local.as_ref().unwrap().lock().unwrap();
        conn.execute(sql, params![clip_id]).map_err(|e| e.to_string())?;
        Ok(())
    }
}
