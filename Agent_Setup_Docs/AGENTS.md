# GIAO THỨC CHUẨN DÀNH CHO AI AGENT: THIẾT LẬP TRANSCRIBLE

Tài liệu này là chỉ thị hành động dành cho AI Agent (Antigravity, Claude Code, Cursor, Codex, Copilot...) khi được yêu cầu: *"Setup hệ thống gỡ băng Transcrible trên máy này"*.

---

## 🤖 4 BƯỚC AGENT PHẢI THỰC HIỆN TỰ ĐỘNG

### 1. Bước 1: Kiểm tra Spec máy tính
Agent chạy lệnh kiểm tra phần cứng qua terminal:
- Quét GPU: `nvidia-smi` (xem có GPU NVIDIA và VRAM >= 4GB hay không để quyết định chạy CUDA `float16` hay CPU `int8`).
- Quét FFmpeg: `ffmpeg -version` (nếu thiếu, hướng dẫn chạy: `winget install Gyan.FFmpeg`).
- Quét RAM & Python: Đảm bảo có Python >= 3.10.

### 2. Bước 2: Phỏng vấn người dùng
Agent **bắt buộc dừng lại hỏi người dùng 2 câu hỏi**:
1. *"Cuộc họp của bạn thường gồm mấy người tham gia chính? (1 người, 2 người hay nhiều người? - Mặc định: 2 người)"*
2. *"Tên cụ thể của từng người nói là gì? (Ví dụ: Thiều Duyên & Anh Phương, hoặc tên khác?)"*

### 3. Bước 3: Dựng mã nguồn & Cài đặt môi trường
- Agent đọc file `SETUP_SPEC.md` nằm cùng thư mục để lấy mã nguồn chuẩn.
- Ghi các file vào thư mục làm việc:
  - `config.json` (ghi tên người nói và chế độ GPU/CPU).
  - `Input/` & `Output/` (khởi tạo 2 thư mục này).
  - `app/pipeline.py` & `app/requirements.txt`.
  - `transcribe.py` & `transcribe.bat`.
- Cài đặt thư viện: `pip install -r app/requirements.txt`.

### 4. Bước 4: Kiểm thử & Bàn giao
- Chạy: `.\transcribe.bat --list`.
- Báo cáo kết quả và thông báo người dùng chỉ cần thả file audio vào `Input/` rồi yêu cầu Agent gỡ băng.
