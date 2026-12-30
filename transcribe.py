# -*- coding: utf-8 -*-
"""CLI entrypoint cho Transcrible — gỡ băng cuộc họp tự động cho Antigravity, Claude & Terminal."""

import argparse
import json
import sys
from pathlib import Path

# Đảm bảo in tiếng Việt trên console Windows không bị UnicodeEncodeError
if sys.platform == "win32":
    try:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    except Exception:
        pass

# Thêm thư mục app vào sys.path để import pipeline
APP_DIR = Path(__file__).resolve().parent / "app"
sys.path.insert(0, str(APP_DIR))

import pipeline  # noqa: E402

ROOT = pipeline.ROOT
INPUT_DIR = getattr(pipeline, "INPUT_DIR", ROOT / "Input")
OUTPUT_DIR = pipeline.OUTPUT_DIR
AUDIO_EXTS = {".mp3", ".m4a", ".wav", ".aac", ".ogg", ".wma", ".mp4", ".amr", ".flac"}


def get_audio_files():
    files = []
    seen = set()
    # Quét thư mục Input/ trước
    if INPUT_DIR.is_dir():
        for p in sorted(INPUT_DIR.iterdir()):
            if p.is_file() and p.suffix.lower() in AUDIO_EXTS and p.name not in seen:
                files.append(p)
                seen.add(p.name)
    # Quét thêm thư mục gốc ROOT (tương thích ngược)
    for p in sorted(ROOT.iterdir()):
        if p.is_file() and p.suffix.lower() in AUDIO_EXTS and p.name not in seen:
            files.append(p)
            seen.add(p.name)
    return files


def list_files():
    cfg_spks = getattr(pipeline, "APP_CONFIG", {}).get("default_speakers")
    if cfg_spks:
        print(f"👥 Cấu hình người nói mặc định (config.json): {', '.join(cfg_spks)}\n")

    files = get_audio_files()
    if not files:
        print("Không có file audio nào trong thư mục gốc Transcrible.")
        return []

    print(f"{'Tên file':<40} {'Kích thước':<12} {'Trạng thái'}")
    print("-" * 70)
    res = []
    for f in files:
        done = pipeline.has_transcript(f.name)
        size_mb = round(f.stat().st_size / (1024 * 1024), 1)
        status = "[Đã gỡ băng]" if done else "[Chưa xử lý]"
        print(f"{f.name:<40} {f'{size_mb} MB':<12} {status}")
        res.append({
            "name": f.name,
            "path": str(f),
            "size_mb": size_mb,
            "done": done
        })
    print("-" * 70)
    todo_count = sum(1 for item in res if not item["done"])
    print(f"Tổng cộng: {len(res)} file ({todo_count} file chưa xử lý).")
    return res


def process_audio(audio_path: Path, overwrite: bool = False, as_json: bool = False, speakers: list = None, emit: bool = True) -> dict:
    if not audio_path.is_file():
        err_msg = f"Không tìm thấy file audio: {audio_path}"
        if as_json and emit:
            print(json.dumps({"status": "error", "error": err_msg}, ensure_ascii=False))
        else:
            print(f"❌ Lỗi: {err_msg}", file=sys.stderr)
        return {"status": "error", "error": err_msg}

    out_file = pipeline.output_path_for(audio_path.name)
    if (out_file.exists() or pipeline.has_transcript(audio_path.name)) and not overwrite:
        msg = f"Transcript đã tồn tại: {out_file.name}. Dùng cờ --overwrite để ghi đè."
        if as_json and emit:
            print(json.dumps({"status": "skipped", "output": str(out_file), "message": msg}, ensure_ascii=False))
        else:
            print(f"⚠️ {msg}")
        return {"status": "skipped", "output": str(out_file), "message": msg}

    if not as_json:
        print(f"🎙️ Bắt đầu gỡ băng: {audio_path.name}")

    def progress_cb(pct, msg):
        pct_str = f"[{pct:5.1f}%]" if pct is not None else " [----] "
        if as_json:
            print(f"  {pct_str} {msg}", file=sys.stderr, flush=True)
        else:
            print(f"  {pct_str} {msg}", flush=True)

    try:
        res = pipeline.run(audio_path, progress_cb=progress_cb, speakers=speakers)
        OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
        out_file.write_text(res["text"], encoding="utf-8")
        pipeline.clear_cache(audio_path.name)

        stats = res.get("stats", {})
        result_payload = {
            "status": "success",
            "filename": audio_path.name,
            "output": str(out_file),
            "duration_seconds": stats.get("duration", 0),
            "duration_minutes": round(stats.get("duration", 0) / 60, 2),
            "segments": stats.get("segments", 0),
            "unclear_count": stats.get("unclear", 0),
            "f0": stats.get("f0", {}),
            "note": stats.get("note", "")
        }

        if as_json:
            if emit:
                print(json.dumps(result_payload, ensure_ascii=False, indent=2))
        else:
            print(f"\n✅ Hoàn tất gỡ băng: {audio_path.name}")
            print(f"📁 Lưu tại: {out_file}")
            print(f"⏱ Thời lượng: {result_payload['duration_minutes']} phút ({result_payload['segments']} đoạn)")
            print(f"🔍 Chỗ [không nghe rõ]: {result_payload['unclear_count']}")
            if result_payload["f0"]:
                f0_info = ", ".join(f"{k}: {v}Hz" for k, v in result_payload["f0"].items())
                print(f"🎵 F0 cao độ: {f0_info}")
            if result_payload["note"]:
                print(f"⚠️ Lưu ý: {result_payload['note']}")

        return result_payload
    except Exception as e:
        import traceback
        traceback.print_exc(file=sys.stderr)
        err_msg = str(e) or repr(e)
        if as_json and emit:
            print(json.dumps({"status": "error", "error": err_msg}, ensure_ascii=False))
        else:
            print(f"\n❌ Lỗi khi xử lý {audio_path.name}: {err_msg}", file=sys.stderr)
        return {"status": "error", "error": err_msg}


def main():
    parser = argparse.ArgumentParser(
        description="Transcrible CLI — Pipeline gỡ băng cuộc họp tiếng Việt tự động cho Antigravity & Claude.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""Ví dụ sử dụng:
  transcribe.bat --list
  transcribe.bat hop-tuan.m4a
  transcribe.bat --all
  transcribe.bat hop-tuan.m4a --overwrite --json
"""
    )
    parser.add_argument("audio", nargs="?", help="Tên file hoặc đường dẫn file audio cần gỡ băng.")
    parser.add_argument("--all", action="store_true", help="Quét và gỡ băng tất cả các file audio chưa xử lý trong thư mục.")
    parser.add_argument("--list", action="store_true", help="Liệt kê danh sách file audio và trạng thái xử lý.")
    parser.add_argument("--overwrite", action="store_true", help="Ghi đè file transcript nếu đã tồn tại trong Output/.")
    parser.add_argument("--json", action="store_true", help="Xuất kết quả dưới định dạng JSON (dễ dàng parse bởi AI Agent).")
    parser.add_argument("--speakers", help="Tên các người nói, phân tách bằng dấu phẩy (vd: 'Thiều Duyên,Thuỳ Linh').")

    args = parser.parse_args()

    speakers = None
    if args.speakers:
        speakers = [s.strip() for s in args.speakers.split(",") if s.strip()]

    if args.list:
        files = list_files()
        if args.json:
            print(json.dumps(files, ensure_ascii=False, indent=2))
        return

    if args.all:
        audio_files = get_audio_files()
        unprocessed = [f for f in audio_files if not pipeline.has_transcript(f.name) or args.overwrite]
        if not unprocessed:
            if args.json:
                print(json.dumps({"status": "done", "message": "Tất cả các file đều đã được gỡ băng."}, ensure_ascii=False))
            else:
                print("✨ Tất cả các file audio đều đã có bản gỡ băng trong Output/. Không có file nào cần xử lý.")
            return

        if not args.json:
            print(f"📋 Tìm thấy {len(unprocessed)} file cần gỡ băng:")
            for f in unprocessed:
                print(f"  - {f.name}")
            print()

        results = []
        for f in unprocessed:
            res = process_audio(f, overwrite=args.overwrite, as_json=args.json, speakers=speakers, emit=not args.json)
            results.append(res)
            if not args.json:
                print("-" * 50)
        if args.json:
            print(json.dumps(results, ensure_ascii=False, indent=2))
        return

    if args.audio:
        target = Path(args.audio)
        if not target.is_absolute():
            if (INPUT_DIR / target.name).is_file():
                target = INPUT_DIR / target.name
            elif (ROOT / target.name).is_file():
                target = ROOT / target.name
            elif target.is_file():
                target = target.resolve()
            else:
                target = INPUT_DIR / target.name

        process_audio(target, overwrite=args.overwrite, as_json=args.json, speakers=speakers)
        return

    # Nếu không truyền tham số nào: hiển thị danh sách và hướng dẫn
    print("Không có file audio nào được chỉ định.\n")
    list_files()
    print("\nCách dùng:")
    print("  transcribe.bat <tên_file>     : Gỡ băng 1 file")
    print("  transcribe.bat --all          : Gỡ băng tất cả file chưa xử lý")
    print("  transcribe.bat --list         : Xem danh sách file")


if __name__ == "__main__":
    main()
