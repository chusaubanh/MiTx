# -*- coding: utf-8 -*-
"""Cầu nối thuần Windows Worker cho Transcrible Hub (gọi từ binary Rattle trong WSL2).

Chỉ đảm nhiệm 2 tác vụ Windows-native mà binary Linux Rattle không chạy trực tiếp:
1. --scan-hardware      : Quét CPU, RAM, GPU CUDA, FFmpeg trên Windows -> JSON stdout.
2. --transcribe <file>  : Gọi pipeline CUDA Transcrible (transcribe.py) cho 1 file trong Input/.
"""

import argparse
import ctypes
import json
import os
import platform
import shutil
import subprocess
import sys
from datetime import datetime
from pathlib import Path

HUB_DIR = Path(__file__).resolve().parent.parent
TRANSCRIBLE_ROOT = HUB_DIR.parent


def scan_hardware() -> dict:
    cpu_cores = os.cpu_count() or 1
    cpu_name = platform.processor() or "Unknown CPU"

    ram_gb = 0.0
    try:
        class MEMORYSTATUSEX(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong),
                ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong),
                ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong),
                ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong),
                ("ullAvailVirtual", ctypes.c_ulonglong),
                ("sullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]
        stat = MEMORYSTATUSEX()
        stat.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(stat))
        ram_gb = round(stat.ullTotalPhys / (1024 ** 3), 1)
    except Exception:
        pass

    gpu_name, vram_gb, cuda_ok = None, 0.0, False
    try:
        out = subprocess.check_output(
            ["nvidia-smi", "--query-gpu=name,memory.total", "--format=csv,noheader,nounits"],
            stderr=subprocess.DEVNULL, text=True, timeout=4,
        ).strip()
        if out:
            parts = [p.strip() for p in out.splitlines()[0].split(",")]
            gpu_name = parts[0]
            vram_gb = round(float(parts[1]) / 1024.0, 1)
            cuda_ok = vram_gb >= 4.0
    except Exception:
        pass

    ffmpeg_ok = shutil.which("ffmpeg") is not None
    rec = (
        "pho-whisper-large-ct2" if cuda_ok
        else ("pho-whisper-small-ct2" if cpu_cores >= 8 and ram_gb >= 16 else "pho-whisper-base-ct2")
    )

    return {
        "scanned_at": datetime.now().astimezone().isoformat(timespec="seconds"),
        "os": f"{platform.system()} {platform.release()}",
        "cpu_name": cpu_name,
        "cpu_cores": cpu_cores,
        "ram_gb": ram_gb,
        "gpu_name": gpu_name,
        "vram_gb": vram_gb,
        "cuda_available": cuda_ok,
        "ffmpeg_available": ffmpeg_ok,
        "recommended_model": rec,
        "available_models": [
            {"id": "pho-whisper-large-ct2", "label": "PhoWhisper Large (CT2 · GPU fp16)", "params": "1.55B"},
            {"id": "quan-transcribe-1.0", "label": "QUAN-Transcribe 1.0 (CTC · bf16)", "params": "100M"},
            {"id": "pho-whisper-small-ct2", "label": "PhoWhisper Small (CT2 · CPU int8)", "params": "244M"},
            {"id": "pho-whisper-base-ct2", "label": "PhoWhisper Base (CT2 · CPU int8)", "params": "74M"},
        ],
    }


def run_transcribe(file_name: str) -> int:
    cmd = [sys.executable, str(TRANSCRIBLE_ROOT / "transcribe.py"), file_name, "--json"]
    proc = subprocess.run(cmd, cwd=str(TRANSCRIBLE_ROOT))
    return proc.returncode


def main():
    ap = argparse.ArgumentParser(description="Windows Hardware & CUDA ASR Worker cho Rattle Hub")
    ap.add_argument("--scan-hardware", action="store_true", help="Quet phan cung Windows -> JSON")
    ap.add_argument("--transcribe", type=str, metavar="FILE", help="Go bang 1 file trong Input/")
    args = ap.parse_args()

    if args.scan_hardware:
        print(json.dumps(scan_hardware(), ensure_ascii=False, indent=2))
        return
    if args.transcribe:
        sys.exit(run_transcribe(args.transcribe))
    ap.print_help()


if __name__ == "__main__":
    main()
