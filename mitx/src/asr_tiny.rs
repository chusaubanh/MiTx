//! Bộ gỡ băng tiếng Việt thuần Rust dựa trên `dkaraush/tinyasr` (INT4 Zipformer, ~35 MB).
//! Không cần Python, không cần GPU; tự động tải model lần đầu về `data/models/tinyasr/`.

use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const HF_MODELS_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

fn hide_console(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn file_ready(path: &Path) -> bool {
    path.is_file() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false)
}

fn download_and_gunzip(
    url: &str,
    dest: &Path,
    progress_msg: &str,
    progress_pct: u64,
    on_progress: &mut dyn FnMut(u64, &str),
) -> Result<(), String> {
    if file_ready(dest) {
        return Ok(());
    }
    on_progress(progress_pct, progress_msg);

    let tmp_gz = dest.with_extension("gz.tmp");
    let tmp_out = dest.with_extension("part.tmp");
    let _ = fs::remove_file(&tmp_gz);
    let _ = fs::remove_file(&tmp_out);

    let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    cmd.args(["-fsSL", "-o"])
        .arg(&tmp_gz)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let output = hide_console(&mut cmd)
        .output()
        .map_err(|e| format!("curl failed to start: {e}"))?;

    if !output.status.success() {
        let _ = fs::remove_file(&tmp_gz);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("curl download failed ({url}): {}", stderr.trim()));
    }

    on_progress(progress_pct + 1, "Đang giải nén model TinyASR...");

    let gz_file = File::open(&tmp_gz).map_err(|e| format!("cannot open downloaded gz: {e}"))?;
    let mut decoder = GzDecoder::new(gz_file);
    let mut out_file = File::create(&tmp_out).map_err(|e| format!("cannot create model tmp: {e}"))?;
    let copy_res = io::copy(&mut decoder, &mut out_file).and_then(|_| out_file.flush());
    drop(out_file);
    drop(decoder);
    let _ = fs::remove_file(&tmp_gz);

    if let Err(e) = copy_res {
        let _ = fs::remove_file(&tmp_out);
        return Err(format!("gunzip failed: {e}"));
    }

    if !file_ready(&tmp_out) {
        let _ = fs::remove_file(&tmp_out);
        return Err("decompressed model file is empty".to_string());
    }

    fs::rename(&tmp_out, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp_out);
        format!("cannot finalize model file: {e}")
    })?;
    Ok(())
}

/// Đảm bảo các file model TinyASR đã sẵn sàng trên máy; tự động tải lần đầu nếu thiếu.
pub fn ensure_models(
    models_dir: &Path,
    on_progress: &mut dyn FnMut(u64, &str),
) -> Result<(PathBuf, PathBuf, Option<PathBuf>), String> {
    fs::create_dir_all(models_dir).map_err(|e| format!("cannot create models dir: {e}"))?;

    let asr_path = models_dir.join("vi.tzf");
    let vad_path = models_dir.join("silero_vad.onnx");
    let para_path = models_dir.join("tinypar.tpar");

    download_and_gunzip(
        &format!("{HF_MODELS_BASE}/vi.tzf.gz"),
        &asr_path,
        "Đang tải model tiếng Việt TinyASR (35 MB)...",
        3,
        on_progress,
    )?;

    download_and_gunzip(
        &format!("{HF_MODELS_BASE}/silero_vad.onnx.gz"),
        &vad_path,
        "Đang tải bộ tách giọng nói VAD...",
        7,
        on_progress,
    )?;

    let opt_para = match download_and_gunzip(
        &format!("{HF_MODELS_BASE}/tinypar.tpar.gz"),
        &para_path,
        "Đang tải bộ ngắt đoạn văn...",
        9,
        on_progress,
    ) {
        Ok(()) => Some(para_path),
        Err(_) => None,
    };

    Ok((asr_path, vad_path, opt_para))
}

pub fn format_timestamp(secs: f32) -> String {
    let s = if secs.is_finite() && secs > 0.0 {
        secs.floor() as u64
    } else {
        0
    };
    if s >= 3600 {
        format!("[{}:{:02}:{:02}]", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("[{:02}:{:02}]", s / 60, s % 60)
    }
}

pub fn format_words_to_transcript(pieces: &[Vec<tinyasr::Word>]) -> String {
    let mut out = String::new();
    for piece in pieces {
        if piece.is_empty() {
            continue;
        }
        let mut at_line_start = true;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str("\n\n");
        }
        for w in piece {
            let mut text = w.text.as_str();
            if text.is_empty() {
                continue;
            }
            if text.contains('\n') {
                let parts: Vec<&str> = text.split('\n').collect();
                for (i, part) in parts.iter().enumerate() {
                    if i > 0 {
                        let trimmed_len = out.trim_end_matches(' ').len();
                        out.truncate(trimmed_len);
                        if !out.is_empty() && !out.ends_with("\n\n") {
                            if out.ends_with('\n') {
                                out.push('\n');
                            } else {
                                out.push_str("\n\n");
                            }
                        }
                        at_line_start = true;
                    }
                    let seg = part.trim();
                    if !seg.is_empty() {
                        if at_line_start {
                            out.push_str(&format_timestamp(w.start));
                            out.push(' ');
                            at_line_start = false;
                        } else if !w.join || i > 0 {
                            out.push(' ');
                        }
                        out.push_str(seg);
                    }
                }
                continue;
            }

            text = text.trim();
            if text.is_empty() {
                continue;
            }
            if at_line_start {
                out.push_str(&format_timestamp(w.start));
                out.push(' ');
                at_line_start = false;
            } else if !w.join {
                out.push(' ');
            }
            out.push_str(text);
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() {
        trimmed
    } else {
        format!("{trimmed}\n")
    }
}

/// Đổi Unix epoch (UTC+7) -> chuỗi ngày `YYYY-MM-DD` (thuật toán Howard Hinnant).
pub fn today_ymd_utc7() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + 7 * 3600).div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Gỡ băng 1 file âm thanh bằng TinyASR thuần Rust và lưu kết quả vào `output_dir`.
/// Tuyệt đối không sửa, xóa hoặc đổi tên `audio_path` trong `Input/`.
pub fn transcribe_file(
    audio_path: &Path,
    output_dir: &Path,
    models_dir: &Path,
    threads: usize,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, &str),
) -> Result<PathBuf, String> {
    if !audio_path.is_file() {
        return Err("FileNotFoundError: audio file not found".to_string());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_string());
    }

    let (asr_path, vad_path, para_path) = ensure_models(models_dir, &mut on_progress)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_string());
    }

    on_progress(12, "Đang nạp model TinyASR vào bộ nhớ...");
    let asr_bytes = fs::read(&asr_path).map_err(|e| format!("Không đọc được model TinyASR: {e}"))?;
    let vad_bytes = fs::read(&vad_path).map_err(|e| format!("Không đọc được file VAD: {e}"))?;
    let mut models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| format!("Không nạp được model TinyASR: {e}"))?;
    drop(asr_bytes);
    drop(vad_bytes);
    if let Some(p) = para_path {
        if let Ok(para_bytes) = fs::read(&p) {
            let _ = models.set_para(Some(&para_bytes));
        }
    }
    models.set_threads(threads.clamp(1, 8));

    on_progress(16, "Đang đọc âm thanh...");

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(audio_path)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = hide_console(&mut cmd)
        .spawn()
        .map_err(|e| format!("ffmpeg spawn failed: {e}"))?;

    let stderr_handle = child.stderr.take().map(|mut err| {
        thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        })
    });

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "ffmpeg stdout unavailable".to_string())?;

    let mut raw_pcm = Vec::new();
    stdout
        .read_to_end(&mut raw_pcm)
        .map_err(|e| format!("ffmpeg read failed: {e}"))?;

    let ff_stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let status = child
        .wait()
        .map_err(|e| format!("ffmpeg wait failed: {e}"))?;
    if !status.success() {
        return Err(format!("ffmpeg decode failed: {}", ff_stderr.trim()));
    }

    let audio_samples: Vec<f32> = raw_pcm
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    drop(raw_pcm);

    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_string());
    }

    on_progress(20, "Đang gỡ băng TinyASR...");
    let mut tr = tinyasr::Transcription::new(&models, &audio_samples, &["vi"], tinyasr::DEFAULT_BEAM);
    let total_secs = tr.duration().max(0.001_f32);
    let mut all_pieces: Vec<Vec<tinyasr::Word>> = Vec::new();
    let mut last_pct: u64 = 20;

    while let Some(words) = tr.next() {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_string());
        }
        if !words.is_empty() {
            all_pieces.push(words);
        }
        let pos = tr.position();
        let pct = (20.0_f32 + (pos / total_secs).clamp(0.0_f32, 1.0_f32) * 74.0_f32).round() as u64;
        if pct > last_pct {
            last_pct = pct.clamp(20, 94);
            on_progress(
                last_pct,
                &format!(
                    "Đang gỡ băng TinyASR ({} / {})...",
                    format_timestamp(pos),
                    format_timestamp(total_secs)
                ),
            );
        }
    }

    on_progress(96, "Đang lưu biên bản...");
    let transcript = format_words_to_transcript(&all_pieces);

    fs::create_dir_all(output_dir).map_err(|e| format!("cannot create output dir: {e}"))?;
    let stem = audio_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let base_name = format!("{}_{}", today_ymd_utc7(), stem);
    let default_out = output_dir.join(format!("{base_name}.txt"));
    let out_path = if default_out.exists() {
        output_dir.join(format!("{base_name}_tinyasr.txt"))
    } else {
        default_out
    };
    let raw_path = out_path.with_extension("raw.txt");

    fs::write(&raw_path, &transcript).map_err(|e| format!("cannot write raw transcript: {e}"))?;
    fs::write(&out_path, &transcript).map_err(|e| format!("cannot write transcript: {e}"))?;

    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_timestamp_formats_mm_ss_and_hh_mm_ss() {
        assert_eq!(format_timestamp(0.0), "[00:00]");
        assert_eq!(format_timestamp(65.9), "[01:05]");
        assert_eq!(format_timestamp(3661.2), "[1:01:01]");
        assert_eq!(format_timestamp(-5.0), "[00:00]");
    }

    #[test]
    fn today_ymd_utc7_valid_format() {
        let s = today_ymd_utc7();
        assert_eq!(s.len(), 10);
        let bytes = s.as_bytes();
        assert_eq!(bytes[4], b'-');
        assert_eq!(bytes[7], b'-');
        assert!(bytes[..4].iter().all(|b| b.is_ascii_digit()));
        assert!(bytes[5..7].iter().all(|b| b.is_ascii_digit()));
        assert!(bytes[8..10].iter().all(|b| b.is_ascii_digit()));
    }

    #[test]
    fn format_words_joins_text_cleanly() {
        let pieces = vec![
            vec![
                tinyasr::Word {
                    text: "Xin".into(),
                    start: 0.5,
                    end: 0.9,
                    join: false,
                },
                tinyasr::Word {
                    text: "chào,".into(),
                    start: 0.9,
                    end: 1.4,
                    join: false,
                },
                tinyasr::Word {
                    text: "đây".into(),
                    start: 1.5,
                    end: 1.8,
                    join: false,
                },
                tinyasr::Word {
                    text: "là\nđoạn".into(),
                    start: 1.8,
                    end: 2.5,
                    join: false,
                },
                tinyasr::Word {
                    text: "mới.".into(),
                    start: 2.5,
                    end: 3.0,
                    join: false,
                },
            ],
            vec![tinyasr::Word {
                text: "Cảm".into(),
                start: 62.0,
                end: 62.4,
                join: false,
            }, tinyasr::Word {
                text: "ơn!".into(),
                start: 62.4,
                end: 62.8,
                join: false,
            }],
        ];
        let out = format_words_to_transcript(&pieces);
        assert!(out.contains("[00:00] Xin chào, đây là"));
        assert!(out.contains("[00:01] đoạn mới."));
        assert!(out.contains("[01:02] Cảm ơn!"));
    }
}
