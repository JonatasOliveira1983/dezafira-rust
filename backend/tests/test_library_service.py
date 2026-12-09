"""Tests for 2D/3D visual library bootstrap and character assembly."""

from app.services.compositor_service import assemble_character
from app.services.library_service import EXPRESSIONS_LIST, get_library_manifest


def test_library_manifest_populated():
    manifest = get_library_manifest()
    assert len(manifest["expressions"]) >= len(EXPRESSIONS_LIST)
    assert len(manifest["heads"]) >= 4
    assert len(manifest["scenes_3d"]) >= 4


def test_assemble_character_returns_rgba_512():
    sprite = assemble_character("head_cream", "surprised", "dark_swoop", "office_shirt", "coffee_mug")
    assert sprite.mode == "RGBA"
    assert sprite.size == (512, 512)
