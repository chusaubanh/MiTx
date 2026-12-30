from pathlib import Path
from shutil import copyfile
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
FILES = (
    "setup.bat", "setup.py", "transcribe.bat", "transcribe.py", "AGENTS.md", "SKILL.md",
    "app/pipeline.py", "app/requirements.txt", "docs/SETUP.md", "docs/DESIGN.md",
)

quick_guide = """================================================================================
   HƯỚNG DẪN NHANH DÀNH CHO MÁY MỚI (TRANSCRIBLE LOCAL SETUP)
================================================================================

1. YÊU CẦU NỀN TẢNG (Nếu máy tính chưa có):
   - Cài đặt FFmpeg: Mở PowerShell (Admin) gõ lệnh:
       winget install Gyan.FFmpeg
   - Cài đặt Miniconda: https://docs.anaconda.com/miniconda/
     Sau đó mở Anaconda Prompt gõ:
       conda create -n speechlocal python=3.11 -y
       conda activate speechlocal
       pip install torch torchaudio --index-url https://download.pytorch.org/whl/cu124
       pip install -r app/requirements.txt
     (Nếu máy không có card NVIDIA, bỏ dòng cu124 chỉ cần: pip install torch torchaudio)

2. THIẾT LẬP MÁY MỚI (CHỈ 1-CLICK):
   - Nhấp đúp chạy file: setup.bat
   - Chương trình sẽ tự động:
       + Kiểm tra cấu hình phần cứng (RAM, CPU, GPU NVIDIA, VRAM, FFmpeg, Python).
       + Đánh giá máy chạy GPU siêu tốc (float16) hay CPU (int8).
       + Bật câu hỏi tương tác: Cuộc họp gồm mấy người và tên của từng người nói là gì.
       + Tự động lưu cấu hình vào file config.json.

3. BẮT ĐẦU SỬ DỤNG:
   - Thả file ghi âm cuộc họp (.mp3, .m4a, ...) vào thư mục: Input/
   - Nhấp đúp transcribe.bat hoặc mở terminal gõ:
       .\\transcribe.bat --list         (Xem danh sách file)
       .\\transcribe.bat "tên_file.m4a" (Gỡ băng file cụ thể)
       .\\transcribe.bat --all          (Gỡ băng toàn bộ)
   - Kết quả gỡ băng sẽ được lưu trong thư mục: Output/

Chúc bạn sử dụng hiệu quả!
"""


def build(output_dir):
    package = output_dir / "Transcrible_Setup_Package"
    notes = {
        "Input/DAT_FILE_AUDIO_VAO_DAY.txt": "Thả các file ghi âm cuộc họp vào thư mục này.\n",
        "Output/KET_QUA_GOM_TAI_DAY.txt": "Bản gỡ băng dạng .txt được lưu tại đây.\n",
        "app/models/LUU_Y_MODELS.txt": "Lần chạy đầu cần mạng để tải model. Có thể sao chép app/models từ máy cũ.\n",
        "HUONG_DAN_NHANH.txt": quick_guide,
    }
    # Chỉ đóng gói các tệp đã chọn, kể cả khi thư mục đích có dữ liệu từ lần trước.
    for name in (*FILES, *notes):
        dest = package / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if name in notes:
            dest.write_text(notes[name], encoding="utf-8")
        else:
            copyfile(ROOT / name, dest)

    archive = package.with_suffix(".zip")
    with ZipFile(archive, "w", ZIP_DEFLATED) as zip_file:
        for name in (*FILES, *notes):
            zip_file.write(package / name, f"{package.name}/{name}")
    return archive


if __name__ == "__main__":
    print(build(ROOT / "dist"))
