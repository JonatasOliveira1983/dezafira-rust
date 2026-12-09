---
name: instatikyou-video-production
description: Workflow do Desafira (Rust) v2.0.0 para roteirizar, gerar voz (Gemini TTS / Kaggle Kokoro), gerar clipes no Kaggle GPU, compor personagens 2D sobre cenários 3D, renderizar MP4 9:16 e otimizar tráfego/SEO.
---

# Skill: Produção de Vídeos & Tráfego — Desafira (Rust)

1. **Roteiro Viral (Fórmula)**:
   - História real absurda ou curiosidade envolvente (~1 min, nunca copiada literalmente).
   - Abertura imediata com ano/lugar/contexto, escalada do problema e virada final.
   - Dividir em cenas curtas de `1.0s` a `1.5s`.
2. **Voz & GPU Remota (Gemini TTS + Kaggle Worker)**:
   - Gerar áudio via `POST /api/v1/tts/generate` (usa Gemini TTS ou Kaggle `Kokoro-82M` quando `use_kaggle: true` / sem chave Gemini).
   - Para clipes T2V (`Wan2.1-T2V-1.3B` ou `LTX-Video`) ou LLM (`Qwen3-Coder-30B`), usar `POST /api/v1/kaggle/video` e `POST /api/v1/kaggle/llm`.
3. **Cenários 3D & Assets 2D (`backend-rust/src/render.rs`)**:
   - Verificar `GET /api/v1/library`. Localmente, o servidor Rust orquestra o Blender 5.3 EEVEE (`backend-rust/scripts/director_render.py`); em nuvem (Render), usa composição 2D-sobre-3D nativa em Rust.
4. **Renderização & Tráfego (`backend-rust/src/traffic.rs`)**:
   - O MP4 final `1080x1920 @ 30fps` é salvo em `backend/storage/renders/` e fica disponível na aba **Resultados** (`http://127.0.0.1:8000`).
   - Gerar título SEO, hashtags e agendar distribuição via `POST /api/v1/traffic/optimize` e `POST /api/v1/traffic/campaigns`.
