# Hướng dẫn Cài đặt & Cấu hình Máy tính Mới cho Transcrible

Tài liệu này hướng dẫn thiết lập từ đầu khi bạn copy thư mục **Transcrible** sang một máy tính mới để chạy gỡ băng cuộc họp cục bộ (local).

---

## 🚀 1. Khởi động Nhanh: 1-Click Setup (`setup.bat`)

Trên máy tính mới, chỉ cần **nhấp đúp chạy file `setup.bat`** (hoặc chạy lệnh `.\setup.bat` trong PowerShell/CMD).

Bộ cài đặt tự động thực hiện 3 nhiệm vụ:
1. **Kiểm tra phần cứng & Môi trường (Spec Check)**:
   - Hệ điều hành, CPU, dung lượng RAM vật lý và RAM khả dụng.
   - Dung lượng ổ đĩa trống (đảm bảo >= 6GB).
   - Kiểm tra công cụ FFmpeg/FFprobe trong PATH.
   - Kiểm tra card đồ hoạ NVIDIA GPU, dung lượng VRAM, phiên bản CUDA Driver.
   - Đánh giá khả năng xử lý: Tự động đề xuất cấu hình tối ưu (GPU CUDA `float16` nếu VRAM >= 4GB, hoặc CPU `int8` nếu không có GPU).
   - Quét trạng thái các thư viện Python cốt lõi.
2. **Hỏi đáp cấu hình Người nói (Speaker Wizard)**:
   - Hỏi số lượng người nói chính trong các cuộc họp (1 người, 2 người, hoặc nhiều người).
   - Hỏi tên cụ thể của từng người nói (hoặc chọn các mẫu có sẵn: *Thiều Duyên & Anh Phương*, *Thiều Duyên & Thuỳ Linh*, hoặc nhập tên tuỳ chỉnh kèm giới tính).
3. **Lưu cấu hình & Khởi tạo sẵn sàng**:
   - Tự động ghi cấu hình vào file `config.json`.
   - Tự động tạo thư mục `Input/` và `Output/`.
   - Cung cấp hướng dẫn sử dụng ngay trên màn hình.

---

## 🛠️ 2. Yêu cầu Hệ thống & Cài đặt Môi trường (Nếu máy mới tinh)

Nếu máy tính mới chưa từng cài đặt Python hoặc FFmpeg, vui lòng hoàn tất 2 bước nền tảng dưới đây trước khi chạy `setup.bat`:

### Bước 1: Cài đặt FFmpeg (Bắt buộc)
FFmpeg dùng để giải mã và chuyển đổi các định dạng âm thanh (`.m4a`, `.mp3`, `.aac`, `.mp4`...) sang chuẩn WAV 16kHz mono.

Mở **PowerShell (Run as Administrator)** và chạy:
```powershell
winget install Gyan.FFmpeg
```
*(Sau khi cài xong, tắt và mở lại terminal rồi gõ `ffmpeg -version` để kiểm tra).*

---

### Bước 2: Cài đặt Miniconda & Tạo môi trường Python 3.11

1. Tải bộ cài **Miniconda cho Windows 64-bit** tại: [https://docs.anaconda.com/miniconda/](https://docs.anaconda.com/miniconda/)
2. Mở **Anaconda Prompt** hoặc **PowerShell** và tạo môi trường tên `speechlocal`:
```cmd
conda create -n speechlocal python=3.11 -y
conda activate speechlocal
```

> [!TIP]
> `setup.bat` và `transcribe.bat` đều đã được lập trình sẵn để tự động nhận diện môi trường Conda `speechlocal` hoặc `transcrible`. Bạn không cần cấu hình PATH thủ công.

---

### Bước 3: Cài đặt PyTorch & Các thư viện phụ thuộc

- **Nếu máy có GPU NVIDIA (Khuyến nghị)**:
  ```cmd
  pip install torch torchaudio --index-url https://download.pytorch.org/whl/cu124
  ```

- **Nếu máy chỉ dùng CPU**:
  ```cmd
  pip install torch torchaudio
  ```

- **Cài đặt các thư viện còn lại của Transcrible**:
  ```cmd
  pip install -r app/requirements.txt
  ```

Sau khi cài đặt xong các thư viện trên, chỉ cần chạy `.\setup.bat` để hoàn tất cấu hình!

---

## ⚙️ 3. Cấu trúc file cấu hình `config.json`

Sau khi chạy `setup.bat`, file `config.json` sẽ được tạo tại thư mục gốc với định dạng chuẩn:

```json
{
  "_comment": "File cấu hình môi trường & người nói cho Transcrible — tự động tạo bởi setup.py",
  "num_speakers": 2,
  "default_speakers": [
    "Thiều Duyên",
    "Anh Phương"
  ],
  "female_label": "Thiều Duyên",
  "male_label": "Anh Phương",
  "speaker_profiles": {
    "Thiều Duyên": {
      "gender": "female",
      "role": "host"
    },
    "Anh Phương": {
      "gender": "male",
      "role": "mentee"
    }
  },
  "hardware": {
    "device": "cuda",
    "compute_type": "float16",
    "gpu_name": "NVIDIA GeForce RTX 3050",
    "vram_gb": 8.0,
    "ram_gb": 31.9
  },
  "directories": {
    "input": "Input",
    "output": "Output",
    "models": "app/models"
  }
}
```

> [!NOTE]
> Bạn có thể thay đổi số lượng hoặc tên người nói bất kỳ lúc nào bằng cách chạy lại `.\setup.bat` hoặc chỉnh sửa trực tiếp file `config.json`.

---

## 📁 4. Mô hình AI (Chạy Offline)

Hệ thống sử dụng 2 mô hình chính:
1. **PhoWhisper-large-ct2** (`mad1999/pho-whisper-large-ct2` ~ 3.1GB): Nhận diện tiếng Việt độ chính xác cao.
2. **ECAPA-TDNN** (`speechbrain/spkrec-ecapa-voxceleb` ~ 80MB): Nhận diện vân giọng người nói.

- Khi chạy lần đầu có Internet: Chương trình tự động tải model về thư mục `app/models/`.
- Chạy hoàn toàn Offline: Copy nguyên thư mục `app/models/` từ máy cũ sang máy mới là có thể gỡ băng không cần mạng.

---

## 🎯 5. Sử dụng Hệ thống

Sau khi setup xong:
1. Thả file ghi âm vào thư mục `Input/`.
2. Kiểm tra danh sách file:
   ```cmd
   .\transcribe.bat --list
   ```
3. Gỡ băng file cụ thể:
   ```cmd
   .\transcribe.bat "tên_file.m4a"
   ```
4. Gỡ băng toàn bộ file chưa xử lý:
   ```cmd
   .\transcribe.bat --all
   ```
Kết quả transcript sẽ luôn được lưu vào thư mục `Output/` dưới dạng file văn bản `.txt`.
