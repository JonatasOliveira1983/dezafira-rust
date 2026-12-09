use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::config::Settings;

pub const EXPRESSIONS_LIST: &[&str] = &[
    "neutral", "happy", "surprised", "shocked", "angry_shout", "angry_tooth",
    "angry_wince", "blink", "bored", "cool_shades", "creepy_stare", "crying",
    "smirk", "confused", "laughing", "sad", "panic", "suspicious", "proud",
    "exhausted", "wink", "scheming", "dizzy", "deadpan", "excited", "terrified",
];

#[derive(Clone, Debug, Serialize)]
pub struct Scene3dMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub palette: &'static str,
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AssetItem {
    pub id: String,
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AudioItem {
    pub id: String,
    pub name: String,
    pub url: String,
    pub available: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LibraryManifest {
    pub heroes: Vec<AssetItem>,
    pub heads: Vec<AssetItem>,
    pub expressions: Vec<AssetItem>,
    pub hair: Vec<AssetItem>,
    pub poses: Vec<AssetItem>,
    pub outfits: Vec<AssetItem>,
    pub props: Vec<AssetItem>,
    pub scenes_3d: Vec<Scene3dMeta>,
    pub bgm: Vec<AudioItem>,
    pub sfx: Vec<AudioItem>,
}

pub const SCENES_3D_META: &[(&str, &str, &str, &str)] = &[
    ("office_coffee_3d", "Escritório & Copa do Café (3D EEVEE)", "Paredes verde-tijolo, porta azul, mesa com monitor e máquina de café.", "#2d4c3e"),
    ("corporate_hall_3d", "Corredor Corporativo (3D EEVEE)", "Corredor iluminado com portas, rodapé, luminárias e piso reflexivo.", "#25364a"),
    ("city_street_3d", "Rua Urbana Noturna (3D EEVEE)", "Calçada, postes de luz quente, prédios estilizados e asfalto PBR.", "#1b2234"),
    ("courtroom_3d", "Tribunal / Sala de Audiência (3D EEVEE)", "Bancada de madeira escura, pilares e iluminação dramática.", "#3d291e"),
    ("home_living_3d", "Quarto / Sala Aconchegante (3D EEVEE)", "Ambiente doméstico quente com janela, feixe de luz e estante.", "#3e3226"),
    ("sanctuary_light_3d", "Altar / Luz Dourada (3D EEVEE)", "Cenário inspiracional com colunas, janela alta e luz dourada.", "#2a251c"),
];

pub const CURATED_BGM: &[(&str, &str, &str)] = &[
    ("none", "Sem música de fundo", ""),
    ("bgm-carefree", "Carefree (Positivo / Leve)", "music/bgm-carefree.mp3"),
    ("bgm-morning", "Morning (Calmo / Devocional)", "music/bgm-morning.mp3"),
    ("bgm-getting-it-done", "Getting It Done (Ritmo / App)", "music/bgm-getting-it-done.mp3"),
    ("bgm-cipher", "Cipher (Tecnologia / Explicação)", "music/bgm-cipher.mp3"),
    ("bgm-easy-lemon", "Easy Lemon (Narração Suave)", "music/bgm-easy-lemon.mp3"),
    ("bgm-investigations", "Investigations (Curiosidade / Mistério)", "music/bgm-investigations.mp3"),
];

pub const CURATED_SFX: &[(&str, &str, &str)] = &[
    ("sfx-whoosh", "Whoosh Transição", "artisticdude-swishes/swish-1.wav"),
    ("sfx-swish-fast", "Swish Rápido", "artisticdude-swishes/swish-5.wav"),
    ("sfx-boing", "Boing Cartoon", "aeva-boing/boing.flac"),
    ("sfx-bounce", "Cartoon Bounce", "bf-cartoon-bounce/BounceYoFrankie.flac"),
    ("sfx-pop", "Bubble Pop", "rubberduck-water-40/bubble_01.ogg"),
    ("sfx-bell", "Impacto Sino", "kenney-impact/impactBell_heavy_000.ogg"),
    ("sfx-powerup", "PowerUp Digital", "kenney-digital/powerUp1.ogg"),
    ("sfx-applause", "Aplausos", "expl0it3r-applause/applause-clapping-church-crowd-immersive.wav"),
];

pub fn stickman_audio_dir(settings: &Settings) -> PathBuf {
    settings
        .root_dir
        .join("tools")
        .join("stickman-video-director")
        .join("skills")
        .join("directing-stickman-videos")
        .join("assets")
        .join("b-audio-library")
        .join("audio")
}

pub fn ensure_storage_dirs(settings: &Settings) {
    let char_2d = settings.storage_dir.join("assets").join("char_2d");
    for sub in ["heads", "expressions", "hair", "outfits", "poses", "props", "heroes"] {
        let _ = std::fs::create_dir_all(char_2d.join(sub));
    }
    let _ = std::fs::create_dir_all(settings.storage_dir.join("assets").join("scenes_3d"));
    let _ = std::fs::create_dir_all(settings.storage_dir.join("assets").join("textures"));
    let _ = std::fs::create_dir_all(settings.storage_dir.join("renders"));
    let _ = std::fs::create_dir_all(settings.storage_dir.join("audio"));
    let _ = std::fs::create_dir_all(settings.storage_dir.join("temp"));
}

pub fn resolve_bgm_path(settings: &Settings, bgm_id: &str) -> Option<PathBuf> {
    if bgm_id.is_empty() || bgm_id == "none" {
        return None;
    }
    let audio_dir = stickman_audio_dir(settings);
    for (id, _, rel_file) in CURATED_BGM {
        if *id == bgm_id && !rel_file.is_empty() {
            let candidate = audio_dir.join(rel_file);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn resolve_sfx_path(settings: &Settings, sfx_id: &str) -> Option<PathBuf> {
    let audio_dir = stickman_audio_dir(settings);
    for (id, _, rel_file) in CURATED_SFX {
        if *id == sfx_id && !rel_file.is_empty() {
            let candidate = audio_dir.join(rel_file);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn title_case_stem(stem: &str) -> String {
    stem.replace('_', " ")
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn list_pngs(folder: &Path, url_prefix: &str) -> Vec<AssetItem> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(folder) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
            .collect(),
        Err(_) => Vec::new(),
    };
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let fname = p.file_name()?.to_str()?.to_string();
            let stem = p.file_stem()?.to_str()?.to_string();
            Some(AssetItem {
                id: stem.clone(),
                name: title_case_stem(&stem),
                url: format!("{url_prefix}/{fname}"),
            })
        })
        .collect()
}

pub fn get_library_manifest(settings: &Settings) -> LibraryManifest {
    ensure_storage_dirs(settings);
    let char_2d = settings.storage_dir.join("assets").join("char_2d");
    let audio_dir = stickman_audio_dir(settings);

    let scenes_3d = SCENES_3D_META
        .iter()
        .map(|(id, name, desc, palette)| Scene3dMeta {
            id,
            name,
            description: desc,
            palette,
            url: format!("/media/assets/scenes_3d/{id}.png"),
        })
        .collect();

    let bgm = CURATED_BGM
        .iter()
        .map(|(id, name, file)| AudioItem {
            id: (*id).to_string(),
            name: (*name).to_string(),
            url: if file.is_empty() {
                String::new()
            } else {
                format!("/media/stickman-audio/{file}")
            },
            available: *id == "none" || resolve_bgm_path(settings, id).is_some(),
        })
        .collect();

    let sfx = CURATED_SFX
        .iter()
        .map(|(id, name, file)| AudioItem {
            id: (*id).to_string(),
            name: (*name).to_string(),
            url: format!("/media/stickman-audio/{file}"),
            available: audio_dir.join(file).exists(),
        })
        .collect();

    LibraryManifest {
        heroes: list_pngs(&char_2d.join("heroes"), "/media/assets/char_2d/heroes"),
        heads: list_pngs(&char_2d.join("heads"), "/media/assets/char_2d/heads"),
        expressions: list_pngs(&char_2d.join("expressions"), "/media/assets/char_2d/expressions"),
        hair: list_pngs(&char_2d.join("hair"), "/media/assets/char_2d/hair"),
        poses: list_pngs(&char_2d.join("poses"), "/media/assets/char_2d/poses"),
        outfits: list_pngs(&char_2d.join("outfits"), "/media/assets/char_2d/outfits"),
        props: list_pngs(&char_2d.join("props"), "/media/assets/char_2d/props"),
        scenes_3d,
        bgm,
        sfx,
    }
}
