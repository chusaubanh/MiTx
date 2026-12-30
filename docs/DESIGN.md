# Thiết kế Transcrible — Gỡ băng tiếng Việt local

> Chạy hoàn toàn trên máy (RTX 3050) qua dòng lệnh `transcribe.bat`: file audio → transcript tiếng Việt
> có gán tên người nói, theo đúng quy tắc trong `..\SKILL.md`. Không có giao diện web.

## Mục tiêu

1. **Chuẩn tiếng Việt, ít nghe sai**: dùng PhoWhisper-large (VinAI) — model Whisper được
   huấn luyện riêng cho tiếng Việt, độ chính xác cao nhất trong các model mở.
2. **Riêng tư**: audio không rời khỏi máy, không cần internet khi chạy.
3. **Đúng quy trình sẵn có**: kết quả theo format SKILL.md — nhãn `Thiều Duyên:` (nữ),
   `Anh Phương:` (nam), đánh dấu `[không nghe rõ]`, lưu `Output\YYYY-MM-DD_<tên file>.txt`.

## Kiến trúc

```
transcribe.bat / transcribe.py  — quét Input\, gọi pipeline, lưu Output\ (không ghi đè nếu thiếu --overwrite)
        │
pipeline.py — 5 bước:
  1. ffmpeg: audio bất kỳ → WAV 16kHz mono
  2. faster-whisper + PhoWhisper-large-ct2 (GPU fp16): nhận dạng tiếng Việt,
     VAD lọc khoảng lặng, lấy timestamp + độ tin cậy từng đoạn (cache checkpoint mỗi 20 phút)
  3. Phân biệt người nói: ECAPA-TDNN (speechbrain) tạo "vân giọng" mỗi đoạn
     → gom cụm 2 nhóm (AgglomerativeClustering)
  4. Gán tên: đo cao độ giọng (median F0) mỗi cụm → cụm cao = nữ, cụm thấp = nam;
     2 giọng nữ → phân định theo cách xưng hô
  5. Format: gộp lượt nói liên tiếp cùng người, đoạn độ tin cậy thấp
     (avg_logprob < ngưỡng) → [không nghe rõ], xuất .txt UTF-8
```

## Lựa chọn kỹ thuật & lý do

| Thành phần | Chọn | Lý do |
|---|---|---|
| ASR model | `PhoWhisper-large` (bản CT2: `mad1999/pho-whisper-large-ct2`) | SOTA tiếng Việt mã mở; bản CTranslate2 chạy nhanh trên GPU |
| Runtime | `faster-whisper` (CTranslate2, fp16) | Nhanh gấp ~4 lần whisper gốc, vừa 8GB VRAM |
| Fallback | `faster-whisper large-v3` | Nếu bản CT2 của PhoWhisper lỗi |
| Phân biệt người nói | ECAPA-TDNN (speechbrain) + clustering | Không cần đăng ký token (pyannote bị khóa), đủ tốt cho đúng 2 người |
| Gán nam/nữ | Cao độ F0 (librosa.pyin) | Cuộc họp 1 nam 1 nữ → F0 phân biệt tin cậy |
| Giao diện | Dòng lệnh (CLI) | Chỉ chạy local, không cần web |
| Môi trường | conda env `speechlocal` (Python 3.11) | Python 3.14 hệ thống quá mới, thiếu wheel |

## Ngưỡng "không nghe rõ"

- `avg_logprob < -1.0` → thay cả đoạn bằng `[không nghe rõ]`
- `-1.0 ≤ avg_logprob < -0.7` → giữ chữ nhưng chèn `[không nghe rõ]` phía sau để bạn nghe lại
- `no_speech_prob > 0.6` và độ tin cậy thấp → bỏ (nhạc/tạp âm)

## Giới hạn đã biết

- Hai người nói **đè tiếng lên nhau** trong cùng một đoạn → chỉ ghi được người nói to hơn.
- Chỉ phân biệt **2 người**; giọng thứ 3 bị ép về 2 nhóm → cần nghe lại và sửa tay file .txt.
- Quy tắc "số viết bằng chữ số" chỉ có hậu xử lý regex cơ bản; trường hợp phức tạp sửa tay.

## Cấu trúc thư mục

```
Transcrible\
├── transcribe.bat / transcribe.py  ← lệnh gỡ băng
├── setup.bat / setup.py            ← kiểm tra máy + tạo config.json
├── Input\                          ← audio gốc
├── Output\                         ← transcript
├── docs\DESIGN.md                 ← file này
└── app\
    ├── pipeline.py                 ← lõi transcribe + diarization
    ├── requirements.txt
    └── models\                     ← model tải về lần đầu
```

## Cách chạy

`.\transcribe.bat --list` · `.\transcribe.bat "<file>" --json` · `.\transcribe.bat --all --json`
Lần chạy đầu cần mạng để tải model (~3GB), các lần sau hoàn toàn offline.
