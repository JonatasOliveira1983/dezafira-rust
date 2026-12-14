use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Settings;
use crate::db::{ProjectRecord, TimelineClipRecord};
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

fn escape_drawtext(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "\u{2019}")
        .replace('%', "\\%")
        .replace('\n', " ")
        .replace('\r', "")
}

pub fn resolve_clip_local_path(settings: &Settings, source_path: &str, source_url: &str) -> Option<PathBuf> {
    if !source_path.trim().is_empty() {
        let p = PathBuf::from(source_path.trim());
        if p.exists() {
            return Some(p);
        }
    }
    if let Some(rel) = source_url.trim().strip_prefix("/media/") {
        let p = settings.storage_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn render_timeline_mp4(
    settings: &Settings,
    project: &ProjectRecord,
    clips: &[TimelineClipRecord],
    output_mp4: &Path,
) -> Result<(PathBuf, f64), String> {
    let ffmpeg = resolve_ffmpeg_executable(settings)?;
    if let Some(parent) = output_mp4.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let (w, h) = if project.aspect_ratio.trim() == "16:9" {
        (1920u32, 1080u32)
    } else {
        (1080u32, 1920u32)
    };

    let work_dir = settings
        .storage_dir
        .join("temp")
        .join(format!("timeline_render_{}", project.id));
    let _ = std::fs::remove_dir_all(&work_dir);
    std::fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    let mut video_clips: Vec<&TimelineClipRecord> =
        clips.iter().filter(|c| c.track == "video").collect();
    video_clips.sort_by_key(|c| (c.start_ms, c.id));

    let font_spec = if Path::new(r"C:\Windows\Fonts\arial.ttf").exists() {
        "fontfile='C\\:/Windows/Fonts/arial.ttf':"
    } else {
        ""
    };
    let title_fontsize = if w > h { 54 } else { 46 };

    let mut seg_paths: Vec<PathBuf> = Vec::new();
    let mut total_video_ms: i64 = 0;

    if video_clips.is_empty() {
        let seg = work_dir.join("seg_000.mp4");
        let safe_title = escape_drawtext(&project.title);
        let vf = format!(
            "drawtext={font_spec}text='{safe_title}':fontcolor=white:fontsize={title_fontsize}:x=(w-text_w)/2:y=(h-text_h)/2,format=yuv420p"
        );
        let out = Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                &format!("color=c=#111827:s={w}x{h}:r=30:d=3"),
                "-vf",
                &vf,
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "20",
                &seg.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("Falha ao gerar clipe base FFmpeg: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "FFmpeg falhou no clipe base: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        seg_paths.push(seg);
        total_video_ms = 3000;
    } else {
        for (idx, vc) in video_clips.iter().enumerate() {
            let seg = work_dir.join(format!("seg_{idx:03}.mp4"));
            let dur_ms = vc.duration_ms.max(300);
            let dur_s = (dur_ms as f64) / 1000.0;
            total_video_ms += dur_ms;

            let local_opt = resolve_clip_local_path(settings, &vc.source_path, &vc.source_url);
            let ext = local_opt
                .as_ref()
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();

            let status_res = if let Some(ref local_path) = local_opt {
                if matches!(ext.as_str(), "mp4" | "mov" | "webm" | "mkv") {
                    let vf = format!(
                        "scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},fps=30,format=yuv420p"
                    );
                    Command::new(&ffmpeg)
                        .args([
                            "-y",
                            "-stream_loop",
                            "-1",
                            "-t",
                            &format!("{dur_s:.3}"),
                            "-i",
                            &local_path.to_string_lossy(),
                            "-vf",
                            &vf,
                            "-an",
                            "-c:v",
                            "libx264",
                            "-preset",
                            "fast",
                            "-crf",
                            "20",
                            &seg.to_string_lossy(),
                        ])
                        .output()
                } else {
                    let vf = format!(
                        "scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},fps=30,format=yuv420p"
                    );
                    Command::new(&ffmpeg)
                        .args([
                            "-y",
                            "-loop",
                            "1",
                            "-t",
                            &format!("{dur_s:.3}"),
                            "-i",
                            &local_path.to_string_lossy(),
                            "-vf",
                            &vf,
                            "-an",
                            "-c:v",
                            "libx264",
                            "-preset",
                            "fast",
                            "-crf",
                            "20",
                            &seg.to_string_lossy(),
                        ])
                        .output()
                }
            } else {
                let safe_label = escape_drawtext(&vc.label);
                let vf = format!(
                    "drawtext={font_spec}text='{safe_label}':fontcolor=white:fontsize={title_fontsize}:x=(w-text_w)/2:y=(h-text_h)/2,format=yuv420p"
                );
                Command::new(&ffmpeg)
                    .args([
                        "-y",
                        "-f",
                        "lavfi",
                        "-i",
                        &format!("color=c=#141a24:s={w}x{h}:r=30:d={dur_s:.3}"),
                        "-vf",
                        &vf,
                        "-c:v",
                        "libx264",
                        "-preset",
                        "fast",
                        "-crf",
                        "20",
                        &seg.to_string_lossy(),
                    ])
                    .output()
            };

            let out = status_res.map_err(|e| format!("Falha ao executar FFmpeg no segmento {idx}: {e}"))?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                return Err(format!("FFmpeg falhou no segmento {idx}: {stderr}"));
            }
            seg_paths.push(seg);
        }
    }

    let concat_txt = work_dir.join("concat.txt");
    let concat_body: String = seg_paths
        .iter()
        .map(|p| format!("file '{}'\n", p.to_string_lossy().replace('\\', "/")))
        .collect();
    std::fs::write(&concat_txt, concat_body).map_err(|e| e.to_string())?;

    let video_track = work_dir.join("video_track.mp4");
    let concat_out = Command::new(&ffmpeg)
        .args([
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &concat_txt.to_string_lossy(),
            "-c",
            "copy",
            &video_track.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("Falha ao concatenar faixas de vídeo: {e}"))?;
    if !concat_out.status.success() {
        return Err(format!(
            "FFmpeg concat falhou: {}",
            String::from_utf8_lossy(&concat_out.stderr)
        ));
    }

    let total_dur_s = ((total_video_ms.max(500)) as f64) / 1000.0;

    // Captions overlay filters
    let mut cap_clips: Vec<&TimelineClipRecord> =
        clips.iter().filter(|c| c.track == "captions").collect();
    cap_clips.sort_by_key(|c| (c.start_ms, c.id));
    let cap_fontsize = if w > h { 42 } else { 44 };
    let cap_y = if w > h { "h*0.84" } else { "h*0.78" };
    let mut cap_filters: Vec<String> = Vec::new();
    for cc in cap_clips {
        let txt = escape_drawtext(&cc.label);
        if txt.is_empty() {
            continue;
        }
        let t0 = (cc.start_ms.max(0) as f64) / 1000.0;
        let t1 = ((cc.start_ms + cc.duration_ms.max(250)) as f64) / 1000.0;
        cap_filters.push(format!(
            "drawtext={font_spec}text='{txt}':fontcolor=white:fontsize={cap_fontsize}:box=1:boxcolor=black@0.65:boxborderw=14:x=(w-text_w)/2:y={cap_y}:enable='between(t,{t0:.3},{t1:.3})'"
        ));
    }

    let mut cmd = Command::new(&ffmpeg);
    cmd.args(["-y", "-i", &video_track.to_string_lossy()]);
    cmd.args([
        "-f",
        "lavfi",
        "-t",
        &format!("{total_dur_s:.3}"),
        "-i",
        "anullsrc=r=44100:cl=stereo",
    ]);

    let mut audio_filters: Vec<String> = vec!["[1:a]volume=0.0[abase]".to_string()];
    let mut mix_labels: Vec<String> = vec!["abase".to_string()];
    let mut input_idx: usize = 2;

    for ac in clips
        .iter()
        .filter(|c| matches!(c.track.as_str(), "tts" | "sfx" | "music"))
    {
        let Some(local_audio) = resolve_clip_local_path(settings, &ac.source_path, &ac.source_url) else {
            continue;
        };
        if ac.track == "music" {
            cmd.args([
                "-stream_loop",
                "-1",
                "-t",
                &format!("{total_dur_s:.3}"),
                "-i",
                &local_audio.to_string_lossy(),
            ]);
        } else {
            cmd.args(["-i", &local_audio.to_string_lossy()]);
        }
        let vol = ac.volume.clamp(0.0, 2.0);
        let delay = ac.start_ms.max(0);
        let lbl = format!("a{input_idx}");
        audio_filters.push(format!(
            "[{input_idx}:a]aresample=44100,aformat=channel_layouts=stereo,volume={vol:.2},adelay={delay}|{delay}[{lbl}]"
        ));
        mix_labels.push(lbl);
        input_idx += 1;
    }

    let mut filter_parts: Vec<String> = Vec::new();
    let v_map = if cap_filters.is_empty() {
        "0:v".to_string()
    } else {
        filter_parts.push(format!("[0:v]{}[vout]", cap_filters.join(",")));
        "[vout]".to_string()
    };

    filter_parts.extend(audio_filters);
    let mix_in: String = mix_labels.iter().map(|l| format!("[{l}]")).collect();
    filter_parts.push(format!(
        "{mix_in}amix=inputs={}:duration=first:normalize=0[aout]",
        mix_labels.len()
    ));

    cmd.args([
        "-filter_complex",
        &filter_parts.join(";"),
        "-map",
        &v_map,
        "-map",
        "[aout]",
        "-c:v",
        "libx264",
        "-preset",
        "medium",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-shortest",
        "-movflags",
        "+faststart",
        &output_mp4.to_string_lossy(),
    ]);

    let final_out = cmd
        .output()
        .map_err(|e| format!("Falha ao executar FFmpeg final da timeline: {e}"))?;
    if !final_out.status.success() {
        let stderr = String::from_utf8_lossy(&final_out.stderr);
        let tail: String = stderr.chars().rev().take(600).collect::<String>().chars().rev().collect();
        return Err(format!("FFmpeg timeline falhou: {tail}"));
    }

    let _ = std::fs::remove_dir_all(&work_dir);
    Ok((output_mp4.to_path_buf(), (total_dur_s * 100.0).round() / 100.0))
}
