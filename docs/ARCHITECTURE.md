# Arquitetura — Desafira (Rust) v2.0.0

> **Repositório:** `https://github.com/JonatasOliveira1983/dezafira-rust`  
> **Núcleo:** Backend **Rust (Axum + Tokio)** unificando o estúdio 9:16 (**InstaTikYou**) com os módulos de mídia e tráfego do **Dezafira 3.0**.

---

## 1. Visão Geral & Topologia de Produção

```mermaid
flowchart TD
    User["Criador / Estúdio Web"] --> CF["Cloudflare (DNS + SSL + R2 Media)"]
    CF --> Render["Render Web Service (Docker: Desafira Rust + FFmpeg)"]
    Render --> Turso["Turso (libSQL Edge Database)"]
    Render --> Gemini["Google Gemini API (Roteiro + TTS Fallback)"]
    Render --> Kaggle["Kaggle GPU Worker (2x T4 32GB via Cloudflare Tunnel)"]
    Render --> Traffic["Módulo Tráfego & SEO (Postiz / Shorts / TikTok / Reels)"]
    Local["PC Local (Windows)"] --> Blender["Blender 5.3 EEVEE (Render 3D)"]
    Local --> Render
```

### Componentes Principais
1. **Servidor Principal (`backend-rust/`):**
   * **Axum + Tokio:** API REST `/api/v1/*`, arquivos estáticos (`/static`, `/media`), baixa latência e binário único (`desafira-server`).
   * **Motor de Curvas (`src/curves.rs`):** Bezier cúbica (*Speed Graph* & *Value Graph*) com 7 presets nativos.
   * **Compositor & Blender (`src/render.rs`, `scripts/director_render.py`):** composição 2D em Rust (`image` crate) e orquestração headless do **Blender 5.3 EEVEE** localmente, com fallback 2D-sobre-3D puro em Rust para ambientes sem GPU (como Render).
   * **Pós-Produção (`src/ffmpeg.rs`):** concatenação de áudio WAV (`hound`) e mixagem final H.264 `1080×1920 @ 30fps` com narração + BGM + SFX.
   * **Tráfego & SEO (`src/traffic.rs`):** geração de títulos virais, descrições, hashtags, CTAs e fila de agendamento multiplataforma (`traffic_campaigns`), portando a base do `Dezafira 3.0`.
2. **Banco de Dados (`src/db.rs`):**
   * Localmente usa SQLite (`rusqlite` *bundled*).
   * Preparado via `TURSO_DATABASE_URL` e `TURSO_AUTH_TOKEN` para migração para **Turso (libSQL)** na Fase 2 (Render).
3. **Worker GPU Gratuito no Kaggle (`kaggle_worker/instatikyou_kaggle_worker.py`):**
   * Sem ComfyUI — servidor **FastAPI** em Python puro exposto por `cloudflared` (`KAGGLE_WORKER_URL`), com gerenciamento de VRAM sob demanda (`torch.cuda.empty_cache()`):
     * `POST /video` — `Wan-AI/Wan2.1-T2V-1.3B-Diffusers` ou `Lightricks/LTX-Video`
     * `POST /tts` — `Kokoro-82M` (Português PT-BR)
     * `POST /llm` — `Qwen/Qwen3-Coder-30B-A3B-Instruct` (`GGUF Q4_K_M`)

---

## 2. MCP (Model Context Protocol)

O ecossistema **Desafira** adota **MCP** em duas frentes:

1. **Migração Incremental Python → Rust (`rust-anything mcp`):**
   * Instalado e validado com **31 tools MCP** via `rust-anything mcp`.
   * Fluxo padrão para portar os módulos restantes do `Dezafira 3.0` (`yt_*`, `vsl_*`, `distributor`, `scheduler`, `keyword_miner`):
     `analyze` → `bridge` → `record` → `port src/port.rs` → `build` → `diff` → `gate`.
2. **Orquestração de Agentes & Produção:**
   * Integração via MCP com fluxos externos (ex.: Postiz/n8n para publicação, leitura de métricas e automação de agendamentos).

---

## 3. RAG (Retrieval-Augmented Generation)

O módulo de **RAG** do Desafira foi desenhado para evitar roteiros repetitivos e reaproveitar conhecimento validado de retenção:

* **Base Vetorial / FTS5 (Turso / libSQL):**
  * O Turso/libSQL suporta busca vetorial nativa (`F32_BLOB` + `vector_distance_cos`) junto com SQL relacional — eliminando a necessidade de um banco vetorial separado no Render.
* **Fontes Indexadas:**
  1. **Histórico de Roteiros & Ganchos Virais:** ganchos dos primeiros 3 segundos que tiveram maior retenção, organizados por nicho.
  2. **Catálogo de Assets 2D/3D (`library`):** descrições semânticas das 26 expressões, heróis, props e cenários 3D para que o gerador de roteiro escolha automaticamente as combinações visuais mais coerentes.
  3. **Base de Conhecimento de Nichos (do Dezafira 3.0):** pesquisas de palavras-chave (`keyword_miner`), ângulos de copy (`vsl_jon_benson`) e regras de marca (`1Convite`, `Desafira`).

---

## 4. Fine-Tuning & Especialização de Modelos (Kaggle 30h/semana)

Aproveitando a cota gratuita de **30 horas/semana** de GPU no Kaggle (`2× T4 = 32 GB VRAM`), o pipeline de **Fine-Tuning** foca em 3 ativos próprios do Desafira:

1. **LoRA Visual (Estilo Desafira 2D-sobre-3D):**
   * Dataset curado a partir dos heróis em `backend/storage/assets/char_2d/heroes/` + frames de referência para treinar LoRA leve (SDXL / Flux) e gerar novos personagens, expressões (boca aberta/fechada, piscar) e props com traço 100% consistente.
2. **Fine-Tuning / LoRA de Roteiros Virais PT-BR (`Qwen`):**
   * Conjunto de pares `(tema/nicho -> roteiro JSON em cenas de 1.0s–1.5s)` no formato exato da timeline do Desafira, reduzindo dependência de APIs pagas para geração em lote.
3. **Adaptação de Voz (TTS PT-BR):**
   * Amostras limpas de narração em português para consistência de timbre e cadência rápida de Shorts/TikTok/Reels.

---

## 5. Roadmap de Fases

* **Fase 1 (Concluída neste repositório):**
  * Núcleo Rust (`Axum`, `curves`, `db`, `library`, `render`, `ffmpeg`, `tts`, `kaggle_client`, `traffic`) compilado e validado.
  * Worker GPU do Kaggle sem ComfyUI (`Wan2.1`, `LTX-Video`, `Kokoro`, `Qwen3`) publicado.
  * `Dockerfile`, `render.yaml` e `.env.example` prontos.
* **Fase 2 (Próxima — Infra de Produção):**
  * Conectar `db.rs` ao **Turso (`libsql` crate)** via `TURSO_DATABASE_URL` + `TURSO_AUTH_TOKEN`.
  * Upload automático dos MP4s/áudios para **Cloudflare R2** (`R2_ENDPOINT`, `R2_BUCKET`).
  * Deploy contínuo no **Render** via GitHub + domínio **Desafira** no **Cloudflare**.
* **Fase 3 (Escala de Mídia & Tráfego):**
  * Portar os módulos avançados de pesquisa/distribuição do `Dezafira 3.0` (`yt_research`, `facebook_ads_spy`, `postiz_client`, `scheduler`) para Rust usando `rust-anything`.
