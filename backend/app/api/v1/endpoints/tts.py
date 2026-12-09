"""Google Gemini TTS & viral script generation endpoints."""

from fastapi import APIRouter, HTTPException
from pydantic import BaseModel, Field

from app.services.library_service import EXPRESSIONS_LIST, SCENES_3D_CATALOG
from app.services.tts_service import GEMINI_VOICES, generate_viral_script, generate_voice_audio


router = APIRouter(prefix="/tts", tags=["tts"])


class TTSGenerateRequest(BaseModel):
    text: str = Field(min_length=2, max_length=2000)
    voice_name: str = "Charon"
    voice_style: str = "Narrador de curiosidades e histórias reais virais em português do Brasil, ritmo dinâmico"


class ScriptGenerateRequest(BaseModel):
    topic: str = Field(min_length=3, max_length=500)
    target_scenes: int = Field(default=10, ge=3, le=30)


@router.get("/voices")
def list_voices():
    """Return available Gemini TTS voices."""
    return {"voices": GEMINI_VOICES}


@router.post("/generate")
def synthesize_voice(body: TTSGenerateRequest):
    """Synthesize Portuguese speech via Gemini 2.5 Flash TTS."""
    try:
        return generate_voice_audio(
            text=body.text,
            voice_name=body.voice_name,
            voice_style=body.voice_style,
            filename_prefix="preview",
        )
    except Exception as exc:
        raise HTTPException(status_code=502, detail=str(exc)) from exc


@router.post("/script")
def build_script(body: ScriptGenerateRequest):
    """Generate a viral 1-minute story split into 1.0s-1.5s scenes."""
    try:
        scene_ids = [s["id"] for s in SCENES_3D_CATALOG]
        return generate_viral_script(
            topic=body.topic,
            available_expressions=EXPRESSIONS_LIST,
            available_scenes_3d=scene_ids,
            target_scenes=body.target_scenes,
        )
    except Exception as exc:
        raise HTTPException(status_code=502, detail=str(exc)) from exc
