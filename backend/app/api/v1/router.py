"""API v1 router registration."""

from fastapi import APIRouter

from app.api.v1.endpoints import curves, library, projects, tts


api_router = APIRouter(prefix="/api/v1")
api_router.include_router(library.router)
api_router.include_router(curves.router)
api_router.include_router(tts.router)
api_router.include_router(projects.router)
