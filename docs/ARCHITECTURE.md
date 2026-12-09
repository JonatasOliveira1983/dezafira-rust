# Arquitetura — Dezafira (Rust) v2.1.0

> **Repositório:** `https://github.com/JonatasOliveira1983/dezafira-rust`  
> **Produção:** `https://dezafira.com.br`  
> **Núcleo:** Backend **Rust (Axum + Tokio)** unificando o estúdio 9:16 (**InstaTikYou**) com os módulos de mídia, orquestração (**Hermes + Laya + DeepSeek + MCP**) e tráfego do **Dezafira 3.0**.

---

## 1. Visão Geral & Topologia de Produção

```mermaid
flowchart TD
    User["Criador / Estúdio Web (Resend UI + Hermes Chat)"] --> CF["Cloudflare DNS + SSL (dezafira.com.br)"]
    CF --> Render["Render Web Service (Docker: dezafira-server Rust + FFmpeg)"]
    Render --> Turso["Turso (libSQL HTTP API - DB + RAG + Config)"]
    Render --> DeepSeek["DeepSeek API (deepseek-chat: Roteiros, SEO & Hermes MCP)"]
    Render --> Openverse["Openverse API (B-roll & Áudios Creative Commons)"]
    Render --> Kaggle["Kaggle GPU Worker (2x T4 32GB via TryCloudflare Auto-Link)"]
    Kaggle -->|"POST /api/v1/kaggle/register"| Render
    Render --> Traffic["Módulo Tráfego & SEO (Shorts / TikTok / Reels)"]
```

### Componentes Principais
1. **Servidor Principal (`backend-rust/` — `v2.1.0`):**
   * **Axum + Tokio (`src/main.rs`):** API REST `/api/v1/*`, JSON-RPC `/mcp`, arquivos estáticos (`/static`, `/media`), baixa latência e binário único (`desafira-server`).
   * **Orquestrador Hermes + Laya (`src/hermes.rs`, `src/laya.rs`):** Classificador de intenção determinístico/Laya-322M + loop multi-turn **DeepSeek** com **9 ferramentas MCP** e renderização de Markdown + players `<audio>`/`<video>` inline.
   * **Motor de Curvas (`src/curves.rs`):** Bezier cúbica (*Speed Graph* & *Value Graph*) com 7 presets nativos e presets customizados.
   * **Compositor 2D/3D (`src/render.rs`, `src/ffmpeg.rs`):** Composição 2D-sobre-3D puro em Rust (`image` crate) e mixagem final FFmpeg H.264 `1080×1920 @ 30fps` com narração + BGM + SFX.
   * **Tráfego & SEO (`src/traffic.rs`):** Geração de títulos virais, descrições, hashtags, CTAs e fila de agendamento multiplataforma (`traffic_campaigns`) via DeepSeek.
   * **Painel Admin & Custos (`/api/v1/admin/overview`):** Monitoramento de saúde em tempo real (Render, Turso latência, DeepSeek, Kaggle GPU e tempo de sessão online).
2. **Banco de Dados (`src/db.rs`):**
   * **Produção:** **Turso (libSQL)** via HTTP Pipeline API (`TURSO_DATABASE_URL` + `TURSO_AUTH_TOKEN`).
   * **Local:** SQLite (`rusqlite` *bundled*).
   * Armazena projetos, cenas, presets de curvas, produtos (RAG), histórico do Hermes, campanhas de tráfego, logs de uso/custo e configurações dinâmicas (`app_settings`).
3. **Worker GPU Gratuito no Kaggle (`kaggle_worker/dezafira_kaggle_worker.py`):**
   * Sem ComfyUI — servidor **FastAPI** em Python 3.13 exposto por `cloudflared` com gerenciamento de VRAM sob demanda (`ModelSlot` + `gpu_lock` + `torch.cuda.empty_cache()`):
     * `GET /health` — status e contagem de GPUs.
     * `POST /video` + `GET /video/status/{job_id}` + `GET /video/result/{job_id}` — fila assíncrona (`Wan-AI/Wan2.1-T2V-1.3B-Diffusers` ou `Lightricks/LTX-Video`), eliminando timeout `524` de 100s do Cloudflare.
     * `POST /tts` — `Kokoro-ONNX` (`kokoro-v1.0.onnx` PT-BR, compatível com Python 3.13 sem `spacy`) com fallback automático para `edge-tts`.
     * `POST /audio-beats` — análise de BPM e batidas com `librosa`.
     * `POST /intent` — classificação `Laya-322M`.
     * `POST /llm` — `Qwen/Qwen3-Coder-30B-A3B-Instruct` (`GGUF Q4_K_M`).

---

## 2. MCP (Model Context Protocol)

O ecossistema **Dezafira** opera com **MCP** em duas frentes (`src/mcp.rs`):

1. **9 Tools MCP Nativas do Orquestrador Hermes (`/mcp` JSON-RPC + OpenAI Function Calling):**
   * `get_product_context` — consulta produtos cadastrados no RAG (Turso).
   * `generate_viral_script` — roteiro viral 9:16 em cenas de 1.0s–1.5s via DeepSeek.
   * `kaggle_generate_video` — dispara renderização assíncrona na GPU Kaggle com polling de progresso em tempo real no card da UI.
   * `generate_voice` — gera narração PT-BR via Kaggle `Kokoro-ONNX` (`pf_dora`, `pm_alex`, etc.) com fallback `edge-tts`.
   * `create_project` — cria projeto vertical 9:16 no Turso/SQLite com falas e animações por cena.
   * `optimize_and_schedule_traffic` — gera SEO (título, descrição, hashtags) e agenda campanha multiplataforma.
   * `check_kaggle_gpu` — verifica saúde e GPUs disponíveis no worker Kaggle.
   * `openverse_search_media` — busca imagens e áudios Creative Commons gratuitos na API do Openverse.
   * `get_projects_status` — consulta no Turso o status real (`rendering`, `completed`, `failed`), progresso e URL MP4 dos projetos recentes.
2. **Migração Incremental Python → Rust (`rust-anything mcp`):**
   * Fluxo padrão para portar módulos restantes do `Dezafira 3.0`: `analyze` → `bridge` → `record` → `port src/port.rs` → `build` → `diff` → `gate`.

---

## 3. RAG (Retrieval-Augmented Generation)

O módulo de **RAG** evita roteiros genéricos e ancora o Hermes no contexto real dos produtos e campanhas:

* **Base Ativa no Turso (`products` & `hermes_messages`):**
  * Produtos cadastrados (**Dezafira**, **1Convite**, etc.) com resumo, público-alvo, tom de voz e CTAs, injetados automaticamente no prompt do Hermes e acessíveis via `get_product_context`.
  * Memória conversacional persistente por sessão no Turso (`hermes_messages`).
* **Expansão Vetorial Nativa (Turso / libSQL `F32_BLOB`):**
  * Suporte nativo a `F32_BLOB` + `vector_distance_cos` no mesmo banco Turso (sem vector DB separado) para indexar:
    1. **Histórico de Roteiros & Ganchos Virais** de maior retenção por nicho.
    2. **Catálogo de Assets 2D/3D (`library`)** (26 expressões, heróis, props e cenários 3D).
    3. **Base de Nichos do Dezafira 3.0** (`keyword_miner`, ângulos de copy VSL).

---

## 4. Fine-Tuning & Especialização de Modelos (Kaggle 30h/semana)

Aproveitando a cota gratuita de **30 horas/semana** de GPU no Kaggle (`2× T4 = 32 GB VRAM`), com ferramentas já clonadas na base tecnológica (`VoiceStudio`, `WhisperX`, `motion-design-skill`, `remotion-skills`, `effectcraft`):

1. **LoRA Visual (Estilo Dezafira 2D-sobre-3D):**
   * Dataset curado a partir dos heróis em `backend/storage/assets/char_2d/heroes/` para treinar LoRA leve (SDXL / Flux) mantendo traço e identidade consistentes.
2. **Fine-Tuning / LoRA de Roteiros Virais PT-BR (`Qwen`):**
   * Pares `(tema/nicho -> roteiro JSON em cenas de 1.0s–1.5s)` no formato exato da timeline do Dezafira.
3. **Adaptação de Voz & Alinhamento (`VoiceStudio` + `Kokoro-ONNX` + `WhisperX`):**
   * Narração PT-BR com timbre consistente, alinhamento palavra-a-palavra via `WhisperX` e detecção de batidas via `librosa` (`/audio-beats`).

---

## 5. Open-Link (Túnel Dinâmico) & Openverse (Mídia Aberta)

1. **Open-Link / Auto-Registro do Worker Kaggle (`POST /api/v1/kaggle/register`):**
   * Ao iniciar no Kaggle, `dezafira_kaggle_worker.py` sobe o túnel `trycloudflare.com` e envia automaticamente sua URL para `https://dezafira.com.br/api/v1/kaggle/register`, que persiste em `app_settings` no Turso e atualiza a memória do servidor Rust sem precisar editar variáveis no Render.
   * O protocolo assíncrono (`/video` → `/video/status/{job_id}` → `/video/result/{job_id}`) usa apenas requisições curtas (<100ms), evitando o erro `524` (limite de 100s do Cloudflare).
2. **Openverse (`openverse_search_media`):**
   * Integração direta com `https://api.openverse.org/v1/` para buscar B-rolls (imagens) e trilhas/áudios Creative Commons gratuitos para compor os vídeos sem custo de licença.

---

## 6. Histórico de Versões & Próximas Fases

* **v2.0.0:** Migração completa do núcleo para Rust (`Axum`), deploy no **Render** + **Turso** + **Cloudflare** (`dezafira.com.br`), UI estilo Resend em 3 colunas + Hermes Chat + Painel Admin & Custos.
* **v2.1.0 (Atual):** Remoção da dependência obrigatória do Gemini (prioridade **DeepSeek** + **Kaggle Kokoro-ONNX**), fila assíncrona no Kaggle eliminando erro `524`, progresso ao vivo nos cards da UI, tool MCP `get_projects_status`, `openverse_search_media` e worker renomeado para `dezafira_kaggle_worker.py`.
* **Próxima Fase (Refinamento & Escala):**
  * Montagem automática final (concatenar múltiplos clipes Wan2.1/LTX + áudio Kokoro-ONNX + BGM Openverse em MP4 1080×1920 via FFmpeg).
  * Upload automático para **Cloudflare R2** (`R2_ENDPOINT`, `R2_BUCKET`) e publicação via **Postiz**.
  * Portar módulos avançados do `Dezafira 3.0` (`yt_research`, `facebook_ads_spy`, `scheduler`) para Rust.
