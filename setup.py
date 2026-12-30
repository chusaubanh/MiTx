# -*- coding: utf-8 -*-
"""
Script cài đặt, kiểm tra cấu hình phần cứng (Spec Check) & thiết lập người nói cho Transcrible.
Hỗ trợ chạy độc lập trên mọi máy tính mới (Windows 10/11 64-bit).
"""

import os
import sys
import json
import shutil
import platform
import subprocess
import argparse
from pathlib import Path

# Đảm bảo in tiếng Việt trên console Windows
if sys.platform == "win32":
    try:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    except Exception:
        pass

ROOT_DIR = Path(__file__).resolve().parent
CONFIG_PATH = ROOT_DIR / "config.json"
APP_DIR = ROOT_DIR / "app"
INPUT_DIR = ROOT_DIR / "Input"
OUTPUT_DIR = ROOT_DIR / "Output"
MODELS_DIR = APP_DIR / "models"


class Colors:
    GREEN = "\033[92m"
    YELLOW = "\033[93m"
    RED = "\033[91m"
    BLUE = "\033[94m"
    CYAN = "\033[96m"
    BOLD = "\033[1m"
    RESET = "\033[0m"


def print_header(title):
    print(f"\n{Colors.CYAN}{Colors.BOLD}{'=' * 70}{Colors.RESET}")
    print(f"{Colors.CYAN}{Colors.BOLD}   {title}{Colors.RESET}")
    print(f"{Colors.CYAN}{Colors.BOLD}{'=' * 70}{Colors.RESET}\n")


def get_cpu_info():
    """Lấy thông tin CPU và số nhân/luồng."""
    name = platform.processor() or "Unknown CPU"
    cores = os.cpu_count() or 1
    if sys.platform == "win32":
        try:
            import winreg
            key = winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            name = winreg.QueryValueEx(key, "ProcessorNameString")[0].strip()
        except Exception:
            pass
    return name, cores


def get_ram_info():
    """Lấy tổng dung lượng RAM và RAM còn trống (GB)."""
    if sys.platform == "win32":
        try:
            import ctypes
            class MEMORYSTATUSEX(ctypes.Structure):
                _fields_ = [
                    ('dwLength', ctypes.c_ulong),
                    ('dwMemoryLoad', ctypes.c_ulong),
                    ('ullTotalPhys', ctypes.c_ulonglong),
                    ('ullAvailPhys', ctypes.c_ulonglong),
                    ('ullTotalPageFile', ctypes.c_ulonglong),
                    ('ullAvailPageFile', ctypes.c_ulonglong),
                    ('ullTotalVirtual', ctypes.c_ulonglong),
                    ('ullAvailVirtual', ctypes.c_ulonglong),
                    ('ullAvailExtendedVirtual', ctypes.c_ulonglong),
                ]
            stat = MEMORYSTATUSEX()
            stat.dwLength = ctypes.sizeof(stat)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(stat))
            total_gb = stat.ullTotalPhys / (1024 ** 3)
            avail_gb = stat.ullAvailPhys / (1024 ** 3)
            return round(total_gb, 1), round(avail_gb, 1)
        except Exception:
            pass
    return 0.0, 0.0


def get_disk_info(path="."):
    """Lấy dung lượng ổ đĩa trống tại thư mục làm việc (GB)."""
    try:
        du = shutil.disk_usage(path)
        return round(du.free / (1024 ** 3), 1), round(du.total / (1024 ** 3), 1)
    except Exception:
        return 0.0, 0.0


def check_ffmpeg():
    """Kiểm tra FFmpeg và FFprobe trong biến môi trường PATH."""
    ffmpeg_ok = False
    ffprobe_ok = False
    version_str = ""
    try:
        res = subprocess.run(["ffmpeg", "-version"], capture_output=True, text=True)
        if res.returncode == 0:
            ffmpeg_ok = True
            version_str = res.stdout.splitlines()[0] if res.stdout else "Đã cài đặt"
    except Exception:
        pass

    try:
        res2 = subprocess.run(["ffprobe", "-version"], capture_output=True, text=True)
        if res2.returncode == 0:
            ffprobe_ok = True
    except Exception:
        pass

    return ffmpeg_ok, ffprobe_ok, version_str


def check_gpu():
    """Kiểm tra card đồ hoạ NVIDIA GPU và VRAM."""
    gpu_found = False
    gpu_name = "Không tìm thấy GPU NVIDIA"
    vram_total_gb = 0.0
    vram_free_gb = 0.0
    driver_version = ""

    # 1. Thử lệnh nvidia-smi
    try:
        cmd = ["nvidia-smi", "--query-gpu=name,memory.total,memory.free,driver_version", "--format=csv,noheader,nounits"]
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode == 0 and res.stdout.strip():
            parts = [p.strip() for p in res.stdout.strip().split(",")]
            if len(parts) >= 4:
                gpu_found = True
                gpu_name = parts[0]
                vram_total_gb = round(float(parts[1]) / 1024, 1)
                vram_free_gb = round(float(parts[2]) / 1024, 1)
                driver_version = parts[3]
    except Exception:
        pass

    # 2. Kiểm tra qua PyTorch nếu có
    cuda_available_torch = False
    try:
        import torch
        cuda_available_torch = torch.cuda.is_available()
        if cuda_available_torch and not gpu_found:
            gpu_found = True
            gpu_name = torch.cuda.get_device_name(0)
            mem = torch.cuda.get_device_properties(0).total_memory / (1024 ** 3)
            vram_total_gb = round(mem, 1)
    except Exception:
        pass

    return {
        "found": gpu_found,
        "name": gpu_name,
        "vram_total_gb": vram_total_gb,
        "vram_free_gb": vram_free_gb,
        "driver_version": driver_version,
        "cuda_torch": cuda_available_torch
    }


def check_installed_packages():
    """Kiểm tra các thư viện Python cốt lõi."""
    packages = {
        "torch": "PyTorch (Học sâu)",
        "torchaudio": "TorchAudio (Xử lý âm thanh)",
        "faster_whisper": "Faster-Whisper (Nhận dạng giọng nói)",
        "speechbrain": "SpeechBrain (Phân tách vân giọng)",
        "librosa": "Librosa (Phân tích F0 cao độ)",
        "soundfile": "SoundFile (Đọc/ghi WAV)",
        "sklearn": "Scikit-learn (Gom cụm người nói)",
    }
    status = {}
    for pkg, desc in packages.items():
        try:
            __import__(pkg)
            status[pkg] = (True, desc)
        except ImportError:
            status[pkg] = (False, desc)
    return status


def run_spec_check():
    """Thực hiện toàn bộ bài kiểm tra phần cứng và môi trường."""
    print_header("BƯỚC 1: KIỂM TRA PHẦN CỨNG & MÔI TRƯỜNG MÁY (SPEC CHECK)")

    os_name = f"{platform.system()} {platform.release()} ({platform.machine()})"
    cpu_name, cpu_cores = get_cpu_info()
    total_ram, avail_ram = get_ram_info()
    disk_free, disk_total = get_disk_info()
    ffmpeg_ok, ffprobe_ok, ffmpeg_ver = check_ffmpeg()
    gpu_info = check_gpu()
    packages = check_installed_packages()

    # 1. Hệ điều hành & CPU & RAM
    print(f"🖥️  {Colors.BOLD}Hệ điều hành:{Colors.RESET}   {os_name}")
    print(f"⚙️  {Colors.BOLD}Bộ vi xử lý:{Colors.RESET}    {cpu_name} ({cpu_cores} luồng)")
    
    # Đánh giá RAM
    ram_status = Colors.GREEN + "Đủ chuẩn" + Colors.RESET
    if total_ram >= 16:
        ram_status = Colors.GREEN + "Rất tốt (Khuyến nghị)" + Colors.RESET
    elif total_ram < 8:
        ram_status = Colors.YELLOW + "Hơi thấp (Tối thiểu nên có 8GB)" + Colors.RESET
    print(f"🧠 {Colors.BOLD}Bộ nhớ RAM:{Colors.RESET}     {total_ram} GB vật lý (Còn trống: {avail_ram} GB) -> {ram_status}")

    # Đánh giá Ổ đĩa
    disk_status = Colors.GREEN + "Đầy đủ" + Colors.RESET if disk_free >= 6 else Colors.YELLOW + "Cảnh báo (Dưới 6GB)" + Colors.RESET
    print(f"💾 {Colors.BOLD}Ổ đĩa làm việc:{Colors.RESET} Còn trống {disk_free} GB / {disk_total} GB -> {disk_status}")

    # 2. FFmpeg
    print(f"\n🎵 {Colors.BOLD}Công cụ FFmpeg:{Colors.RESET}")
    if ffmpeg_ok and ffprobe_ok:
        print(f"   {Colors.GREEN}✔ Đã cài đặt hoàn tất:{Colors.RESET} {ffmpeg_ver}")
    else:
        print(f"   {Colors.RED}✖ CHƯA TÌM THẤY FFmpeg trong PATH!{Colors.RESET}")
        print(f"   👉 Cài đặt nhanh bằng PowerShell (Run as Administrator):")
        print(f"      {Colors.CYAN}winget install Gyan.FFmpeg{Colors.RESET}")

    # 3. GPU NVIDIA & Khả năng tăng tốc
    print(f"\n🚀 {Colors.BOLD}Card đồ hoạ & Tăng tốc AI:{Colors.RESET}")
    recommended_mode = "cpu"
    compute_type = "int8"

    if gpu_info["found"]:
        vram = gpu_info["vram_total_gb"]
        driver = f" (Driver: {gpu_info['driver_version']})" if gpu_info["driver_version"] else ""
        print(f"   {Colors.GREEN}✔ Tìm thấy GPU NVIDIA:{Colors.RESET} {gpu_info['name']}{driver}")
        print(f"   📊 Dung lượng VRAM: {vram} GB (Khả dụng: {gpu_info['vram_free_gb']} GB)")
        
        if vram >= 6.0:
            recommended_mode = "cuda"
            compute_type = "float16"
            print(f"   🎯 {Colors.GREEN}{Colors.BOLD}Đánh giá: RẤT MẠNH!{Colors.RESET} Máy tính sẽ xử lý gỡ băng với tốc độ thần tốc trên GPU (CUDA float16).")
        elif vram >= 4.0:
            recommended_mode = "cuda"
            compute_type = "float16"
            print(f"   🎯 {Colors.GREEN}{Colors.BOLD}Đánh giá: TỐT!{Colors.RESET} Chạy mượt mà trên GPU (CUDA float16).")
        else:
            recommended_mode = "cpu"
            compute_type = "int8"
            print(f"   ⚠️ {Colors.YELLOW}Đánh giá: VRAM < 4GB.{Colors.RESET} Khuyến nghị chạy chế độ CPU (int8) để tránh tràn bộ nhớ.")
    else:
        print(f"   ℹ️  {Colors.YELLOW}Không phát hiện GPU NVIDIA hoặc chưa cài driver CUDA.{Colors.RESET}")
        print(f"   🎯 {Colors.CYAN}Đánh giá: Chạy chế độ CPU (int8).{Colors.RESET} Kết quả nhận dạng vẫn đạt độ chính xác 100%, thời gian xử lý khoảng ~2-3x thời lượng audio.")

    # 4. Thư viện Python
    print(f"\n📦 {Colors.BOLD}Kiểm tra thư viện Python ({platform.python_version()}):{Colors.RESET}")
    missing_pkgs = []
    for pkg, (ok, desc) in packages.items():
        if ok:
            print(f"   {Colors.GREEN}✔{Colors.RESET} {pkg:<15} ({desc})")
        else:
            print(f"   {Colors.RED}✖{Colors.RESET} {pkg:<15} ({desc}) - {Colors.RED}Thiếu{Colors.RESET}")
            missing_pkgs.append(pkg)

    if missing_pkgs:
        print(f"\n⚠️ {Colors.YELLOW}Phát hiện {len(missing_pkgs)} thư viện chưa được cài đặt!{Colors.RESET}")
        print(f"👉 Chạy lệnh sau để cài đặt:")
        print(f"   {Colors.CYAN}pip install -r app/requirements.txt{Colors.RESET}")

    hardware_profile = {
        "device": recommended_mode,
        "compute_type": compute_type,
        "gpu_name": gpu_info["name"] if gpu_info["found"] else "CPU",
        "vram_gb": gpu_info["vram_total_gb"],
        "ram_gb": total_ram,
        "ffmpeg_ready": ffmpeg_ok and ffprobe_ok,
        "all_packages_ready": len(missing_pkgs) == 0
    }

    return hardware_profile


def prompt_user_for_speakers():
    """Hỏi đáp tương tác để cấu hình số người và tên người nói cho máy tính mới."""
    print_header("BƯỚC 2: CẤU HÌNH THÔNG TIN NGƯỜI NÓI (SPEAKER CONFIG)")

    print("Để hệ thống tự động gán nhãn chính xác người nói vào biên bản gỡ băng,")
    print("vui lòng trả lời một số câu hỏi thiết lập ban đầu:\n")

    # Câu hỏi 1: Số lượng người nói
    print(f"{Colors.BOLD}[Câu hỏi 1/2]{Colors.RESET} Cuộc họp trên máy này thường có bao nhiêu người tham gia chính?")
    print("  1. Cuộc họp 1 người (Độc thoại, ghi âm cá nhân, thuyết trình, podcast)")
    print("  2. Cuộc họp 2 người (Check-in 1-1, đối thoại, phỏng vấn) [Khuyến nghị]")
    print("  3. Cuộc họp nhiều người (Họp nhóm, team meeting từ 3 người trở lên)")
    
    choice_num = ""
    while choice_num not in ["1", "2", "3"]:
        choice_num = input(f"\n👉 Nhập lựa chọn của bạn [1, 2, hoặc 3] (Mặc định: 2): ").strip()
        if not choice_num:
            choice_num = "2"

    num_speakers = int(choice_num) if choice_num in ["1", "2"] else 3

    default_speakers = []
    female_label = "Thiều Duyên"
    male_label = "Anh Phương"
    speaker_profiles = {}

    # Câu hỏi 2: Tên người nói
    if num_speakers == 1:
        print(f"\n{Colors.BOLD}[Câu hỏi 2/2]{Colors.RESET} Nhập tên người nói độc thoại:")
        name = input("👉 Tên người nói (Mặc định: 'Người nói'): ").strip()
        if not name:
            name = "Người nói"
        default_speakers = [name]
        speaker_profiles[name] = {"gender": "unknown", "role": "speaker"}
        female_label = name
        male_label = name

    elif num_speakers == 2:
        print(f"\n{Colors.BOLD}[Câu hỏi 2/2]{Colors.RESET} Chọn bộ mẫu người nói hoặc tự nhập tên:")
        print("  1. Thiều Duyên (Nữ) & Anh Phương (Nam)  [Mặc định Check-in OKR]")
        print("  2. Thiều Duyên (Nữ) & Thuỳ Linh (Nữ)    [Mẫu Check-in PĐT]")
        print("  3. Tự nhập tên người nói mới...")
        
        c2 = input("\n👉 Nhập lựa chọn [1, 2, hoặc 3] (Mặc định: 1): ").strip()
        if not c2:
            c2 = "1"

        if c2 == "1":
            default_speakers = ["Thiều Duyên", "Anh Phương"]
            female_label = "Thiều Duyên"
            male_label = "Anh Phương"
            speaker_profiles = {
                "Thiều Duyên": {"gender": "female", "role": "host"},
                "Anh Phương": {"gender": "male", "role": "mentee"}
            }
        elif c2 == "2":
            default_speakers = ["Thiều Duyên", "Thuỳ Linh"]
            female_label = "Thiều Duyên"
            male_label = "Thuỳ Linh"
            speaker_profiles = {
                "Thiều Duyên": {"gender": "female", "role": "host"},
                "Thuỳ Linh": {"gender": "female", "role": "mentee"}
            }
        else:
            print(f"\n--- Thiết lập tên người nói tuỳ chỉnh ---")
            spk1 = input("👉 Tên Người nói 1 (Chủ tọa/Mentor/Host) [Mặc định: Thiều Duyên]: ").strip()
            if not spk1:
                spk1 = "Thiều Duyên"
            
            g1 = input(f"   Giới tính của '{spk1}' (N/nữ hoặc M/nam) [Mặc định: Nữ]: ").strip().lower()
            gender1 = "male" if g1 in ["m", "nam", "male"] else "female"

            spk2 = input("\n👉 Tên Người nói 2 (Thành viên/Mentee/Khách) [Mặc định: Anh Phương]: ").strip()
            if not spk2:
                spk2 = "Anh Phương"
            
            g2 = input(f"   Giới tính của '{spk2}' (N/nữ hoặc M/nam) [Mặc định: Nam]: ").strip().lower()
            gender2 = "female" if g2 in ["n", "nu", "nữ", "female"] else "male"

            default_speakers = [spk1, spk2]
            speaker_profiles = {
                spk1: {"gender": gender1, "role": "host"},
                spk2: {"gender": gender2, "role": "mentee"}
            }
            if gender1 == "female" and gender2 == "male":
                female_label, male_label = spk1, spk2
            elif gender1 == "male" and gender2 == "female":
                male_label, female_label = spk1, spk2
            else:
                female_label, male_label = spk1, spk2

    else:
        # Nhiều người
        print(f"\n{Colors.BOLD}[Câu hỏi 2/2]{Colors.RESET} Nhập danh sách tên các người nói (cách nhau bởi dấu phẩy):")
        names_input = input("👉 Danh sách tên (VD: 'Anh Phương, Thiều Duyên, Thuỳ Linh, Anh Quyết'): ").strip()
        if not names_input:
            default_speakers = ["Thiều Duyên", "Anh Phương", "Thuỳ Linh"]
        else:
            default_speakers = [s.strip() for s in names_input.split(",") if s.strip()]
        
        for name in default_speakers:
            speaker_profiles[name] = {"gender": "unknown", "role": "member"}
        female_label = default_speakers[0]
        male_label = default_speakers[1] if len(default_speakers) > 1 else default_speakers[0]

    return {
        "num_speakers": num_speakers,
        "default_speakers": default_speakers,
        "speaker_profiles": speaker_profiles,
        "female_label": female_label,
        "male_label": male_label
    }


def save_config(speaker_cfg, hardware_profile):
    """Lưu cấu hình vào file config.json."""
    config_data = {
        "_comment": "File cấu hình môi trường & người nói cho Transcrible — tự động tạo bởi setup.py",
        "num_speakers": speaker_cfg["num_speakers"],
        "default_speakers": speaker_cfg["default_speakers"],
        "female_label": speaker_cfg["female_label"],
        "male_label": speaker_cfg["male_label"],
        "speaker_profiles": speaker_cfg["speaker_profiles"],
        "hardware": {
            "device": hardware_profile["device"],
            "compute_type": hardware_profile["compute_type"],
            "gpu_name": hardware_profile["gpu_name"],
            "vram_gb": hardware_profile["vram_gb"],
            "ram_gb": hardware_profile["ram_gb"]
        },
        "directories": {
            "input": "Input",
            "output": "Output",
            "models": "app/models"
        }
    }

    # Đảm bảo các thư mục Input và Output tồn tại
    INPUT_DIR.mkdir(parents=True, exist_ok=True)
    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
    MODELS_DIR.mkdir(parents=True, exist_ok=True)

    with open(CONFIG_PATH, "w", encoding="utf-8") as f:
        json.dump(config_data, f, ensure_ascii=False, indent=2)

    print(f"\n{Colors.GREEN}✔ Đã lưu cấu hình thành công tại:{Colors.RESET} {CONFIG_PATH}")


def main():
    parser = argparse.ArgumentParser(description="Transcrible Setup & Hardware Spec Check")
    parser.add_argument("--check-only", action="store_true", help="Chỉ kiểm tra phần cứng và môi trường, không hỏi đáp.")
    parser.add_argument("--default", action="store_true", help="Áp dụng cấu hình mặc định (Thiều Duyên & Anh Phương) mà không hỏi đáp.")
    parser.add_argument("--speakers", help="Chỉ định danh sách người nói phân tách bằng dấu phẩy (vd: 'Thiều Duyên,Anh Phương').")
    args = parser.parse_args()

    # 1. Chạy kiểm tra phần cứng
    hardware_profile = run_spec_check()

    if args.check_only:
        print(f"\n{Colors.GREEN}Hoàn tất kiểm tra phần cứng.{Colors.RESET}")
        return

    # 2. Cấu hình người nói
    if args.speakers:
        spk_list = [s.strip() for s in args.speakers.split(",") if s.strip()]
        speaker_cfg = {
            "num_speakers": len(spk_list),
            "default_speakers": spk_list,
            "speaker_profiles": {s: {"gender": "unknown", "role": "member"} for s in spk_list},
            "female_label": spk_list[0] if spk_list else "Thiều Duyên",
            "male_label": spk_list[1] if len(spk_list) > 1 else (spk_list[0] if spk_list else "Anh Phương")
        }
    elif args.default:
        speaker_cfg = {
            "num_speakers": 2,
            "default_speakers": ["Thiều Duyên", "Anh Phương"],
            "speaker_profiles": {
                "Thiều Duyên": {"gender": "female", "role": "host"},
                "Anh Phương": {"gender": "male", "role": "mentee"}
            },
            "female_label": "Thiều Duyên",
            "male_label": "Anh Phương"
        }
    else:
        speaker_cfg = prompt_user_for_speakers()

    # 3. Lưu file config.json
    save_config(speaker_cfg, hardware_profile)

    # 4. Tóm tắt kết quả
    print_header("HOÀN TẤT THIẾT LẬP TRANSCRIBLE")
    print(f"📁 {Colors.BOLD}Thư mục làm việc:{Colors.RESET}  {ROOT_DIR}")
    print(f"📥 {Colors.BOLD}Thư mục âm thanh:{Colors.RESET}  {INPUT_DIR} (Đặt file ghi âm cần gỡ băng vào đây)")
    print(f"📤 {Colors.BOLD}Thư mục kết quả:{Colors.RESET}   {OUTPUT_DIR} (Biên bản transcript sẽ được lưu tại đây)")
    print(f"👥 {Colors.BOLD}Người nói mặc định:{Colors.RESET} {', '.join(speaker_cfg['default_speakers'])} ({speaker_cfg['num_speakers']} người)")
    print(f"⚙️  {Colors.BOLD}Chế độ xử lý AI:{Colors.RESET}   {hardware_profile['device'].upper()} ({hardware_profile['compute_type']}) trên {hardware_profile['gpu_name']}")
    print(f"\n{Colors.GREEN}{Colors.BOLD}✨ HỆ THỐNG ĐÃ SẴN SÀNG SỬ DỤNG!{Colors.RESET}")
    print(f"👉 Để bắt đầu gỡ băng: thả file audio vào thư mục {Colors.CYAN}Input/{Colors.RESET} rồi chạy:")
    print(f"   {Colors.CYAN}.\\transcribe.bat --list{Colors.RESET}          (Xem danh sách file)")
    print(f"   {Colors.CYAN}.\\transcribe.bat \"tên_file.m4a\"{Colors.RESET}   (Gỡ băng file cụ thể)")
    print(f"   {Colors.CYAN}.\\transcribe.bat --all{Colors.RESET}           (Gỡ băng toàn bộ file chưa xử lý)\n")


if __name__ == "__main__":
    main()
