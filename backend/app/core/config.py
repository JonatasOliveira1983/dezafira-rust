"""Application settings loaded from .env."""

from functools import lru_cache
from pathlib import Path
from pydantic_settings import BaseSettings, SettingsConfigDict


ROOT_DIR = Path(__file__).resolve().parents[3]
BACKEND_DIR = ROOT_DIR / "backend"
STORAGE_DIR = BACKEND_DIR / "storage"


class Settings(BaseSettings):
    """InstaTikYou configuration settings."""

    PROJECT_NAME: str = "InstaTikYou"
    GOOGLE_API_KEY: str = ""
    DATABASE_URL: str = f"sqlite:///{(BACKEND_DIR / 'instatikyou.db').as_posix()}"
    BLENDER_PATH: str = r"C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
    FFMPEG_PATH: str = "ffmpeg"
    HOST: str = "127.0.0.1"
    PORT: int = 8000
    GEMINI_TTS_MODEL: str = "gemini-2.5-flash-preview-tts"
    GEMINI_TEXT_MODEL: str = "gemini-2.5-flash"

    model_config = SettingsConfigDict(
        env_file=str(ROOT_DIR / ".env"),
        env_file_encoding="utf-8",
        extra="ignore",
    )


@lru_cache
def get_settings() -> Settings:
    """Return cached settings instance."""
    return Settings()
