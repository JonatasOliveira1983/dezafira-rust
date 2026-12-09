"""InstaTikYou FastAPI application entrypoint."""

from contextlib import asynccontextmanager
from pathlib import Path
from fastapi import FastAPI
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles

from app.api.v1.router import api_router
from app.core.config import STORAGE_DIR, get_settings
from app.core.database import init_db
from app.services.ffmpeg_service import resolve_ffmpeg_executable
from app.services.library_service import STICKMAN_AUDIO_DIR, bootstrap_library


STATIC_DIR = Path(__file__).resolve().parent / "static"


@asynccontextmanager
async def lifespan(app: FastAPI):
    """Initialize SQLite schema and bootstrap starter 2D/3D library assets."""
    init_db()
    bootstrap_library()
    yield


settings = get_settings()
app = FastAPI(title=settings.PROJECT_NAME, version="1.0.0", lifespan=lifespan)

STORAGE_DIR.mkdir(parents=True, exist_ok=True)
app.include_router(api_router)
app.mount("/static", StaticFiles(directory=str(STATIC_DIR)), name="static")
app.mount("/media", StaticFiles(directory=str(STORAGE_DIR)), name="media")
if STICKMAN_AUDIO_DIR.exists():
    app.mount("/media/stickman-audio", StaticFiles(directory=str(STICKMAN_AUDIO_DIR)), name="stickman_audio")


@app.get("/health")
def healthcheck():
    """System health and local runtime availability."""
    blender_ok = Path(settings.BLENDER_PATH).exists()
    try:
        resolve_ffmpeg_executable()
        ffmpeg_ok = True
    except RuntimeError:
        ffmpeg_ok = False
    return {
        "status": "healthy",
        "project": settings.PROJECT_NAME,
        "blender_available": blender_ok,
        "ffmpeg_available": ffmpeg_ok,
        "google_api_configured": bool(settings.GOOGLE_API_KEY),
    }


@app.get("/")
def studio_home():
    """Serve the InstaTikYou Local Studio Web UI."""
    return FileResponse(STATIC_DIR / "index.html")
