"""Integration tests for InstaTikYou FastAPI endpoints."""

from fastapi.testclient import TestClient
from app.main import app


def test_health_and_core_endpoints():
    with TestClient(app) as client:
        r_health = client.get("/health")
        assert r_health.status_code == 200
        assert r_health.json()["status"] == "healthy"

        r_lib = client.get("/api/v1/library")
        assert r_lib.status_code == 200
        assert len(r_lib.json()["expressions"]) >= 26

        r_curves = client.get("/api/v1/curves")
        assert r_curves.status_code == 200
        assert len(r_curves.json()["presets"]) >= 7

        r_voices = client.get("/api/v1/tts/voices")
        assert r_voices.status_code == 200
        assert len(r_voices.json()["voices"]) >= 4
