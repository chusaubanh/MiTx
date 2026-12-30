# Hướng dẫn dành cho AI Agent: Cài đặt & Vận hành Transcrible trên máy mới

Tài liệu này là **giao thức chuẩn (Standard Operating Procedure)** dành cho AI Agent (Antigravity, Claude Code, Cursor, Codex...) khi người dùng yêu cầu setup hoặc vận hành Transcrible trên máy tính này.

---

## 🤖 QUY TRÌNH SETUP TỰ ĐỘNG DÀNH CHO AI AGENT (4 BƯỚC)

Khi người dùng yêu cầu: *"Setup hệ thống gỡ băng / transcribe trên máy này"* hoặc *"Đọc file AGENTS.md và cài đặt"*, bạn (AI Agent) hãy thực hiện lần lượt 4 bước sau:

### Bước 1: Chẩn đoán Phần cứng & Môi trường (Hardware Spec Check)
Chạy lệnh kiểm tra phần cứng không chặn tương tác:
```cmd
python setup.py --check-only
```
Hoặc chạy qua file batch nếu đang dùng shell cmd:
```cmd
.\setup.bat --check-only
```
**Nhiệm vụ của Agent:**
1. **Kiểm tra GPU & VRAM**:
   - Nếu có GPU NVIDIA với VRAM >= 4GB: Hệ thống sẽ tự kích hoạt GPU CUDA (`float16`) siêu tốc.
   - Nếu không có GPU NVIDIA hoặc VRAM < 4GB: Hệ thống sẽ chạy CPU (`int8`) ổn định.
2. **Kiểm tra FFmpeg**:
   - Nếu FFmpeg chưa cài đặt trong PATH: Hãy hướng dẫn người dùng chạy PowerShell Admin lệnh:
     `winget install Gyan.FFmpeg`
3. **Kiểm tra thư viện Python**:
   - Nếu phát hiện thư viện bị thiếu: Chạy lệnh cài đặt:
     `pip install -r app/requirements.txt`

---

### Bước 2: Phỏng vấn Người dùng về Cấu hình Người nói (User Interview)
AI Agent **bắt buộc phải hỏi người dùng 2 câu hỏi ngắn** trước khi hoàn tất setup:
1. *"Cuộc họp của bạn thường có mấy người tham gia chính? (1 người, 2 người hay nhiều người?)"*
2. *"Tên cụ thể của từng người nói là gì? (Ví dụ: Thiều Duyên & Anh Phương, hoặc Thiều Duyên & Thuỳ Linh, hoặc tên tuỳ chỉnh khác?)"*

---

### Bước 3: Áp dụng Cấu hình vào `config.json`
Sau khi nhận được câu trả lời từ người dùng, Agent áp dụng cấu hình bằng lệnh:
```cmd
python setup.py --speakers "<Tên_Người_1>,<Tên_Người_2>"
```
*(Hoặc `python setup.py --default` nếu người dùng muốn dùng cấu hình mặc định: Thiều Duyên & Anh Phương).*

Lệnh này sẽ tự động:
- Ghi cấu hình chuẩn vào `config.json`.
- Khởi tạo thư mục `Input/` và `Output/`.

---

### Bước 4: Kiểm thử Hệ thống & Báo cáo Sẵn sàng
Chạy lệnh kiểm tra cuối cùng:
```cmd
.\transcribe.bat --list
```
Báo cáo cho người dùng:
- Cấu hình phần cứng máy (GPU/CPU, RAM, FFmpeg).
- Tên những người nói đã được thiết lập.
- Cách sử dụng: Thả file ghi âm vào thư mục `Input/` rồi báo Agent gỡ băng.

---

## 🎙️ QUY TRÌNH GỠ BĂNG CUỘC HỌP HÀNG NGÀY

Sau khi đã setup xong, khi người dùng yêu cầu gỡ băng hoặc có file audio mới trong thư mục `Input/`:
1. **Xem danh sách file**: `.\transcribe.bat --list`
2. **Gỡ băng file cụ thể**: `.\transcribe.bat "tên_file.m4a" --json`
3. **Gỡ băng toàn bộ**: `.\transcribe.bat --all --json`
4. **Quy tắc bảo toàn dữ liệu**:
   - Tuyệt đối không xóa hoặc đổi tên file audio trong `Input/`.
   - File kết quả luôn được ghi vào `Output/YYYY-MM-DD_<tên_file>.txt`.
   - Sao lưu bản thô sang `.raw.txt`, sau đó hiệu đính các lỗi phát âm STT và thuật ngữ công việc theo ngữ cảnh.
