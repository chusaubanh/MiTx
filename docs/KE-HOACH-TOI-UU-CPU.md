# Kế hoạch: AI Agent tự setup Transcrible theo cấu hình máy (ưu tiên máy CPU yếu)

> Tài liệu định hướng cho người làm hệ thống sau này. Ghi ngày 20/12/2026.
> Trạng thái: **chưa benchmark, chưa sửa code**. Mọi con số và cách chia mức máy dưới đây là đề xuất cần đo, không phải kết quả.

## 1. Bối cảnh & mục tiêu

- Hiện tại pipeline chạy tốt trên máy GPU NVIDIA (RTX 3050 8GB, PhoWhisper Large, float16).
- Mục tiêu mới: người nhận chỉ cần thả bộ file `.md` vào máy rồi bảo AI Agent (Claude Code, Antigravity, Cursor, Codex...) "setup giúp tôi". Agent tự:
  1. **Quét cấu hình máy** (CPU, số nhân, RAM, GPU/VRAM, ổ đĩa, FFmpeg, Python).
  2. **Chọn model phù hợp** với máy đó (bảng mức máy ở mục 3).
  3. **Tự cài đặt và chỉnh tham số** cho máy yếu: beam, số luồng, độ dài đo F0...
  4. Giữ đúng quy trình hiện có: nhãn người nói, `[không nghe rõ]`, đặt tên file `Output/YYYY-MM-DD_<tên>.txt`, không ghi đè.
  5. **Hiệu đính chính tả theo ngữ cảnh** trên bản transcript đã có chữ (mục 5).
- Chỉ chạy local qua dòng lệnh (`transcribe.bat`), không có web.

## 2. Ứng viên model nhận diện giọng nói (cần benchmark trước khi chốt)

| Model | Tham số | Mục đích |
|---|---:|---|
| Moonshine Tiny Streaming VI | 34M | Siêu nhẹ |
| PhoWhisper Tiny | 39M | Kiểm thử máy yếu |
| PhoWhisper Base | 74M | Máy văn phòng |
| PhoWhisper Small | 244M | Cân bằng chất lượng |
| PhoWhisper Large | 1.550M | Đối chứng chất lượng hiện tại |

Lưu ý (chưa kiểm tra, cần xác minh):
- PhoWhisper bản gốc (vinai/PhoWhisper-*) ở định dạng Hugging Face Transformers. `faster-whisper` cần **bản CTranslate2**. Hiện chỉ có sẵn bản Large (`mad1999/pho-whisper-large-ct2`).
  - Việc chuyển định dạng cần `transformers` + `torch` và khá nặng. **Không nên để Agent chuyển trên máy yếu.**
  - Nên chuyển sẵn một lần (Tiny/Base/Small, int8) trên máy mạnh, rồi để Agent tải hoặc copy về `app/models/`.
- Moonshine không thuộc họ Whisper, không chạy bằng `faster-whisper`; cần runtime riêng (có thể ONNX). Phải kiểm tra model có trả timestamp và độ tin cậy từng đoạn không, vì bước gán người nói và `[không nghe rõ]` phụ thuộc vào hai thứ này.
- Có thể cân nhắc thêm PhoWhisper Medium (769M) nếu Small chưa đủ chất lượng.

## 3. Luồng setup bằng AI Agent

```
Bước 1  Quét máy      → python setup.py --check-only --json   (cần thêm cờ --json để Agent đọc kết quả)
Bước 2  Xếp mức máy   → so cấu hình với bảng mức máy bên dưới
Bước 3  Hỏi người dùng → số người nói, tên, giới tính (đã có)
Bước 4  Cài đặt       → torch bản CPU hoặc CUDA theo máy; pip install -r app/requirements.txt;
                        tải đúng model của mức máy về app/models/
Bước 5  Ghi config    → config.json: asr_model, device, compute_type, tham số tinh chỉnh, người nói
Bước 6  Chạy thử      → gỡ băng 1 đoạn mẫu ngắn, đo RTF thật; nếu RTF quá chậm thì hạ 1 mức model và báo người dùng
Bước 7  Bàn giao      → báo mức máy, model đã chọn, thời gian dự kiến cho cuộc họp 1 giờ
```

**Bảng mức máy (đề xuất, sẽ chốt lại sau benchmark):**

| Mức | Điều kiện | Model đề xuất | Tinh chỉnh |
|---|---|---|---|
| GPU | NVIDIA, VRAM ≥ 4GB | PhoWhisper Large, float16 | Giữ như hiện tại |
| CPU khoẻ | ≥ 8 nhân, RAM ≥ 16GB | PhoWhisper Small, int8 | beam 2–3 |
| Văn phòng | 4 nhân, RAM 8GB | PhoWhisper Base, int8 | beam 1–2, đo F0 ngắn hơn |
| Rất yếu | < 4 nhân hoặc RAM < 8GB | PhoWhisper Tiny hoặc Moonshine | beam 1; báo trước chất lượng thấp |

- Người dùng luôn được chọn **"chế độ chất lượng cao"** (bản Large) cho file quan trọng, chấp nhận chạy chậm.
- Mức máy và model ghi vào `config.json`, nên chỉ chạy lại `setup` khi đổi máy.

## 4. Điểm nghẽn trên CPU trong code hiện tại (đã đọc code, chưa đo)

| Chỗ | Vấn đề trên CPU | Hướng tối ưu |
|---|---|---|
| `load_asr` | Luôn nạp PhoWhisper Large | Đọc `asr_model` từ `config.json`; thêm cờ `--model` để thử nhanh |
| `model.transcribe(beam_size=5)` | Beam 5 tốn gấp vài lần beam 1 | Lấy beam theo mức máy; đo xem WER thay đổi bao nhiêu |
| Số luồng CPU | Chưa đặt `cpu_threads` | Đặt bằng số nhân vật lý |
| `librosa.pyin` (đo F0) | Chậm với 60 giây mỗi cụm | Rút còn 20–30 giây hoặc tăng hop length |
| ECAPA embedding | Chạy từng đoạn một | Chạy gộp nhiều đoạn (batch), lấy mẫu khi có quá nhiều đoạn |
| Cache checkpoint | Không gắn với model | Thêm tên model vào tên cache, tránh trộn kết quả 2 model |
| Đọc cả WAV vào RAM | Audio 2 giờ tốn khoảng 460MB | Chấp nhận được với 8GB; theo dõi RAM đỉnh khi đo |

## 5. Hiệu đính chính tả theo ngữ cảnh (sau khi đã có chữ)

Model nhỏ nghe sai nhiều hơn, nên bước này quan trọng hơn trên máy yếu. AGENTS.md hiện đã nhắc ý này ("sao lưu bản thô `.raw.txt`, hiệu đính lỗi STT theo ngữ cảnh"), nhưng chưa có quy tắc cụ thể.

**Quy tắc bắt buộc** (giữ đúng SKILL.md):
- Luôn giữ bản thô `Output/YYYY-MM-DD_<tên>.raw.txt`, bản đã hiệu đính là file `.txt` chính.
- Chỉ sửa **lỗi nghe nhầm** (từ đồng âm, gần âm, sai dấu, thuật ngữ, tên riêng). Không thêm ý, không viết lại câu, không tóm tắt.
- Không động vào nhãn người nói, không bỏ `[không nghe rõ]`. Chỗ nào không chắc thì giữ nguyên chữ gốc.
- Thuật ngữ tiếng Anh giữ nguyên tiếng Anh; số liệu ghi bằng chữ số.
- Ghi lại danh sách thay đổi (chữ cũ → chữ mới) để người dùng rà soát.

**Ba cách làm, có thể kết hợp:**

| Cách | Chạy ở đâu | Ưu | Nhược |
|---|---|---|---|
| A. Bảng từ điển thuật ngữ (`glossary`): tên người, tên dự án, từ chuyên môn (OKR, L&D, campaign...) và các lỗi nghe nhầm hay gặp | Local, máy nào cũng chạy | Nhanh, chắc chắn, không cần mạng | Chỉ sửa được lỗi đã biết |
| B. Chính AI Agent đang dùng đọc `.raw.txt` và sửa theo ngữ cảnh | Trên mây (Claude/Gemini...) | Chất lượng tốt nhất, không tốn máy | **Nội dung cuộc họp (dạng chữ) được gửi lên dịch vụ AI**, audio thì không |
| C. Model sửa chính tả tiếng Việt chạy local (vd. model họ BARTpho, hoặc LLM nhỏ qua llama.cpp/Ollama) | Local | Riêng tư | Chậm trên CPU yếu; chất lượng tiếng Việt chưa kiểm tra |

Đề xuất: **A luôn chạy** (rẻ, an toàn), **B là mặc định** khi người dùng đồng ý gửi chữ lên AI, **C để benchmark sau** cho trường hợp bắt buộc riêng tư.

## 6. Bộ tài liệu cho Agent (`Agent_Setup_Docs/`) cần làm lại

- `TRANSCRIBLE_AI_SETUP.md` và `SETUP_SPEC.md` đang **chép tay toàn bộ mã nguồn bản cũ**: chưa có 22 bản sửa lỗi ngày 20/12, chưa có chọn model theo máy.
- Đề xuất: sinh lại bộ tài liệu này **tự động từ source thật** (mở rộng `tools/create_export_package.py`), để code và tài liệu luôn khớp nhau, không ai phải chép tay.

## 7. Cách benchmark

**Bộ dữ liệu thử** (giữ trên máy, không đưa ra ngoài):
- 3–5 đoạn, mỗi đoạn 5–10 phút, cắt từ audio thật trong `Input/`; có cả cặp nam–nữ và cặp hai giọng nữ.
- Đáp án chuẩn: transcript trong `Output/` **đã được người sửa tay**, khớp đúng đoạn đã cắt.

**Chỉ số đo cho từng model:**
- RTF (thời gian xử lý ÷ thời lượng audio).
- WER/CER tiếng Việt, đo **trước và sau hiệu đính** (mục 5): model nhỏ cộng hiệu đính có thể đủ tốt.
- Số chỗ `[không nghe rõ]`.
- Tỉ lệ gán đúng người nói.
- RAM đỉnh.
- Thời gian nạp model.

**Máy thử:** máy GPU hiện tại chạy Large (làm mốc) và ít nhất 1 máy văn phòng thật không có GPU.

## 8. Việc cần làm (theo thứ tự)

1. Chuyển PhoWhisper Tiny, Base, Small sang CTranslate2 int8 trên máy mạnh, lưu vào `app/models/`.
2. Kiểm tra Moonshine Tiny VI: model có sẵn không, chạy bằng runtime nào, có timestamp và độ tin cậy không.
3. Chuẩn bị bộ dữ liệu thử và đáp án chuẩn.
4. Viết script benchmark riêng, không sửa pipeline. Chạy trên 2 máy.
5. Anh xem kết quả, chốt bảng mức máy và model.
6. Sửa code:
   - `setup.py`: thêm `--json`, xếp mức máy, ghi `asr_model` cùng tham số tinh chỉnh.
   - `pipeline.py`: đọc `asr_model`, beam, `cpu_threads`; cache gắn với tên model.
   - Cờ `--model` cho CLI.
7. Làm bước hiệu đính: bảng từ điển thuật ngữ + quy trình Agent hiệu đính trong SKILL.md/AGENTS.md.
8. Sinh lại `Agent_Setup_Docs/` từ source thật. Thử trọn luồng trên một máy sạch.

## 9. Câu hỏi còn mở

- Máy văn phòng mục tiêu có cấu hình cụ thể nào? Có máy thật để đo không?
- Cuộc họp 1 giờ thì chờ bao lâu là chấp nhận được?
- Chất lượng được phép kém Large tối đa bao nhiêu?
- Hiệu đính: có cho phép gửi **nội dung chữ** của cuộc họp lên AI Agent trên mây (cách B) không, hay bắt buộc chạy local?
- Có cần gỡ băng trực tiếp trong lúc họp (streaming) không? Đây là lý do duy nhất để chọn Moonshine Streaming.
