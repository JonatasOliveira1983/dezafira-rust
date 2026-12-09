# Dezafira (Rust) — Estúdio de Mídia & Tráfego 9:16

> **Versão 2.1.0 (Rust + DeepSeek + Kaggle GPU)** — Evolução do estúdio **InstaTikYou** unificada com os módulos de mídia e tráfego do **Dezafira 3.0**, em produção em `https://dezafira.com.br` (**Render + Turso + Cloudflare + DeepSeek + Kaggle**).

---

## 1. Visão Geral da Arquitetura

* **Servidor & API (`backend-rust/`):** **Rust (`Axum` + `Tokio` + `Turso HTTP/SQLite`)** compilado em binário nativo (`desafira-server`).
* **Estúdio Web (`backend/app/static/`):** Interface estilo Resend em 3 colunas (Sidebar + Workspace + Chat **Hermes** com Markdown e players inline).
* **Orquestrador Hermes (`src/hermes.rs`, `src/laya.rs`, `src/mcp.rs`):** **Laya + DeepSeek (`deepseek-chat`) + 9 tools MCP** (roteiros, vídeo Kaggle assíncrono, voz Kokoro-ONNX, status de projetos, Openverse e SEO/tráfego).
* **Motor de Curvas & Composição (`src/curves.rs`, `src/render.rs`, `src/ffmpeg.rs`):** Bezier cúbica (*Speed/Value Graph*), composição 2D-sobre-3D em Rust e mixagem FFmpeg H.264 `1080×1920 @ 30fps`.
* **Worker GPU Gratuito no Kaggle (`kaggle_worker/dezafira_kaggle_worker.py`):** API **FastAPI** sem ComfyUI com auto-registro (`POST /api/v1/kaggle/register`) e fila assíncrona anti-524 (`2× T4 = 32 GB VRAM`, `30h/semana` grátis):
  * **Vídeo (assíncrono):** `Wan-AI/Wan2.1-T2V-1.3B-Diffusers` e `Lightricks/LTX-Video`
  * **Voz PT-BR:** `Kokoro-ONNX` (`kokoro-v1.0.onnx`) com fallback `edge-tts`
  * **Áudio / Intenção / LLM:** `librosa` (`/audio-beats`), `Laya-322M` (`/intent`) e `Qwen3-Coder-30B-A3B-Instruct` (`GGUF Q4_K_M`)
* **Tráfego, SEO & Mídia Aberta (`src/traffic.rs`, `src/mcp.rs`):** DeepSeek SEO + **Openverse** (`openverse_search_media`) + fila de campanhas (`traffic_campaigns`).

Para detalhes completos de **MCP**, **RAG (Turso/libSQL)**, **Fine-Tuning**, **Open-Link (Túnel Dinâmico)** e **Openverse**, veja [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## 2. Como Rodar Localmente (Windows)

1. Copie `.env.example` para `.env` e preencha suas chaves (`DEEPSEEK_API_KEY`, `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`, etc.).
2. Execute `.\backend-rust\target\release\instatikyou-server.exe` (ou `iniciar_sistema.bat`).
3. Acesse `http://127.0.0.1:8000`.

### Compilar e Testar em Rust
```powershell
cd backend-rust
cargo test
cargo build --release
```

---

## 3. Worker GPU no Kaggle (Sem ComfyUI)

1. No notebook `Dezafira-Rust GPU Worker` no Kaggle, ative **GPU T4 x2** e **Internet ON**.
2. Cole o conteúdo de `kaggle_worker/dezafira_kaggle_worker.py` e clique em **Run All**.
3. O worker gera o túnel `trycloudflare.com` e se auto-registra em `https://dezafira.com.br/api/v1/kaggle/register` automaticamente.

---

## 4. Deploy em Produção (Render + Turso + Cloudflare)

* `Dockerfile` (multi-stage Rust + FFmpeg) e `render.yaml` na raiz.
* Variáveis de produção mapeadas em `.env.example`: `DEEPSEEK_API_KEY`, `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`, `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `POSTIZ_API_URL`, `POSTIZ_API_KEY`.
