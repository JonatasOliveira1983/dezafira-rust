"""Articulated 2D-over-3D rigged animator with ground shadow, blinking, squash-stretch, and curve easing."""

import math
from pathlib import Path
from typing import Dict, List, Tuple
from PIL import Image, ImageDraw, ImageFont

from app.services.curves_engine import evaluate_curve, get_preset_points
from app.services.library_service import CHAR_2D_DIR, SCENES_3D_DIR


WIDTH, HEIGHT = 1080, 1920
FPS = 30


def _load_rgba(path: Path) -> Image.Image | None:
    if path.exists():
        return Image.open(path).convert("RGBA")
    return None


def assemble_character(
    head_id: str,
    expression_id: str,
    hair_id: str,
    outfit_id: str,
    prop_id: str,
    pose_id: str = "holding_item",
) -> Image.Image:
    """Composite modular 2D character layers into a 512x512 RGBA sprite (for static preview & tests)."""
    canvas = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
    layers = [
        CHAR_2D_DIR / "poses" / f"{pose_id}.png",
        CHAR_2D_DIR / "outfits" / f"{outfit_id}.png",
        CHAR_2D_DIR / "heads" / f"{head_id}.png",
        CHAR_2D_DIR / "expressions" / f"{expression_id}.png",
        CHAR_2D_DIR / "hair" / f"{hair_id}.png",
        CHAR_2D_DIR / "props" / f"{prop_id}.png",
    ]
    for lp in layers:
        layer_img = _load_rgba(lp)
        if layer_img is not None:
            canvas.alpha_composite(layer_img)
    return canvas


def _draw_articulated_limbs(
    sprite: Image.Image,
    pose_id: str,
    phase: float,
    eased: float,
) -> Tuple[int, int]:
    """Draw animated articulated stickman legs and arms onto a 512x512 sprite. Returns right-hand (x, y) anchor."""
    d = ImageDraw.Draw(sprite)
    ink = (15, 15, 18, 255)
    lw = 10

    # Legs (hip y=386, ground y=488)
    if pose_id == "running":
        stride = math.sin(phase * 2.2) * 34
        d.line([(232, 386), (212 + stride * 0.5, 438), (200 + stride, 486)], fill=ink, width=lw, joint="curve")
        d.line([(280, 386), (300 - stride * 0.5, 438), (312 - stride, 486)], fill=ink, width=lw, joint="curve")
    elif pose_id == "workout":
        bob = abs(math.sin(phase * 1.6)) * 14
        d.line([(230, 386), (205, 438 + bob * 0.4), (202, 486)], fill=ink, width=lw, joint="curve")
        d.line([(282, 386), (307, 438 + bob * 0.4), (310, 486)], fill=ink, width=lw, joint="curve")
    else:
        sway = math.sin(phase * 0.7) * 4
        d.line([(232, 386), (226 + sway * 0.4, 438), (224, 488)], fill=ink, width=lw, joint="curve")
        d.line([(280, 386), (286 + sway * 0.4, 438), (288, 488)], fill=ink, width=lw, joint="curve")
        # Feet
        d.line([(224, 488), (208, 488)], fill=ink, width=lw)
        d.line([(288, 488), (304, 488)], fill=ink, width=lw)

    # Arms (shoulders at (192, 296) and (320, 296))
    gesture = math.sin(phase * 1.4) * 14
    hand_x, hand_y = 358, 342
    if pose_id == "holding_item":
        d.line([(192, 296), (168, 332), (162, 364 + gesture * 0.4)], fill=ink, width=lw, joint="curve")
        hand_y = int(336 - eased * 10 + gesture * 0.35)
        d.line([(320, 296), (346, 326), (hand_x, hand_y)], fill=ink, width=lw, joint="curve")
    elif pose_id == "pointing":
        d.line([(192, 296), (168, 332), (162, 362)], fill=ink, width=lw, joint="curve")
        px = int(395 + eased * 18)
        py = int(272 + gesture * 0.5)
        d.line([(320, 296), (362, 286), (px, py)], fill=ink, width=lw, joint="curve")
        hand_x, hand_y = px, py
    elif pose_id == "celebrating":
        wave = math.sin(phase * 2.0) * 18
        d.line([(192, 296), (164, 258), (144, int(222 + wave))], fill=ink, width=lw, joint="curve")
        d.line([(320, 296), (348, 258), (368, int(222 - wave))], fill=ink, width=lw, joint="curve")
        hand_x, hand_y = 368, int(222 - wave)
    elif pose_id == "running":
        swing = math.sin(phase * 2.2) * 26
        d.line([(192, 296), (162, 322), (144, int(338 + swing))], fill=ink, width=lw, joint="curve")
        d.line([(320, 296), (350, 312), (370, int(282 - swing))], fill=ink, width=lw, joint="curve")
        hand_x, hand_y = 370, int(282 - swing)
    elif pose_id == "workout":
        lift = abs(math.sin(phase * 1.6)) * 28
        d.line([(192, 296), (156, 304), (146, int(274 - lift))], fill=ink, width=lw, joint="curve")
        d.line([(320, 296), (356, 304), (366, int(274 - lift))], fill=ink, width=lw, joint="curve")
        hand_x, hand_y = 366, int(274 - lift)
    else:  # idle
        d.line([(192, 296), (166, 330), (162, int(364 + gesture * 0.4))], fill=ink, width=lw, joint="curve")
        d.line([(320, 296), (346, 330), (352, int(364 - gesture * 0.4))], fill=ink, width=lw, joint="curve")

    return hand_x, hand_y


def _load_caption_font(size: int = 78) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in [
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\impact.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ]:
        if Path(candidate).exists():
            return ImageFont.truetype(candidate, size=size)
    return ImageFont.load_default()


def _split_caption_chunks(text: str, words_per_chunk: int = 2) -> List[str]:
    words = [w for w in text.strip().split() if w]
    if not words:
        return []
    return [" ".join(words[i : i + words_per_chunk]) for i in range(0, len(words), words_per_chunk)]


def _draw_caption(frame: Image.Image, text: str, chunk_progress: float = 1.0) -> None:
    if not text.strip():
        return
    pop_scale = 1.0 + 0.10 * max(0.0, 1.0 - chunk_progress * 4.0)
    font = _load_caption_font(int(78 * pop_scale))
    draw = ImageDraw.Draw(frame)
    bbox = draw.textbbox((0, 0), text, font=font)
    tw = bbox[2] - bbox[0]
    x = (WIDTH - tw) // 2
    y = 1410
    draw.text(
        (x, y),
        text,
        font=font,
        fill=(255, 255, 255, 255),
        stroke_width=11,
        stroke_fill=(10, 10, 14, 255),
    )


def render_scene_frames(
    scene_data: Dict,
    output_dir: Path,
    frame_offset: int = 0,
) -> int:
    """Render articulated 2D-over-3D frames with curve easing, blinking, head-bob, and ground shadow."""
    output_dir.mkdir(parents=True, exist_ok=True)
    duration = max(0.8, float(scene_data.get("duration_seconds", 1.4)))
    total_frames = max(1, int(round(duration * FPS)))

    bg_path = SCENES_3D_DIR / f"{scene_data.get('scene_3d_id', 'office_coffee_3d')}.png"
    bg_base = Image.open(bg_path).convert("RGBA").resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS)

    outfit_img = _load_rgba(CHAR_2D_DIR / "outfits" / f"{scene_data.get('char_outfit', 'office_shirt')}.png")
    head_img = _load_rgba(CHAR_2D_DIR / "heads" / f"{scene_data.get('char_head', 'head_cream')}.png")
    expr_img = _load_rgba(CHAR_2D_DIR / "expressions" / f"{scene_data.get('char_expression', 'surprised')}.png")
    blink_img = _load_rgba(CHAR_2D_DIR / "expressions" / "blink.png")
    hair_img = _load_rgba(CHAR_2D_DIR / "hair" / f"{scene_data.get('char_hair', 'dark_swoop')}.png")
    prop_id = scene_data.get("char_prop", "none")
    prop_img = _load_rgba(CHAR_2D_DIR / "props" / f"{prop_id}.png") if prop_id != "none" else None

    pose_id = scene_data.get("char_pose", "holding_item")
    preset = get_preset_points(scene_data.get("curve_preset", "pico"))
    motion = scene_data.get("camera_motion", "zoom_in")
    chunks = _split_caption_chunks(scene_data.get("narration_text", ""), words_per_chunk=2)

    for i in range(total_frames):
        global_f = frame_offset + i
        t = i / max(1, total_frames - 1)
        eased, _ = evaluate_curve(t, preset.p1x, preset.p1y, preset.p2x, preset.p2y)
        phase = global_f * 0.22

        # 1. Background 3D camera transform
        zoom = 1.0
        pan_x = 0
        if motion == "zoom_in":
            zoom = 1.0 + 0.14 * eased
        elif motion == "zoom_out":
            zoom = 1.15 - 0.15 * eased
        elif motion == "pan_left":
            zoom = 1.14
            pan_x = int(-75 * eased)
        elif motion == "pan_right":
            zoom = 1.14
            pan_x = int(75 * eased)
        elif motion == "pop_center":
            zoom = 1.10 + 0.06 * eased

        zw, zh = int(WIDTH * zoom), int(HEIGHT * zoom)
        bg_scaled = bg_base.resize((zw, zh), Image.Resampling.BILINEAR)
        cx = max(0, min(zw - WIDTH, (zw - WIDTH) // 2 + pan_x))
        cy = max(0, (zh - HEIGHT) // 2)
        frame = bg_scaled.crop((cx, cy, cx + WIDTH, cy + HEIGHT))

        # 2. Articulated character sprite (512x512)
        char_canvas = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
        hand_x, hand_y = _draw_articulated_limbs(char_canvas, pose_id, phase, eased)

        # Torso with subtle breathing
        if outfit_img is not None:
            char_canvas.alpha_composite(outfit_img)

        # Head + Face + Hair with head-bob & natural blinking
        bob_y = int(math.sin(phase * 1.8) * 4)
        head_layer = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
        if head_img is not None:
            head_layer.alpha_composite(head_img)
        is_blinking = (global_f % 54) in (51, 52, 53) and blink_img is not None
        active_expr = blink_img if is_blinking else expr_img
        if active_expr is not None:
            head_layer.alpha_composite(active_expr)
        if hair_img is not None:
            head_layer.alpha_composite(hair_img)
        char_canvas.alpha_composite(head_layer, dest=(0, bob_y))

        # Prop attached dynamically near hand_y
        if prop_img is not None:
            prop_dy = int((hand_y - 342) * 0.7)
            char_canvas.alpha_composite(prop_img, dest=(0, prop_dy))

        # 3. Framing, squash & stretch, lateral entrance, and ground contact shadow
        entry_t = min(1.0, t * 3.2)
        entry_eased, _ = evaluate_curve(entry_t, preset.p1x, preset.p1y, preset.p2x, preset.p2y)

        base_scale = 1.65 if motion == "pop_center" else 1.38
        squash_x = 1.0 + 0.08 * math.sin(entry_t * math.pi)
        squash_y = 1.0 - 0.06 * math.sin(entry_t * math.pi)
        cw = int(512 * base_scale * squash_x)
        ch = int(512 * base_scale * squash_y)
        char_resized = char_canvas.resize((cw, ch), Image.Resampling.LANCZOS)

        offset_x = 0
        if motion == "pan_left":
            offset_x = int((1.0 - entry_eased) * -280)
        elif motion == "pan_right":
            offset_x = int((1.0 - entry_eased) * 280)

        char_x = (WIDTH - cw) // 2 + offset_x
        # Keep feet cleanly above y=1320 so captions at y=1410 never overlap!
        floor_y = 1320 if motion != "pop_center" else 1420
        char_y = int(floor_y - ch + (1.0 - entry_eased) * 45)

        # Ground contact shadow
        shadow_layer = Image.new("RGBA", (WIDTH, HEIGHT), (0, 0, 0, 0))
        sd = ImageDraw.Draw(shadow_layer)
        sw = int(cw * 0.42)
        sx = char_x + (cw - sw) // 2
        sy = char_y + int(ch * 0.93)
        sd.ellipse((sx, sy, sx + sw, sy + 30), fill=(0, 0, 0, 95))
        frame.alpha_composite(shadow_layer)

        frame.alpha_composite(char_resized, dest=(char_x, char_y))

        # 4. Dynamic 2-word caption with pop-in
        if chunks:
            raw_pos = (i / total_frames) * len(chunks)
            chunk_idx = min(len(chunks) - 1, int(raw_pos))
            chunk_prog = raw_pos - chunk_idx
            _draw_caption(frame, chunks[chunk_idx], chunk_prog)

        frame.convert("RGB").save(output_dir / f"frame_{frame_offset + i:06d}.jpg", quality=92)

    return frame_offset + total_frames
