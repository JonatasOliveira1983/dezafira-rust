"""Google Gemini API service for Portuguese TTS voice generation and story scripting."""

import base64
import json
import re
import uuid
import wave
from pathlib import Path
from typing import Any, Dict, List

import httpx

from app.core.config import STORAGE_DIR, get_settings


AUDIO_DIR = STORAGE_DIR / "audio"

GEMINI_VOICES: List[Dict[str, str]] = [
    {"id": "Charon", "label": "Charon (Grave / Storytelling)", "gender": "M"},
    {"id": "Kore", "label": "Kore (Clara / Dinâmica)", "gender": "F"},
    {"id": "Fenrir", "label": "Fenrir (Energético / Viral)", "gender": "M"},
    {"id": "Aoede", "label": "Aoede (Expressiva / Natural)", "gender": "F"},
    {"id": "Puck", "label": "Puck (Jovem / Ágil)", "gender": "M"},
    {"id": "Zephyr", "label": "Zephyr (Leve / Narrativa)", "gender": "F"},
]


def _parse_pcm_rate(mime_type: str) -> int:
    match = re.search(r"rate=(\d+)", mime_type or "")
    return int(match.group(1)) if match else 24000


def _write_wav(pcm_bytes: bytes, output_path: Path, sample_rate: int = 24000) -> float:
    output_path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(output_path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)  # 16-bit PCM
        wf.setframerate(sample_rate)
        wf.writeframes(pcm_bytes)
    num_frames = len(pcm_bytes) // 2
    return round(num_frames / float(sample_rate), 3)


def generate_voice_audio(
    text: str,
    voice_name: str = "Charon",
    voice_style: str = "Narrador de curiosidades e histórias reais virais em português do Brasil, ritmo dinâmico",
    filename_prefix: str = "tts",
) -> Dict[str, Any]:
    """Generate a WAV audio file via Gemini 2.5 Flash TTS and return path + exact duration."""
    settings = get_settings()
    if not settings.GOOGLE_API_KEY:
        raise RuntimeError("GOOGLE_API_KEY não configurada no .env.")

    prompt_text = f"Instrução de estilo: {voice_style}\n\nFale exatamente em português do Brasil:\n{text.strip()}"
    url = f"https://generativelanguage.googleapis.com/v1beta/models/{settings.GEMINI_TTS_MODEL}:generateContent"
    payload = {
        "contents": [{"parts": [{"text": prompt_text}]}],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "voiceConfig": {
                    "prebuiltVoiceConfig": {"voiceName": voice_name}
                }
            },
        },
    }

    with httpx.Client(timeout=60.0) as client:
        resp = client.post(url, params={"key": settings.GOOGLE_API_KEY}, json=payload)

    if resp.status_code != 200:
        raise RuntimeError(f"Erro na Gemini TTS API ({resp.status_code}): {resp.text[:400]}")

    data = resp.json()
    try:
        part = data["candidates"][0]["content"]["parts"][0]
        inline = part["inlineData"]
        audio_bytes = base64.b64decode(inline["data"])
        mime_type = inline.get("mimeType", "audio/L16;rate=24000")
    except (KeyError, IndexError) as exc:
        raise RuntimeError(f"Resposta inesperada da Gemini TTS API: {json.dumps(data)[:300]}") from exc

    file_name = f"{filename_prefix}_{uuid.uuid4().hex[:8]}.wav"
    out_path = AUDIO_DIR / file_name

    if "wav" in mime_type.lower():
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_bytes(audio_bytes)
        with wave.open(str(out_path), "rb") as wf:
            duration = round(wf.getnframes() / float(wf.getframerate()), 3)
    else:
        rate = _parse_pcm_rate(mime_type)
        duration = _write_wav(audio_bytes, out_path, sample_rate=rate)

    return {
        "audio_path": str(out_path),
        "audio_url": f"/media/audio/{file_name}",
        "duration_seconds": duration,
        "voice_name": voice_name,
    }


def generate_viral_script(
    topic: str,
    available_expressions: List[str],
    available_scenes_3d: List[str],
    target_scenes: int = 12,
) -> Dict[str, Any]:
    """Generate a 1-minute viral story split into 1.0s-1.5s scenes using Gemini Flash."""
    settings = get_settings()
    if not settings.GOOGLE_API_KEY:
        raise RuntimeError("GOOGLE_API_KEY não configurada no .env.")

    system_prompt = (
        "Você é um roteirista especialista em Shorts/TikTok/Reels virais no estilo storytelling "
        "(história real absurda, gancho imediato com ano/lugar, escalada rápida e virada final).\n"
        f"Divida o roteiro em exatamente {target_scenes} cenas curtas (1.0s a 1.5s cada, 4 a 9 palavras por cena).\n"
        f"Expressões disponíveis: {', '.join(available_expressions)}.\n"
        f"Cenários 3D disponíveis: {', '.join(available_scenes_3d)}.\n"
        "Curvas disponíveis: pico, pico_suave, arranque_tardio, freio_longo, geo_all_day, easy_ease.\n"
        "Movimentos de câmera: zoom_in, zoom_out, pan_left, pan_right, pop_center.\n"
        "Retorne APENAS JSON válido no formato:\n"
        '{"title": "...", "scenes": [{"narration_text": "...", "char_expression": "...", '
        '"scene_3d_id": "...", "curve_preset": "...", "camera_motion": "..."}]}'
    )

    url = f"https://generativelanguage.googleapis.com/v1beta/models/{settings.GEMINI_TEXT_MODEL}:generateContent"
    payload = {
        "contents": [{"parts": [{"text": f"{system_prompt}\n\nTema/Ideia: {topic}"}]}],
        "generationConfig": {"responseMimeType": "application/json"},
    }

    with httpx.Client(timeout=45.0) as client:
        resp = client.post(url, params={"key": settings.GOOGLE_API_KEY}, json=payload)

    if resp.status_code != 200:
        raise RuntimeError(f"Erro na Gemini Text API ({resp.status_code}): {resp.text[:400]}")

    raw_text = resp.json()["candidates"][0]["content"]["parts"][0]["text"]
    return json.loads(raw_text)
