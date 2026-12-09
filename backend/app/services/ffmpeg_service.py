"""FFmpeg video assembly service (image sequence + narration + BGM + transition SFX -> 1080x1920 MP4)."""

import os
import shutil
import subprocess
import wave
from pathlib import Path
from typing import List

from app.core.config import STORAGE_DIR, get_settings
from app.services.library_service import resolve_sfx_path


RENDERS_DIR = STORAGE_DIR / "renders"


def resolve_ffmpeg_executable() -> str:
    """Locate ffmpeg in settings, PATH, or common Winget/Windows install directories."""
    settings = get_settings()
    if settings.FFMPEG_PATH and shutil.which(settings.FFMPEG_PATH):
        return settings.FFMPEG_PATH

    local_app = Path(os.environ.get("LOCALAPPDATA", ""))
    winget_pkgs = local_app / "Microsoft" / "WinGet" / "Packages"
    if winget_pkgs.exists():
        for exe in winget_pkgs.rglob("ffmpeg.exe"):
            return str(exe)

    for candidate in [r"C:\ffmpeg\bin\ffmpeg.exe", r"C:\Program Files\ffmpeg\bin\ffmpeg.exe"]:
        if Path(candidate).exists():
            return candidate

    raise RuntimeError("FFmpeg não encontrado. Instale com: winget install Gyan.FFmpeg")


def concat_wav_files(wav_paths: List[Path], output_wav: Path) -> float:
    """Concatenate mono/stereo 16-bit WAV files into one master audio track."""
    output_wav.parent.mkdir(parents=True, exist_ok=True)
    valid = [p for p in wav_paths if p and p.exists()]
    if not valid:
        return 0.0

    with wave.open(str(valid[0]), "rb") as first:
        params = first.getparams()

    total_frames = 0
    with wave.open(str(output_wav), "wb") as out:
        out.setparams(params)
        for wp in valid:
            with wave.open(str(wp), "rb") as w:
                frames = w.readframes(w.getnframes())
                out.writeframes(frames)
                total_frames += w.getnframes()

    return round(total_frames / float(params.framerate), 3)


def assemble_mp4(
    frames_dir: Path,
    master_audio_wav: Path | None,
    output_mp4: Path,
    fps: int = 30,
    bgm_path: Path | None = None,
    scene_durations: List[float] | None = None,
) -> Path:
    """Encode frame_%06d.jpg sequence (+ narration + optional BGM + transition SFX) into 1080x1920 MP4."""
    ffmpeg = resolve_ffmpeg_executable()
    output_mp4.parent.mkdir(parents=True, exist_ok=True)
    pattern = str(frames_dir / "frame_%06d.jpg")

    cmd = [ffmpeg, "-y", "-framerate", str(fps), "-i", pattern]
    has_narration = master_audio_wav is not None and master_audio_wav.exists()
    has_bgm = bgm_path is not None and bgm_path.exists()
    whoosh_path = resolve_sfx_path("sfx-whoosh")

    audio_inputs: List[str] = []
    input_idx = 1

    if has_narration:
        cmd.extend(["-i", str(master_audio_wav)])
        audio_inputs.append(f"[{input_idx}:a]volume=1.0[voice]")
        input_idx += 1

    if has_bgm:
        cmd.extend(["-stream_loop", "-1", "-i", str(bgm_path)])
        audio_inputs.append(f"[{input_idx}:a]volume=0.13[bgm]")
        input_idx += 1

    # Add subtle whoosh SFX at scene cuts (skip first scene at 0s)
    if whoosh_path and scene_durations and len(scene_durations) > 1 and has_narration:
        t_acc = 0.0
        for idx_cut, dur in enumerate(scene_durations[:-1]):
            t_acc += dur
            if idx_cut % 2 == 0:  # every other cut for clean pacing without clutter
                delay_ms = max(0, int(t_acc * 1000) - 80)
                cmd.extend(["-i", str(whoosh_path)])
                lbl = f"sfx{input_idx}"
                audio_inputs.append(f"[{input_idx}:a]volume=0.22,adelay={delay_ms}|{delay_ms}[{lbl}]")
                input_idx += 1

    if audio_inputs:
        labels = [seg.split("[")[-1].rstrip("]") for seg in audio_inputs]
        if len(labels) == 1:
            cmd.extend(["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "192k", "-shortest"])
        else:
            mix_in = "".join(f"[{l}]" for l in labels)
            filter_str = ";".join(audio_inputs) + f";{mix_in}amix=inputs={len(labels)}:duration=first:dropout_transition=2[aout]"
            cmd.extend(["-filter_complex", filter_str, "-map", "0:v", "-map", "[aout]", "-c:a", "aac", "-b:a", "192k", "-shortest"])

    cmd.extend([
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-preset",
        "medium",
        "-crf",
        "20",
        "-movflags",
        "+faststart",
        str(output_mp4),
    ])

    proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=180)
    if proc.returncode != 0:
        raise RuntimeError(f"FFmpeg falhou: {proc.stderr[-400:]}")
    return output_mp4
