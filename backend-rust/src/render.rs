use image::{imageops, DynamicImage, ImageFormat, RgbaImage};
use std::path::{Path, PathBuf};

use crate::config::Settings;
use crate::curves::{evaluate_curve, get_preset_points};
use crate::db::SceneRecord;

pub const FPS: f64 = 30.0;

struct PreparedScene {
    scene_3d_id: String,
    char_dir: String,
    hero_file: String,
    n_frames: usize,
    frame_offset: usize,
    eased: Vec<f64>,
}

fn load_rgba(path: &Path) -> Option<RgbaImage> {
    if path.exists() {
        image::open(path).ok().map(|img| img.to_rgba8())
    } else {
        None
    }
}

fn resolve_hero_sprite(char_2d_dir: &Path, sc: &SceneRecord) -> Option<PathBuf> {
    let heroes_dir = char_2d_dir.join("heroes");
    let prop = sc.char_prop.as_str();
    let pose = sc.char_pose.as_str();
    let expr = sc.char_expression.as_str();

    if prop == "vip_voucher" && heroes_dir.join("hero_vip.png").exists() {
        return Some(heroes_dir.join("hero_vip.png"));
    }
    if prop == "bible_book" && heroes_dir.join("hero_bible.png").exists() {
        return Some(heroes_dir.join("hero_bible.png"));
    }
    if (pose == "workout" || prop == "dumbbell") && heroes_dir.join("hero_workout.png").exists() {
        return Some(heroes_dir.join("hero_workout.png"));
    }
    if (matches!(pose, "celebrating" | "pointing") || matches!(expr, "excited" | "laughing" | "wink"))
        && heroes_dir.join("hero_celebrating.png").exists()
    {
        return Some(heroes_dir.join("hero_celebrating.png"));
    }
    if (prop == "smartphone" || matches!(expr, "surprised" | "shocked" | "suspicious" | "confused"))
        && heroes_dir.join("hero_surprised.png").exists()
    {
        return Some(heroes_dir.join("hero_surprised.png"));
    }
    if heroes_dir.join("hero_vip.png").exists() {
        return Some(heroes_dir.join("hero_vip.png"));
    }
    None
}

pub fn assemble_character_rgba(
    char_2d_dir: &Path,
    head_id: &str,
    expression_id: &str,
    hair_id: &str,
    outfit_id: &str,
    prop_id: &str,
    pose_id: &str,
) -> RgbaImage {
    let mut canvas = RgbaImage::new(512, 512);
    let layers = [
        char_2d_dir.join("poses").join(format!("{pose_id}.png")),
        char_2d_dir.join("outfits").join(format!("{outfit_id}.png")),
        char_2d_dir.join("heads").join(format!("{head_id}.png")),
        char_2d_dir.join("expressions").join(format!("{expression_id}.png")),
        char_2d_dir.join("hair").join(format!("{hair_id}.png")),
        char_2d_dir.join("props").join(format!("{prop_id}.png")),
    ];
    for lp in layers {
        if let Some(layer) = load_rgba(&lp) {
            imageops::overlay(&mut canvas, &layer, 0, 0);
        }
    }
    canvas
}

fn prepare_char_sequence(
    char_2d_dir: &Path,
    sc: &SceneRecord,
    char_seq_dir: &Path,
    total_frames: usize,
    frame_offset: usize,
) -> Vec<f64> {
    let _ = std::fs::create_dir_all(char_seq_dir);
    let pose_img = load_rgba(&char_2d_dir.join("poses").join(format!("{}.png", sc.char_pose)));
    let outfit_img = load_rgba(&char_2d_dir.join("outfits").join(format!("{}.png", sc.char_outfit)));
    let head_img = load_rgba(&char_2d_dir.join("heads").join(format!("{}.png", sc.char_head)));
    let expr_img = load_rgba(&char_2d_dir.join("expressions").join(format!("{}.png", sc.char_expression)));
    let blink_img = load_rgba(&char_2d_dir.join("expressions").join("blink.png"));
    let hair_img = load_rgba(&char_2d_dir.join("hair").join(format!("{}.png", sc.char_hair)));
    let prop_img = if sc.char_prop != "none" {
        load_rgba(&char_2d_dir.join("props").join(format!("{}.png", sc.char_prop)))
    } else {
        None
    };

    let preset = get_preset_points(&sc.curve_preset);
    let mut eased_values = Vec::with_capacity(total_frames);

    for i in 0..total_frames {
        let global_f = frame_offset + i;
        let t = i as f64 / (total_frames.saturating_sub(1).max(1)) as f64;
        let (eased, _) = evaluate_curve(t, preset.p1x, preset.p1y, preset.p2x, preset.p2y);
        eased_values.push((eased * 100000.0).round() / 100000.0);

        let mut char_canvas = RgbaImage::new(512, 512);
        if let Some(ref p) = pose_img {
            imageops::overlay(&mut char_canvas, p, 0, 0);
        }
        if let Some(ref o) = outfit_img {
            imageops::overlay(&mut char_canvas, o, 0, 0);
        }

        let phase = global_f as f64 * 0.22;
        let bob_y = (3.5 * (phase * 1.8).sin()).round() as i64;
        if let Some(ref h) = head_img {
            imageops::overlay(&mut char_canvas, h, 0, bob_y);
        }
        let is_blinking = matches!(global_f % 54, 51..=53) && blink_img.is_some();
        let active_expr = if is_blinking { &blink_img } else { &expr_img };
        if let Some(ref ex) = active_expr {
            imageops::overlay(&mut char_canvas, ex, 0, bob_y);
        }
        if let Some(ref hr) = hair_img {
            imageops::overlay(&mut char_canvas, hr, 0, bob_y);
        }
        if let Some(ref pr) = prop_img {
            imageops::overlay(&mut char_canvas, pr, 0, 0);
        }

        let out_file = char_seq_dir.join(format!("char_{i:04}.png"));
        let _ = DynamicImage::ImageRgba8(char_canvas).save_with_format(out_file, ImageFormat::Png);
    }
    eased_values
}

pub fn render_project_frames(
    settings: &Settings,
    scenes: &[SceneRecord],
    output_frames_dir: &Path,
    project_id: i64,
    width: u32,
    height: u32,
) -> Result<usize, String> {
    std::fs::create_dir_all(output_frames_dir).map_err(|e| e.to_string())?;
    let char_2d_dir = settings.storage_dir.join("assets").join("char_2d");
    let work_dir = settings.storage_dir.join("temp").join(format!("render_job_{project_id}"));
    std::fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    let mut prepared_scenes = Vec::with_capacity(scenes.len());
    let mut frame_offset: usize = 0;

    for (idx, sc) in scenes.iter().enumerate() {
        let dur = sc.duration_seconds.max(0.8);
        let n_frames = (dur * FPS).round().max(1.0) as usize;
        let hero_sprite = resolve_hero_sprite(&char_2d_dir, sc);

        let (char_dir, hero_file, eased) = if let Some(hero) = hero_sprite {
            let preset = get_preset_points(&sc.curve_preset);
            let eased: Vec<f64> = (0..n_frames)
                .map(|i| {
                    let t = i as f64 / (n_frames.saturating_sub(1).max(1)) as f64;
                    let (v, _) = evaluate_curve(t, preset.p1x, preset.p1y, preset.p2x, preset.p2y);
                    (v * 100000.0).round() / 100000.0
                })
                .collect();
            (
                hero.parent().unwrap_or(&char_2d_dir).to_path_buf(),
                hero.to_string_lossy().replace('\\', "/"),
                eased,
            )
        } else {
            let cdir = work_dir.join(format!("scene_{idx}_chars"));
            let eased = prepare_char_sequence(&char_2d_dir, sc, &cdir, n_frames, frame_offset);
            (cdir, String::new(), eased)
        };

        prepared_scenes.push(PreparedScene {
            scene_3d_id: sc.scene_3d_id.clone(),
            char_dir: char_dir.to_string_lossy().replace('\\', "/"),
            hero_file,
            n_frames,
            frame_offset,
            eased,
        });
        frame_offset += n_frames;
    }

    // Pure-Rust 2D-over-3D-backdrop composition (CPU, supports 9:16 and 16:9)
    let scenes_3d_dir = settings.storage_dir.join("assets").join("scenes_3d");
    let sprite_size = ((height.min(width) as f64) * 0.62).round() as u32;
    let sprite_x = ((width as i64) - (sprite_size as i64)) / 2;
    let sprite_y = ((height as f64) * 0.42).round() as i64;

    for sc in &prepared_scenes {
        let bg_path = scenes_3d_dir.join(format!("{}.png", sc.scene_3d_id));
        let bg = load_rgba(&bg_path)
            .map(|img| imageops::resize(&img, width, height, imageops::FilterType::Triangle))
            .unwrap_or_else(|| RgbaImage::from_pixel(width, height, image::Rgba([20, 26, 36, 255])));

        let hero_opt = if !sc.hero_file.is_empty() {
            load_rgba(Path::new(&sc.hero_file))
        } else {
            None
        };

        for i in 0..sc.n_frames {
            let mut frame = bg.clone();
            let sprite_opt = hero_opt.clone().or_else(|| {
                load_rgba(&Path::new(&sc.char_dir).join(format!("char_{i:04}.png")))
            });
            if let Some(sp) = sprite_opt {
                let scaled = imageops::resize(&sp, sprite_size, sprite_size, imageops::FilterType::Triangle);
                let bob = (sc.eased[i] * -24.0).round() as i64;
                imageops::overlay(&mut frame, &scaled, sprite_x, sprite_y + bob);
            }
            let fpath = output_frames_dir.join(format!("frame_{:06}.jpg", sc.frame_offset + i));
            let _ = DynamicImage::ImageRgba8(frame).to_rgb8().save(fpath);
        }
    }

    Ok(frame_offset)
}
