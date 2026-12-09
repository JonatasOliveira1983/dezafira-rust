"""Database models for video projects, scenes, and custom curves."""

from datetime import datetime, timezone
from sqlalchemy import DateTime, Float, ForeignKey, Integer, String, Text
from sqlalchemy.orm import Mapped, mapped_column, relationship

from app.core.database import Base


def _utcnow() -> datetime:
    return datetime.now(timezone.utc)


class VideoProject(Base):
    """Represents a 9:16 short-form video project."""

    __tablename__ = "video_projects"

    id: Mapped[int] = mapped_column(Integer, primary_key=True, index=True)
    title: Mapped[str] = mapped_column(String(200), nullable=False)
    style: Mapped[str] = mapped_column(String(80), default="rick-clips-2d3d")
    status: Mapped[str] = mapped_column(String(40), default="draft")  # draft, rendering, completed, failed
    voice_name: Mapped[str] = mapped_column(String(60), default="Charon")
    voice_style: Mapped[str] = mapped_column(String(200), default="Narrador rápido de suspense, tom envolvente de storytelling")
    bgm_id: Mapped[str] = mapped_column(String(80), default="bgm-carefree")
    script_text: Mapped[str] = mapped_column(Text, default="")
    output_video_path: Mapped[str] = mapped_column(String(500), default="")
    duration_seconds: Mapped[float] = mapped_column(Float, default=0.0)
    error_message: Mapped[str] = mapped_column(Text, default="")
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=_utcnow)
    updated_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=_utcnow, onupdate=_utcnow)

    scenes: Mapped[list["VideoScene"]] = relationship(
        "VideoScene",
        back_populates="project",
        cascade="all, delete-orphan",
        order_by="VideoScene.order_index",
    )


class VideoScene(Base):
    """Represents a single 1.0s-1.5s scene inside a VideoProject."""

    __tablename__ = "video_scenes"

    id: Mapped[int] = mapped_column(Integer, primary_key=True, index=True)
    project_id: Mapped[int] = mapped_column(ForeignKey("video_projects.id", ondelete="CASCADE"), index=True)
    order_index: Mapped[int] = mapped_column(Integer, default=0)
    narration_text: Mapped[str] = mapped_column(Text, default="")
    duration_seconds: Mapped[float] = mapped_column(Float, default=1.4)
    scene_3d_id: Mapped[str] = mapped_column(String(100), default="office_coffee_3d")
    char_head: Mapped[str] = mapped_column(String(100), default="head_cream")
    char_expression: Mapped[str] = mapped_column(String(100), default="surprised")
    char_hair: Mapped[str] = mapped_column(String(100), default="dark_swoop")
    char_pose: Mapped[str] = mapped_column(String(100), default="holding_item")
    char_outfit: Mapped[str] = mapped_column(String(100), default="office_shirt")
    char_prop: Mapped[str] = mapped_column(String(100), default="none")
    curve_preset: Mapped[str] = mapped_column(String(80), default="pico")
    camera_motion: Mapped[str] = mapped_column(String(60), default="zoom_in")
    audio_path: Mapped[str] = mapped_column(String(500), default="")

    project: Mapped["VideoProject"] = relationship("VideoProject", back_populates="scenes")


class CurvePresetModel(Base):
    """User-saved custom cubic-bezier motion curve presets."""

    __tablename__ = "curve_presets"

    id: Mapped[int] = mapped_column(Integer, primary_key=True, index=True)
    slug: Mapped[str] = mapped_column(String(80), unique=True, index=True)
    name: Mapped[str] = mapped_column(String(120), nullable=False)
    description: Mapped[str] = mapped_column(String(300), default="")
    p1x: Mapped[float] = mapped_column(Float, default=0.16)
    p1y: Mapped[float] = mapped_column(Float, default=1.0)
    p2x: Mapped[float] = mapped_column(Float, default=0.3)
    p2y: Mapped[float] = mapped_column(Float, default=1.0)
    graph_mode: Mapped[str] = mapped_column(String(20), default="speed")
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=_utcnow)
