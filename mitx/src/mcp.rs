//! Bộ xử lý giao thức MCP (JSON-RPC 2.0) cho cả Streamable HTTP (/mcp) và --stdio.

use crate::storage::HubStore;
use serde_json::{json, Value};
use std::sync::Arc;

pub const MCP_INSTRUCTIONS: &str = "\
Bạn đang kết nối với Transcrible Hub (Sổ tay Cuộc họp cục bộ). Quy trình chuẩn:\n\
1. Gọi `get_hardware_profile` để đọc cấu hình máy (CPU, RAM, GPU CUDA, FFmpeg).\n\
2. Tư vấn và gọi `configure_asr` để chốt model gỡ băng + tên người nói phù hợp.\n\
3. Khi tổng hợp cuộc họp: gọi `list_meetings` -> `get_meeting_transcript` -> phân tích rồi gọi `save_meeting_analysis` và `upsert_action_item` để ghi ngược lên giao diện Desktop.\n\
4. Chuyển trạng thái công việc qua `update_action_item_status` (việc `done` chỉ có thể mở lại về `in_progress`).";

pub fn mcp_tools() -> Value {
    json!([
        {"name": "get_hardware_profile", "description": "Đọc hồ sơ phần cứng máy tính Windows", "inputSchema": {"type": "object", "properties": {"rescan": {"type": "boolean"}}}},
        {"name": "configure_asr", "description": "Chốt model ASR và danh sách người nói", "inputSchema": {"type": "object", "properties": {"asr_model": {"type": "string"}, "speakers": {"type": "array", "items": {"type": "string"}}}, "required": ["asr_model"]}},
        {"name": "list_audio_files", "description": "Liệt kê audio trong Input/", "inputSchema": {"type": "object", "properties": {}}},
        {"name": "start_transcription", "description": "Đẩy 1 file audio vào hàng đợi gỡ băng", "inputSchema": {"type": "object", "properties": {"file_name": {"type": "string"}}, "required": ["file_name"]}},
        {"name": "get_job_status", "description": "Xem tiến độ các job gỡ băng", "inputSchema": {"type": "object", "properties": {}}},
        {"name": "list_meetings", "description": "Liệt kê các cuộc họp đã lưu", "inputSchema": {"type": "object", "properties": {}}},
        {"name": "get_meeting_transcript", "description": "Đọc biên bản gốc và phần phân tích của 1 cuộc họp", "inputSchema": {"type": "object", "properties": {"meeting_id": {"type": "string"}}, "required": ["meeting_id"]}},
        {"name": "search_meetings", "description": "Tìm từ khóa xuyên suốt các cuộc họp", "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}},
        {"name": "list_action_items", "description": "Liệt kê Action Items", "inputSchema": {"type": "object", "properties": {"owner": {"type": "string"}, "status": {"type": "string"}}}},
        {"name": "save_meeting_analysis", "description": "Ghi ngược tóm tắt, quyết định, rủi ro cho 1 cuộc họp", "inputSchema": {"type": "object", "properties": {"meeting_id": {"type": "string"}, "summary": {"type": "string"}, "decisions": {"type": "array", "items": {"type": "string"}}, "risks": {"type": "array", "items": {"type": "string"}}, "tags": {"type": "array", "items": {"type": "string"}}}, "required": ["meeting_id", "summary"]}},
        {"name": "upsert_action_item", "description": "Tạo hoặc cập nhật ActionItem", "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}, "title": {"type": "string"}, "owner": {"type": "string"}, "due_date": {"type": "string"}, "meeting_id": {"type": "string"}}, "required": ["title", "owner"]}},
        {"name": "update_action_item_status", "description": "Chuyển trạng thái ActionItem qua FSM", "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}, "status": {"type": "string"}}, "required": ["id", "status"]}}
    ])
}

/// Trả về `None` cho JSON-RPC notifications (không có `id` hoặc `notifications/*`).
pub fn handle_mcp(store: &Arc<HubStore>, req: &Value) -> Option<Value> {
    let method = req["method"].as_str().unwrap_or("");
    let has_id = req.get("id").map_or(false, |v| !v.is_null());

    // Notifications (đặc biệt `notifications/initialized`) tuyệt đối không được trả response!
    if method.starts_with("notifications/") || !has_id {
        if method == "notifications/initialized" {
            store.mark_mcp_connected("AI Client");
        }
        return None;
    }

    let rid = req.get("id").cloned().unwrap_or(Value::Null);
    let params = &req["params"];

    let reply = match method {
        "initialize" => {
            let client = params["clientInfo"]["name"].as_str().unwrap_or("AI Client");
            store.mark_mcp_connected(client);
            json!({
                "jsonrpc": "2.0",
                "id": rid,
                "result": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "transcrible-hub", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": MCP_INSTRUCTIONS
                }
            })
        }
        "ping" => json!({"jsonrpc": "2.0", "id": rid, "result": {}}),
        "tools/list" => {
            store.mark_mcp_connected("AI Client");
            json!({"jsonrpc": "2.0", "id": rid, "result": {"tools": mcp_tools()}})
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let args = &params["arguments"];
            let res: Result<Value, String> = match name {
                "get_hardware_profile" => {
                    if args["rescan"].as_bool() == Some(true) {
                        Ok(store.scan_hardware_now())
                    } else {
                        Ok(store.get_hardware())
                    }
                }
                "configure_asr" => Ok(store.update_config(&json!({
                    "asr_model": args["asr_model"].as_str().unwrap_or("pho-whisper-large-ct2"),
                    "speakers": args.get("speakers").cloned().unwrap_or_else(|| json!([])),
                    "asr_configured": true
                }))),
                "list_audio_files" => Ok(store.list_audio()),
                "start_transcription" => store.enqueue_job(args["file_name"].as_str().unwrap_or("")),
                "get_job_status" => Ok(store.list_jobs()),
                "list_meetings" => Ok(store.list_meetings()),
                "get_meeting_transcript" => store
                    .get_meeting(args["meeting_id"].as_str().unwrap_or(""))
                    .ok_or_else(|| "Meeting not found".into()),
                "search_meetings" => {
                    let q = args["query"].as_str().unwrap_or("").to_lowercase();
                    let list = store.list_meetings();
                    let matched: Vec<Value> = list
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|m| m.to_string().to_lowercase().contains(&q))
                        .collect();
                    Ok(Value::Array(matched))
                }
                "list_action_items" => {
                    let owner = args["owner"].as_str();
                    let status = args["status"].as_str();
                    let list = store.list_actions();
                    let matched: Vec<Value> = list
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|a| owner.map_or(true, |o| a["owner"].as_str() == Some(o)))
                        .filter(|a| status.map_or(true, |s| a["status"].as_str() == Some(s)))
                        .collect();
                    Ok(Value::Array(matched))
                }
                "save_meeting_analysis" => {
                    store.save_meeting_analysis(args["meeting_id"].as_str().unwrap_or(""), args)
                }
                "upsert_action_item" => store.upsert_action(args),
                "update_action_item_status" => store.update_action_status(
                    args["id"].as_str().unwrap_or(""),
                    args["status"].as_str().unwrap_or(""),
                ),
                _ => Err(format!("Unknown tool: {name}")),
            };
            match res {
                Ok(v) => json!({
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {"content": [{"type": "text", "text": v.to_string()}]}
                }),
                Err(msg) => json!({
                    "jsonrpc": "2.0",
                    "id": rid,
                    "error": {"code": -32000, "message": msg}
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": rid,
            "error": {"code": -32601, "message": format!("Unknown method: {method}")}
        }),
    };
    Some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_store(name: &str) -> Arc<HubStore> {
        let dir = std::env::temp_dir().join(format!("transcrible_hub_mcp_test_{name}"));
        Arc::new(HubStore::new(dir.clone(), dir))
    }

    #[test]
    fn notifications_return_none() {
        let store = temp_store("notif");
        let req = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle_mcp(&store, &req).is_none());

        let no_id = json!({"jsonrpc": "2.0", "method": "ping"});
        assert!(handle_mcp(&store, &no_id).is_none());
    }

    #[test]
    fn ping_returns_empty_result() {
        let store = temp_store("ping");
        let req = json!({"jsonrpc": "2.0", "id": 7, "method": "ping"});
        let resp = handle_mcp(&store, &req).expect("ping must return a response");
        assert_eq!(resp["id"], 7);
        assert_eq!(resp["result"], json!({}));
    }

    #[test]
    fn initialize_includes_instructions() {
        let store = temp_store("init");
        let req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"clientInfo": {"name": "TestAgent"}}
        });
        let resp = handle_mcp(&store, &req).expect("initialize must return a response");
        assert_eq!(resp["result"]["protocolVersion"], "2025-03-26");
        assert!(resp["result"]["instructions"].as_str().unwrap_or("").contains("get_hardware_profile"));
        let _ = std::fs::remove_dir_all(PathBuf::from(&store.base_dir));
    }
}
