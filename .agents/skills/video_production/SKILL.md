---
name: instatikyou-video-production
description: Workflow do Desafira (Rust) v2.1.0 para roteirizar, gerar voz (Kaggle Kokoro / Gemini TTS), gerar SFX (earshot CPU), buscar B-roll (Openverse), montar Timeline multi-faixa (9:16 e 16:9), renderizar MP4 via FFmpeg CPU e otimizar tráfego/SEO.
---

# Skill: Produção de Vídeos & Timeline Studio — Desafira (Rust)

## 1. Formatos & Personas (inspirado em OpenMontage + agency-agents)
- **Vídeo Curto Vertical (`9:16`, `1080x1920`, `pipeline_mode: "short"`)**: Reels, TikTok e Shorts. Abertura imediata com gancho nos primeiros 3s, cortes rápidos (`1.5s–3.0s`) e legendas centralizadas.
- **Vídeo Longo Horizontal (`16:9`, `1920x1080`, `pipeline_mode: "long"`)**: YouTube. Estrutura em atos (Gancho -> Contexto -> Desenvolvimento -> Virada -> Fechamento) com cenas de `4.0s–8.0s` e trilha sonora de fundo.

## 2. Geração de Mídia (Híbrido: Kaggle GPU + CPU Local)
- **Voz (PT-BR):** `POST /api/v1/tts/generate` ou MCP `generate_voice` (Kaggle `Kokoro-82M` / Edge-TTS / Gemini TTS).
- **Efeitos Sonoros (CPU Local):** `POST /api/v1/sfx/generate` ou MCP `generate_sfx_earshot` (usa `earshot` em CPU para *whooshes*, impactos e ambiências).
- **Mídia Aberta (B-Roll & Música CC0/CC-BY):** `GET /api/v1/media/openverse` ou MCP `openverse_search_media`.
- **Clipes IA (Kaggle GPU):** `POST /api/v1/kaggle/video` ou MCP `kaggle_generate_video` (`Wan2.1-T2V-1.3B` ou `LTX-Video`).

## 3. Timeline Multi-Faixa (CapCut Studio) & Renderização CPU (FFmpeg)
- Criar projeto com `POST /api/v1/projects` (ou MCP `create_project`) definindo `aspect_ratio` (`"9:16"` ou `"16:9"`) e `pipeline_mode`.
- Adicionar clipes nas faixas `video`, `tts`, `sfx`, `music` e `captions` via `POST /api/v1/projects/{id}/timeline/clips` (ou MCP `timeline_add_clip`).
- Renderizar todas as faixas sincronizadas em MP4 via `POST /api/v1/projects/{id}/timeline/render` (ou MCP `render_timeline`), composto 100% em CPU com FFmpeg (sem Blender).
- O MP4 final fica em `backend/storage/renders/` e aparece automaticamente no **Timeline Studio** e na aba **Resultados** (`http://127.0.0.1:8000`).

## 4. Tráfego & SEO
- Gerar título SEO, descrição e hashtags via `POST /api/v1/traffic/optimize` e agendar via `POST /api/v1/traffic/campaigns`.
