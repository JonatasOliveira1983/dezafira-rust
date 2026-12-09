"""Library endpoints for 2D/3D assets and Blender EEVEE scene rendering."""

from fastapi import APIRouter, HTTPException

from app.services.blender_service import render_3d_scene_eevee
from app.services.library_service import SCENES_3D_CATALOG, get_library_manifest


router = APIRouter(prefix="/library", tags=["library"])


@router.get("")
def list_library():
    """Return full 2D & 3D visual asset library manifest."""
    return get_library_manifest()


@router.post("/render-3d/{scene_id}")
def render_3d_backdrop(scene_id: str):
    """Trigger Blender 5.3 EEVEE render for a 3D scene backdrop."""
    valid_ids = {s["id"] for s in SCENES_3D_CATALOG}
    if scene_id not in valid_ids:
        raise HTTPException(status_code=404, detail="Cenário 3D não encontrado.")
    out_png = render_3d_scene_eevee(scene_id, force=True)
    return {"scene_id": scene_id, "url": f"/media/assets/scenes_3d/{out_png.name}"}
