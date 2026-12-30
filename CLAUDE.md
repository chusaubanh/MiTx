# TRANSCRIBLE — AGENT CONTEXT GUIDE (CLAUDE.md / AGENTS.md)
> File cấu hình tinh gọn chuẩn (< 30 dòng). Giữ Prompt Cache, chống Context Rot.

## 1. TỔNG QUAN & KIẾN TRÚC CỐT LÕI
- **Mục tiêu:** Gỡ băng cuộc họp tiếng Việt local giữa Thiều Duyên (nữ) và Anh Phương (nam) qua PhoWhisper + ECAPA-TDNN + F0 Pitch.
- **Cấu trúc:** `Input/` (audio gốc), `Output/` (transcript YYYY-MM-DD_*.txt), `app/` (pipeline). Chỉ chạy local qua CLI, không có web.

## 2. LỆNH TERMINAL RÚT GỌN (BẮT BUỘC DÙNG FLAG NGẮN)
- **Xem danh sách audio:** `.\transcribe.bat --list`
- **Gỡ băng 1 file:** `.\transcribe.bat "<file.m4a>" --json`
- **Gỡ băng toàn bộ:** `.\transcribe.bat --all --json`
- **Git status:** `git log -n 5 --oneline` | `git status -s`

## 3. NGUYÊN TẮC VẬN HÀNH & BẢO TOÀN DỮ LIỆU
1. **Bảo vệ dữ liệu:** Tuyệt đối không xóa/sửa/di chuyển file audio trong `Input/`. Không tự ghi đè file trong `Output/`.
2. **Quy tắc gỡ băng:** Nữ = `Thiều Duyên:`, Nam = `Anh Phương:`. Đoạn không nghe rõ đánh dấu `[không nghe rõ]`.
3. **On-Demand Skills:** Quy trình gỡ băng 5 bước chi tiết và hướng dẫn cấu hình máy mới đọc tại `SKILL.md` và `docs/SETUP.md`.
