use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Settings;
use crate::library::resolve_sfx_path;

pub fn resolve_ffmpeg_executable(settings: &Settings) -> Result<String, String> {
    if !settings.ffmpeg_path.is_empty() {
        if let Ok(output) = Command::new(&settings.ffmpeg_path).arg("-version").output() {
            if output.status.success() {
                return Ok(settings.ffmpeg_path.clone());
            }
        }
    }

    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let winget_pkgs = PathBuf::from(local_app)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
        if winget_pkgs.exists() {
            if let Some(found) = find_exe_recursive(&winget_pkgs, "ffmpeg.exe") {
                return Ok(found.to_string_lossy().to_string());
            }
        }
    }

    for candidate in [
        r"C:\ffmpeg\bin\ffmpeg.exe",
        r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
    ] {
        if Path::new(candidate).exists() {
            return Ok(candidate.to_string());
        }
    }

    Err("FFmpeg não encontrado. Instale com: winget install Gyan.FFmpeg".to_string())
}

fn find_exe_recursive(dir: &Path, target: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_exe_recursive(&path, target) {
                return Some(found);
            }
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(target))
            .unwrap_or(false)
        {
            return Some(path);
        }
    }
    None
}

pub fn concat_wav_files(wav_paths: &[PathBuf], output_wav: &Path) -> Result<f64, String> {
    let valid: Vec<&PathBuf> = wav_paths.iter().filter(|p| p.exists()).collect();
    if valid.is_empty() {
        return Ok(0.0);
    }
    if let Some(parent) = output_wav.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let first = hound::WavReader::open(valid[0]).map_err(|e| e.to_string())?;
    let spec = first.spec();
    drop(first);

    let mut writer = hound::WavWriter::create(output_wav, spec).map_err(|e| e.to_string())?;
    let mut total_samples: u64 = 0;

    for wp in valid {
        let mut reader = hound::WavReader::open(wp).map_err(|e| e.to_string())?;
        for sample in reader.samples::<i16>() {
            let s = sample.map_err(|e| e.to_string())?;
            writer.write_sample(s).map_err(|e| e.to_string())?;
            total_samples += 1;
        }
    }
    writer.finalize().map_err(|e| e.to_string())?;

    let frames = total_samples as f64 / spec.channels.max(1) as f64;
    let duration = (frames / spec.sample_rate.max(1) as f64 * 1000.0).round() / 1000.0;
    Ok(duration)
}

pub fn assemble_mp4(
    settings: &Settings,
    frames_dir: &Path,
    master_audio_wav: Option<&Path>,
    output_mp4: &Path,
    fps: u32,
    bgm_path: Option<&Path>,
    scene_durations: &[f64],
) -> Result<PathBuf, String> {
    let ffmpeg = resolve_ffmpeg_executable(settings)?;
    if let Some(parent) = output_mp4.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let pattern = frames_dir.join("frame_%06d.jpg");
    let mut cmd = Command::new(&ffmpeg);
    cmd.args([
        "-y",
        "-framerate",
        &fps.to_string(),
        "-i",
        &pattern.to_string_lossy(),
    ]);

    let has_narration = master_audio_wav.map(|p| p.exists()).unwrap_or(false);
    let has_bgm = bgm_path.map(|p| p.exists()).unwrap_or(false);
    let whoosh_path = resolve_sfx_path(settings, "sfx-whoosh");

    let mut audio_inputs: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut input_idx: usize = 1;

    if has_narration {
        if let Some(wav) = master_audio_wav {
            cmd.args(["-i", &wav.to_string_lossy()]);
            audio_inputs.push(format!("[{input_idx}:a]volume=1.0[voice]"));
            labels.push("voice".to_string());
            input_idx += 1;
        }
    }

    if has_bgm {
        if let Some(bgm) = bgm_path {
            cmd.args(["-stream_loop", "-1", "-i", &bgm.to_string_lossy()]);
            audio_inputs.push(format!("[{input_idx}:a]volume=0.13[bgm]"));
            labels.push("bgm".to_string());
            input_idx += 1;
        }
    }

    if let Some(ref whoosh) = whoosh_path {
        if scene_durations.len() > 1 && has_narration {
            let mut t_acc = 0.0;
            for (idx_cut, dur) in scene_durations[..scene_durations.len() - 1].iter().enumerate() {
                t_acc += dur;
                if idx_cut % 2 == 0 {
                    let delay_ms = ((t_acc * 1000.0) as i64 - 80).max(0);
                    cmd.args(["-i", &whoosh.to_string_lossy()]);
                    let lbl = format!("sfx{input_idx}");
                    audio_inputs.push(format!(
                        "[{input_idx}:a]volume=0.22,adelay={delay_ms}|{delay_ms}[{lbl}]"
                    ));
                    labels.push(lbl);
                    input_idx += 1;
                }
            }
        }
    }

    if !audio_inputs.is_empty() {
        if labels.len() == 1 {
            cmd.args(["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "192k", "-shortest"]);
        } else {
            let mix_in: String = labels.iter().map(|l| format!("[{l}]")).collect();
            let filter_str = format!(
                "{};{mix_in}amix=inputs={}:duration=first:dropout_transition=2[aout]",
                audio_inputs.join(";"),
                labels.len()
            );
            cmd.args([
                "-filter_complex",
                &filter_str,
                "-map",
                "0:v",
                "-map",
                "[aout]",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-shortest",
            ]);
        }
    }

    cmd.args([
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
        &output_mp4.to_string_lossy(),
    ]);

    let output = cmd.output().map_err(|e| format!("Falha ao executar FFmpeg: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = stderr.chars().rev().take(400).collect::<String>().chars().rev().collect();
        return Err(format!("FFmpeg falhou: {tail}"));
    }

    Ok(output_mp4.to_path_buf())
}
