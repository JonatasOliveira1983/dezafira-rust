"""Blender 5.3 EEVEE Animated 2D-in-3D Director (renders 2D characters + 1Convite screens inside 3D rooms)."""

import json
import subprocess
from pathlib import Path
from typing import Dict, List

from app.core.config import STORAGE_DIR, get_settings
from app.services.compositor_service import (
    FPS,
    _draw_articulated_limbs,
    _draw_caption,
    _load_rgba,
    _split_caption_chunks,
)
from app.services.curves_engine import evaluate_curve, get_preset_points
from app.services.library_service import CHAR_2D_DIR, TEXTURES_DIR
from PIL import Image


def _resolve_hero_sprite(sc: Dict) -> Path | None:
    """Select the matching illustrated Ricks-Clips-style hero RGBA PNG if available."""
    heroes_dir = CHAR_2D_DIR / "heroes"
    prop = sc.get("char_prop", "")
    pose = sc.get("char_pose", "")
    expr = sc.get("char_expression", "")
    if prop == "vip_voucher" and (heroes_dir / "hero_vip.png").exists():
        return heroes_dir / "hero_vip.png"
    if prop == "bible_book" and (heroes_dir / "hero_bible.png").exists():
        return heroes_dir / "hero_bible.png"
    if (pose == "workout" or prop == "dumbbell") and (heroes_dir / "hero_workout.png").exists():
        return heroes_dir / "hero_workout.png"
    if (pose in ("celebrating", "pointing") or expr in ("excited", "laughing", "wink")) and (heroes_dir / "hero_celebrating.png").exists():
        return heroes_dir / "hero_celebrating.png"
    if (prop == "smartphone" or expr in ("surprised", "shocked", "suspicious", "confused")) and (heroes_dir / "hero_surprised.png").exists():
        return heroes_dir / "hero_surprised.png"
    if (heroes_dir / "hero_vip.png").exists():
        return heroes_dir / "hero_vip.png"
    return None


def _prepare_char_sequence(
    scene_data: Dict,
    char_seq_dir: Path,
    total_frames: int,
    frame_offset: int,
) -> List[float]:
    """Generate articulated 2D character RGBA frames + curve easing values for Blender Image Plane."""
    char_seq_dir.mkdir(parents=True, exist_ok=True)
    outfit_img = _load_rgba(CHAR_2D_DIR / "outfits" / f"{scene_data.get('char_outfit', 'office_shirt')}.png")
    head_img = _load_rgba(CHAR_2D_DIR / "heads" / f"{scene_data.get('char_head', 'head_cream')}.png")
    expr_img = _load_rgba(CHAR_2D_DIR / "expressions" / f"{scene_data.get('char_expression', 'surprised')}.png")
    blink_img = _load_rgba(CHAR_2D_DIR / "expressions" / "blink.png")
    hair_img = _load_rgba(CHAR_2D_DIR / "hair" / f"{scene_data.get('char_hair', 'dark_swoop')}.png")
    prop_id = scene_data.get("char_prop", "none")
    prop_img = _load_rgba(CHAR_2D_DIR / "props" / f"{prop_id}.png") if prop_id != "none" else None
    pose_id = scene_data.get("char_pose", "holding_item")

    preset = get_preset_points(scene_data.get("curve_preset", "pico"))
    eased_values: List[float] = []

    for i in range(total_frames):
        global_f = frame_offset + i
        t = i / max(1, total_frames - 1)
        eased, _ = evaluate_curve(t, preset.p1x, preset.p1y, preset.p2x, preset.p2y)
        eased_values.append(round(eased, 5))
        phase = global_f * 0.22

        char_canvas = Image.new("RGBA", (512, 512), (0, 0, 0, 0))
        _, hand_y = _draw_articulated_limbs(char_canvas, pose_id, phase, eased)

        if outfit_img is not None:
            char_canvas.alpha_composite(outfit_img)

        bob_y = int(round(3.5 * __import__("math").sin(phase * 1.8)))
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

        if prop_img is not None:
            prop_dy = int((hand_y - 342) * 0.7)
            char_canvas.alpha_composite(prop_img, dest=(0, prop_dy))

        char_canvas.save(char_seq_dir / f"char_{i:04d}.png")

    return eased_values


def render_animated_project_blender(
    scenes_data: List[Dict],
    output_frames_dir: Path,
    project_id: int,
) -> int:
    """Render all scenes of a project inside Blender 5.3 EEVEE with 2D-in-3D characters & 1Convite screens."""
    settings = get_settings()
    blender_exe = Path(settings.BLENDER_PATH)
    if not blender_exe.exists():
        raise RuntimeError(f"Blender não encontrado em {blender_exe}")

    output_frames_dir.mkdir(parents=True, exist_ok=True)
    work_dir = STORAGE_DIR / "temp" / f"blender_job_{project_id}"
    work_dir.mkdir(parents=True, exist_ok=True)

    tex_dir = TEXTURES_DIR / "1convite"
    manifest_scenes = []
    frame_offset = 0

    for idx, sc in enumerate(scenes_data):
        dur = max(0.8, float(sc.get("duration_seconds", 1.4)))
        n_frames = max(1, int(round(dur * FPS)))
        hero_sprite = _resolve_hero_sprite(sc)
        if hero_sprite is not None:
            preset = get_preset_points(sc.get("curve_preset", "pico"))
            eased = [round(evaluate_curve(i / max(1, n_frames - 1), preset.p1x, preset.p1y, preset.p2x, preset.p2y)[0], 5) for i in range(n_frames)]
            char_dir = hero_sprite.parent
            hero_file = hero_sprite.as_posix()
        else:
            char_dir = work_dir / f"scene_{idx}_chars"
            eased = _prepare_char_sequence(sc, char_dir, n_frames, frame_offset)
            hero_file = ""
        manifest_scenes.append({
            "index": idx,
            "scene_3d_id": sc.get("scene_3d_id", "office_coffee_3d"),
            "camera_motion": sc.get("camera_motion", "zoom_in"),
            "char_dir": char_dir.as_posix(),
            "hero_file": hero_file,
            "n_frames": n_frames,
            "frame_offset": frame_offset,
            "eased": eased,
            "narration_text": sc.get("narration_text", ""),
        })
        frame_offset += n_frames

    manifest_path = work_dir / "manifest.json"
    manifest_path.write_text(
        json.dumps(
            {
                "output_frames_dir": output_frames_dir.as_posix(),
                "tex_dir": tex_dir.as_posix(),
                "scenes": manifest_scenes,
            }
        ),
        encoding="utf-8",
    )

    blender_script = work_dir / "director_render.py"
    blender_script.write_text(
        '''
import json
import math
import pathlib
import bpy

manifest = json.loads(pathlib.Path(r"'''
        + manifest_path.as_posix()
        + '''").read_text(encoding="utf-8"))
out_dir = pathlib.Path(manifest["output_frames_dir"])
tex_dir = pathlib.Path(manifest["tex_dir"])

def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
    scene.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in engines else "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 4
    scene.render.resolution_x = 540
    scene.render.resolution_y = 960
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "JPEG"
    scene.render.image_settings.quality = 90
    return scene

def make_mat(name, color, roughness=0.5, metallic=0.0, emission=None, em_strength=0.0):
    m = bpy.data.materials.new(name=name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if emission is not None and "Emission Color" in bsdf.inputs:
        bsdf.inputs["Emission Color"].default_value = emission
        bsdf.inputs["Emission Strength"].default_value = em_strength
    return m

def make_tex_mat(name, img_path, em_strength=1.4):
    m = bpy.data.materials.new(name=name)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    tex_node = nt.nodes.new("ShaderNodeTexImage")
    tex_node.image = bpy.data.images.load(str(img_path))
    nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Base Color"])
    if "Emission Color" in bsdf.inputs:
        nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = em_strength
    bsdf.inputs["Roughness"].default_value = 0.25
    return m

def box(name, loc, scale, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    obj.data.materials.append(material)
    return obj

def screen_plane(name, loc, width, height, material):
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=loc, rotation=(math.radians(90), 0, 0))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = (width, height, 1.0)
    obj.data.materials.append(material)
    return obj

def cyl(name, loc, radius, depth, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cylinder_add(radius=radius, depth=depth, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.materials.append(material)
    return obj

def build_environment(scene, scene_id):
    world = bpy.data.worlds.new("World")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.08, 0.10, 0.14, 1.0)
    bg.inputs["Strength"].default_value = 0.9

    desktop_img = tex_dir / "app_desktop_mockup.png"
    mobile_img = tex_dir / "app_mobile_mockup.png"
    logo_img = tex_dir / "LOGOMARCA_DARK.png"

    def room_shell(wall_col, floor_col, trim_col):
        m_w = make_mat("Wall", wall_col, 0.7)
        m_f = make_mat("Floor", floor_col, 0.35)
        m_t = make_mat("Trim", trim_col, 0.4)
        box("Floor", (0, 1.0, -0.05), (10.0, 12.0, 0.1), m_f)
        box("Ceiling", (0, 1.0, 5.0), (10.0, 12.0, 0.1), make_mat("Ceil", (0.84, 0.86, 0.89, 1.0), 0.85))
        box("BackWall", (0, 4.4, 2.5), (10.0, 0.2, 5.2), m_w)
        box("LeftWall", (-3.5, 1.0, 2.5), (0.2, 12.0, 5.2), m_w)
        box("RightWall", (3.5, 1.0, 2.5), (0.2, 12.0, 5.2), m_w)
        box("BaseBack", (0, 4.28, 0.12), (9.8, 0.06, 0.24), m_t)

    if scene_id == "office_coffee_3d":
        room_shell((0.18, 0.34, 0.27, 1.0), (0.14, 0.16, 0.20, 1.0), (0.10, 0.12, 0.15, 1.0))
        box("DoorFrame", (1.25, 4.25, 1.55), (1.45, 0.12, 3.1), make_mat("Frame", (0.9, 0.9, 0.92, 1.0)))
        box("Door", (1.25, 4.22, 1.52), (1.28, 0.12, 2.95), make_mat("DoorBlue", (0.18, 0.42, 0.68, 1.0), 0.35))
        # Desk in front of back wall (character stands behind or beside it!)
        box("DeskTop", (-0.85, 2.25, 0.92), (2.2, 0.95, 0.08), make_mat("Wood", (0.45, 0.28, 0.16, 1.0), 0.45))
        box("DeskFront", (-0.85, 1.82, 0.46), (2.1, 0.08, 0.92), make_mat("DeskDark", (0.14, 0.16, 0.20, 1.0), 0.5))
        if desktop_img.exists():
            screen_plane("Monitor1Convite", (-1.15, 2.32, 1.48), 1.15, 0.72, make_tex_mat("MonTex", desktop_img, 1.4))
        if logo_img.exists():
            screen_plane("WallPoster", (-1.0, 4.24, 2.85), 1.5, 0.9, make_tex_mat("LogoTex", logo_img, 1.1))
        box("CoffeeMach", (-0.25, 2.30, 1.24), (0.42, 0.40, 0.56), make_mat("Metal", (0.25, 0.28, 0.32, 1.0), 0.25, 0.8))

    elif scene_id == "corporate_hall_3d":
        room_shell((0.16, 0.22, 0.32, 1.0), (0.10, 0.12, 0.16, 1.0), (0.78, 0.65, 0.25, 1.0))
        m_gold = make_mat("Gold", (0.92, 0.75, 0.25, 1.0), 0.25, 0.85)
        box("EndDoor", (0, 4.25, 1.6), (1.6, 0.12, 3.2), make_mat("DarkDoor", (0.12, 0.16, 0.22, 1.0), 0.3))
        box("DoorTrim", (0, 4.27, 1.6), (1.8, 0.08, 3.35), m_gold)
        if mobile_img.exists():
            screen_plane("HallScreen", (-1.35, 4.22, 2.2), 0.95, 1.65, make_tex_mat("MobTex", mobile_img, 1.4))
        for y in (0.6, 2.2, 3.6):
            box(f"CL_{y}", (0, y, 4.92), (1.5, 0.6, 0.06), make_mat("LP", (0.95, 0.97, 1.0, 1.0), 0.1, 0.0, (0.95, 0.97, 1.0, 1.0), 3.5))

    elif scene_id == "city_street_3d":
        bg.inputs["Color"].default_value = (0.04, 0.06, 0.12, 1.0)
        box("Road", (0, 2.0, -0.05), (14, 14, 0.1), make_mat("Asphalt", (0.08, 0.09, 0.11, 1.0), 0.65))
        box("Sidewalk", (0, 3.6, 0.05), (14, 4.4, 0.2), make_mat("Walk", (0.24, 0.25, 0.28, 1.0), 0.8))
        box("Bldg1", (-1.8, 5.3, 3.2), (2.4, 2.2, 6.4), make_mat("Bldg", (0.12, 0.15, 0.24, 1.0), 0.7))
        box("Bldg2", (1.7, 5.5, 3.8), (2.6, 2.2, 7.6), make_mat("Bldg2", (0.14, 0.17, 0.26, 1.0), 0.7))
        m_win = make_mat("LitWin", (1.0, 0.85, 0.35, 1.0), 0.1, 0.0, (1.0, 0.82, 0.28, 1.0), 2.8)
        for z in (2.0, 3.0, 4.0):
            box(f"W1_{z}", (-1.8, 4.18, z), (1.4, 0.05, 0.45), m_win)
            box(f"W2_{z}", (1.7, 4.38, z + 0.3), (1.5, 0.05, 0.45), m_win)
        cyl("Lamp", (1.35, 2.6, 1.8), 0.06, 3.6, make_mat("Iron", (0.15, 0.15, 0.18, 1.0), 0.3, 0.8))
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.22, location=(1.35, 2.6, 3.65))
        bpy.context.active_object.data.materials.append(m_win)
        if mobile_img.exists():
            box("KioskFrame", (-1.15, 2.65, 1.35), (0.82, 0.12, 1.45), make_mat("Kiosk", (0.12, 0.14, 0.18, 1.0), 0.3, 0.6))
            screen_plane("KioskScreen", (-1.15, 2.57, 1.35), 0.72, 1.28, make_tex_mat("KioskTex", mobile_img, 1.5))

    elif scene_id == "home_living_3d":
        room_shell((0.36, 0.29, 0.22, 1.0), (0.25, 0.18, 0.12, 1.0), (0.92, 0.88, 0.80, 1.0))
        m_sky = make_mat("WinGlow", (1.0, 0.95, 0.82, 1.0), 0.1, 0.0, (1.0, 0.92, 0.75, 1.0), 3.0)
        box("WinFrame", (-1.2, 4.26, 2.6), (1.5, 0.1, 1.8), make_mat("White", (0.95, 0.95, 0.95, 1.0)))
        box("WinGlass", (-1.2, 4.22, 2.6), (1.3, 0.06, 1.6), m_sky)
        box("SofaBase", (1.0, 3.3, 0.45), (2.2, 0.95, 0.6), make_mat("Sofa", (0.22, 0.32, 0.42, 1.0), 0.85))
        box("SofaBack", (1.0, 3.7, 0.95), (2.2, 0.25, 0.7), make_mat("SofaB", (0.22, 0.32, 0.42, 1.0), 0.85))
        if desktop_img.exists():
            box("TVFrame", (0.95, 4.25, 2.35), (1.75, 0.08, 1.05), make_mat("TVB", (0.08, 0.09, 0.11, 1.0), 0.2))
            screen_plane("TVScreen", (0.95, 4.19, 2.35), 1.62, 0.94, make_tex_mat("TVTex", desktop_img, 1.4))

    else:  # sanctuary_light_3d / courtroom_3d
        room_shell((0.18, 0.16, 0.14, 1.0), (0.12, 0.10, 0.09, 1.0), (0.98, 0.82, 0.21, 1.0))
        m_gold = make_mat("Gold", (0.98, 0.82, 0.21, 1.0), 0.22, 0.85)
        m_glow = make_mat("SGlow", (1.0, 0.90, 0.55, 1.0), 0.1, 0.0, (1.0, 0.88, 0.45, 1.0), 3.8)
        box("ArchWin", (0, 4.24, 2.8), (1.6, 0.08, 3.2), m_glow)
        box("AltarStep", (0, 3.1, 0.18), (3.6, 1.6, 0.36), make_mat("Marble", (0.88, 0.86, 0.82, 1.0), 0.25))
        box("VipPedestal", (-0.95, 1.95, 0.55), (0.65, 0.65, 1.1), make_mat("PedDark", (0.10, 0.12, 0.16, 1.0), 0.3))
        box("VipCard3D", (-0.95, 1.95, 1.28), (0.48, 0.06, 0.32), m_gold, (0.2, 0.0, 0.3))
        if logo_img.exists():
            screen_plane("SanctBanner", (1.35, 4.22, 2.4), 1.1, 1.1, make_tex_mat("BanTex", logo_img, 1.2))
        for x in (-2.3, 2.3):
            cyl(f"Col_{x}", (x, 3.8, 2.5), 0.26, 5.0, make_mat("Stone", (0.78, 0.74, 0.68, 1.0), 0.5))

    bpy.ops.object.light_add(type="AREA", location=(1.2, -1.2, 4.2))
    key = bpy.context.active_object
    key.data.energy = 440
    key.data.size = 3.2
    key.data.color = (1.0, 0.96, 0.90)

    bpy.ops.object.light_add(type="POINT", location=(-1.5, 2.2, 3.6))
    fill = bpy.context.active_object
    fill.data.energy = 170
    fill.data.color = (0.85, 0.92, 1.0)

def create_char_plane(name, loc, scale_xy):
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=loc, rotation=(math.radians(90), 0, 0))
    plane = bpy.context.active_object
    plane.name = name
    plane.scale = (scale_xy, scale_xy, 1.0)
    mat = bpy.data.materials.new(name=f"{name}_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    bsdf.inputs["Roughness"].default_value = 0.85
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = 0.05
    tex_node = nt.nodes.new("ShaderNodeTexImage")
    nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(tex_node.outputs["Alpha"], bsdf.inputs["Alpha"])
    plane.data.materials.append(mat)
    return plane, tex_node

for sc in manifest["scenes"]:
    scene = clear_scene()
    build_environment(scene, sc["scene_3d_id"])

    # Place hero 2D character inside the 3D scene (behind front desk / next to VIP pedestal)
    hero_y = 2.65 if sc["scene_3d_id"] == "office_coffee_3d" else 2.05
    hero_x = 0.55 if sc["scene_3d_id"] == "office_coffee_3d" else 0.35
    is_illustrated = bool(sc.get("hero_file"))
    hero_plane, hero_tex = create_char_plane("Hero2D", (hero_x, hero_y, 1.02 if is_illustrated else 0.88), 1.55)
    if is_illustrated:
        hero_plane.scale = (1.55, 2.07, 1.0)
        hero_tex.image = bpy.data.images.load(sc["hero_file"], check_existing=True)

    bpy.ops.object.camera_add(location=(0, -3.1, 1.48), rotation=(math.radians(88), 0, 0))
    cam = bpy.context.active_object
    scene.camera = cam
    cam.data.lens = 28

    char_dir = pathlib.Path(sc["char_dir"])
    n_frames = sc["n_frames"]
    offset = sc["frame_offset"]
    motion = sc["camera_motion"]
    eased_list = sc["eased"]

    for i in range(n_frames):
        e = eased_list[i]
        t = i / max(1, n_frames - 1)

        if not is_illustrated:
            img_file = char_dir / f"char_{i:04d}.png"
            hero_tex.image = bpy.data.images.load(str(img_file), check_existing=True)

        base_z = 1.02 if is_illustrated else 0.88
        bob_z = 0.02 * math.sin(t * 10.0)
        if motion == "zoom_in":
            cam.location = (0.0, -3.1 + 0.75 * e, 1.48 - 0.10 * e)
            cam.rotation_euler = (math.radians(88), 0, 0)
            hero_plane.location = (hero_x, hero_y, base_z + bob_z)
        elif motion == "zoom_out":
            cam.location = (0.0, -2.25 - 1.05 * e, 1.35 + 0.14 * e)
            cam.rotation_euler = (math.radians(88), 0, 0)
            hero_plane.location = (hero_x, hero_y, base_z + bob_z)
        elif motion == "pan_left":
            cam.location = (-0.50 + 0.65 * e, -2.95, 1.44)
            cam.rotation_euler = (math.radians(88), 0, math.radians(-3.5 + 3.5 * e))
            hero_plane.location = (-1.15 + (hero_x + 1.15) * e, hero_y, base_z + 0.04 * abs(math.sin(t * 9.0)))
        elif motion == "pan_right":
            cam.location = (0.50 - 0.65 * e, -2.95, 1.44)
            cam.rotation_euler = (math.radians(88), 0, math.radians(3.5 - 3.5 * e))
            hero_plane.location = (1.45 - (1.45 - hero_x) * e, hero_y, base_z + 0.04 * abs(math.sin(t * 9.0)))
        else:  # pop_center close-up reaction
            cam.location = (hero_x * 0.6, -1.95 + 0.30 * e, 1.32)
            cam.rotation_euler = (math.radians(89), math.radians(2.2 * e), 0)
            hero_plane.location = (hero_x, hero_y, base_z + 0.06 * math.sin(min(1.0, t * 3.0) * math.pi))

        scene.render.filepath = str(out_dir / f"frame_{offset + i:06d}.jpg")
        bpy.ops.render.render(write_still=True)
''',
        encoding="utf-8",
    )

    proc = subprocess.run(
        [str(blender_exe), "--background", "--python", str(blender_script)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=1200,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"Blender render falhou: {proc.stderr[-500:]}")

    # Upscale to 1080x1920 and overlay crisp 2-word dynamic pop-in captions
    for sc in manifest_scenes:
        chunks = _split_caption_chunks(sc["narration_text"], words_per_chunk=2)
        n_frames = sc["n_frames"]
        offset = sc["frame_offset"]
        for i in range(n_frames):
            fpath = output_frames_dir / f"frame_{offset + i:06d}.jpg"
            if not fpath.exists():
                continue
            frame = Image.open(fpath).convert("RGBA").resize((1080, 1920), Image.Resampling.LANCZOS)
            if chunks:
                raw_pos = (i / n_frames) * len(chunks)
                chunk_idx = min(len(chunks) - 1, int(raw_pos))
                chunk_prog = raw_pos - chunk_idx
                _draw_caption(frame, chunks[chunk_idx], chunk_prog)
            frame.convert("RGB").save(fpath, quality=92)

    return frame_offset
