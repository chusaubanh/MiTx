//! Kiểm tra và tự động cập nhật MiTx qua GitHub Releases (`chusaubanh/MiTx`).

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_API: &str = "https://api.github.com/repos/chusaubanh/MiTx/releases/latest";

fn hide_console(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub zip_url: Option<String>,
}

#[derive(Clone, Debug)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading(String),
    ReadyToRestart,
    Error,
}

pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(remote_tag: &str, current: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

pub fn parse_release_json(body: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let val: Value = serde_json::from_str(body).map_err(|e| format!("Invalid release JSON: {e}"))?;
    let tag = val["tag_name"]
        .as_str()
        .ok_or_else(|| "Missing tag_name".to_string())?
        .to_string();
    if !is_newer(&tag, current_version) {
        return Ok(None);
    }
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let html_url = val["html_url"]
        .as_str()
        .unwrap_or("https://github.com/chusaubanh/MiTx/releases/latest")
        .to_string();
    let zip_url = val["assets"].as_array().and_then(|arr| {
        arr.iter().find_map(|a| {
            let name = a["name"].as_str().unwrap_or("");
            if name.starts_with("MiTx-") && name.ends_with("-windows-x64.zip") {
                a["browser_download_url"].as_str().map(String::from)
            } else {
                None
            }
        })
    });
    Ok(Some(ReleaseInfo {
        version,
        tag,
        html_url,
        zip_url,
    }))
}

pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let mut cmd = Command::new(curl_bin);
    cmd.args([
        "-fsSL",
        "--max-time",
        "10",
        "-H",
        "User-Agent: MiTx-Updater",
        "-H",
        "Accept: application/vnd.github+json",
        RELEASES_API,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let out = hide_console(&mut cmd)
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_release_json(&body, CURRENT_VERSION)
}

fn find_mitx_exe(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("MiTx.exe");
    if direct.is_file() {
        return Some(direct);
    }
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let nested = p.join("MiTx.exe");
            if nested.is_file() {
                return Some(nested);
            }
        }
    }
    None
}

pub fn download_and_apply_update(info: &ReleaseInfo) -> Result<(), String> {
    let zip_url = info
        .zip_url
        .as_deref()
        .ok_or_else(|| "Release has no Windows ZIP asset".to_string())?;
    let update_dir = std::env::temp_dir().join("mitx_update");
    let _ = fs::remove_dir_all(&update_dir);
    fs::create_dir_all(&update_dir).map_err(|e| format!("mkdir failed: {e}"))?;

    let zip_path = update_dir.join("update.zip");
    let extract_dir = update_dir.join("extracted");

    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let mut dl = Command::new(curl_bin);
    dl.args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&zip_path)
        .arg(zip_url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let dl_out = hide_console(&mut dl)
        .output()
        .map_err(|e| format!("download failed: {e}"))?;
    if !dl_out.status.success() {
        return Err(String::from_utf8_lossy(&dl_out.stderr).trim().to_string());
    }

    #[cfg(target_os = "windows")]
    {
        let ps_cmd = format!(
            "Expand-Archive -Force -Path '{}' -DestinationPath '{}'",
            zip_path.display().to_string().replace('\'', "''"),
            extract_dir.display().to_string().replace('\'', "''")
        );
        let mut ex = Command::new("powershell");
        ex.args(["-NoProfile", "-Command", &ps_cmd])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let ex_out = hide_console(&mut ex)
            .output()
            .map_err(|e| format!("extract failed: {e}"))?;
        if !ex_out.status.success() {
            return Err(String::from_utf8_lossy(&ex_out.stderr).trim().to_string());
        }

        let new_exe =
            find_mitx_exe(&extract_dir).ok_or_else(|| "MiTx.exe not found in update archive".to_string())?;
        let size = fs::metadata(&new_exe).map(|m| m.len()).unwrap_or(0);
        if size < 500 * 1024 {
            return Err("Downloaded MiTx.exe appears incomplete".to_string());
        }
        let current_exe =
            std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;

        let script_path = update_dir.join("apply_update.cmd");
        let script = format!(
            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\ncopy /Y \"{}\" \"{}\" >nul\r\nstart \"\" \"{}\"\r\nrmdir /S /Q \"{}\" >nul 2>&1\r\n",
            new_exe.display(),
            current_exe.display(),
            current_exe.display(),
            update_dir.display()
        );
        fs::write(&script_path, script).map_err(|e| format!("write apply script failed: {e}"))?;

        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", &script_path.display().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_console(&mut cmd)
            .spawn()
            .map_err(|e| format!("failed to launch updater script: {e}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = extract_dir;
        Err("Auto-install is currently supported on Windows only".to_string())
    }
}

pub fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", "start", "", url]);
        let _ = hide_console(&mut cmd).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_multi_digit() {
        assert_eq!(parse_semver("v0.2.1"), Some((0, 2, 1)));
        assert_eq!(parse_semver("V1.10.2-beta1"), Some((1, 10, 2)));
        assert!(is_newer("v0.2.1", "0.2.0"));
        assert!(is_newer("v0.10.0", "0.2.9"));
        assert!(!is_newer("v0.2.0", "0.2.0"));
        assert!(!is_newer("v0.1.9", "0.2.0"));
    }

    #[test]
    fn parse_release_json_detects_newer_windows_zip() {
        let body = r#"{
            "tag_name": "v0.3.0",
            "html_url": "https://github.com/chusaubanh/MiTx/releases/tag/v0.3.0",
            "assets": [
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt"},
                {"name": "MiTx-v0.3.0-windows-x64.zip", "browser_download_url": "https://example.com/MiTx-v0.3.0-windows-x64.zip"}
            ]
        }"#;
        let info = parse_release_json(body, "0.2.1").unwrap().unwrap();
        assert_eq!(info.version, "0.3.0");
        assert_eq!(info.tag, "v0.3.0");
        assert_eq!(
            info.zip_url.as_deref(),
            Some("https://example.com/MiTx-v0.3.0-windows-x64.zip")
        );
    }

    #[test]
    fn parse_release_json_returns_none_when_up_to_date() {
        let body = r#"{
            "tag_name": "v0.2.1",
            "html_url": "https://github.com/chusaubanh/MiTx/releases/tag/v0.2.1",
            "assets": []
        }"#;
        assert!(parse_release_json(body, "0.2.1").unwrap().is_none());
    }
}
