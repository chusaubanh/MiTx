---
name: transcribe-cuoc-hop
description: Chuyển bản ghi âm cuộc họp trong thư mục này thành file .txt có gán tên người nói (Thiều Duyên - nữ, Anh Phương - nam). Dùng khi có file audio mới chưa có transcript, hoặc khi được yêu cầu "transcribe", "gỡ băng", "bóc băng" file trong thư mục Transcrible.
---

# Quy trình transcribe bản ghi âm cuộc họp

## Mục đích

Tạo bản ghi văn bản đầy đủ, chính xác từ file ghi âm cuộc họp, phục vụ lưu trữ và tham khảo chính thức. Ưu tiên tuyệt đối: **trung thực với âm thanh gốc** — thà đánh dấu [không nghe rõ] còn hơn phỏng đoán sai.

## Thực thi tự động bằng CLI (Dành cho AI Agent & Terminal)

Thay vì xử lý thủ công, AI Agent hoặc người dùng hãy kích hoạt script pipeline tự động:
- **Liệt kê file cần xử lý**: `.\transcribe.bat --list`
- **Gỡ băng một file**: `.\transcribe.bat "ten_file.m4a" --json`
- **Gỡ băng hàng loạt**: `.\transcribe.bat --all --json`

## Bước 1 — Quét thư mục, xác định file cần xử lý

1. Liệt kê toàn bộ file audio trong thư mục `Input/` và thư mục gốc (các đuôi: `.mp3`, `.m4a`, `.wav`, `.aac`, `.ogg`, `.wma`, `.mp4`, `.amr`).
2. Một file audio **cần xử lý** khi trong thư mục con `Output` chưa có file `.txt` nào chứa tên file audio đó (xem quy tắc đặt tên ở Bước 5). Nếu thư mục `Output` chưa tồn tại, mọi file audio đều cần xử lý.
3. Bỏ qua các file trong thư mục con `Output` khi quét.
4. Báo cho người dùng danh sách file sẽ xử lý trước khi bắt đầu. Nếu không có file nào cần xử lý, báo rõ và dừng.

## Bước 2 — Transcribe theo quy tắc

Áp dụng cho từng file:

### Người nói (cố định cho thư mục này)

- Giọng **nữ** → gán nhãn `Thiều Duyên:`
- Giọng **nam** → gán nhãn `Anh Phương:`
- Nếu xuất hiện giọng thứ ba trở lên → gán `Người nói 3:`, `Người nói 4:`... và ghi chú ở cuối file rằng có người nói chưa xác định danh tính.
- Nếu một đoạn không phân biệt được ai nói → gán `[Chưa xác định]:` — không đoán.

### Nội dung

- Ghi lại **mọi lời nói** trong bản ghi, không bỏ sót đoạn nào từ đầu đến cuối file.
- **Không thêm** bất kỳ nội dung, diễn giải, tóm tắt nào không có trong âm thanh gốc.
- Đoạn không nghe rõ hoặc không hiểu được → đánh dấu `[không nghe rõ]` ngay tại vị trí đó. Tuyệt đối không phỏng đoán hoặc bịa nội dung lấp chỗ trống.
- Giữ nguyên ngôn ngữ gốc (tiếng Việt). Thuật ngữ tiếng Anh xen kẽ (ví dụ: content, media buyer, campaign, budget...) giữ nguyên tiếng Anh, không dịch.
- Số liệu, số tiền, phần trăm: ghi bằng chữ số (ví dụ: "30%", "500 nghìn", "1.200 đơn") để dễ tra cứu.
- Từ đệm thuần túy không mang nghĩa ("ừm", "à", "ờ" lặp lại) được phép lược bỏ để bản ghi dễ đọc; **nhưng** các từ thể hiện thái độ/quyết định ("ừ, đồng ý", "à, quên mất") phải giữ nguyên.
- Không ghi dấu mốc thời gian.

## Bước 3 — Định dạng đầu ra

File văn bản thuần (`.txt`, mã hóa UTF-8), mỗi lượt nói một đoạn, cách nhau một dòng trống:

```
Anh Phương: Nội dung lời nói...

Thiều Duyên: Nội dung lời nói... [không nghe rõ] ...nội dung tiếp theo.

Anh Phương: Nội dung lời nói...
```

- Không thêm tiêu đề, lời mở đầu, nhận xét hay tóm tắt của AI vào file.
- Khi một người nói dài, được phép xuống dòng tách đoạn trong cùng lượt nói, nhưng không lặp lại nhãn tên.

## Bước 4 — Kiểm tra chất lượng (bắt buộc trước khi lưu)

Rà lại toàn bộ bản ghi theo checklist:

1. **Độ phủ**: bản ghi có bao trọn từ đầu đến cuối file audio không? Có đoạn nào bị nhảy cóc không?
2. **Nhãn người nói**: nhất quán từ đầu đến cuối, đúng quy tắc nữ = Thiều Duyên, nam = Anh Phương.
3. **Không bịa**: mọi chỗ nghe không chắc đã đánh dấu `[không nghe rõ]`, không có câu nào do AI tự suy diễn.
4. **Định dạng**: đúng cấu trúc ở Bước 3, không có timestamp, không có nội dung thừa.

## Bước 5 — Lưu file và báo cáo

1. Lưu transcript vào thư mục con **`Output`** (tạo thư mục nếu chưa có).
2. Đặt tên file theo **ngày transcribe** kèm tên file audio gốc để tránh trùng và truy vết được nguồn: `YYYY-MM-DD_<tên file audio>.txt` (ví dụ: transcribe file `hop-tuan.m4a` vào ngày 20/07/2026 → `Output/2026-07-20_hop-tuan.txt`).
3. Không xóa, không di chuyển, không đổi tên file audio gốc.
4. Nếu file đích đã tồn tại trong `Output`, hỏi người dùng trước khi ghi đè.
4. Báo cáo kết quả: số file đã xử lý, số lượt `[không nghe rõ]` trong mỗi file, và có giọng người nói chưa xác định hay không — để người dùng biết chỗ nào cần nghe lại thủ công.

## Giới hạn

- Skill này chỉ transcribe; không tóm tắt, không viết biên bản họp, không phân tích nội dung — trừ khi người dùng yêu cầu riêng sau khi đã có transcript.
- Nếu công cụ đang chạy không có khả năng nghe audio trực tiếp, báo rõ cho người dùng thay vì tạo transcript giả.
