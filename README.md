<div align="center">

<img src="rattle_hub/assets/favicon.svg" width="80" height="80" alt="MiTx logo" />

# MiTx

**Sổ tay Cuộc họp thuần Native Rust cho Windows**  
Gỡ băng tiếng Việt cục bộ · Tóm tắt & quản lý việc cần làm · Kết nối trực tiếp AI Agent qua MCP

[![Rust](https://img.shields.io/badge/Rust-Native%20Desktop-18181B?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white)](#cài-đặt--sử-dụng-nhanh)
[![TinyASR](https://img.shields.io/badge/TinyASR-35%20MB%20INT4-F59E0B?style=flat-square)](#so-sánh-2-chế-độ-nhận-dạng)
[![MCP](https://img.shields.io/badge/MCP-12%20Tools-10B981?style=flat-square)](#tích-hợp-trợ-lý-ai-mcp)
[![Safety](https://img.shields.io/badge/forbid(unsafe__code)-100%25%20Safe-2563EB?style=flat-square)](#kiến-trúc--cấu-trúc-dự-án)
[![License](https://img.shields.io/badge/License-MIT-6B7280?style=flat-square)](LICENSE)

<br />

<img src="docs/screenshots/meetings-light.png" alt="Giao diện MiTx — Sổ tay Cuộc họp (Light Mode)" width="100%" />

</div>

---

## Tại sao chọn MiTx?

**MiTx** được xây dựng dành cho **người dùng không rành kỹ thuật**: mở app, kéo thả file ghi âm vào cửa sổ, bấm gỡ băng — và đọc, sao chép hoặc nhờ trợ lý AI tóm tắt ngay trong **1 cú nhấp chuột**.

| | Tính năng nổi bật |
|---|---|
| **Siêu nhẹ, không cần GPU** | Tích hợp sẵn [**TinyASR**](https://github.com/dkaraush/tinyasr) (INT4 Zipformer, ~35 MB) chạy **thuần Rust**, tự tải model lần đầu, không cần Python, không cần Conda hay card đồ họa rời. |
| **Chế độ GPU chuẩn cao nhất** | Tùy chọn **PhoWhisper Large (CT2 · fp16)** cho máy có GPU NVIDIA, độ chính xác tiếng Việt tối ưu và hỗ trợ tách tên người nói. |
| **100% cục bộ & riêng tư** | Toàn bộ file âm thanh, biên bản và danh sách việc cần làm đều lưu ngay trên máy (`Input/`, `Output/`, `data/`). Không tải dữ liệu họp lên máy chủ bên thứ ba. |
| **Thao tác 1-click sau khi gỡ băng** | Gỡ xong tự thông báo & cập nhật ngay, kèm 4 nút hành động liền tay: **`Xem biên bản →`**, **`Copy nội dung`**, **`Nhờ AI tóm tắt`**, **`Mở file`**. |
| **Kiểm soát hàng chờ thông minh** | Có sẵn nút **`Dừng`** từng lượt và **`Dừng tất cả`** để giải phóng hàng chờ khi cần, chặn hoàn toàn lỗi kẹt tiến trình cũ. |
| **Trợ lý AI qua MCP** | Tích hợp **MCP Server** (STDIO & Streamable HTTP) với **12 công cụ**. Hỗ trợ gắn tự động 1-click cho **Antigravity**, **Cursor**, **Claude Desktop** hoặc 1 nút copy cho mọi AI Client khác. |
| **Giao diện Apple Minimalist** | Hai chế độ **Sáng / Tối**, kéo-thả âm thanh 0-click, tìm kiếm xuyên biên bản, `Ctrl+K` Command Palette, Smart Radar cảnh báo việc quá hạn/treo nhiều tuần. |

---

## Giao diện ứng dụng

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/meetings-light.png" alt="Cuộc họp — Light Mode" /><br />
      <sub><b>Cuộc họp (Sáng)</b> — Đọc biên bản, tóm tắt AI & trích đoạn tìm kiếm</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/meetings-dark.png" alt="Cuộc họp — Dark Mode" /><br />
      <sub><b>Cuộc họp (Tối)</b> — Đồng bộ toàn bộ bảng màu & control macOS</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/queue-light.png" alt="Gỡ băng mới" /><br />
      <sub><b>Gỡ băng mới</b> — Kéo-thả file, tiến độ trực tiếp, Dừng / Dọn lịch sử</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/setup-light.png" alt="Cài đặt & Kết nối AI" /><br />
      <sub><b>Cài đặt & AI</b> — Quét cấu hình, gắn MCP 1-click & chọn model</sub>
    </td>
  </tr>
</table>

> *Toàn bộ ảnh chụp màn hình đều sử dụng bộ dữ liệu giả lập (`--fixtures`) — không chứa nội dung cuộc họp thực tế.*

---

## So sánh 2 chế độ nhận dạng

| Tiêu chí | TinyASR Siêu nhẹ (`tinyasr-vi-int4`) | PhoWhisper Large (`pho-whisper-large-ct2`) |
|---|---|---|
| **Dung lượng model** | ~35 MB (+ VAD ~2.1 MB, TinyPar ~0.8 MB) | ~3 GB (CT2) |
| **Yêu cầu phần cứng** | Chạy mượt trên **mọi CPU**, không cần GPU | Khuyên dùng GPU NVIDIA ≥ 4 GB VRAM (CUDA) |
| **Cài Python / Conda** | **Không cần** (thuần Rust) | Cần môi trường Python (`setup.bat`) |
| **Tốc độ đo thực tế** *(i5-10400F, 8 luồng CPU)* | **~1.33s cho 30s audio** (~22.5× realtime) | Nhanh với CUDA `fp16` |
| **Tách người nói** | Một luồng có mốc thời gian `[MM:SS]` | Có (hỗ trợ gán tên người nói) |
| **Phù hợp khi** | Máy yếu, gỡ băng nhanh, dùng ngay không cài đặt | Cuộc họp dài cần độ chính xác tối đa & tách vai |

---

## Cài đặt & Sử dụng nhanh

### Yêu cầu tối thiểu
- **Windows 10 / 11** (64-bit)
- **FFmpeg** trong `PATH` (`winget install Gyan.FFmpeg`)
- **Rust toolchain** (chỉ cần khi tự biên dịch từ mã nguồn)

### Chạy ứng dụng Desktop (`MiTx`)

```powershell
git clone https://github.com/chusaubanh/MiTx.git
cd MiTx/rattle_hub

# Biên dịch bản release tối ưu
cargo build --release

# Mở ứng dụng
.\start_hub.bat
# hoặc chạy trực tiếp:
.\target\release\transcrible-hub.exe
```

> **Kiểm thử với dữ liệu mẫu (không đụng tới `Input/` hay `Output/` thật):**
> ```powershell
> .\target\release\transcrible-hub.exe --fixtures
> ```

### Quy trình 3 bước cho người dùng mới
1. **Kéo thả file ghi âm** (`.m4a`, `.mp3`, `.wav`, `.flac`, `.ogg`, `.mp4`, `.webm`) vào bất kỳ đâu trên cửa sổ **MiTx** — app tự sao chép vào `Input/` (không bao giờ xóa/đổi tên bản gốc).
2. Vào **Cài đặt & AI → Bước 3**, chọn **`TinyASR Siêu nhẹ (35 MB · Không cần GPU/Python)`** (hoặc `PhoWhisper Large` nếu có GPU), bấm **Lưu thiết lập**.
3. Quay lại **Gỡ băng mới**, bấm **`Gỡ băng`** → xong bấm **`Xem biên bản →`**, **`Copy nội dung`** hoặc **`Nhờ AI tóm tắt`**.

### Pipeline CLI tùy chọn (PhoWhisper + tách người nói)

Nếu muốn chạy gỡ băng qua dòng lệnh bằng Python/CUDA:

```powershell
.\setup.bat
.\transcribe.bat --list
.\transcribe.bat "hop-tuan.m4a" --json
```

---

## Tích hợp Trợ lý AI (MCP)

**MiTx** mở sẵn máy chủ **Model Context Protocol (MCP)** hỗ trợ cả **STDIO** (hoạt động kể cả khi đã đóng cửa sổ app) và **Streamable HTTP** (`http://127.0.0.1:8765/mcp`).

### Cách nhanh nhất (trong app)
Mở tab **Cài đặt & AI → Bước 2**:
- Bấm **`Gắn tự động`** cho **Antigravity** / **Cursor** / **Claude Desktop**, **hoặc**
- Bấm **`Copy để AI tự kết nối`** rồi dán thẳng vào khung chat của AI Agent.

### Cấu hình thủ công (STDIO)

```json
{
  "mcpServers": {
    "transcrible-hub": {
      "command": "C:\\duong-dan\\MiTx\\rattle_hub\\target\\release\\transcrible-hub.exe",
      "args": ["--stdio"]
    }
  }
}
```

### Danh sách 12 MCP Tools

| Nhóm | Công cụ |
|---|---|
| **Cấu hình & Gỡ băng** | `get_hardware_profile`, `configure_asr`, `list_audio_files`, `start_transcription`, `get_job_status` |
| **Đọc & Tìm kiếm** | `list_meetings`, `get_meeting_transcript`, `search_meetings`, `list_action_items` |
| **Ghi ngược lên UI** | `save_meeting_analysis`, `upsert_action_item`, `update_action_item_status` |

Xem hướng dẫn đầy đủ cho AI Agent tại [`rattle_hub/MCP_AGENT_GUIDE.md`](rattle_hub/MCP_AGENT_GUIDE.md).

---

## Kiến trúc & Cấu trúc dự án

```text
MiTx/
├── rattle_hub/                 # Ứng dụng Desktop Native Rust (#![forbid(unsafe_code)])
│   ├── src/
│   │   ├── main.rs             # Entry point, MCP HTTP/STDIO server, CLI flags
│   │   ├── gui.rs              # 4 màn hình Apple Minimalist, Ctrl+K, Drag & Drop
│   │   ├── theme.rs            # Bảng màu Light/Dark, component chuẩn macOS
│   │   ├── asr_tiny.rs         # Engine TinyASR thuần Rust + tự tải model lần đầu
│   │   ├── storage.rs          # Kho Markdown/JSON, hàng chờ, hủy tiến trình, Radar
│   │   ├── mcp.rs              # 12 MCP tools (JSON-RPC 2.0)
│   │   ├── mcp_installer.rs    # Dò & gắn tự động MCP cho AI Client
│   │   ├── action_fsm.rs       # Máy trạng thái công việc (done chỉ mở về in_progress)
│   │   ├── path_guard.rs       # Chống path traversal
│   │   └── icon.rs             # Biểu tượng thương hiệu MiTx
│   ├── assets/                 # icon.ico & favicon.svg
│   ├── bridge/win_worker.py    # Cầu nối tùy chọn sang PhoWhisper Python/GPU
│   ├── tests/fixtures/         # Dữ liệu mẫu sạch dùng cho chụp ảnh & kiểm thử UI
│   ├── HARNESS.md              # Bộ tiêu chuẩn kiểm tra giao diện & UX
│   └── MCP_AGENT_GUIDE.md      # Giao thức chuẩn cho AI Agent kết nối
├── docs/screenshots/           # Ảnh chụp giao diện mẫu
├── app/                        # Pipeline Python PhoWhisper + tách người nói
├── setup.bat / transcribe.bat  # Kịch bản cài đặt & gỡ băng CLI tùy chọn
└── LICENSE                     # MIT License
```

### Bảo mật & Quy tắc dữ liệu
- **An toàn bộ nhớ:** Toàn bộ crate `transcrible-hub` bật `#![forbid(unsafe_code)]`.
- **Bảo toàn bản ghi gốc:** Không bao giờ xóa hoặc đổi tên file trong `Input/`; bản thô luôn được sao lưu với đuôi `.raw.txt`.
- **Không lộ dữ liệu riêng tư:** `.gitignore` chặn sẵn `/Input/`, `/Output/`, `/data/`, `/config.json`, model nặng và file âm thanh.

---

## Kiểm thử

```powershell
cd rattle_hub
cargo test
```

Hiện tại gồm **14/14 unit test** bao phủ `path_guard`, `action_fsm`, `mcp`, `mcp_installer`, `asr_tiny`, `storage` (Smart Radar, dịch lỗi tiếng Việt, hủy tiến trình hàng chờ, liên kết biên bản sau gỡ băng).

---

## Ghi công

- [**dkaraush/tinyasr**](https://github.com/dkaraush/tinyasr) — Thư viện ASR thuần Rust không dependency & bộ model INT4 tiếng Việt siêu nhẹ.
- [**VinAI PhoWhisper**](https://github.com/VinAIResearch/PhoWhisper) — Mô hình nhận dạng tiếng Việt độ chính xác cao.
- [**eframe / egui**](https://github.com/emilk/egui) — Framework GUI thuần Rust mượt mà, nhẹ máy.

## Giấy phép

Phát hành theo giấy phép [**MIT License**](LICENSE) © 2026 [chusaubanh](https://github.com/chusaubanh).
