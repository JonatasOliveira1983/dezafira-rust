# Regras de Produção Visual — InstaTikYou

1. **Regra 2D sobre 3D**: Todo vídeo do estilo principal deve compor personagens 2D de contorno preto espesso sobre cenários 3D (renderizados em Blender 5.3 EEVEE ou biblioteca `scenes_3d`). Nunca gere personagens 3D genéricos quando o estilo for 2D-on-3D.
2. **Consultar a Biblioteca Primeiro**: Antes de desenhar qualquer novo personagem, expressão ou cenário, consulte `backend/storage/assets/` (via `GET /api/v1/library`) e reutilize os assets existentes.
3. **Movimento Profissional (Curvas)**: Nunca use interpolação linear crua em câmera ou entrada de personagem. Aplique os presets de `curves_engine.py` (`pico`, `pico_suave`, `arranque_tardio`, `freio_longo`, `geo_all_day`, `easy_ease`).
4. **Ritmo de Retenção 9:16**: Mantenha cada cena entre **1,0s e 1,5s**, formato `1080x1920 @ 30fps`, com narração em português via **Google Gemini TTS** e legendas centralizadas de alto contraste.
5. **Segurança**: Nunca exponha chaves do `.env` em código, logs ou commits.
