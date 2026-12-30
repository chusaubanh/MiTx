# Đặc tả kỹ thuật: Transcrible Hub (`rattle_hub`)

> Ứng dụng tổng hợp & phân tích cuộc họp End-to-End, xây dựng bằng **[anthropics/rattle](https://github.com/anthropics/rattle)** (chạy trong WSL2 Ubuntu), mở cổng **MCP** (`Streamable HTTP` + `stdio`) và **Web Dashboard** trên `http://127.0.0.1:8765`, kết nối trực tiếp với pipeline gỡ băng CUDA của `Transcrible` trên Windows.

---

## 1. Kiến trúc tổng thể

```text
Windows Host (RTX 3050 8GB, 32GB RAM)
├── Trình duyệt ──────────► http://127.0.0.1:8765/         (Web Dashboard tĩnh)
├── AI Client (MCP) ──────► http://127.0.0.1:8765/mcp      (Streamable HTTP)
│                       └── wsl ... rattle_hub --stdio     (chế độ stdio)
└── Python Worker ◄─────── WSL2 interop (python.exe)       (quét máy & gỡ băng CUDA)
                            ▲
WSL2 Ubuntu (x86-64 Linux)  │
└── rattle_hub_server (biên dịch từ Rattle, build trong ~/rattle-build)
    ├── HTTP/1.1 Server (static web + /api/* + /mcp)
    ├── MCP JSON-RPC 2.0 Engine (handshake tracking + 12 tools)
    ├── Verified Core Modules (AnTT contracts: parser, path guard, action state machine)
    └── File Storage (Markdown + JSON trên /mnt/d/.../Transcrible/data)
```

---

## 2. Cấu trúc thư mục

```text
Transcrible/
├── Input/                              ← Audio gốc (không sửa/xóa)
├── Output/                             ← Biên bản .txt / .raw.txt từ Transcrible
├── data/                               ← Kho dữ liệu phân tích mới (100% local, JSON/MD)
│   ├── hardware.json                   ← Kết quả quét máy Windows (CPU, RAM, GPU, FFmpeg)
│   ├── hub_config.json                 ← Model ASR đã chốt, speakers, trạng thái onboarding
│   ├── jobs.json                       ← Hàng đợi & trạng thái job gỡ băng
│   ├── actions.json                    ← Danh sách ActionItem xuyên suốt các cuộc họp
│   ├── people.json                     ← Hồ sơ tổng hợp theo người tham gia / chủ đề
│   └── meetings/
│       └── <meeting_id>.json           ← Metadata + summary/decisions/tags AI ghi ngược
└── rattle_hub/
    ├── HARNESS.md                      ← Quy chuẩn thiết kế & kiểm thử giao diện
    ├── docs/SPEC.md                    ← File đặc tả này
    ├── bridge/
    │   └── win_worker.py               ← Cầu nối Python trên Windows (hardware scan + ASR job)
    ├── src/                            ← Mã nguồn Rattle (sync/build trong WSL2 ext4)
    │   ├── main.rt                     ← Entrypoint CLI (--port, --data-dir, --stdio)
    │   ├── path_guard.rt               ← [AnTT contract] Chống path traversal
    │   ├── json_rpc.rt                 ← [AnTT contract] Parser HTTP + JSON-RPC 2.0
    │   ├── action_fsm.rt               ← [AnTT contract] State machine ActionItem
    │   ├── storage.rt                  ← Đọc/ghi Markdown + JSON trên data/ và Output/
    │   ├── mcp.rt                      ← Dispatcher 12 MCP tools + theo dõi handshake
    │   └── http_server.rt              ← TCP socket Linux, phục vụ web/ + /api/* + /mcp
    ├── web/                            ← Giao diện Web Dashboard tĩnh (không framework nặng)
    │   ├── tokens.css
    │   ├── app.css
    │   ├── index.html
    │   └── app.js
    └── tests/
        └── fixtures/                   ← Dữ liệu giả lập để test & chụp ảnh (không lộ dữ liệu thật)
```

---

## 3. Luồng Onboarding 3 bước tự động

1. **Bước 1 — Quét phần cứng (`hardware_scanned`):**
   * Khi server khởi động (hoặc bấm "Quét lại máy"), server gọi `bridge/win_worker.py --scan-hardware` và lưu kết quả vào `data/hardware.json` (CPU, số nhân, RAM GB, GPU/VRAM, FFmpeg, danh sách model ASR khả dụng).
2. **Bước 2 — Chờ kết nối MCP (`mcp_connected`):**
   * Dashboard hiển thị cấu hình copy 1 chạm cho AI Client (`http://127.0.0.1:8765/mcp` và lệnh `stdio`).
   * Ngay khi bất kỳ AI Client nào gửi `initialize` / `tools/list` vào `/mcp` (hoặc `--stdio`), server đánh dấu `mcp_connected = true`, ghi `last_mcp_client` + timestamp và tự mở khóa Bước 3.
3. **Bước 3 — Chọn model ASR & cấu hình người nói (`asr_configured`):**
   * AI Client gọi `get_hardware_profile`, tư vấn model phù hợp (`pho-whisper-large-ct2`, `pho-whisper-small-ct2`, `pho-whisper-base-ct2`, hoặc `quan-transcribe-1.0`) và gọi `configure_asr` (hoặc người dùng xác nhận trực tiếp trên Dashboard).

---

## 4. Mô hình dữ liệu (JSON + Markdown)

### `data/meetings/<meeting_id>.json`
```json
{
  "id": "2026-12-22_check-in-anh-phuong",
  "date": "2026-12-22",
  "title": "Check-in Anh Phương",
  "participants": ["Thiều Duyên", "Anh Phương"],
  "transcript_file": "Output/2026-12-22_Check-in Anh Phương 22-12-2026.txt",
  "analysis_status": "analyzed",
  "summary": "Tóm tắt ngắn do AI Client ghi ngược qua MCP.",
  "decisions": ["Chốt lịch chạy chiến dịch Q1"],
  "risks": ["Thiếu dữ liệu đo lường tuần trước"],
  "tags": ["check-in", "Q1"],
  "updated_at": "2026-12-30T14:00:00+07:00"
}
```

### `data/actions.json`
```json
[
  {
    "id": "act-001",
    "title": "Hoàn thiện báo cáo tiến độ tuần 52",
    "owner": "Anh Phương",
    "due_date": "2026-12-31",
    "status": "in_progress",
    "meeting_id": "2026-12-22_check-in-anh-phuong",
    "history": [
      { "at": "2026-12-22", "from": "todo", "to": "in_progress", "note": "Cập nhật từ buổi check-in" }
    ]
  }
]
```

### `data/people.json`
Tổng hợp động theo từng người tham gia (`name`, `role`, `meeting_count`, `open_actions`, `done_actions`, `recent_topics`).

---

## 5. Bộ 12 MCP Tools (JSON-RPC 2.0 tại `/mcp` & `--stdio`)

| Nhóm | Tool | Mô tả |
|---|---|---|
| **Onboarding & ASR** | `get_hardware_profile` | Đọc cấu hình phần cứng máy từ `hardware.json` (có tùy chọn quét lại). |
| | `configure_asr` | Chốt `asr_model`, `device`, `compute_type`, `speakers` vào `hub_config.json` & `config.json`. |
| | `list_audio_files` | Liệt kê file audio trong `Input/` kèm trạng thái đã gỡ băng hay chưa. |
| | `start_transcription` | Đẩy 1 file audio vào hàng đợi và kích hoạt `win_worker.py` gỡ băng. |
| | `get_job_status` | Xem tiến độ/kết quả các job gỡ băng hiện tại. |
| **Đọc & Tìm kiếm** | `list_meetings` | Danh sách cuộc họp (lọc theo người tham gia, ngày, trạng thái phân tích). |
| | `get_meeting_transcript` | Đọc toàn văn biên bản `.txt` gốc + phần phân tích hiện có của 1 cuộc họp. |
| | `search_meetings` | Tìm kiếm từ khóa xuyên suốt toàn bộ biên bản & tóm tắt. |
| | `list_action_items` | Lọc danh sách ActionItem theo `owner`, `status`, `meeting_id`. |
| **Ghi ngược (Write-back)** | `save_meeting_analysis` | Ghi `summary`, `decisions`, `risks`, `tags`, `participants` cho 1 cuộc họp. |
| | `upsert_action_item` | Tạo mới hoặc cập nhật thông tin ActionItem. |
| | `update_action_item_status` | Chuyển trạng thái ActionItem qua state machine đã chứng minh (`todo ↔ in_progress ↔ blocked → done`). |

---

## 6. REST API cho Web Dashboard (`127.0.0.1:8765`)

| Method & Path | Chức năng |
|---|---|
| `GET /` & `GET /assets/*` | Phục vụ Web Dashboard tĩnh từ `rattle_hub/web/`. |
| `GET /api/health` | Kiểm tra server sống, phiên bản, đường dẫn data. |
| `GET /api/onboarding` | Trả trạng thái 3 bước + `hardware.json` + trạng thái kết nối MCP + cấu hình copy. |
| `POST /api/hardware/scan` | Kích hoạt quét lại phần cứng Windows. |
| `POST /api/config/asr` | Lưu cấu hình model ASR & speakers từ giao diện. |
| `GET /api/audio` & `POST /api/jobs` | Xem danh sách `Input/` và bắt đầu job gỡ băng. |
| `GET /api/jobs` | Lấy danh sách & tiến độ các job gỡ băng. |
| `GET /api/meetings` & `GET /api/meetings/:id` | Timeline cuộc họp & chi tiết (kèm biên bản gốc `.txt` và phần AI phân tích). |
| `GET /api/actions` & `PATCH /api/actions/:id` | Bảng Action Items & cập nhật nhanh trạng thái. |
| `GET /api/stats` | Số liệu cho biểu đồ tiến độ (tỉ lệ hoàn thành, việc theo người, tần suất họp). |
| `POST /mcp` | Cổng MCP Streamable HTTP (JSON-RPC 2.0). |

---

## 7. Ba module lõi có AnTT Contracts (`requires` / `ensures`)

1. **`path_guard.rt` — Chống Path Traversal:**
   * *Contract*: Với mọi đường dẫn tương đối `rel` do client gửi vào, `safe_join(root, rel)` chỉ trả `Ok(path)` khi `rel` không rỗng, không chứa `..`, không bắt đầu bằng `/` hoặc `\`, và không chứa byte null (`\0`). Đảm bảo server không bao giờ đọc/ghi ngoài `data/` và `Output/`.
2. **`action_fsm.rt` — State Machine cho ActionItem:**
   * *Contract*: Biểu diễn 4 trạng thái `Todo(0)`, `InProgress(1)`, `Blocked(2)`, `Done(3)`. Chứng minh hàm `transition(curr, next)` chỉ cho phép các chuyển đổi hợp lệ và bảo toàn bất biến: mọi `ActionItem` ở trạng thái `Done` chỉ có thể quay lại `InProgress` (reopen), không bao giờ nhảy về trạng thái không xác định.
3. **`json_rpc.rt` — Bounds-safe Parser cho khung HTTP & JSON-RPC:**
   * *Contract*: Kiểm tra độ dài header/body nằm trong giới hạn `MAX_BODY_BYTES`, mọi chỉ số cắt lát (slice index) đều chứng minh `start <= end <= buf.len()` tại thời điểm biên dịch, không panic và không đọc ngoài biên bộ nhớ.
