use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct DbPool {
    conn: Arc<Mutex<Connection>>,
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
    pub video_url: String,
    pub output_video_path: String,
    pub error_message: String,
    pub created_at: String,
    pub scenes: Vec<SceneRecord>,
}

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

impl DbPool {
    pub fn open(db_path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let pool = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        pool.init_schema()?;
        Ok(pool)
    }

    fn init_schema(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS video_projects (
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
            );
            CREATE TABLE IF NOT EXISTS video_scenes (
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
            );
            CREATE TABLE IF NOT EXISTS curve_presets (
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
            );
            CREATE TABLE IF NOT EXISTS traffic_campaigns (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                project_id INTEGER,
                seo_title VARCHAR(250) NOT NULL,
                description TEXT DEFAULT '',
                hashtags TEXT DEFAULT '',
                platforms VARCHAR(200) DEFAULT 'youtube_shorts,tiktok,instagram_reels',
                status VARCHAR(40) DEFAULT 'queued',
                scheduled_at VARCHAR(60) DEFAULT '',
                created_at DATETIME
            );
            "#,
        )?;
        Ok(())
    }

    pub fn list_custom_curves(&self) -> Result<Vec<CustomCurveRecord>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT slug, name, COALESCE(description, ''), p1x, p1y, p2x, p2y, COALESCE(graph_mode, 'speed')
             FROM curve_presets ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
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
        })?;
        rows.collect()
    }

    pub fn custom_curve_exists(&self, slug: &str) -> Result<bool, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let found: Option<i64> = conn
            .query_row("SELECT id FROM curve_presets WHERE slug = ?1", params![slug], |r| r.get(0))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn insert_custom_curve(&self, curve: &CustomCurveRecord) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO curve_presets (slug, name, description, p1x, p1y, p2x, p2y, graph_mode, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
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
        )?;
        Ok(())
    }

    fn load_scenes_for_project(conn: &Connection, project_id: i64) -> Result<Vec<SceneRecord>, rusqlite::Error> {
        let mut stmt = conn.prepare(
            "SELECT id, COALESCE(order_index, 0), COALESCE(narration_text, ''), COALESCE(duration_seconds, 1.4),
                    COALESCE(scene_3d_id, 'office_coffee_3d'), COALESCE(char_head, 'head_cream'),
                    COALESCE(char_expression, 'surprised'), COALESCE(char_hair, 'dark_swoop'),
                    COALESCE(char_pose, 'holding_item'), COALESCE(char_outfit, 'office_shirt'),
                    COALESCE(char_prop, 'none'), COALESCE(curve_preset, 'pico'),
                    COALESCE(camera_motion, 'zoom_in'), COALESCE(audio_path, '')
             FROM video_scenes WHERE project_id = ?1 ORDER BY order_index ASC",
        )?;
        let rows = stmt.query_map(params![project_id], |row| {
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
        })?;
        rows.collect()
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, COALESCE(style, 'rick-clips-2d3d'), COALESCE(status, 'draft'),
                    COALESCE(voice_name, 'Charon'), COALESCE(voice_style, ''), COALESCE(bgm_id, 'bgm-carefree'),
                    COALESCE(duration_seconds, 0.0), COALESCE(output_video_path, ''),
                    COALESCE(error_message, ''), COALESCE(created_at, '')
             FROM video_projects ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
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
                video_url,
                output_video_path,
                error_message: row.get(9)?,
                created_at: row.get(10)?,
                scenes: Vec::new(),
            })
        })?;
        let mut projects: Vec<ProjectRecord> = rows.collect::<Result<Vec<_>, _>>()?;
        for p in &mut projects {
            p.scenes = Self::load_scenes_for_project(&conn, p.id)?;
        }
        Ok(projects)
    }

    pub fn get_project(&self, project_id: i64) -> Result<Option<ProjectRecord>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, COALESCE(style, 'rick-clips-2d3d'), COALESCE(status, 'draft'),
                    COALESCE(voice_name, 'Charon'), COALESCE(voice_style, ''), COALESCE(bgm_id, 'bgm-carefree'),
                    COALESCE(duration_seconds, 0.0), COALESCE(output_video_path, ''),
                    COALESCE(error_message, ''), COALESCE(created_at, '')
             FROM video_projects WHERE id = ?1",
        )?;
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
                    video_url,
                    output_video_path,
                    error_message: row.get(9)?,
                    created_at: row.get(10)?,
                    scenes: Vec::new(),
                })
            })
            .optional()?;
        if let Some(ref mut p) = project {
            p.scenes = Self::load_scenes_for_project(&conn, p.id)?;
        }
        Ok(project)
    }

    pub fn create_project(
        &self,
        title: &str,
        style: &str,
        voice_name: &str,
        voice_style: &str,
        bgm_id: &str,
        scenes: &[SceneInput],
    ) -> Result<ProjectRecord, rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();
        let script_text: String = scenes
            .iter()
            .filter(|s| !s.narration_text.trim().is_empty())
            .map(|s| s.narration_text.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        tx.execute(
            "INSERT INTO video_projects (title, style, status, voice_name, voice_style, bgm_id, script_text, output_video_path, duration_seconds, error_message, created_at, updated_at)
             VALUES (?1, ?2, 'draft', ?3, ?4, ?5, ?6, '', 0.0, '', ?7, ?7)",
            params![title, style, voice_name, voice_style, bgm_id, script_text, now],
        )?;
        let project_id = tx.last_insert_rowid();

        for (idx, sc) in scenes.iter().enumerate() {
            tx.execute(
                "INSERT INTO video_scenes (project_id, order_index, narration_text, duration_seconds, scene_3d_id, char_head, char_expression, char_hair, char_pose, char_outfit, char_prop, curve_preset, camera_motion, audio_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '')",
                params![
                    project_id,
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
            )?;
        }
        tx.commit()?;
        drop(conn);
        Ok(self.get_project(project_id)?.expect("created project exists"))
    }

    pub fn update_project_status(&self, project_id: i64, status: &str, error_message: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE video_projects SET status = ?1, error_message = ?2, updated_at = ?3 WHERE id = ?4",
            params![status, error_message, now, project_id],
        )?;
        Ok(())
    }

    pub fn update_scene_duration(&self, scene_id: i64, duration_seconds: f64) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE video_scenes SET duration_seconds = ?1 WHERE id = ?2",
            params![duration_seconds, scene_id],
        )?;
        Ok(())
    }

    pub fn complete_project_render(&self, project_id: i64, output_video_path: &str, duration_seconds: f64) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE video_projects SET output_video_path = ?1, duration_seconds = ?2, status = 'completed', error_message = '', updated_at = ?3 WHERE id = ?4",
            params![output_video_path, duration_seconds, now, project_id],
        )?;
        Ok(())
    }

    pub fn delete_project(&self, project_id: i64) -> Result<Option<String>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let output_path: Option<String> = conn
            .query_row(
                "SELECT COALESCE(output_video_path, '') FROM video_projects WHERE id = ?1",
                params![project_id],
                |r| r.get(0),
            )
            .optional()?;
        if output_path.is_some() {
            conn.execute("DELETE FROM video_projects WHERE id = ?1", params![project_id])?;
        }
        Ok(output_path)
    }

    pub fn list_traffic_campaigns(&self) -> Result<Vec<TrafficCampaignRecord>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, seo_title, COALESCE(description, ''), COALESCE(hashtags, ''),
                    COALESCE(platforms, ''), COALESCE(status, 'queued'), COALESCE(scheduled_at, ''),
                    COALESCE(created_at, '')
             FROM traffic_campaigns ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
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
        })?;
        rows.collect()
    }

    pub fn insert_traffic_campaign(
        &self,
        project_id: Option<i64>,
        seo_title: &str,
        description: &str,
        hashtags: &str,
        platforms: &str,
        scheduled_at: &str,
    ) -> Result<i64, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO traffic_campaigns (project_id, seo_title, description, hashtags, platforms, status, scheduled_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'queued', ?6, ?7)",
            params![project_id, seo_title, description, hashtags, platforms, scheduled_at, now],
        )?;
        Ok(conn.last_insert_rowid())
    }
}
