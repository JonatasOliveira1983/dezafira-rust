"""Motion curves endpoints (Speed Graph & Value Graph)."""

import re
from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field
from sqlalchemy.orm import Session

from app.core.database import get_db
from app.models.project import CurvePresetModel
from app.services.curves_engine import BUILTIN_PRESETS, sample_curve


router = APIRouter(prefix="/curves", tags=["curves"])


class CurveSampleRequest(BaseModel):
    p1x: float = Field(ge=0.0, le=1.0)
    p1y: float = Field(ge=-0.5, le=1.5)
    p2x: float = Field(ge=0.0, le=1.0)
    p2y: float = Field(ge=-0.5, le=1.5)
    steps: int = Field(default=60, ge=10, le=120)


class CurveCreateRequest(BaseModel):
    name: str = Field(min_length=2, max_length=120)
    description: str = ""
    p1x: float = Field(ge=0.0, le=1.0)
    p1y: float = Field(ge=-0.5, le=1.5)
    p2x: float = Field(ge=0.0, le=1.0)
    p2y: float = Field(ge=-0.5, le=1.5)
    graph_mode: str = "speed"


@router.get("")
def list_curves(db: Session = Depends(get_db)):
    """List built-in and user-saved motion curve presets."""
    items = []
    for preset in BUILTIN_PRESETS.values():
        items.append({
            "slug": preset.slug,
            "name": preset.name,
            "description": preset.description,
            "p1x": preset.p1x,
            "p1y": preset.p1y,
            "p2x": preset.p2x,
            "p2y": preset.p2y,
            "graph_mode": preset.graph_mode,
            "builtin": True,
            "samples": sample_curve(preset.p1x, preset.p1y, preset.p2x, preset.p2y, steps=40),
        })
    custom = db.query(CurvePresetModel).order_by(CurvePresetModel.created_at.desc()).all()
    for c in custom:
        items.append({
            "slug": c.slug,
            "name": c.name,
            "description": c.description,
            "p1x": c.p1x,
            "p1y": c.p1y,
            "p2x": c.p2x,
            "p2y": c.p2y,
            "graph_mode": c.graph_mode,
            "builtin": False,
            "samples": sample_curve(c.p1x, c.p1y, c.p2x, c.p2y, steps=40),
        })
    return {"presets": items}


@router.post("/sample")
def sample_custom_curve(body: CurveSampleRequest):
    """Sample points for an arbitrary cubic-bezier curve."""
    return {"samples": sample_curve(body.p1x, body.p1y, body.p2x, body.p2y, steps=body.steps)}


@router.post("")
def create_curve(body: CurveCreateRequest, db: Session = Depends(get_db)):
    """Save a custom curve preset into SQLite."""
    slug = re.sub(r"[^a-z0-9]+", "_", body.name.lower()).strip("_") or "custom_curve"
    if slug in BUILTIN_PRESETS or db.query(CurvePresetModel).filter(CurvePresetModel.slug == slug).first():
        raise HTTPException(status_code=409, detail="Já existe uma curva com esse nome.")
    model = CurvePresetModel(
        slug=slug,
        name=body.name,
        description=body.description,
        p1x=body.p1x,
        p1y=body.p1y,
        p2x=body.p2x,
        p2y=body.p2y,
        graph_mode=body.graph_mode,
    )
    db.add(model)
    db.commit()
    db.refresh(model)
    return {"slug": model.slug, "name": model.name}
