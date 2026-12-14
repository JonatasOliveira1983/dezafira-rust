use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use chrono::Utc;
use serde::Serialize;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::config::Settings;

/// Comparação em tempo constante para evitar timing attacks na validação de tokens.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone, Debug)]
pub struct AuthClient {
    pub name: String,
    pub authenticated: bool,
}

#[derive(Clone, Debug)]
pub struct McpSession {
    pub id: String,
    pub client_name: String,
    pub protocol_version: String,
    pub created_at: chrono::DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AuditRecord {
    pub timestamp: String,
    pub client: String,
    pub session_id: Option<String>,
    pub endpoint: String,
    pub method: String,
    pub tool: Option<String>,
    pub status: String,
    pub latency_ms: u128,
}

#[derive(Clone)]
pub struct SecurityState {
    /// Mapa: nome_do_cliente -> token
    tokens: Arc<HashMap<String, String>>,
    rate_limit_per_min: usize,
    allow_unauthenticated_mcp: bool,
    public_base_url: String,
    /// Janela deslizante de timestamps por cliente
    rate_windows: Arc<RwLock<HashMap<String, VecDeque<Instant>>>>,
    /// Sessões MCP ativas (Mcp-Session-Id -> McpSession)
    sessions: Arc<RwLock<HashMap<String, McpSession>>>,
}

impl SecurityState {
    pub fn from_settings(settings: &Settings) -> Self {
        let mut tokens = HashMap::new();
        for entry in settings.mcp_client_tokens.split([',', ';', '\n']) {
            let trimmed = entry.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((name, tok)) = trimmed.split_once(':') {
                let n = name.trim().to_string();
                let t = tok.trim().to_string();
                if !n.is_empty() && !t.is_empty() {
                    tokens.insert(n, t);
                }
            }
        }
        Self {
            tokens: Arc::new(tokens),
            rate_limit_per_min: settings.mcp_rate_limit_per_min.max(1),
            allow_unauthenticated_mcp: settings.allow_unauthenticated_mcp,
            public_base_url: settings.public_base_url.clone(),
            rate_windows: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn has_tokens_configured(&self) -> bool {
        !self.tokens.is_empty()
    }

    pub fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
        let raw = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
        let stripped = raw
            .strip_prefix("Bearer ")
            .or_else(|| raw.strip_prefix("bearer "))?;
        let tok = stripped.trim();
        if tok.is_empty() {
            None
        } else {
            Some(tok)
        }
    }

    pub fn validate_bearer(&self, headers: &HeaderMap) -> Option<AuthClient> {
        let candidate = Self::extract_bearer(headers)?;
        for (client_name, expected_token) in self.tokens.iter() {
            if constant_time_eq(candidate.as_bytes(), expected_token.as_bytes()) {
                return Some(AuthClient {
                    name: client_name.clone(),
                    authenticated: true,
                });
            }
        }
        None
    }

    /// Autenticação estrita para `/mcp` (fail-closed quando nenhum token está configurado,
    /// salvo se `ALLOW_UNAUTHENTICATED_MCP=true` para desenvolvimento local).
    pub fn authenticate_mcp(&self, headers: &HeaderMap) -> Result<AuthClient, (u16, String)> {
        if let Some(client) = self.validate_bearer(headers) {
            return Ok(client);
        }
        if self.allow_unauthenticated_mcp && self.tokens.is_empty() {
            return Ok(AuthClient {
                name: "local-dev".to_string(),
                authenticated: false,
            });
        }
        if self.tokens.is_empty() {
            return Err((
                503,
                "MCP desabilitado por segurança: configure MCP_CLIENT_TOKENS no servidor.".to_string(),
            ));
        }
        Err((
            401,
            "Autenticação obrigatória: envie header 'Authorization: Bearer <token>'.".to_string(),
        ))
    }

    /// Autenticação para endpoints sensíveis de API (GPU/TTS/DeepSeek).
    /// Aceita Bearer Token válido; se nenhum token estiver configurado, permite apenas em dev local.
    /// Se houver tokens configurados, também permite chamadas same-origin da própria UI do estúdio.
    pub fn authenticate_sensitive_api(&self, headers: &HeaderMap) -> Result<AuthClient, (u16, String)> {
        if let Some(client) = self.validate_bearer(headers) {
            return Ok(client);
        }
        if self.tokens.is_empty() {
            return Ok(AuthClient {
                name: "studio-local".to_string(),
                authenticated: false,
            });
        }
        if self.is_same_origin_studio(headers) {
            return Ok(AuthClient {
                name: "studio-ui".to_string(),
                authenticated: true,
            });
        }
        Err((
            401,
            "Acesso negado: envie 'Authorization: Bearer <token>' para acionar TTS/GPU/LLM.".to_string(),
        ))
    }

    fn is_same_origin_studio(&self, headers: &HeaderMap) -> bool {
        let origin_or_ref = headers
            .get(axum::http::header::ORIGIN)
            .or_else(|| headers.get(axum::http::header::REFERER))
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if origin_or_ref.is_empty() {
            return false;
        }
        if !self.public_base_url.is_empty() && origin_or_ref.starts_with(&self.public_base_url) {
            return true;
        }
        origin_or_ref.starts_with("http://127.0.0.1:")
            || origin_or_ref.starts_with("http://localhost:")
    }

    /// Verifica rate limit (janela deslizante de 60s) para um cliente.
    /// Retorna `Ok(remaining)` ou `Err(retry_after_secs)`.
    pub async fn check_rate_limit(&self, client_key: &str) -> Result<usize, u64> {
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let mut map = self.rate_windows.write().await;
        let queue = map.entry(client_key.to_string()).or_default();
        while let Some(&front) = queue.front() {
            if now.duration_since(front) >= window {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.len() >= self.rate_limit_per_min {
            let retry_after = queue
                .front()
                .map(|&oldest| {
                    window
                        .saturating_sub(now.duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(60);
            return Err(retry_after);
        }
        queue.push_back(now);
        Ok(self.rate_limit_per_min.saturating_sub(queue.len()))
    }

    pub async fn create_session(&self, client_name: &str, protocol_version: &str) -> McpSession {
        let sess = McpSession {
            id: Uuid::new_v4().to_string(),
            client_name: client_name.to_string(),
            protocol_version: protocol_version.to_string(),
            created_at: Utc::now(),
        };
        let mut guard = self.sessions.write().await;
        // Limpeza simples se acumular muitas sessões
        if guard.len() > 500 {
            let cutoff = Utc::now() - chrono::Duration::hours(24);
            guard.retain(|_, v| v.created_at > cutoff);
        }
        guard.insert(sess.id.clone(), sess.clone());
        sess
    }

    pub async fn validate_session(&self, session_id: &str, client_name: &str) -> bool {
        let guard = self.sessions.read().await;
        guard
            .get(session_id)
            .map(|s| s.client_name == client_name)
            .unwrap_or(false)
    }

    pub async fn delete_session(&self, session_id: &str, client_name: &str) -> bool {
        let mut guard = self.sessions.write().await;
        if let Some(existing) = guard.get(session_id) {
            if existing.client_name == client_name {
                guard.remove(session_id);
                return true;
            }
        }
        false
    }
}

pub fn append_audit_log(storage_dir: &Path, record: &AuditRecord) {
    let logs_dir = storage_dir.join("logs");
    if std::fs::create_dir_all(&logs_dir).is_err() {
        return;
    }
    let log_file = logs_dir.join("mcp_audit.jsonl");
    if let Ok(line) = serde_json::to_string(record) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file)
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

pub fn read_recent_audit_logs(storage_dir: &Path, limit: usize) -> Vec<serde_json::Value> {
    let log_file = storage_dir.join("logs").join("mcp_audit.jsonl");
    let Ok(content) = std::fs::read_to_string(&log_file) else {
        return vec![];
    };
    let lines: Vec<&str> = content.lines().rev().take(limit.clamp(1, 200)).collect();
    lines
        .into_iter()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn test_settings(tokens: &str, rate: usize) -> Settings {
        let mut s = Settings::load();
        s.mcp_client_tokens = tokens.to_string();
        s.mcp_rate_limit_per_min = rate;
        s.allow_unauthenticated_mcp = false;
        s.public_base_url = "https://dezafira.com.br".to_string();
        s
    }

    #[test]
    fn test_bearer_auth_and_fail_closed() {
        let sec = SecurityState::from_settings(&test_settings("muse:tok_123,antigravity:tok_456", 30));
        let mut h = HeaderMap::new();
        assert!(sec.authenticate_mcp(&h).is_err());

        h.insert(axum::http::header::AUTHORIZATION, HeaderValue::from_static("Bearer wrong"));
        assert_eq!(sec.authenticate_mcp(&h).unwrap_err().0, 401);

        h.insert(axum::http::header::AUTHORIZATION, HeaderValue::from_static("Bearer tok_123"));
        let client = sec.authenticate_mcp(&h).unwrap();
        assert_eq!(client.name, "muse");

        // Fail-closed quando não há tokens configurados
        let sec_empty = SecurityState::from_settings(&test_settings("", 30));
        assert_eq!(sec_empty.authenticate_mcp(&HeaderMap::new()).unwrap_err().0, 503);
    }

    #[tokio::test]
    async fn test_rate_limiter_enforces_limit() {
        let sec = SecurityState::from_settings(&test_settings("muse:tok_123", 2));
        assert!(sec.check_rate_limit("muse").await.is_ok());
        assert!(sec.check_rate_limit("muse").await.is_ok());
        assert!(sec.check_rate_limit("muse").await.is_err());
    }
}
