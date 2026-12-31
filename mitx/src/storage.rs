//! Kho lưu trữ thuần Markdown + JSON trên ổ cứng (data/ + Input/ + Output/).
//! Bổ sung: Drag & Drop import, Live Streaming Progress, Full-text Snippet Search và Smart Radar.

use crate::action_fsm::can_transition;
use crate::path_guard::is_safe_relative_path;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::System;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hide_console(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = hide_console(&mut cmd).status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
    }
}

struct ActiveJobHandle {
    cancel: Arc<AtomicBool>,
    child_pid: Option<u32>,
}

/// Tự động dò môi trường Python Conda giống `transcribe.bat` (ưu tiên `speechlocal`).
pub fn resolve_python_exe() -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(up) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        candidates.push(up.join("miniconda3").join("envs").join("speechlocal").join("python.exe"));
        candidates.push(up.join("miniconda3").join("envs").join("transcrible").join("python.exe"));
        candidates.push(up.join("anaconda3").join("envs").join("speechlocal").join("python.exe"));
        candidates.push(up.join("anaconda3").join("envs").join("transcrible").join("python.exe"));
    }
    candidates.push(PathBuf::from(r"C:\Users\ADMIN\miniconda3\envs\speechlocal\python.exe"));
    for c in candidates {
        if c.is_file() {
            return c;
        }
    }
    PathBuf::from("python")
}

/// Dịch lỗi kỹ thuật Python/CUDA sang câu tiếng Việt dễ hiểu cho người không rành công nghệ.
pub fn friendly_job_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("curl") || lower.contains("download failed") || lower.contains("tinyasr") && lower.contains("network") {
        "Không tải được model TinyASR. Hãy kiểm tra kết nối mạng rồi thử lại.".to_string()
    } else if lower.contains("no module named") || lower.contains("modulenotfounderror") || lower.contains("importerror") {
        "Thiếu thư viện gỡ băng trong môi trường Python. Hãy chạy lại setup.bat để cài đủ.".to_string()
    } else if lower.contains("ffmpeg") || lower.contains("filenotfounderror") || lower.contains("no such file") {
        "Không tìm thấy file âm thanh hoặc thiếu FFmpeg.".to_string()
    } else if lower.contains("out of memory") || lower.contains("cuda") {
        "Máy đang thiếu bộ nhớ GPU. Hãy đóng bớt ứng dụng nặng rồi thử lại.".to_string()
    } else {
        "Chưa gỡ băng được file này. Hãy bấm Thử lại sau vài giây.".to_string()
    }
}

const AUDIO_EXTS: &[&str] = &["m4a", "mp3", "wav", "flac", "ogg", "mp4", "webm"];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum RadarAlert {
    Overdue(i64),
    Stale,
}

/// Chuyển timestamp Unix (UTC+7) -> số ngày kể từ epoch 1970-01-01.
fn today_days_utc7() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (secs + 7 * 3600).div_euclid(86_400)
}

/// Thuật toán Howard Hinnant đổi `YYYY-MM-DD` -> số ngày kể từ 1970-01-01.
fn parse_date_days(s: &str) -> Option<i64> {
    let mut parts = s.trim().split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe as i64 - 719_468)
}

/// Phát hiện thông minh: Quá hạn X ngày hoặc Treo nhiều tuần (blocked / lịch sử >= 2 bước chưa xong).
pub fn action_radar(action: &Value) -> Option<RadarAlert> {
    action_radar_at(action, today_days_utc7())
}

pub fn action_radar_at(action: &Value, today_days: i64) -> Option<RadarAlert> {
    let status = action["status"].as_str().unwrap_or("todo");
    if status == "done" {
        return None;
    }
    if let Some(due) = action["due_date"].as_str() {
        if let Some(due_days) = parse_date_days(due) {
            let diff = today_days - due_days;
            if diff > 0 {
                return Some(RadarAlert::Overdue(diff));
            }
        }
    }
    let hist_len = action["history"].as_array().map(|a| a.len()).unwrap_or(0);
    if status == "blocked" || hist_len >= 2 {
        return Some(RadarAlert::Stale);
    }
    None
}

pub struct HubStore {
    pub base_dir: PathBuf,
    pub hub_dir: PathBuf,
    pub data_dir: PathBuf,
    pub meetings_dir: PathBuf,
    pub input_dir: PathBuf,
    pub output_dir: PathBuf,
    lock: Mutex<()>,
    active_jobs: Mutex<HashMap<String, ActiveJobHandle>>,
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl HubStore {
    pub fn new(base_dir: PathBuf, hub_dir: PathBuf) -> Self {
        let data_dir = base_dir.join("data");
        let meetings_dir = data_dir.join("meetings");
        let input_dir = base_dir.join("Input");
        let output_dir = base_dir.join("Output");
        let _ = fs::create_dir_all(&meetings_dir);
        let _ = fs::create_dir_all(&input_dir);
        let _ = fs::create_dir_all(&output_dir);
        Self {
            base_dir,
            hub_dir,
            data_dir,
            meetings_dir,
            input_dir,
            output_dir,
            lock: Mutex::new(()),
            active_jobs: Mutex::new(HashMap::new()),
        }
    }

    fn read_json(&self, path: &Path, default: Value) -> Value {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(default)
    }

    fn write_json(&self, path: &Path, val: &Value) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(val).map_err(|e| e.to_string())? + "\n";
        fs::write(path, body).map_err(|e| e.to_string())
    }

    /// Nhập file audio kéo-thả vào `Input/` (không ghi đè file trùng tên).
    pub fn import_audio_file(&self, src: &Path) -> Result<String, String> {
        if !src.is_file() {
            return Err("Không tìm thấy file nguồn".into());
        }
        let ext = src
            .extension()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !AUDIO_EXTS.contains(&ext.as_str()) {
            return Err(format!("Định dạng .{ext} chưa được hỗ trợ"));
        }
        fs::create_dir_all(&self.input_dir).map_err(|e| e.to_string())?;
        let orig_name = src
            .file_name()
            .ok_or("Tên file không hợp lệ")?
            .to_string_lossy()
            .to_string();
        let mut target = self.input_dir.join(&orig_name);
        let final_name = if target.exists() {
            let stem = src.file_stem().unwrap_or_default().to_string_lossy();
            let renamed = format!("{stem}_{}.{ext}", now_epoch());
            target = self.input_dir.join(&renamed);
            renamed
        } else {
            orig_name
        };
        fs::copy(src, &target).map_err(|e| format!("Không chép được file: {e}"))?;
        Ok(final_name)
    }

    /// Tìm từ khóa xuyên nội dung file `.txt` gốc, trả về trích đoạn ngắn quanh vị trí khớp.
    pub fn search_transcript_snippet(&self, meeting: &Value, query: &str) -> Option<String> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return None;
        }
        let tf = meeting["transcript_file"].as_str().unwrap_or("");
        if tf.is_empty() || !is_safe_relative_path(tf) {
            return None;
        }
        let text = fs::read_to_string(self.base_dir.join(tf)).ok()?;
        let lower = text.to_lowercase();
        let byte_idx = lower.find(&q)?;

        // Quy đổi an toàn theo biên ký tự UTF-8 để không panic với tiếng Việt có dấu
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let match_char_pos = chars
            .iter()
            .position(|(b, _)| *b >= byte_idx)
            .unwrap_or(0);
        let start_c = match_char_pos.saturating_sub(32);
        let end_c = (match_char_pos + 64).min(chars.len());
        let start_b = chars.get(start_c).map(|(b, _)| *b).unwrap_or(0);
        let end_b = chars.get(end_c).map(|(b, _)| *b).unwrap_or(text.len());
        let mut snippet = text[start_b..end_b].replace('\n', " ").trim().to_string();
        if start_c > 0 {
            snippet = format!("…{snippet}");
        }
        if end_c < chars.len() {
            snippet.push('…');
        }
        Some(snippet)
    }

    pub fn scan_hardware_now(&self) -> Value {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        sys.refresh_memory();

        let cpu_cores = sys.cpus().len().max(1);
        let cpu_name = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());
        let ram_gb = ((sys.total_memory() as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;

        let mut nvsmi = Command::new("nvidia-smi");
        nvsmi.args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]);
        let (gpu_name, vram_gb, cuda_ok) = match hide_console(&mut nvsmi).output() {
            Ok(o) if o.status.success() => {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some(line) = s.lines().next() {
                    let parts: Vec<&str> = line.split(',').map(|p| p.trim()).collect();
                    if parts.len() >= 2 {
                        let mb: f64 = parts[1].parse().unwrap_or(0.0);
                        let gb = (mb / 1024.0 * 10.0).round() / 10.0;
                        (Some(parts[0].to_string()), gb, gb >= 4.0)
                    } else {
                        (None, 0.0, false)
                    }
                } else {
                    (None, 0.0, false)
                }
            }
            _ => (None, 0.0, false),
        };

        let mut ff = Command::new("ffmpeg");
        ff.arg("-version");
        let ffmpeg_ok = hide_console(&mut ff)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        let has_python_worker = self.hub_dir.join("bridge").join("win_worker.py").is_file();
        let rec = if cuda_ok && has_python_worker {
            "pho-whisper-large-ct2"
        } else {
            "tinyasr-vi-int4"
        };

        let hw = json!({
            "scanned_at": format!("epoch:{}", now_epoch()),
            "os": format!("{} {}", System::name().unwrap_or_else(|| std::env::consts::OS.into()), System::os_version().unwrap_or_default()).trim().to_string(),
            "cpu_name": cpu_name,
            "cpu_cores": cpu_cores,
            "ram_gb": ram_gb,
            "gpu_name": gpu_name,
            "vram_gb": vram_gb,
            "cuda_available": cuda_ok,
            "ffmpeg_available": ffmpeg_ok,
            "has_python_worker": has_python_worker,
            "recommended_model": rec,
            "available_models": [
                {"id": "pho-whisper-large-ct2", "label": "PhoWhisper Large (CT2 · GPU fp16)", "params": "1.55B"},
                {"id": "tinyasr-vi-int4", "label": "TinyASR Siêu nhẹ (35 MB · Không cần GPU/Python)", "params": "INT4 · 35 MB"},
                {"id": "quan-transcribe-1.0", "label": "QUAN-Transcribe 1.0 (CTC · bf16)", "params": "100M"},
                {"id": "pho-whisper-small-ct2", "label": "PhoWhisper Small (CT2 · CPU int8)", "params": "244M"},
                {"id": "pho-whisper-base-ct2", "label": "PhoWhisper Base (CT2 · CPU int8)", "params": "74M"}
            ]
        });
        let _ = self.write_json(&self.data_dir.join("hardware.json"), &hw);
        hw
    }

    pub fn is_model_ready(&self, model_id: &str) -> bool {
        if model_id == "tinyasr-vi-int4" {
            return crate::asr_tiny::models_ready(&self.data_dir.join("models").join("tinyasr"));
        }
        let needle = match model_id {
            "pho-whisper-large-ct2" => "phowhisper-large",
            "pho-whisper-small-ct2" => "phowhisper-small",
            "pho-whisper-base-ct2" => "phowhisper-base",
            "quan-transcribe-1.0" => "quan-transcribe",
            _ => return false,
        };
        let mut hub_dirs = Vec::new();
        if let Some(hf_home) = std::env::var_os("HF_HOME").map(PathBuf::from) {
            hub_dirs.push(hf_home.join("hub"));
        }
        if let Some(up) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            hub_dirs.push(up.join(".cache").join("huggingface").join("hub"));
        }
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            hub_dirs.push(home.join(".cache").join("huggingface").join("hub"));
        }
        for hub in hub_dirs {
            let Ok(entries) = fs::read_dir(&hub) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !name.starts_with("models--") || !name.contains(needle) {
                    continue;
                }
                let snaps = entry.path().join("snapshots");
                if let Ok(mut it) = fs::read_dir(&snaps) {
                    if it.next().is_some() {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn download_model(
        &self,
        model_id: &str,
        cancel: &AtomicBool,
        mut on_progress: impl FnMut(u64, &str),
    ) -> Result<(), String> {
        if model_id == "tinyasr-vi-int4" {
            return crate::asr_tiny::download_models_with_progress(
                &self.data_dir.join("models").join("tinyasr"),
                cancel,
                on_progress,
            );
        }
        if !self.hub_dir.join("bridge").join("win_worker.py").is_file() {
            return Err(
                "Standalone MiTx runs TinyASR natively. Switch to TinyASR to download & run offline."
                    .to_string(),
            );
        }
        let repo = match model_id {
            "pho-whisper-large-ct2" => "kiendt/PhoWhisper-large-ct2",
            "pho-whisper-small-ct2" => "kiendt/PhoWhisper-small-ct2",
            "pho-whisper-base-ct2" => "kiendt/PhoWhisper-base-ct2",
            "quan-transcribe-1.0" => "qnguyen3/QUAN-Transcribe-1.0",
            _ => return Err(format!("Unsupported model: {model_id}")),
        };
        on_progress(15, &format!("Connecting to HuggingFace ({repo})..."));
        let py = resolve_python_exe();
        let script = format!(
            "from huggingface_hub import snapshot_download; snapshot_download('{repo}')"
        );
        let mut cmd = Command::new(&py);
        cmd.args(["-c", &script])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = hide_console(&mut cmd)
            .spawn()
            .map_err(|e| format!("Failed to start Python downloader: {e}"))?;
        let mut pct = 15_u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("cancelled".to_string());
            }
            match child.try_wait() {
                Ok(Some(st)) => {
                    if st.success() {
                        on_progress(100, "Model ready");
                        return Ok(());
                    }
                    let mut err_out = String::new();
                    if let Some(mut se) = child.stderr.take() {
                        let _ = std::io::Read::read_to_string(&mut se, &mut err_out);
                    }
                    return Err(friendly_job_error(&err_out));
                }
                Ok(None) => {
                    pct = (pct + 2).min(92);
                    on_progress(pct, &format!("Downloading {repo}..."));
                    thread::sleep(std::time::Duration::from_millis(600));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("Download wait failed: {e}"));
                }
            }
        }
    }

    pub fn get_hardware(&self) -> Value {
        let p = self.data_dir.join("hardware.json");
        if p.is_file() {
            let hw = self.read_json(&p, json!({}));
            let has_tiny = hw["available_models"]
                .as_array()
                .map(|arr| arr.iter().any(|m| m["id"].as_str() == Some("tinyasr-vi-int4")))
                .unwrap_or(false);
            if has_tiny {
                hw
            } else {
                self.scan_hardware_now()
            }
        } else {
            self.scan_hardware_now()
        }
    }

    pub fn get_config(&self) -> Value {
        self.read_json(
            &self.data_dir.join("hub_config.json"),
            json!({
                "mcp_connected": false,
                "last_mcp_client": null,
                "last_mcp_seen_at": null,
                "asr_configured": false,
                "asr_model": "tinyasr-vi-int4",
                "speakers": [],
                "dark_mode": false,
                "language": "en"
            }),
        )
    }

    pub fn update_config(&self, patch: &Value) -> Value {
        let _g = self.lock.lock().unwrap();
        let mut cfg = self.get_config();
        if let (Some(dst), Some(src)) = (cfg.as_object_mut(), patch.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        let _ = self.write_json(&self.data_dir.join("hub_config.json"), &cfg);
        cfg
    }

    pub fn mark_mcp_connected(&self, client: &str) -> Value {
        self.update_config(&json!({
            "mcp_connected": true,
            "last_mcp_client": client,
            "last_mcp_seen_at": format!("epoch:{}", now_epoch())
        }))
    }

    pub fn find_meeting_for_audio(&self, file_name: &str) -> Option<(String, String)> {
        if !self.output_dir.is_dir() {
            return None;
        }
        let stem = Path::new(file_name)
            .file_stem()?
            .to_string_lossy()
            .to_lowercase();
        if stem.is_empty() {
            return None;
        }
        let mut best: Option<(String, String, String)> = None;
        if let Ok(entries) = fs::read_dir(&self.output_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if !name.ends_with(".txt") || name.ends_with(".raw.txt") {
                    continue;
                }
                let out_stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if !out_stem.to_lowercase().contains(&stem) {
                    continue;
                }
                let mid = out_stem.replace(' ', "_").to_lowercase();
                if !is_safe_relative_path(&mid) {
                    continue;
                }
                let rel = format!("Output/{name}");
                let replace = best
                    .as_ref()
                    .map(|(bname, _, _)| name > *bname)
                    .unwrap_or(true);
                if replace {
                    best = Some((name, mid, rel));
                }
            }
        }
        best.map(|(_, mid, rel)| (mid, rel))
    }

    pub fn list_audio(&self) -> Value {
        if !self.input_dir.is_dir() {
            return json!([]);
        }
        let mut items = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.input_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !AUDIO_EXTS.contains(&ext.as_str()) {
                    continue;
                }
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                let size_mb = fs::metadata(&p)
                    .map(|m| ((m.len() as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0)
                    .unwrap_or(0.0);
                let meeting_id = self.find_meeting_for_audio(&name).map(|(id, _)| id);
                let transcribed = meeting_id.is_some();
                items.push(json!({
                    "name": name,
                    "size_mb": size_mb,
                    "transcribed": transcribed,
                    "meeting_id": meeting_id
                }));
            }
        }
        items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Value::Array(items)
    }

    pub fn list_jobs(&self) -> Value {
        self.read_json(&self.data_dir.join("jobs.json"), json!([]))
    }

    pub fn clear_finished_jobs(&self) {
        let _g = self.lock.lock().unwrap();
        let mut jobs = self.list_jobs();
        if let Some(arr) = jobs.as_array_mut() {
            arr.retain(|j| {
                matches!(j["status"].as_str(), Some("queued" | "running"))
            });
        }
        let _ = self.write_json(&self.data_dir.join("jobs.json"), &jobs);
    }

    fn update_job(&self, job_id: &str, status: &str, progress: u64, msg: &str) {
        let _g = self.lock.lock().unwrap();
        let mut jobs = self.list_jobs();
        let mut changed = false;
        if let Some(arr) = jobs.as_array_mut() {
            for j in arr.iter_mut() {
                if j["id"].as_str() == Some(job_id) {
                    if j["status"].as_str() == Some("cancelled")
                        && matches!(status, "running" | "error")
                    {
                        return;
                    }
                    j["status"] = json!(status);
                    j["progress"] = json!(progress);
                    j["message"] = json!(msg);
                    if matches!(status, "done" | "error" | "cancelled") {
                        j["finished_at"] = json!(format!("epoch:{}", now_epoch()));
                    }
                    changed = true;
                    break;
                }
            }
        }
        if changed {
            let _ = self.write_json(&self.data_dir.join("jobs.json"), &jobs);
        }
    }

    fn finish_job_with_output(
        &self,
        job_id: &str,
        msg: &str,
        meeting_id: Option<&str>,
        output_file: Option<&str>,
    ) {
        let _g = self.lock.lock().unwrap();
        let mut jobs = self.list_jobs();
        let mut changed = false;
        if let Some(arr) = jobs.as_array_mut() {
            for j in arr.iter_mut() {
                if j["id"].as_str() == Some(job_id) {
                    j["status"] = json!("done");
                    j["progress"] = json!(100);
                    j["message"] = json!(msg);
                    j["finished_at"] = json!(format!("epoch:{}", now_epoch()));
                    if let Some(mid) = meeting_id {
                        j["meeting_id"] = json!(mid);
                    }
                    if let Some(out) = output_file {
                        j["output_file"] = json!(out);
                    }
                    changed = true;
                    break;
                }
            }
        }
        if changed {
            let _ = self.write_json(&self.data_dir.join("jobs.json"), &jobs);
        }
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        let handle = self.active_jobs.lock().unwrap().remove(job_id);
        if let Some(h) = handle {
            h.cancel.store(true, Ordering::Relaxed);
            if let Some(pid) = h.child_pid {
                kill_process_tree(pid);
            }
        }
        let _g = self.lock.lock().unwrap();
        let mut jobs = self.list_jobs();
        let mut cancelled = false;
        if let Some(arr) = jobs.as_array_mut() {
            for j in arr.iter_mut() {
                if j["id"].as_str() == Some(job_id)
                    && matches!(j["status"].as_str(), Some("queued" | "running"))
                {
                    j["status"] = json!("cancelled");
                    j["message"] = json!("Đã tạm dừng bởi người dùng");
                    j["finished_at"] = json!(format!("epoch:{}", now_epoch()));
                    cancelled = true;
                    break;
                }
            }
        }
        if cancelled {
            let _ = self.write_json(&self.data_dir.join("jobs.json"), &jobs);
        }
        cancelled
    }

    pub fn cancel_all_active_jobs(&self) -> usize {
        let handles: Vec<ActiveJobHandle> = {
            let mut map = self.active_jobs.lock().unwrap();
            map.drain().map(|(_, h)| h).collect()
        };
        for h in handles {
            h.cancel.store(true, Ordering::Relaxed);
            if let Some(pid) = h.child_pid {
                kill_process_tree(pid);
            }
        }
        let _g = self.lock.lock().unwrap();
        let mut jobs = self.list_jobs();
        let mut count = 0usize;
        if let Some(arr) = jobs.as_array_mut() {
            for j in arr.iter_mut() {
                if matches!(j["status"].as_str(), Some("queued" | "running")) {
                    j["status"] = json!("cancelled");
                    j["message"] = json!("Đã dừng để giải phóng hàng chờ");
                    j["finished_at"] = json!(format!("epoch:{}", now_epoch()));
                    count += 1;
                }
            }
        }
        if count > 0 {
            let _ = self.write_json(&self.data_dir.join("jobs.json"), &jobs);
        }
        count
    }

    pub fn enqueue_job(self: &Arc<Self>, file_name: &str) -> Result<Value, String> {
        if !is_safe_relative_path(file_name) {
            return Err("Tên file không hợp lệ".into());
        }
        let job_id = format!("job-{}", now_epoch());
        let cfg = self.get_config();
        let model = cfg["asr_model"].as_str().unwrap_or("pho-whisper-large-ct2").to_string();
        let job = json!({
            "id": job_id,
            "file_name": file_name,
            "model": model,
            "status": "queued",
            "progress": 0,
            "message": "Đã xếp hàng chờ xử lý",
            "started_at": format!("epoch:{}", now_epoch()),
            "finished_at": null
        });
        {
            let _g = self.lock.lock().unwrap();
            let mut jobs = self.list_jobs();
            if let Some(arr) = jobs.as_array_mut() {
                let already_active = arr.iter().any(|j| {
                    j["file_name"].as_str() == Some(file_name)
                        && matches!(j["status"].as_str(), Some("queued" | "running"))
                });
                if already_active {
                    return Err("File này đang được gỡ băng rồi".into());
                }
                arr.insert(0, job.clone());
            }
            self.write_json(&self.data_dir.join("jobs.json"), &jobs)?;
        }

        let audio_path = self.input_dir.join(file_name);
        if model == "tinyasr-vi-int4" && audio_path.is_file() {
            let cancel = Arc::new(AtomicBool::new(false));
            self.active_jobs.lock().unwrap().insert(
                job_id.clone(),
                ActiveJobHandle {
                    cancel: Arc::clone(&cancel),
                    child_pid: None,
                },
            );
            let store = Arc::clone(self);
            let jid = job_id.clone();
            let models_dir = self.data_dir.join("models").join("tinyasr");
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(2)
                .clamp(1, 8);
            thread::spawn(move || {
                let res = crate::asr_tiny::transcribe_file(
                    &audio_path,
                    &store.output_dir,
                    &models_dir,
                    threads,
                    &cancel,
                    |pct, msg| {
                        if !cancel.load(Ordering::Relaxed) {
                            store.update_job(&jid, "running", pct, msg);
                        }
                    },
                );
                store.active_jobs.lock().unwrap().remove(&jid);
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match res {
                    Ok(out_path) => {
                        store.sync_output_meetings();
                        let fname_out = out_path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string());
                        let mid = out_path
                            .file_stem()
                            .map(|s| s.to_string_lossy().replace(' ', "_").to_lowercase());
                        let rel = fname_out.as_deref().map(|n| format!("Output/{n}"));
                        store.finish_job_with_output(
                            &jid,
                            "Hoàn tất gỡ băng (TinyASR)",
                            mid.as_deref(),
                            rel.as_deref(),
                        );
                    }
                    Err(e) => {
                        store.update_job(&jid, "error", 0, &friendly_job_error(&e));
                    }
                }
            });
            return Ok(job);
        }

        let worker = self.hub_dir.join("bridge").join("win_worker.py");
        if audio_path.is_file() && worker.is_file() {
            let cancel = Arc::new(AtomicBool::new(false));
            self.active_jobs.lock().unwrap().insert(
                job_id.clone(),
                ActiveJobHandle {
                    cancel: Arc::clone(&cancel),
                    child_pid: None,
                },
            );
            let store = Arc::clone(self);
            let fname = file_name.to_string();
            let jid = job_id.clone();
            let python_exe = resolve_python_exe();
            thread::spawn(move || {
                if cancel.load(Ordering::Relaxed) {
                    store.active_jobs.lock().unwrap().remove(&jid);
                    return;
                }
                store.update_job(&jid, "running", 8, "Đang khởi động bộ nhận dạng...");
                let mut cmd = Command::new(&python_exe);
                cmd.arg(&worker)
                    .arg("--transcribe")
                    .arg(&fname)
                    .env("PYTHONIOENCODING", "utf-8")
                    .env("PYTHONUNBUFFERED", "1")
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                let spawn_res = hide_console(&mut cmd).spawn();

                let mut child = match spawn_res {
                    Ok(c) => c,
                    Err(e) => {
                        store.active_jobs.lock().unwrap().remove(&jid);
                        if !cancel.load(Ordering::Relaxed) {
                            store.update_job(&jid, "error", 0, &friendly_job_error(&e.to_string()));
                        }
                        return;
                    }
                };

                if cancel.load(Ordering::Relaxed) {
                    kill_process_tree(child.id());
                    let _ = child.wait();
                    store.active_jobs.lock().unwrap().remove(&jid);
                    return;
                }
                if let Some(h) = store.active_jobs.lock().unwrap().get_mut(&jid) {
                    h.child_pid = Some(child.id());
                }

                // Đọc live progress từ stderr trên thread riêng (không để traceback thô lọt ra UI)
                let store_err = Arc::clone(&store);
                let jid_err = jid.clone();
                let cancel_err = Arc::clone(&cancel);
                let stderr_handle = child.stderr.take().map(|err| {
                    thread::spawn(move || {
                        let mut collected = String::new();
                        let mut pct: u64 = 12;
                        for line in BufReader::new(err).lines().flatten() {
                            if cancel_err.load(Ordering::Relaxed) {
                                break;
                            }
                            let t = line.trim();
                            if t.is_empty() {
                                continue;
                            }
                            if !collected.is_empty() {
                                collected.push('\n');
                            }
                            collected.push_str(t);
                            // Chỉ hiển thị dòng tiến độ sạch, bỏ qua dòng traceback kỹ thuật
                            let low = t.to_lowercase();
                            let is_trace = low.starts_with("traceback")
                                || low.starts_with("file \"")
                                || low.contains("modulenotfounderror")
                                || low.contains("importerror")
                                || low.contains("exception");
                            if !is_trace {
                                if let Some(v) = extract_percent(t) {
                                    pct = v.clamp(12, 96);
                                } else if pct < 90 {
                                    pct += 2;
                                }
                                store_err.update_job(&jid_err, "running", pct, t);
                            }
                        }
                        collected
                    })
                });

                if let Some(out) = child.stdout.take() {
                    for line in BufReader::new(out).lines().flatten() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let t = line.trim();
                        if t.is_empty() {
                            continue;
                        }
                        if let Some(v) = extract_percent(t) {
                            let pct = v.clamp(15, 97);
                            store.update_job(&jid, "running", pct, t);
                        }
                    }
                }

                let all_err = stderr_handle
                    .and_then(|h| h.join().ok())
                    .unwrap_or_default();

                let wait_res = child.wait();
                store.active_jobs.lock().unwrap().remove(&jid);
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match wait_res {
                    Ok(status) if status.success() => {
                        store.sync_output_meetings();
                        let found = store.find_meeting_for_audio(&fname);
                        store.finish_job_with_output(
                            &jid,
                            "Hoàn tất gỡ băng",
                            found.as_ref().map(|x| x.0.as_str()),
                            found.as_ref().map(|x| x.1.as_str()),
                        );
                    }
                    Ok(_) => {
                        store.update_job(&jid, "error", 0, &friendly_job_error(&all_err));
                    }
                    Err(e) => store.update_job(&jid, "error", 0, &friendly_job_error(&e.to_string())),
                }
            });
        }
        Ok(job)
    }

    pub fn sync_output_meetings(&self) {
        if !self.output_dir.is_dir() {
            return;
        }
        let entries = match fs::read_dir(&self.output_dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        let speakers = self.get_config()["speakers"].clone();
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if !name.ends_with(".txt") || name.ends_with(".raw.txt") {
                continue;
            }
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let mid = stem.replace(' ', "_").to_lowercase();
            if !is_safe_relative_path(&mid) {
                continue;
            }
            let mp = self.meetings_dir.join(format!("{mid}.json"));
            if mp.is_file() {
                continue;
            }
            let (m_date, title) = match stem.split_once('_') {
                Some((d, t)) if d.len() == 10 && d.as_bytes()[4] == b'-' => (d.to_string(), t.to_string()),
                _ => ("".to_string(), stem.clone()),
            };
            let _ = self.write_json(
                &mp,
                &json!({
                    "id": mid,
                    "date": m_date,
                    "title": title,
                    "participants": speakers,
                    "transcript_file": format!("Output/{name}"),
                    "analysis_status": "pending",
                    "summary": "",
                    "decisions": [],
                    "risks": [],
                    "tags": [],
                    "updated_at": format!("epoch:{}", now_epoch())
                }),
            );
        }
    }

    pub fn list_meetings(&self) -> Value {
        self.sync_output_meetings();
        let mut items = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.meetings_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    let v = self.read_json(&p, Value::Null);
                    if v.is_object() {
                        items.push(v);
                    }
                }
            }
        }
        items.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
        Value::Array(items)
    }

    pub fn get_meeting(&self, mid: &str) -> Option<Value> {
        if !is_safe_relative_path(mid) {
            return None;
        }
        let p = self.meetings_dir.join(format!("{mid}.json"));
        if !p.is_file() {
            return None;
        }
        let mut m = self.read_json(&p, Value::Null);
        if !m.is_object() {
            return None;
        }
        let tf = m["transcript_file"].as_str().unwrap_or("");
        let text = if !tf.is_empty() && is_safe_relative_path(tf) {
            fs::read_to_string(self.base_dir.join(tf)).unwrap_or_default()
        } else {
            String::new()
        };
        if let Some(obj) = m.as_object_mut() {
            obj.insert("transcript_text".into(), json!(text));
        }
        Some(m)
    }

    pub fn save_meeting_analysis(&self, mid: &str, payload: &Value) -> Result<Value, String> {
        if !is_safe_relative_path(mid) {
            return Err("Unsafe meeting_id".into());
        }
        let _g = self.lock.lock().unwrap();
        let p = self.meetings_dir.join(format!("{mid}.json"));
        let mut m = self.read_json(&p, json!({"id": mid}));
        if let (Some(dst), Some(src)) = (m.as_object_mut(), payload.as_object()) {
            for k in ["title", "date", "participants", "summary", "decisions", "risks", "tags"] {
                if let Some(v) = src.get(k) {
                    dst.insert(k.into(), v.clone());
                }
            }
            dst.insert("analysis_status".into(), json!("analyzed"));
            dst.insert("updated_at".into(), json!(format!("epoch:{}", now_epoch())));
        }
        self.write_json(&p, &m)?;
        Ok(m)
    }

    pub fn list_actions(&self) -> Value {
        self.read_json(&self.data_dir.join("actions.json"), json!([]))
    }

    pub fn update_action_status(&self, aid: &str, next_status: &str) -> Result<Value, String> {
        let _g = self.lock.lock().unwrap();
        let mut actions = self.list_actions();
        let arr = actions.as_array_mut().ok_or("Corrupted actions.json")?;
        for a in arr.iter_mut() {
            if a["id"].as_str() == Some(aid) {
                let curr = a["status"].as_str().unwrap_or("todo").to_string();
                if !can_transition(&curr, next_status) {
                    return Err(format!("Invalid FSM transition: {curr} -> {next_status}"));
                }
                a["status"] = json!(next_status);
                if let Some(hist) = a["history"].as_array_mut() {
                    hist.push(json!({
                        "at": format!("epoch:{}", now_epoch()),
                        "from": curr,
                        "to": next_status,
                        "note": "Cập nhật trạng thái"
                    }));
                }
                let updated = a.clone();
                self.write_json(&self.data_dir.join("actions.json"), &actions)?;
                return Ok(updated);
            }
        }
        Err("Action not found".into())
    }

    pub fn upsert_action(&self, payload: &Value) -> Result<Value, String> {
        let _g = self.lock.lock().unwrap();
        let mut actions = self.list_actions();
        let arr = actions.as_array_mut().ok_or("Corrupted actions.json")?;
        let aid = payload["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("act-{:03}", arr.len() + 1));

        for a in arr.iter_mut() {
            if a["id"].as_str() == Some(aid.as_str()) {
                if let (Some(dst), Some(src)) = (a.as_object_mut(), payload.as_object()) {
                    for (k, v) in src {
                        if k != "status" {
                            dst.insert(k.clone(), v.clone());
                        }
                    }
                }
                let updated = a.clone();
                self.write_json(&self.data_dir.join("actions.json"), &actions)?;
                return Ok(updated);
            }
        }
        let item = json!({
            "id": aid,
            "title": payload["title"].as_str().unwrap_or(""),
            "owner": payload["owner"].as_str().unwrap_or(""),
            "due_date": payload["due_date"].as_str().unwrap_or(""),
            "status": payload["status"].as_str().unwrap_or("todo"),
            "meeting_id": payload["meeting_id"].as_str().unwrap_or(""),
            "history": []
        });
        arr.push(item.clone());
        self.write_json(&self.data_dir.join("actions.json"), &actions)?;
        Ok(item)
    }
}

fn extract_percent(line: &str) -> Option<u64> {
    let pct_pos = line.find('%')?;
    let prefix = line[..pct_pos].trim_end();
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_radar_detects_overdue_and_stale() {
        let today = parse_date_days("2026-12-30").unwrap();
        let overdue = json!({"status": "in_progress", "due_date": "2026-12-27", "history": []});
        assert_eq!(action_radar_at(&overdue, today), Some(RadarAlert::Overdue(3)));

        let blocked = json!({"status": "blocked", "due_date": "2027-01-10", "history": []});
        assert_eq!(action_radar_at(&blocked, today), Some(RadarAlert::Stale));

        let carried = json!({"status": "todo", "due_date": "2027-01-10", "history": [{}, {}]});
        assert_eq!(action_radar_at(&carried, today), Some(RadarAlert::Stale));

        let done = json!({"status": "done", "due_date": "2026-01-01", "history": [{}, {}]});
        assert_eq!(action_radar_at(&done, today), None);
    }

    #[test]
    fn friendly_error_hides_raw_tracebacks() {
        let missing = friendly_job_error("ModuleNotFoundError: No module named 'numpy'");
        assert!(missing.contains("setup.bat"));
        assert!(!missing.contains("ModuleNotFoundError"));

        let oom = friendly_job_error("CUDA out of memory");
        assert!(oom.contains("GPU"));

        let ff = friendly_job_error("FileNotFoundError: ffmpeg not found");
        assert!(ff.contains("FFmpeg"));

        let other = friendly_job_error("some weird traceback");
        assert!(other.contains("Thử lại"));
    }

    #[test]
    fn resolve_python_returns_non_empty_path() {
        let p = resolve_python_exe();
        assert!(!p.as_os_str().is_empty());
    }

    #[test]
    fn cancel_job_and_cancel_all_unblock_queue() {
        let tmp = std::env::temp_dir().join(format!("transcrible_cancel_test_{}", now_epoch()));
        let store = HubStore::new(tmp.clone(), tmp.clone());
        let jobs = json!([
            {"id": "job-1", "file_name": "a.m4a", "status": "running", "progress": 25, "message": "Đang chạy"},
            {"id": "job-2", "file_name": "b.m4a", "status": "queued", "progress": 0, "message": "Chờ"}
        ]);
        store.write_json(&store.data_dir.join("jobs.json"), &jobs).unwrap();

        assert!(store.cancel_job("job-1"));
        assert!(!store.cancel_job("job-1"));
        // Late update must not resurrect cancelled job
        store.update_job("job-1", "running", 50, "Late line");
        let after_one = store.list_jobs();
        assert_eq!(after_one[0]["status"], "cancelled");
        assert_eq!(after_one[1]["status"], "queued");

        assert_eq!(store.cancel_all_active_jobs(), 1);
        let after_all = store.list_jobs();
        assert_eq!(after_all[0]["status"], "cancelled");
        assert_eq!(after_all[1]["status"], "cancelled");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn finish_job_and_find_meeting_links_output() {
        let tmp = std::env::temp_dir().join(format!("transcrible_link_test_{}", now_epoch()));
        let store = HubStore::new(tmp.clone(), tmp.clone());
        fs::create_dir_all(&store.output_dir).unwrap();
        fs::create_dir_all(&store.input_dir).unwrap();
        fs::write(store.input_dir.join("hop_tuan.m4a"), b"audio").unwrap();
        fs::write(store.output_dir.join("2026-12-30_hop_tuan.txt"), "Noi dung").unwrap();
        fs::write(store.output_dir.join("2026-12-30_hop_tuan.raw.txt"), "Noi dung raw").unwrap();

        let found = store.find_meeting_for_audio("hop_tuan.m4a").unwrap();
        assert_eq!(found.0, "2026-12-30_hop_tuan");
        assert_eq!(found.1, "Output/2026-12-30_hop_tuan.txt");

        let audio = store.list_audio();
        assert_eq!(audio[0]["meeting_id"], "2026-12-30_hop_tuan");
        assert_eq!(audio[0]["transcribed"], true);

        let jobs = json!([
            {"id": "job-9", "file_name": "hop_tuan.m4a", "status": "running", "progress": 50, "message": "..."}
        ]);
        store.write_json(&store.data_dir.join("jobs.json"), &jobs).unwrap();
        store.finish_job_with_output("job-9", "Xong", Some(&found.0), Some(&found.1));
        let done_jobs = store.list_jobs();
        assert_eq!(done_jobs[0]["status"], "done");
        assert_eq!(done_jobs[0]["meeting_id"], "2026-12-30_hop_tuan");
        assert_eq!(done_jobs[0]["output_file"], "Output/2026-12-30_hop_tuan.txt");
        let _ = fs::remove_dir_all(&tmp);
    }
}
