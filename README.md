# Desafira (Rust) — Estúdio de Mídia & Tráfego 9:16

> **Versão 2.0.0 (Rust + Kaggle GPU)** — Evolução do estúdio **InstaTikYou** unificada com os módulos de mídia e tráfego do **Dezafira 3.0**, preparada para produção em **Render + Turso + Cloudflare + Kaggle**.

---

## 1. Visão Geral da Arquitetura

* **Servidor & API (`backend-rust/`):** **Rust (`Axum` + `Tokio` + `rusqlite`)** compilado em binário nativo (`desafira-server` / `instatikyou-server.exe`).
* **Estúdio Web (`backend/app/static/`):** Interface Dark & Gold (`#0b0e11` / `#1e2329` / `#FCD535`) com 5 abas: **Resultados**, **Biblioteca Visual**, **Editor de Curvas**, **Criar Vídeo** e **Kaggle GPU**.
* **Motor de Curvas (`backend-rust/src/curves.rs`):** Bezier cúbica (*Speed Graph* & *Value Graph*) com 7 presets nativos e presets customizados no banco.
* **Motor 2D sobre 3D (`backend-rust/src/render.rs`):** Composição de sprites 2D em Rust (`image`) + orquestração headless do **Blender 5.3.0 (EEVEE)** localmente e fallback 2D-sobre-3D puro em Rust para nuvem/CPU.
* **Pós-Produção (`backend-rust/src/ffmpeg.rs`):** Concatenação WAV (`hound`) + **FFmpeg** para MP4 H.264 `1080×1920 @ 30fps` com narração, BGM e SFX.
* **Worker GPU Gratuito no Kaggle (`kaggle_worker/`):** API **FastAPI** sem ComfyUI exposta via **Cloudflare Tunnel** (`2× T4 = 32 GB VRAM`, `30h/semana` grátis) rodando sob demanda:
  * **Vídeo:** `Wan-AI/Wan2.1-T2V-1.3B-Diffusers` e `Lightricks/LTX-Video`
  * **Voz PT-BR:** `Kokoro-82M`
  * **LLM:** `Qwen/Qwen3-Coder-30B-A3B-Instruct` (`GGUF Q4_K_M`)
* **Módulo de Tráfego & SEO (`backend-rust/src/traffic.rs`):** Geração de títulos virais, descrições, hashtags, CTAs e fila de campanhas (`traffic_campaigns`), portando a base do `Dezafira 3.0`.
* **Voz & Roteiro Cloud:** **Google Gemini API** (`gemini-2.5-flash` e `gemini-2.5-flash-preview-tts`) com fallback automático para o Worker do Kaggle.

Para detalhes de **MCP (`rust-anything`)**, **RAG (Turso/libSQL)**, **Fine-Tuning** e plano de deploy (**Render + Turso + Cloudflare R2**), veja [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## 2. Como Rodar Localmente (Windows)

1. Copie `.env.example` para `.env` e preencha suas chaves (`GOOGLE_API_KEY`, `KAGGLE_WORKER_URL`, etc.).
2. Dê duplo clique em `iniciar_sistema.bat` (ou execute `.\backend-rust\target\release\instatikyou-server.exe`).
3. Acesse `http://127.0.0.1:8000`.

### Compilar e Testar em Rust
```powershell
cd backend-rust
cargo test
cargo build --release
```

---

## 3. Worker GPU no Kaggle (Sem ComfyUI)

1. Configure seu token Kaggle em `%USERPROFILE%\.kaggle\access_token`.
2. Suba/atualize o kernel com GPU + Internet ativos:
   ```powershell
   kaggle kernels push -p kaggle_worker
   ```
3. Copie a URL `https://...trycloudflare.com` gerada nos logs do kernel para `KAGGLE_WORKER_URL=` no `.env`.

---

## 4. Deploy em Produção (Fase 2 — Render + Turso + Cloudflare)

* `Dockerfile` (multi-stage Rust + FFmpeg) e `render.yaml` já incluídos na raiz.
* Variáveis de produção mapeadas em `.env.example`: `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`, `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `POSTIZ_API_URL`, `POSTIZ_API_KEY`.
