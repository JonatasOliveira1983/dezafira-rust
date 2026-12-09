"""Asset library manager with 4x supersampled Ricks-Clips-style 2D parts, poses, 3D scenes, and audio."""

from pathlib import Path
from typing import Dict, List
from PIL import Image, ImageDraw

from app.core.config import ROOT_DIR, STORAGE_DIR


ASSETS_DIR = STORAGE_DIR / "assets"
CHAR_2D_DIR = ASSETS_DIR / "char_2d"
SCENES_3D_DIR = ASSETS_DIR / "scenes_3d"
TEXTURES_DIR = ASSETS_DIR / "textures"
STICKMAN_AUDIO_DIR = (
    ROOT_DIR
    / "tools"
    / "stickman-video-director"
    / "skills"
    / "directing-stickman-videos"
    / "assets"
    / "b-audio-library"
    / "audio"
)

HI = 2048
OUT = 512
S = 4

EXPRESSIONS_LIST: List[str] = [
    "neutral",
    "happy",
    "surprised",
    "shocked",
    "angry_shout",
    "angry_tooth",
    "angry_wince",
    "blink",
    "bored",
    "cool_shades",
    "creepy_stare",
    "crying",
    "smirk",
    "confused",
    "laughing",
    "sad",
    "panic",
    "suspicious",
    "proud",
    "exhausted",
    "wink",
    "scheming",
    "dizzy",
    "deadpan",
    "excited",
    "terrified",
]

POSES_LIST: List[str] = [
    "idle",
    "holding_item",
    "pointing",
    "celebrating",
    "running",
    "workout",
]

SCENES_3D_CATALOG: List[Dict[str, str]] = [
    {
        "id": "office_coffee_3d",
        "name": "Escritório & Copa do Café (3D EEVEE)",
        "description": "Paredes verde-tijolo, porta azul, mesa com monitor e máquina de café.",
        "palette": "#2d4c3e",
    },
    {
        "id": "corporate_hall_3d",
        "name": "Corredor Corporativo (3D EEVEE)",
        "description": "Corredor iluminado com portas, rodapé, luminárias e piso reflexivo.",
        "palette": "#25364a",
    },
    {
        "id": "city_street_3d",
        "name": "Rua Urbana Noturna (3D EEVEE)",
        "description": "Calçada, postes de luz quente, prédios estilizados e asfalto PBR.",
        "palette": "#1b2234",
    },
    {
        "id": "courtroom_3d",
        "name": "Tribunal / Sala de Audiência (3D EEVEE)",
        "description": "Bancada de madeira escura, pilares e iluminação dramática.",
        "palette": "#3d291e",
    },
    {
        "id": "home_living_3d",
        "name": "Quarto / Sala Aconchegante (3D EEVEE)",
        "description": "Ambiente doméstico quente com janela, feixe de luz e estante.",
        "palette": "#3e3226",
    },
    {
        "id": "sanctuary_light_3d",
        "name": "Altar / Luz Dourada (3D EEVEE)",
        "description": "Cenário inspiracional com colunas, janela alta e luz dourada.",
        "palette": "#2a251c",
    },
]

CURATED_BGM: List[Dict[str, str]] = [
    {"id": "none", "name": "Sem música de fundo", "file": ""},
    {"id": "bgm-carefree", "name": "Carefree (Positivo / Leve)", "file": "music/bgm-carefree.mp3"},
    {"id": "bgm-morning", "name": "Morning (Calmo / Devocional)", "file": "music/bgm-morning.mp3"},
    {"id": "bgm-getting-it-done", "name": "Getting It Done (Ritmo / App)", "file": "music/bgm-getting-it-done.mp3"},
    {"id": "bgm-cipher", "name": "Cipher (Tecnologia / Explicação)", "file": "music/bgm-cipher.mp3"},
    {"id": "bgm-easy-lemon", "name": "Easy Lemon (Narração Suave)", "file": "music/bgm-easy-lemon.mp3"},
    {"id": "bgm-investigations", "name": "Investigations (Curiosidade / Mistério)", "file": "music/bgm-investigations.mp3"},
]

CURATED_SFX: List[Dict[str, str]] = [
    {"id": "sfx-whoosh", "name": "Whoosh Transição", "file": "artisticdude-swishes/swish-1.wav"},
    {"id": "sfx-swish-fast", "name": "Swish Rápido", "file": "artisticdude-swishes/swish-5.wav"},
    {"id": "sfx-boing", "name": "Boing Cartoon", "file": "aeva-boing/boing.flac"},
    {"id": "sfx-bounce", "name": "Cartoon Bounce", "file": "bf-cartoon-bounce/BounceYoFrankie.flac"},
    {"id": "sfx-pop", "name": "Bubble Pop", "file": "rubberduck-water-40/bubble_01.ogg"},
    {"id": "sfx-bell", "name": "Impacto Sino", "file": "kenney-impact/impactBell_heavy_000.ogg"},
    {"id": "sfx-powerup", "name": "PowerUp Digital", "file": "kenney-digital/powerUp1.ogg"},
    {"id": "sfx-applause", "name": "Aplausos", "file": "expl0it3r-applause/applause-clapping-church-crowd-immersive.wav"},
]


def resolve_bgm_path(bgm_id: str) -> Path | None:
    """Return local path for a curated BGM track if available."""
    if not bgm_id or bgm_id == "none":
        return None
    for item in CURATED_BGM:
        if item["id"] == bgm_id and item["file"]:
            candidate = STICKMAN_AUDIO_DIR / item["file"]
            if candidate.exists():
                return candidate
    return None


def resolve_sfx_path(sfx_id: str) -> Path | None:
    """Return local path for a curated SFX clip if available."""
    for item in CURATED_SFX:
        if item["id"] == sfx_id and item["file"]:
            candidate = STICKMAN_AUDIO_DIR / item["file"]
            if candidate.exists():
                return candidate
    return None


def _ensure_dirs() -> None:
    for sub in ["heads", "expressions", "hair", "outfits", "poses", "props", "heroes"]:
        (CHAR_2D_DIR / sub).mkdir(parents=True, exist_ok=True)
    SCENES_3D_DIR.mkdir(parents=True, exist_ok=True)
    TEXTURES_DIR.mkdir(parents=True, exist_ok=True)
    (STORAGE_DIR / "renders").mkdir(parents=True, exist_ok=True)
    (STORAGE_DIR / "audio").mkdir(parents=True, exist_ok=True)
    (STORAGE_DIR / "temp").mkdir(parents=True, exist_ok=True)


def _save_hi(img: Image.Image, path: Path) -> None:
    img.resize((OUT, OUT), Image.Resampling.LANCZOS).save(path)


def _draw_starter_heads() -> None:
    """Ricks Clips head proportions: compact oval-circle centered at (256, 168), r~98."""
    heads = {
        "head_cream": ((254, 244, 226, 255), (234, 220, 198, 255)),
        "head_warm": ((230, 186, 144, 255), (206, 160, 118, 255)),
        "head_pale": ((255, 248, 242, 255), (238, 226, 214, 255)),
        "head_deep": ((152, 104, 74, 255), (126, 82, 56, 255)),
    }
    for name, (fill, shadow) in heads.items():
        path = CHAR_2D_DIR / "heads" / f"{name}.png"
        img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        d.ellipse((156 * S, 70 * S, 356 * S, 266 * S), fill=shadow)
        d.ellipse((156 * S, 70 * S, 346 * S, 256 * S), fill=fill)
        d.ellipse((156 * S, 70 * S, 356 * S, 266 * S), outline=(15, 15, 18, 255), width=10 * S)
        _save_hi(img, path)


def _draw_expression(name: str, path: Path) -> None:
    img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    ink = (15, 15, 18, 255)
    white = (255, 255, 255, 255)

    # Eyes closer & expressive (around y=172 inside 70..266 head)
    if name in ("blink", "exhausted"):
        d.line((204 * S, 174 * S, 236 * S, 174 * S), fill=ink, width=8 * S)
        d.line((276 * S, 174 * S, 308 * S, 174 * S), fill=ink, width=8 * S)
    elif name == "cool_shades":
        d.rounded_rectangle((186 * S, 152 * S, 248 * S, 190 * S), radius=8 * S, fill=(20, 22, 28, 255), outline=ink, width=5 * S)
        d.rounded_rectangle((264 * S, 152 * S, 326 * S, 190 * S), radius=8 * S, fill=(20, 22, 28, 255), outline=ink, width=5 * S)
        d.line((248 * S, 166 * S, 264 * S, 166 * S), fill=ink, width=7 * S)
    elif name in ("surprised", "shocked", "panic", "terrified"):
        d.ellipse((198 * S, 148 * S, 240 * S, 194 * S), fill=white, outline=ink, width=6 * S)
        d.ellipse((272 * S, 148 * S, 314 * S, 194 * S), fill=white, outline=ink, width=6 * S)
        d.ellipse((214 * S, 164 * S, 228 * S, 179 * S), fill=ink)
        d.ellipse((288 * S, 164 * S, 302 * S, 179 * S), fill=ink)
    elif name == "wink":
        d.ellipse((208 * S, 160 * S, 230 * S, 185 * S), fill=ink)
        d.arc((274 * S, 160 * S, 312 * S, 188 * S), start=180, end=360, fill=ink, width=8 * S)
    else:
        # Ricks Clips signature expressive half-lidded eyes
        d.ellipse((206 * S, 164 * S, 232 * S, 184 * S), fill=ink)
        d.ellipse((278 * S, 164 * S, 304 * S, 184 * S), fill=ink)
        d.line((198 * S, 164 * S, 238 * S, 164 * S), fill=ink, width=6 * S)
        d.line((272 * S, 164 * S, 312 * S, 164 * S), fill=ink, width=6 * S)

    # Eyebrows
    if name.startswith("angry") or name in ("suspicious", "scheming", "determined"):
        d.line((194 * S, 138 * S, 240 * S, 152 * S), fill=ink, width=8 * S)
        d.line((318 * S, 138 * S, 272 * S, 152 * S), fill=ink, width=8 * S)
    elif name in ("surprised", "shocked", "panic", "terrified", "excited"):
        d.arc((198 * S, 126 * S, 240 * S, 148 * S), start=190, end=350, fill=ink, width=7 * S)
        d.arc((272 * S, 126 * S, 314 * S, 148 * S), start=190, end=350, fill=ink, width=7 * S)
    elif name in ("sad", "crying", "exhausted"):
        d.line((198 * S, 152 * S, 238 * S, 138 * S), fill=ink, width=7 * S)
        d.line((314 * S, 152 * S, 274 * S, 138 * S), fill=ink, width=7 * S)

    if name == "crying":
        d.rounded_rectangle((210 * S, 190 * S, 226 * S, 232 * S), radius=6 * S, fill=(96, 185, 255, 220))
        d.rounded_rectangle((286 * S, 190 * S, 302 * S, 232 * S), radius=6 * S, fill=(96, 185, 255, 220))

    # Mouth (around y=212..244)
    if name in ("happy", "laughing", "excited", "proud"):
        d.chord((222 * S, 206 * S, 294 * S, 248 * S), start=0, end=180, fill=white, outline=ink, width=7 * S)
    elif name in ("angry_shout", "shocked", "panic", "terrified"):
        d.ellipse((234 * S, 208 * S, 280 * S, 248 * S), fill=(165, 42, 42, 255), outline=ink, width=7 * S)
    elif name == "angry_tooth":
        d.rounded_rectangle((224 * S, 212 * S, 290 * S, 242 * S), radius=8 * S, fill=white, outline=ink, width=6 * S)
        d.line((224 * S, 227 * S, 290 * S, 227 * S), fill=ink, width=4 * S)
    elif name in ("surprised", "creepy_stare"):
        d.ellipse((242 * S, 210 * S, 272 * S, 242 * S), fill=(120, 35, 35, 255), outline=ink, width=7 * S)
    elif name in ("sad", "crying", "angry_wince"):
        d.arc((226 * S, 218 * S, 288 * S, 252 * S), start=195, end=345, fill=ink, width=7 * S)
    elif name in ("smirk", "scheming", "wink"):
        d.arc((230 * S, 204 * S, 292 * S, 238 * S), start=10, end=140, fill=ink, width=7 * S)
    else:
        d.line((234 * S, 224 * S, 280 * S, 224 * S), fill=ink, width=7 * S)

    _save_hi(img, path)


def _draw_starter_hair() -> None:
    """Hair that hugs the head contour naturally like Ricks Clips (no mushroom cap)."""
    styles = ["none", "dark_swoop", "spiky_gold", "bun_classic"]
    for style in styles:
        path = CHAR_2D_DIR / "hair" / f"{style}.png"
        img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        ink = (15, 15, 18, 255)
        if style == "dark_swoop":
            hair_col = (84, 54, 34, 255)
            # Fits inside the top arc of the head + curved fringe + top tuft
            d.chord((156 * S, 68 * S, 356 * S, 210 * S), start=185, end=355, fill=hair_col, outline=ink, width=9 * S)
            d.polygon([(246 * S, 72 * S), (266 * S, 24 * S), (282 * S, 74 * S)], fill=hair_col, outline=ink, width=8 * S)
            # Side hair swoops hugging temples
            d.polygon([(158 * S, 128 * S), (186 * S, 114 * S), (170 * S, 175 * S)], fill=hair_col, outline=ink, width=7 * S)
            d.polygon([(354 * S, 128 * S), (326 * S, 114 * S), (342 * S, 175 * S)], fill=hair_col, outline=ink, width=7 * S)
        elif style == "spiky_gold":
            d.polygon([(164 * S, 134 * S), (190 * S, 52 * S), (232 * S, 102 * S), (262 * S, 38 * S), (294 * S, 102 * S), (332 * S, 56 * S), (348 * S, 134 * S)], fill=(252, 213, 53, 255), outline=ink, width=9 * S)
        elif style == "bun_classic":
            hair_col = (62, 42, 32, 255)
            d.ellipse((218 * S, 20 * S, 294 * S, 84 * S), fill=hair_col, outline=ink, width=9 * S)
            d.chord((158 * S, 70 * S, 354 * S, 188 * S), start=185, end=355, fill=hair_col, outline=ink, width=9 * S)
        _save_hi(img, path)


def _draw_starter_poses() -> None:
    """Preview poses for the UI library browser."""
    ink = (15, 15, 18, 255)
    w = 10 * S
    for pose in POSES_LIST:
        path = CHAR_2D_DIR / "poses" / f"{pose}.png"
        img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)

        if pose == "running":
            d.line((232 * S, 386 * S, 195 * S, 438 * S, 172 * S, 486 * S), fill=ink, width=w, joint="curve")
            d.line((280 * S, 386 * S, 322 * S, 434 * S, 342 * S, 482 * S), fill=ink, width=w, joint="curve")
        elif pose == "workout":
            d.line((228 * S, 386 * S, 202 * S, 486 * S), fill=ink, width=w)
            d.line((284 * S, 386 * S, 310 * S, 486 * S), fill=ink, width=w)
        else:
            d.line((232 * S, 386 * S, 224 * S, 488 * S), fill=ink, width=w)
            d.line((280 * S, 386 * S, 288 * S, 488 * S), fill=ink, width=w)

        if pose == "holding_item":
            d.line((192 * S, 296 * S, 164 * S, 356 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 354 * S, 338 * S), fill=ink, width=w)
        elif pose == "pointing":
            d.line((192 * S, 296 * S, 164 * S, 356 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 410 * S, 272 * S), fill=ink, width=w)
        elif pose == "celebrating":
            d.line((192 * S, 296 * S, 146 * S, 224 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 366 * S, 224 * S), fill=ink, width=w)
        elif pose == "running":
            d.line((192 * S, 296 * S, 146 * S, 334 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 368 * S, 272 * S), fill=ink, width=w)
        elif pose == "workout":
            d.line((192 * S, 296 * S, 148 * S, 260 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 364 * S, 260 * S), fill=ink, width=w)
        else:
            d.line((192 * S, 296 * S, 162 * S, 362 * S), fill=ink, width=w)
            d.line((320 * S, 296 * S, 350 * S, 362 * S), fill=ink, width=w)

        _save_hi(img, path)


def _draw_starter_outfits() -> None:
    """Ricks Clips narrower elongated pill torso (204..308 x 260..398) with collar & badge details."""
    outfits = {
        "office_shirt": ((240, 244, 250, 255), (210, 216, 228, 255)),
        "hoodie_dark": ((52, 58, 72, 255), (36, 40, 52, 255)),
        "suit_tie": ((36, 40, 54, 255), (22, 24, 34, 255)),
        "gold_jacket": ((242, 166, 52, 255), (204, 130, 32, 255)),
    }
    for name, (color, shadow) in outfits.items():
        path = CHAR_2D_DIR / "outfits" / f"{name}.png"
        img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        ink = (15, 15, 18, 255)

        d.rounded_rectangle((204 * S, 260 * S, 308 * S, 398 * S), radius=46 * S, fill=shadow)
        d.rounded_rectangle((204 * S, 260 * S, 300 * S, 390 * S), radius=44 * S, fill=color)
        d.rounded_rectangle((204 * S, 260 * S, 308 * S, 398 * S), radius=46 * S, outline=ink, width=10 * S)

        if name == "suit_tie":
            d.polygon([(244 * S, 264 * S), (268 * S, 264 * S), (262 * S, 352 * S), (256 * S, 368 * S), (250 * S, 352 * S)], fill=(205, 45, 45, 255), outline=ink, width=5 * S)
            d.rectangle((276 * S, 306 * S, 292 * S, 316 * S), fill=(252, 213, 53, 255), outline=ink, width=2 * S)
        elif name == "office_shirt":
            d.polygon([(232 * S, 264 * S), (256 * S, 294 * S), (280 * S, 264 * S)], fill=(255, 255, 255, 255), outline=ink, width=6 * S)
            for by in (312, 336, 360):
                d.ellipse((251 * S, by * S, 261 * S, (by + 8) * S), fill=ink)
            d.rectangle((274 * S, 304 * S, 290 * S, 314 * S), fill=(205, 55, 55, 255), outline=ink, width=2 * S)
        elif name == "gold_jacket":
            d.line((256 * S, 264 * S, 256 * S, 392 * S), fill=ink, width=6 * S)
            for by in (296, 320, 344, 368):
                d.ellipse((264 * S, by * S, 272 * S, (by + 8) * S), fill=(255, 255, 255, 255), outline=ink, width=2 * S)

        _save_hi(img, path)


def _draw_starter_props() -> None:
    """Props centered around (0..128) or hand anchor for dynamic rigging."""
    props = ["none", "coffee_mug", "smartphone", "bible_book", "vip_voucher", "dumbbell", "megaphone"]
    for name in props:
        path = CHAR_2D_DIR / "props" / f"{name}.png"
        img = Image.new("RGBA", (HI, HI), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        ink = (15, 15, 18, 255)
        if name == "coffee_mug":
            d.arc((392 * S, 324 * S, 424 * S, 364 * S), start=270, end=90, fill=ink, width=8 * S)
            d.rounded_rectangle((346 * S, 314 * S, 404 * S, 382 * S), radius=8 * S, fill=(242, 242, 245, 255), outline=ink, width=8 * S)
            d.rectangle((354 * S, 322 * S, 396 * S, 332 * S), fill=(95, 55, 30, 255))
        elif name == "smartphone":
            d.rounded_rectangle((346 * S, 284 * S, 398 * S, 372 * S), radius=10 * S, fill=(30, 35, 48, 255), outline=ink, width=8 * S)
            d.rectangle((354 * S, 296 * S, 390 * S, 356 * S), fill=(92, 180, 255, 255))
        elif name == "bible_book":
            d.rounded_rectangle((338 * S, 298 * S, 412 * S, 380 * S), radius=8 * S, fill=(46, 36, 30, 255), outline=ink, width=8 * S)
            d.line((375 * S, 316 * S, 375 * S, 360 * S), fill=(252, 213, 53, 255), width=7 * S)
            d.line((359 * S, 332 * S, 391 * S, 332 * S), fill=(252, 213, 53, 255), width=7 * S)
        elif name == "vip_voucher":
            d.rounded_rectangle((336 * S, 304 * S, 422 * S, 364 * S), radius=8 * S, fill=(252, 213, 53, 255), outline=ink, width=8 * S)
            d.rectangle((348 * S, 322 * S, 410 * S, 334 * S), fill=ink)
        elif name == "dumbbell":
            d.line((336 * S, 342 * S, 416 * S, 342 * S), fill=ink, width=10 * S)
            d.rounded_rectangle((326 * S, 316 * S, 348 * S, 368 * S), radius=6 * S, fill=(75, 82, 95, 255), outline=ink, width=7 * S)
            d.rounded_rectangle((404 * S, 316 * S, 426 * S, 368 * S), radius=6 * S, fill=(75, 82, 95, 255), outline=ink, width=7 * S)
        elif name == "megaphone":
            d.polygon([(336 * S, 342 * S), (424 * S, 306 * S), (424 * S, 378 * S), (336 * S, 356 * S)], fill=(252, 213, 53, 255), outline=ink, width=8 * S)
        _save_hi(img, path)


def _draw_starter_3d_previews() -> None:
    palettes = {
        "office_coffee_3d": ((42, 72, 58), (28, 46, 38), (82, 130, 175)),
        "corporate_hall_3d": ((36, 52, 74), (22, 30, 44), (195, 165, 80)),
        "city_street_3d": ((24, 30, 50), (14, 18, 28), (252, 213, 53)),
        "courtroom_3d": ((64, 42, 30), (42, 26, 18), (212, 175, 55)),
        "home_living_3d": ((68, 54, 42), (44, 34, 24), (235, 195, 115)),
        "sanctuary_light_3d": ((44, 38, 30), (26, 22, 18), (252, 213, 53)),
    }
    for scene_id, (wall_col, floor_col, accent_col) in palettes.items():
        path = SCENES_3D_DIR / f"{scene_id}.png"
        if path.exists():
            continue
        img = Image.new("RGB", (1080, 1920), wall_col)
        d = ImageDraw.Draw(img)
        d.polygon([(0, 0), (1080, 0), (900, 360), (180, 360)], fill=tuple(max(0, c - 14) for c in wall_col))
        d.polygon([(0, 1920), (1080, 1920), (920, 1320), (160, 1320)], fill=floor_col)
        d.rectangle((180, 360, 900, 1320), fill=tuple(min(255, c + 10) for c in wall_col), outline=(15, 18, 22), width=6)
        d.rectangle((370, 520, 710, 1320), fill=accent_col, outline=(15, 18, 22), width=8)
        img.save(path)


def bootstrap_library() -> None:
    """Ensure all 2D & 3D library assets exist on disk (skip existing for fast startup)."""
    _ensure_dirs()
    if not (CHAR_2D_DIR / "heads" / "head_cream.png").exists():
        _draw_starter_heads()
    if not (CHAR_2D_DIR / "expressions" / "neutral.png").exists():
        for expr in EXPRESSIONS_LIST:
            _draw_expression(expr, CHAR_2D_DIR / "expressions" / f"{expr}.png")
    if not (CHAR_2D_DIR / "hair" / "dark_swoop.png").exists():
        _draw_starter_hair()
    if not (CHAR_2D_DIR / "poses" / "idle.png").exists():
        _draw_starter_poses()
    if not (CHAR_2D_DIR / "outfits" / "office_shirt.png").exists():
        _draw_starter_outfits()
    if not (CHAR_2D_DIR / "props" / "none.png").exists():
        _draw_starter_props()
    _draw_starter_3d_previews()


def get_library_manifest() -> Dict[str, object]:
    """Return all available assets grouped by category for the Studio UI."""
    bootstrap_library()

    def _list_pngs(folder: Path, url_prefix: str) -> List[Dict[str, str]]:
        items = []
        for f in sorted(folder.glob("*.png")):
            items.append({"id": f.stem, "name": f.stem.replace("_", " ").title(), "url": f"{url_prefix}/{f.name}"})
        return items

    scenes = []
    for meta in SCENES_3D_CATALOG:
        scenes.append({**meta, "url": f"/media/assets/scenes_3d/{meta['id']}.png"})

    bgm_list = [
        {
            "id": b["id"],
            "name": b["name"],
            "url": f"/media/stickman-audio/{b['file']}" if b["file"] else "",
            "available": (b["id"] == "none" or resolve_bgm_path(b["id"]) is not None),
        }
        for b in CURATED_BGM
    ]

    sfx_list = [
        {
            "id": s["id"],
            "name": s["name"],
            "url": f"/media/stickman-audio/{s['file']}",
            "available": (STICKMAN_AUDIO_DIR / s["file"]).exists(),
        }
        for s in CURATED_SFX
    ]

    return {
        "heroes": _list_pngs(CHAR_2D_DIR / "heroes", "/media/assets/char_2d/heroes"),
        "heads": _list_pngs(CHAR_2D_DIR / "heads", "/media/assets/char_2d/heads"),
        "expressions": _list_pngs(CHAR_2D_DIR / "expressions", "/media/assets/char_2d/expressions"),
        "hair": _list_pngs(CHAR_2D_DIR / "hair", "/media/assets/char_2d/hair"),
        "poses": _list_pngs(CHAR_2D_DIR / "poses", "/media/assets/char_2d/poses"),
        "outfits": _list_pngs(CHAR_2D_DIR / "outfits", "/media/assets/char_2d/outfits"),
        "props": _list_pngs(CHAR_2D_DIR / "props", "/media/assets/char_2d/props"),
        "scenes_3d": scenes,
        "bgm": bgm_list,
        "sfx": sfx_list,
    }
