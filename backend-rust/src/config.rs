use std::env;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Settings {
    pub project_name: String,
    pub root_dir: PathBuf,
    #[allow(dead_code)]
    pub backend_dir: PathBuf,
    pub storage_dir: PathBuf,
    pub static_dir: PathBuf,
    pub db_path: PathBuf,
    pub google_api_key: String,
    pub ffmpeg_path: String,
    pub host: String,
    pub port: u16,
    pub gemini_tts_model: String,
    pub gemini_text_model: String,
    pub deepseek_api_key: String,
    pub deepseek_api_url: String,
    pub deepseek_model: String,
    pub kaggle_worker_url: String,
    pub turso_database_url: String,
    pub turso_auth_token: String,
    pub r2_endpoint: String,
    pub r2_bucket: String,
    pub postiz_api_url: String,
    pub postiz_api_key: String,
    pub public_base_url: String,
    pub mcp_client_tokens: String,
    pub mcp_rate_limit_per_min: usize,
    pub allow_unauthenticated_mcp: bool,
    pub gdrive_root_folder_id: String,
}

fn find_root_dir() -> PathBuf {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for candidate in [cwd.as_path(), cwd.parent().unwrap_or(cwd.as_path())] {
        if candidate.join("backend").join("app").join("static").exists() {
            return candidate.to_path_buf();
        }
    }
    cwd
}

fn parse_sqlite_path(database_url: &str, default_path: &Path) -> PathBuf {
    if let Some(stripped) = database_url.strip_prefix("sqlite:///") {
        return PathBuf::from(stripped);
    }
    default_path.to_path_buf()
}

impl Settings {
    pub fn load() -> Self {
        let root_dir = find_root_dir();
        let env_path = root_dir.join(".env");
        if env_path.exists() {
            let _ = dotenvy::from_path(&env_path);
        } else {
            let _ = dotenvy::dotenv();
        }

        let backend_dir = root_dir.join("backend");
        let storage_dir = backend_dir.join("storage");
        let static_dir = backend_dir.join("app").join("static");
        let default_db = backend_dir.join("instatikyou.db");

        let db_url = env::var("DATABASE_URL").unwrap_or_default();
        let db_path = if db_url.is_empty() {
            default_db
        } else {
            parse_sqlite_path(&db_url, &default_db)
        };

        Self {
            project_name: env::var("PROJECT_NAME").unwrap_or_else(|_| "Desafira".to_string()),
            root_dir,
            backend_dir,
            storage_dir,
            static_dir,
            db_path,
            google_api_key: env::var("GOOGLE_API_KEY").unwrap_or_default(),
            ffmpeg_path: env::var("FFMPEG_PATH").unwrap_or_else(|_| "ffmpeg".to_string()),
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            port: env::var("PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(8000),
            gemini_tts_model: env::var("GEMINI_TTS_MODEL")
                .unwrap_or_else(|_| "gemini-2.5-flash-preview-tts".to_string()),
            gemini_text_model: env::var("GEMINI_TEXT_MODEL")
                .unwrap_or_else(|_| "gemini-2.5-flash".to_string()),
            deepseek_api_key: env::var("DEEPSEEK_API_KEY").unwrap_or_default(),
            deepseek_api_url: env::var("DEEPSEEK_API_URL")
                .unwrap_or_else(|_| "https://api.deepseek.com/chat/completions".to_string()),
            deepseek_model: env::var("DEEPSEEK_MODEL")
                .unwrap_or_else(|_| "deepseek-chat".to_string()),
            kaggle_worker_url: env::var("KAGGLE_WORKER_URL")
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_string(),
            turso_database_url: env::var("TURSO_DATABASE_URL").unwrap_or_default(),
            turso_auth_token: env::var("TURSO_AUTH_TOKEN").unwrap_or_default(),
            r2_endpoint: env::var("R2_ENDPOINT").unwrap_or_default(),
            r2_bucket: env::var("R2_BUCKET").unwrap_or_else(|_| "desafira-media".to_string()),
            postiz_api_url: env::var("POSTIZ_API_URL")
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_string(),
            postiz_api_key: env::var("POSTIZ_API_KEY").unwrap_or_default(),
            public_base_url: env::var("PUBLIC_BASE_URL")
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_string(),
            mcp_client_tokens: env::var("MCP_CLIENT_TOKENS").unwrap_or_default(),
            mcp_rate_limit_per_min: env::var("MCP_RATE_LIMIT_PER_MIN")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(30),
            allow_unauthenticated_mcp: env::var("ALLOW_UNAUTHENTICATED_MCP")
                .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes"))
                .unwrap_or(false),
            gdrive_root_folder_id: env::var("GDRIVE_ROOT_FOLDER_ID")
                .unwrap_or_else(|_| "1L7n5pVv75oMZDqTg-rxbiOMetBdQDwJl".to_string()),
        }
    }
}
