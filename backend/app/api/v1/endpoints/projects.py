"""Video project CRUD and 9:16 MP4 render pipeline endpoints."""

import shutil
from pathlib import Path
from typing import List
from fastapi import APIRouter, BackgroundTasks, Depends, HTTPException
from pydantic import BaseModel, Field
from sqlalchemy.orm import Session

from app.core.config import STORAGE_DIR, get_settings
from app.core.database import SessionLocal, get_db
from app.models.project import VideoProject, VideoScene
from app.services.blender_director_service import render_animated_project_blender
from app.services.compositor_service import render_scene_frames
from app.services.ffmpeg_service import RENDERS_DIR, assemble_mp4, concat_wav_files
from app.services.library_service import bootstrap_library, resolve_bgm_path
from app.services.tts_service import generate_voice_audio


router = APIRouter(prefix="/projects", tags=["projects"])


class SceneInput(BaseModel):
    narration_text: str = ""
    duration_seconds: float = Field(default=1.4, ge=0.8, le=10.0)
    scene_3d_id: str = "office_coffee_3d"
    char_head: str = "head_cream"
    char_expression: str = "surprised"
    char_hair: str = "dark_swoop"
    char_pose: str = "holding_item"
    char_outfit: str = "office_shirt"
    char_prop: str = "none"
    curve_preset: str = "pico"
    camera_motion: str = "zoom_in"


class ProjectCreateRequest(BaseModel):
    title: str = Field(min_length=2, max_length=200)
    style: str = "rick-clips-2d3d"
    voice_name: str = "Charon"
    voice_style: str = "Narrador rápido de suspense, tom envolvente de storytelling"
    bgm_id: str = "bgm-carefree"
    scenes: List[SceneInput] = Field(min_length=1)


def _serialize_project(p: VideoProject) -> dict:
    video_url = ""
    if p.output_video_path:
        video_url = f"/media/renders/{Path(p.output_video_path).name}"
    return {
        "id": p.id,
        "title": p.title,
        "style": p.style,
        "status": p.status,
        "voice_name": p.voice_name,
        "voice_style": p.voice_style,
        "bgm_id": p.bgm_id,
        "duration_seconds": p.duration_seconds,
        "video_url": video_url,
        "output_video_path": p.output_video_path,
        "error_message": p.error_message,
        "created_at": p.created_at.isoformat() if p.created_at else "",
        "scenes": [
            {
                "id": s.id,
                "order_index": s.order_index,
                "narration_text": s.narration_text,
                "duration_seconds": s.duration_seconds,
                "scene_3d_id": s.scene_3d_id,
                "char_head": s.char_head,
                "char_expression": s.char_expression,
                "char_hair": s.char_hair,
                "char_pose": s.char_pose,
                "char_outfit": s.char_outfit,
                "char_prop": s.char_prop,
                "curve_preset": s.curve_preset,
                "camera_motion": s.camera_motion,
                "audio_url": f"/media/audio/{Path(s.audio_path).name}" if s.audio_path else "",
            }
            for s in p.scenes
        ],
    }


def _execute_render_job(project_id: int) -> None:
    db = SessionLocal()
    temp_frames_dir = STORAGE_DIR / "temp" / f"project_{project_id}"
    try:
        bootstrap_library()
        project = db.query(VideoProject).filter(VideoProject.id == project_id).first()
        if not project:
            return
        project.status = "rendering"
        project.error_message = ""
        db.commit()

        if temp_frames_dir.exists():
            shutil.rmtree(temp_frames_dir, ignore_errors=True)
        temp_frames_dir.mkdir(parents=True, exist_ok=True)

        wav_files: List[Path] = []
        frame_offset = 0
        total_duration = 0.0

        # Optimize quota: generate 1 single master TTS audio for all scenes without audio
        scenes_needing_audio = [s for s in project.scenes if s.narration_text.strip() and (not s.audio_path or not Path(s.audio_path).exists())]
        has_all_individual = all(s.audio_path and Path(s.audio_path).exists() for s in project.scenes if s.narration_text.strip())
        master_wav_direct: Path | None = None

        if scenes_needing_audio and not has_all_individual:
            full_text = " ".join(s.narration_text.strip() for s in project.scenes if s.narration_text.strip())
            tts_res = generate_voice_audio(
                text=full_text,
                voice_name=project.voice_name,
                voice_style=project.voice_style,
                filename_prefix=f"p{project.id}_master",
            )
            master_wav_direct = Path(tts_res["audio_path"])
            total_audio_dur = max(float(len(project.scenes)) * 1.2, float(tts_res["duration_seconds"]))
            total_chars = max(1, sum(max(1, len(s.narration_text.strip())) for s in project.scenes))
            for scene in project.scenes:
                weight = max(1, len(scene.narration_text.strip())) / float(total_chars)
                scene.duration_seconds = max(1.0, round(total_audio_dur * weight, 2))
            db.commit()

        scenes_payload = []
        for scene in project.scenes:
            if master_wav_direct is None and scene.audio_path and Path(scene.audio_path).exists():
                wav_files.append(Path(scene.audio_path))
            scenes_payload.append({
                "duration_seconds": scene.duration_seconds,
                "scene_3d_id": scene.scene_3d_id,
                "char_head": scene.char_head,
                "char_expression": scene.char_expression,
                "char_hair": scene.char_hair,
                "char_pose": scene.char_pose,
                "char_outfit": scene.char_outfit,
                "char_prop": scene.char_prop,
                "curve_preset": scene.curve_preset,
                "camera_motion": scene.camera_motion,
                "narration_text": scene.narration_text,
            })
            total_duration += scene.duration_seconds

        if Path(get_settings().BLENDER_PATH).exists():
            render_animated_project_blender(scenes_payload, temp_frames_dir, project.id)
        else:
            for sc_data in scenes_payload:
                frame_offset = render_scene_frames(sc_data, temp_frames_dir, frame_offset=frame_offset)

        master_wav = master_wav_direct if master_wav_direct is not None else (temp_frames_dir / "master.wav")
        has_audio = master_wav.exists() if master_wav_direct is not None else (concat_wav_files(wav_files, master_wav) > 0.0)
        bgm_path = resolve_bgm_path(project.bgm_id)
        output_mp4 = RENDERS_DIR / f"instatikyou_{project.id}.mp4"
        scene_durations = [s.duration_seconds for s in project.scenes]
        assemble_mp4(temp_frames_dir, master_wav if has_audio else None, output_mp4, fps=30, bgm_path=bgm_path, scene_durations=scene_durations)

        project.output_video_path = str(output_mp4)
        project.duration_seconds = round(total_duration, 2)
        project.status = "completed"
        db.commit()
    except Exception as exc:
        project = db.query(VideoProject).filter(VideoProject.id == project_id).first()
        if project:
            project.status = "failed"
            project.error_message = str(exc)
            db.commit()
    finally:
        shutil.rmtree(temp_frames_dir, ignore_errors=True)
        db.close()


@router.get("")
def list_projects(db: Session = Depends(get_db)):
    """List all video projects and rendered outputs."""
    projects = db.query(VideoProject).order_by(VideoProject.created_at.desc()).all()
    return {"projects": [_serialize_project(p) for p in projects]}


@router.post("")
def create_project(body: ProjectCreateRequest, db: Session = Depends(get_db)):
    """Create a new video project with scenes."""
    project = VideoProject(
        title=body.title,
        style=body.style,
        voice_name=body.voice_name,
        voice_style=body.voice_style,
        bgm_id=body.bgm_id,
        script_text="\n".join(s.narration_text for s in body.scenes if s.narration_text),
    )
    for idx, sc in enumerate(body.scenes):
        project.scenes.append(
            VideoScene(
                order_index=idx,
                narration_text=sc.narration_text,
                duration_seconds=sc.duration_seconds,
                scene_3d_id=sc.scene_3d_id,
                char_head=sc.char_head,
                char_expression=sc.char_expression,
                char_hair=sc.char_hair,
                char_pose=sc.char_pose,
                char_outfit=sc.char_outfit,
                char_prop=sc.char_prop,
                curve_preset=sc.curve_preset,
                camera_motion=sc.camera_motion,
            )
        )
    db.add(project)
    db.commit()
    db.refresh(project)
    return _serialize_project(project)


@router.post("/{project_id}/render")
def render_project(project_id: int, background_tasks: BackgroundTasks, db: Session = Depends(get_db)):
    """Queue a 9:16 MP4 render job for the project."""
    project = db.query(VideoProject).filter(VideoProject.id == project_id).first()
    if not project:
        raise HTTPException(status_code=404, detail="Projeto não encontrado.")
    project.status = "rendering"
    db.commit()
    background_tasks.add_task(_execute_render_job, project_id)
    return {"status": "rendering", "project_id": project_id}


@router.delete("/{project_id}")
def delete_project(project_id: int, db: Session = Depends(get_db)):
    """Delete a project and its rendered MP4 if present."""
    project = db.query(VideoProject).filter(VideoProject.id == project_id).first()
    if not project:
        raise HTTPException(status_code=404, detail="Projeto não encontrado.")
    if project.output_video_path and Path(project.output_video_path).exists():
        Path(project.output_video_path).unlink(missing_ok=True)
    db.delete(project)
    db.commit()
    return {"deleted": True, "project_id": project_id}
