"""Headless Blender 5.3 EEVEE 3D scene generator for rich 1080x1920 vertical backdrops."""

import subprocess
from pathlib import Path

from app.core.config import STORAGE_DIR, get_settings
from app.services.library_service import SCENES_3D_DIR


def render_3d_scene_eevee(scene_id: str, force: bool = False) -> Path:
    """Render a 1080x1920 3D EEVEE backdrop via Blender 5.3 CLI, or return cached PNG."""
    output_png = SCENES_3D_DIR / f"{scene_id}.png"
    if output_png.exists() and not force:
        return output_png

    settings = get_settings()
    blender_exe = Path(settings.BLENDER_PATH)
    if not blender_exe.exists():
        return output_png

    temp_dir = STORAGE_DIR / "temp"
    temp_dir.mkdir(parents=True, exist_ok=True)
    script_path = temp_dir / f"render_{scene_id}.py"

    blender_py = f"""
import bpy
import math

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties['engine'].enum_items]
scene.render.engine = 'BLENDER_EEVEE_NEXT' if 'BLENDER_EEVEE_NEXT' in engines else 'BLENDER_EEVEE'
scene.render.resolution_x = 1080
scene.render.resolution_y = 1920
scene.render.resolution_percentage = 100
scene.render.filepath = r"{output_png.as_posix()}"

# World ambient
world = bpy.data.worlds.new("World")
scene.world = world
world.use_nodes = True
bg = world.node_tree.nodes.get("Background")
bg.inputs["Color"].default_value = (0.08, 0.10, 0.14, 1.0)
bg.inputs["Strength"].default_value = 0.8

def mat(name, color, roughness=0.5, metallic=0.0, emission=None, emission_strength=0.0):
    m = bpy.data.materials.new(name=name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if emission is not None and "Emission Color" in bsdf.inputs:
        bsdf.inputs["Emission Color"].default_value = emission
        bsdf.inputs["Emission Strength"].default_value = emission_strength
    return m

def box(name, loc, scale, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    obj.data.materials.append(material)
    return obj

def cyl(name, loc, radius, depth, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cylinder_add(radius=radius, depth=depth, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.materials.append(material)
    return obj

def build_room(wall_col, floor_col, trim_col):
    m_wall = mat("Wall", wall_col, 0.72)
    m_floor = mat("Floor", floor_col, 0.32)
    m_trim = mat("Trim", trim_col, 0.45)
    m_ceil = mat("Ceiling", (0.85, 0.86, 0.88, 1.0), 0.85)
    box("Floor", (0, 1.0, -0.05), (9.0, 10.0, 0.1), m_floor)
    box("Ceiling", (0, 1.0, 4.8), (9.0, 10.0, 0.1), m_ceil)
    box("BackWall", (0, 4.2, 2.4), (9.0, 0.2, 5.0), m_wall)
    box("LeftWall", (-3.2, 1.0, 2.4), (0.2, 10.0, 5.0), m_wall)
    box("RightWall", (3.2, 1.0, 2.4), (0.2, 10.0, 5.0), m_wall)
    box("BaseboardBack", (0, 4.08, 0.12), (8.8, 0.06, 0.24), m_trim)
    box("BaseboardLeft", (-3.08, 1.0, 0.12), (0.06, 9.8, 0.24), m_trim)
    box("BaseboardRight", (3.08, 1.0, 0.12), (0.06, 9.8, 0.24), m_trim)

scene_id = "{scene_id}"

if scene_id == "office_coffee_3d":
    build_room((0.18, 0.34, 0.27, 1.0), (0.14, 0.16, 0.20, 1.0), (0.10, 0.12, 0.15, 1.0))
    m_door = mat("DoorBlue", (0.18, 0.42, 0.68, 1.0), 0.35)
    m_frame = mat("Frame", (0.90, 0.90, 0.92, 1.0), 0.4)
    m_desk = mat("DeskWood", (0.45, 0.28, 0.16, 1.0), 0.45)
    m_metal = mat("Metal", (0.25, 0.28, 0.32, 1.0), 0.25, 0.8)
    m_screen = mat("Screen", (0.20, 0.65, 0.95, 1.0), 0.1, 0.0, (0.20, 0.65, 0.95, 1.0), 2.5)
    # Door
    box("DoorFrame", (0.9, 4.05, 1.55), (1.45, 0.12, 3.1), m_frame)
    box("Door", (0.9, 4.02, 1.52), (1.28, 0.12, 2.95), m_door)
    cyl("DoorKnob", (0.42, 3.92, 1.45), 0.06, 0.12, mat("Brass", (0.85, 0.68, 0.22, 1.0), 0.2, 0.9), (1.57, 0, 0))
    # Desk & Coffee Machine
    box("DeskTop", (-1.1, 3.1, 0.95), (2.2, 1.1, 0.08), m_desk)
    box("DeskLegL", (-2.05, 3.1, 0.47), (0.1, 0.95, 0.94), m_metal)
    box("DeskLegR", (-0.15, 3.1, 0.47), (0.1, 0.95, 0.94), m_metal)
    box("CoffeeMachine", (-0.65, 3.15, 1.28), (0.45, 0.42, 0.58), m_metal)
    box("CoffeeButton", (-0.65, 2.93, 1.32), (0.14, 0.04, 0.14), mat("RedGlow", (0.95, 0.2, 0.2, 1.0), 0.2, 0.0, (0.95, 0.2, 0.2, 1.0), 3.0))
    box("Monitor", (-1.45, 3.25, 1.38), (0.82, 0.06, 0.52), m_screen)
    # Wall Clock
    cyl("Clock", (-1.1, 4.06, 3.15), 0.34, 0.08, m_frame, (1.5708, 0, 0))
    cyl("ClockFace", (-1.1, 4.01, 3.15), 0.28, 0.04, mat("White", (0.96, 0.96, 0.96, 1.0), 0.3), (1.5708, 0, 0))

elif scene_id == "corporate_hall_3d":
    build_room((0.16, 0.22, 0.32, 1.0), (0.10, 0.12, 0.16, 1.0), (0.78, 0.65, 0.25, 1.0))
    m_gold = mat("Gold", (0.92, 0.75, 0.25, 1.0), 0.25, 0.85)
    m_panel = mat("LightPanel", (0.95, 0.97, 1.0, 1.0), 0.1, 0.0, (0.95, 0.97, 1.0, 1.0), 3.5)
    box("EndDoor", (0, 4.05, 1.6), (1.6, 0.12, 3.2), mat("DarkDoor", (0.12, 0.16, 0.22, 1.0), 0.3))
    box("DoorTrim", (0, 4.07, 1.6), (1.8, 0.08, 3.35), m_gold)
    for y in (0.5, 2.0, 3.4):
        box(f"CeilLight_{{y}}", (0, y, 4.72), (1.4, 0.6, 0.06), m_panel)
    for x in (-2.9, 2.9):
        box(f"Pillar_{{x}}", (x, 3.6, 2.4), (0.35, 0.35, 4.8), mat("Pillar", (0.24, 0.30, 0.42, 1.0), 0.5))

elif scene_id == "city_street_3d":
    world.node_tree.nodes.get("Background").inputs["Color"].default_value = (0.04, 0.06, 0.12, 1.0)
    m_road = mat("Asphalt", (0.08, 0.09, 0.11, 1.0), 0.65)
    m_walk = mat("Sidewalk", (0.24, 0.25, 0.28, 1.0), 0.8)
    m_bldg = mat("Building", (0.12, 0.15, 0.24, 1.0), 0.7)
    m_win = mat("LitWin", (1.0, 0.85, 0.35, 1.0), 0.1, 0.0, (1.0, 0.82, 0.28, 1.0), 3.0)
    box("Road", (0, 2.0, -0.05), (14, 14, 0.1), m_road)
    box("Sidewalk", (0, 3.8, 0.05), (14, 4.0, 0.2), m_walk)
    box("Bldg1", (-1.6, 5.2, 3.2), (2.4, 2.2, 6.4), m_bldg)
    box("Bldg2", (1.5, 5.5, 3.8), (2.6, 2.2, 7.6), m_bldg)
    for z in (1.8, 2.8, 3.8, 4.8):
        box(f"W1_{{z}}", (-1.6, 4.08, z), (1.4, 0.05, 0.45), m_win)
        box(f"W2_{{z}}", (1.5, 4.38, z + 0.3), (1.5, 0.05, 0.45), m_win)
    cyl("LampPost", (1.3, 2.4, 1.8), 0.06, 3.6, mat("Iron", (0.15, 0.15, 0.18, 1.0), 0.3, 0.8))
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.22, location=(1.3, 2.4, 3.65))
    bpy.context.active_object.data.materials.append(m_win)

elif scene_id == "courtroom_3d":
    build_room((0.24, 0.15, 0.10, 1.0), (0.16, 0.10, 0.06, 1.0), (0.83, 0.68, 0.22, 1.0))
    m_wood = mat("Mahogany", (0.28, 0.14, 0.08, 1.0), 0.38)
    m_gold = mat("Gold", (0.90, 0.72, 0.22, 1.0), 0.22, 0.85)
    box("JudgeBench", (0, 3.1, 0.75), (3.4, 1.0, 1.5), m_wood)
    box("BenchTop", (0, 3.1, 1.52), (3.6, 1.15, 0.1), m_gold)
    box("Seal", (0, 4.06, 2.95), (0.9, 0.08, 0.9), m_gold, (0, 0.785, 0))
    for x in (-2.4, 2.4):
        cyl(f"Col_{{x}}", (x, 3.8, 2.4), 0.24, 4.8, m_wood)

elif scene_id == "home_living_3d":
    build_room((0.36, 0.29, 0.22, 1.0), (0.25, 0.18, 0.12, 1.0), (0.92, 0.88, 0.80, 1.0))
    m_sky = mat("WindowGlow", (1.0, 0.95, 0.82, 1.0), 0.1, 0.0, (1.0, 0.92, 0.75, 1.0), 3.2)
    m_sofa = mat("Sofa", (0.22, 0.32, 0.42, 1.0), 0.85)
    m_wood = mat("ShelfWood", (0.38, 0.24, 0.14, 1.0), 0.45)
    box("WinFrame", (-1.1, 4.06, 2.55), (1.5, 0.1, 1.8), mat("White", (0.95, 0.95, 0.95, 1.0), 0.4))
    box("WinGlass", (-1.1, 4.02, 2.55), (1.3, 0.06, 1.6), m_sky)
    box("SofaBase", (0.8, 3.2, 0.45), (2.2, 0.95, 0.6), m_sofa)
    box("SofaBack", (0.8, 3.6, 0.95), (2.2, 0.25, 0.7), m_sofa)
    box("Shelf", (-1.8, 3.8, 1.0), (1.0, 0.45, 2.0), m_wood)

else:  # sanctuary_light_3d
    build_room((0.20, 0.18, 0.16, 1.0), (0.14, 0.12, 0.10, 1.0), (0.98, 0.82, 0.21, 1.0))
    m_gold = mat("Gold", (0.98, 0.82, 0.21, 1.0), 0.22, 0.85)
    m_glow = mat("SanctuaryGlow", (1.0, 0.90, 0.55, 1.0), 0.1, 0.0, (1.0, 0.88, 0.45, 1.0), 4.0)
    box("ArchWindow", (0, 4.04, 2.7), (1.5, 0.08, 3.0), m_glow)
    box("AltarStep", (0, 3.2, 0.22), (3.2, 1.5, 0.44), mat("Marble", (0.88, 0.86, 0.82, 1.0), 0.25))
    box("Podium", (0, 3.0, 0.85), (0.9, 0.6, 0.9), m_gold)
    for x in (-2.2, 2.2):
        cyl(f"SanctCol_{{x}}", (x, 3.7, 2.4), 0.26, 4.8, mat("Stone", (0.78, 0.74, 0.68, 1.0), 0.5))

# Key Area Light + Rim Light
bpy.ops.object.light_add(type='AREA', location=(1.2, -1.2, 4.1))
key = bpy.context.active_object
key.data.energy = 420
key.data.size = 3.2
key.data.color = (1.0, 0.96, 0.90)

bpy.ops.object.light_add(type='POINT', location=(-1.5, 2.5, 3.6))
fill = bpy.context.active_object
fill.data.energy = 160
fill.data.color = (0.85, 0.92, 1.0)

# Camera (9:16 vertical framing)
bpy.ops.object.camera_add(location=(0, -3.6, 1.75), rotation=(1.53, 0, 0))
scene.camera = bpy.context.active_object
scene.camera.data.lens = 28

bpy.ops.render.render(write_still=True)
"""
    script_path.write_text(blender_py, encoding="utf-8")
    subprocess.run(
        [str(blender_exe), "--background", "--python", str(script_path)],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=120,
    )
    return output_png
