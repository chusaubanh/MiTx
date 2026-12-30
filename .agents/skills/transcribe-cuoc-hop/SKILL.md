---
name: transcribe-cuoc-hop
description: Tự động gỡ băng (speech-to-text) bản ghi âm cuộc họp thành file .txt có gán tên người nói (Thiều Duyên - nữ, Anh Phương - nam). Kích hoạt khi người dùng yêu cầu "transcribe", "gỡ băng", "bóc băng" hoặc khi phát hiện file audio mới trong thư mục Transcrible.
---

# Quy trình Gỡ băng Cuộc họp (Transcrible Pipeline)

Quy trình chuẩn dành cho AI Agent (Antigravity) để thực thi việc gỡ băng âm thanh cuộc họp tự động, đảm bảo trung thực tuyệt đối với âm thanh gốc, gán đúng nhãn người nói và lưu vào thư mục `Output/`.

## 1. Khi nào kích hoạt Skill này?
- Người dùng nói: "gỡ băng", "transcribe", "bóc băng", "chuyển audio thành text", "xử lý file ghi âm"...
- Người dùng chỉ định một file audio cụ thể (ví dụ: `transcribe file hop-tuan.m4a`).
- Có file audio mới được thêm vào thư mục `Input/` (hoặc thư mục gốc `d:\Gom\Transcrible\`).

---

## 2. Các bước thực hiện của Agent

### Bước 1: Quét và kiểm tra file audio
Chạy lệnh liệt kê các file audio trong thư mục để kiểm tra file nào chưa được gỡ băng:
```powershell
.\transcribe.bat --list
```
Hoặc kiểm tra file cụ thể mà người dùng yêu cầu.

### Bước 2: Chạy pipeline gỡ băng
Sử dụng công cụ `run_command` để thực thi script pipeline CLI:

- **Gỡ băng một file cụ thể**:
  ```powershell
  .\transcribe.bat "tên_file_audio.m4a" --json
  ```
- **Gỡ băng tất cả các file chưa xử lý**:
  ```powershell
  .\transcribe.bat --all --json
  ```
- **Ghi đè transcript cũ** (nếu người dùng yêu cầu gỡ băng lại):
  ```powershell
  .\transcribe.bat "tên_file_audio.m4a" --overwrite --json
  ```

> [!TIP]
> Cờ `--json` sẽ trả về kết quả có cấu trúc: đường dẫn file output, thời lượng, số đoạn, số vị trí `[không nghe rõ]`, F0 giọng nam/nữ để Agent dễ phân tích và báo cáo.

### Bước 3: Kiểm tra chất lượng transcript
Sau khi pipeline hoàn tất:
1. Đọc nội dung file transcript vừa được tạo trong `Output/YYYY-MM-DD_<tên_file>.txt`.
2. Rà soát nhanh theo checklist:
   - **Nhãn người nói**: Đã gán đúng `Thiều Duyên:` (nữ) và `Anh Phương:` (nam) chưa? Có cảnh báo F0 không?
   - **Vị trí không rõ**: Có bao nhiêu đoạn `[không nghe rõ]`? Có đoạn nào bất thường không?
   - **Định dạng**: Các lượt nói cách nhau 1 dòng trống, không có timestamp, số liệu ghi bằng chữ số (`30%`, `500 nghìn`).

### Bước 4: Báo cáo kết quả cho người dùng
Trình bày kết quả ngắn gọn và chuyên nghiệp:
- Đường dẫn clickable đến file transcript: `[tên_file.txt](file:///d:/Gom/Transcrible/Output/...)`.
- Thống kê: Thời lượng ghi âm, số đoạn nói, số vị trí `[không nghe rõ]`.
- Cảnh báo người dùng nếu có đoạn cần nghe lại thủ công hoặc nếu xuất hiện giọng người nói thứ 3 / F0 khó phân biệt.

---

## 3. Quy tắc cốt lõi về nội dung
1. **Trung thực tuyệt đối**: Không đoán từ khi âm thanh bị rè, nhỏ hoặc đè tiếng. Chấp nhận `[không nghe rõ]` thay vì bịa nội dung.
2. **Nhãn người nói**:
   - Nữ = `Thiều Duyên:`
   - Nam = `Anh Phương:`
   - Giọng lạ = `Người nói 3:`, `Người nói 4:`...
   - Không xác định được = `[Chưa xác định]:`
3. **Thuật ngữ & Số liệu**:
   - Giữ nguyên tiếng Anh (ví dụ: `content`, `campaign`, `budget`, `media buyer`...).
   - Số viết bằng số (`1.200 đơn`, `50%`, `5 triệu`).
4. **Không tóm tắt**: Trừ khi người dùng yêu cầu tóm tắt sau khi đã có transcript, mặc định chỉ xuất bản gỡ băng đầy đủ từng lời nói.
