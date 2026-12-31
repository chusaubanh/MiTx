//! Tự dò và gắn cấu hình MCP 1 chạm (có sao lưu .bak) cho Antigravity, Cursor và Claude Desktop.

use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct AiClientTarget {
    pub name: &'static str,
    pub config_path: PathBuf,
    pub detected: bool,
    pub already_configured: bool,
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn has_transcrible_hub(path: &Path) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("mcpServers")?.get("transcrible-hub").cloned())
        .is_some()
}

pub fn detect_clients() -> Vec<AiClientTarget> {
    let user_profile = env::var_os("USERPROFILE").map(PathBuf::from);
    let appdata = env::var_os("APPDATA").map(PathBuf::from);

    let mut targets = Vec::new();
    if let Some(up) = &user_profile {
        let ag = up.join(".gemini").join("antigravity").join("mcp_config.json");
        targets.push(AiClientTarget {
            name: "Antigravity",
            detected: ag.parent().map_or(false, |p| p.is_dir()) || ag.is_file(),
            already_configured: has_transcrible_hub(&ag),
            config_path: ag,
        });

        let cursor = up.join(".cursor").join("mcp.json");
        targets.push(AiClientTarget {
            name: "Cursor",
            detected: cursor.parent().map_or(false, |p| p.is_dir()) || cursor.is_file(),
            already_configured: has_transcrible_hub(&cursor),
            config_path: cursor,
        });
    }
    if let Some(ad) = &appdata {
        let claude = ad.join("Claude").join("claude_desktop_config.json");
        targets.push(AiClientTarget {
            name: "Claude Desktop",
            detected: claude.parent().map_or(false, |p| p.is_dir()) || claude.is_file(),
            already_configured: has_transcrible_hub(&claude),
            config_path: claude,
        });
    }
    targets
}

/// Sao lưu file config cũ sang `.bak.<epoch>` (nếu có) rồi chỉ thêm/cập nhật `mcpServers["transcrible-hub"]`.
pub fn install_mcp_for_client(config_path: &Path, exe_path: &str) -> Result<String, String> {
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục: {e}"))?;
    }

    let mut root: Value = if config_path.is_file() {
        let bak_name = format!(
            "{}.bak.{}",
            config_path.file_name().unwrap_or_default().to_string_lossy(),
            now_epoch()
        );
        let bak_path = config_path.with_file_name(bak_name);
        fs::copy(config_path, &bak_path).map_err(|e| format!("Không sao lưu được file cũ: {e}"))?;
        let raw = fs::read_to_string(config_path).map_err(|e| format!("Không đọc được file config: {e}"))?;
        serde_json::from_str(&raw).unwrap_or_else(|_| json!({}))
    } else {
        json!({})
    };

    if !root.is_object() {
        root = json!({});
    }
    let servers = root
        .as_object_mut()
        .unwrap()
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    servers.as_object_mut().unwrap().insert(
        "transcrible-hub".to_string(),
        json!({
            "command": exe_path,
            "args": ["--stdio"]
        }),
    );

    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())? + "\n";
    fs::write(config_path, pretty).map_err(|e| format!("Không ghi được file config: {e}"))?;
    Ok(format!("Đã gắn MCP vào {}", config_path.display()))
}

/// Gửi HTTP POST `ping` nhanh tới `127.0.0.1:<port>/mcp` để tự kiểm tra cổng MCP đang chạy.
pub fn self_test_mcp(port: u16) -> Result<String, String> {
    let addr = format!("127.0.0.1:{port}");
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().map_err(|e| format!("Địa chỉ lỗi: {e}"))?,
        Duration::from_millis(800),
    )
    .map_err(|e| format!("Không kết nối được {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));

    let body = r#"{"jsonrpc":"2.0","id":99,"method":"ping"}"#;
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    if resp.starts_with("HTTP/1.1 200") || resp.starts_with("HTTP/1.0 200") {
        Ok(format!("Cổng MCP :{port} phản hồi tốt (ping OK)"))
    } else {
        Err(format!("Phản hồi bất thường từ :{port}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_mcp_config_preserving_existing_servers() {
        let dir = env::temp_dir().join(format!("transcrible_hub_mcp_inst_{}", now_epoch()));
        let cfg = dir.join("mcp.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &cfg,
            r#"{"mcpServers":{"existing":{"command":"node","args":["a.js"]}}}"#,
        )
        .unwrap();

        let res = install_mcp_for_client(&cfg, "C:\\app\\transcrible-hub.exe");
        assert!(res.is_ok());

        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert!(parsed["mcpServers"]["existing"].is_object());
        assert_eq!(parsed["mcpServers"]["transcrible-hub"]["args"], json!(["--stdio"]));

        // Có file backup `.bak.*` được tạo ra
        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".bak."));
        assert!(has_bak);

        let _ = fs::remove_dir_all(&dir);
    }
}
