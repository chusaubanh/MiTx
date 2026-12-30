# Hướng dẫn kết nối MCP cho AI Agent · Transcrible Hub

Tài liệu này giúp **AI Agent** (Antigravity, Claude Desktop, Cursor, Claude Code) đọc và kết nối trực tiếp vào **Sổ tay Cuộc họp · Transcrible Hub** (`transcrible-hub.exe`).

---

## Cách 1: Kết nối STDIO (Khuyên dùng)

Hoạt động với mọi AI Client **ngay cả khi người dùng đã đóng cửa sổ ứng dụng**:

```json
{
  "mcpServers": {
    "transcrible-hub": {
      "command": "D:\\Total_AI\\02_Audio_Voice_AI\\Web_Apps\\Transcrible\\rattle_hub\\target\\release\\transcrible-hub.exe",
      "args": ["--stdio"]
    }
  }
}
```

> **Lưu ý cho AI Agent:** Khi muốn kiểm thử bằng dữ liệu mẫu (không đụng `Output/` thật), thêm `"--fixtures"` vào `args`.

---

## Cách 2: Kết nối Streamable HTTP (khi cửa sổ app đang mở)

Cửa sổ `transcrible-hub.exe` tự mở cổng MCP cục bộ tại `http://127.0.0.1:8765/mcp` (hỗ trợ `POST /mcp`, `OPTIONS /mcp` CORS, `DELETE /mcp`, header `Mcp-Session-Id`, và trả `202 Accepted` cho JSON-RPC notifications như `notifications/initialized`).

```json
{
  "mcpServers": {
    "transcrible-hub": {
      "url": "http://127.0.0.1:8765/mcp"
    }
  }
}
```

Kiểm tra nhanh server đang chạy:
```powershell
Invoke-RestMethod "http://127.0.0.1:8765/api/health"
```

---

## Quy trình 3 bước AI Agent thực hiện ngay sau khi kết nối

1. **Đọc phần cứng máy:** Gọi tool `get_hardware_profile` để xem CPU, RAM, GPU CUDA và FFmpeg.
2. **Tư vấn & chốt cấu hình gỡ băng:** Gợi ý model phù hợp (`pho-whisper-large-ct2` cho GPU ≥ 4 GB VRAM, `quan-transcribe-1.0` nếu ưu tiên tốc độ tiếng Việt thuần, `pho-whisper-small-ct2`/`base` cho CPU), rồi gọi `configure_asr`.
3. **Tổng hợp & ghi ngược cuộc họp:**
   - Gọi `list_meetings` → `get_meeting_transcript` để đọc biên bản gốc.
   - Rút tóm tắt, quyết định, rủi ro → gọi `save_meeting_analysis`.
   - Rút các cam kết → gọi `upsert_action_item` hoặc `update_action_item_status` (lưu ý: trạng thái `done` chỉ có thể mở lại về `in_progress`).

---

## Danh sách 12 MCP Tools

- **Onboarding & Gỡ băng:** `get_hardware_profile`, `configure_asr`, `list_audio_files`, `start_transcription`, `get_job_status`
- **Đọc & Tìm kiếm:** `list_meetings`, `get_meeting_transcript`, `search_meetings`, `list_action_items`
- **Ghi ngược:** `save_meeting_analysis`, `upsert_action_item`, `update_action_item_status`
