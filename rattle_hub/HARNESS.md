# Transcrible Hub (`rattle_hub`) · Thiết kế và kiểm thử giao diện Native Rust

## Bắt đầu mỗi công việc

1. Kiểm tra thư mục và nhánh bằng `git rev-parse --show-toplevel` và `git status -sb`. Xác nhận mã nguồn `rattle_hub/src/`, bộ dữ liệu mẫu `rattle_hub/tests/fixtures/` và binary `rattle_hub/target/release/transcrible-hub.exe` cùng thuộc đúng bản đang sửa.
2. Đọc phần liên quan trong [thiết kế pipeline gốc](../docs/DESIGN.md), [kế hoạch tối ưu CPU](../docs/KE-HOACH-TOI-UU-CPU.md) và [đặc tả hệ thống](docs/SPEC.md). Mọi nhãn trạng thái MCP, hồ sơ phần cứng, model ASR (`PhoWhisper` / `QUAN-Transcribe`), thực thể `Meeting` / `ActionItem` / `Person` phải khớp đúng schema JSON/Markdown của `storage.rs` và `mcp.rs`.
3. **Xem màn hình hiện tại trước khi sửa:** Chụp ảnh cửa sổ `transcrible-hub.exe --fixtures` cho đủ các màn hình liên quan (1..4) và soi trực tiếp ảnh chụp để phát hiện lỗi căn trục, cắt chữ tiếng Việt, tràn cột, tương phản hoặc khoảng trống thừa trước khi chỉnh `theme.rs` / `gui.rs`.
4. Chọn skill và bài kiểm tra theo phạm vi thay đổi. Khi bàn giao, nêu rõ màn hình đã sửa, kết quả kiểm tra thực đo (kèm ảnh trước/sau trên fixtures) và phần còn chưa xác minh.

## Nguyên tắc khi tinh chỉnh

- **Thuần Native Rust (`eframe`/`egui`), dùng 1 hệ token duy nhất:** Mọi màu sắc, cỡ chữ, bo góc, nút bấm, thẻ và biểu đồ phải đi qua [theme.rs](src/theme.rs). Không dùng emoji; dùng font hệ thống `Segoe UI` (hỗ trợ đầy đủ dấu tiếng Việt) và `Cascadia Mono` cho JSON/đường dẫn.
- **Trục căn, nhịp đọc và kích thước thao tác:** Giữ bố cục Sidebar trái (`244px`) + Canvas chính có lề thoáng (`28×22px`). Cột đọc biên bản tiếng Việt phải dễ đọc, tách rõ pill từng người nói và làm nổi bật đoạn `[không nghe rõ]`. Chiều cao nút thao tác chính tối thiểu `36–40px`, không để chữ tiếng Việt có dấu bị cắt mất dấu trên/dưới hoặc tràn khỏi thẻ khi co cửa sổ về kích thước tối thiểu (`860×560`).
- **Luồng 4 màn hình cốt lõi phải rõ ràng và nhất quán:**
  1. *Setup & MCP* (`--tab 1`): 3 thẻ ngang đều chiều cao, phân biệt rõ trạng thái Đã xong / Chờ kết nối / Đang khóa; nút sao chép cấu hình MCP 1 chạm.
  2. *Hàng đợi Audio* (`--tab 2`): Dải KPI tổng quan + 2 cột danh sách `Input/` và tiến trình gỡ băng.
  3. *Timeline & Biên bản* (`--tab 3`): Thanh tìm kiếm + lọc trạng thái MCP; chia cột master-detail tách biệt hoàn toàn **Khối phân tích AI ghi ngược qua MCP** với **Biên bản gốc `.txt`**.
  4. *Action Items & Biểu đồ* (`--tab 4`): 4 ô KPI + bộ lọc người phụ trách/trạng thái + bảng việc chuyển trạng thái qua FSM + 2 biểu đồ thanh ngang.
- **Phản hồi ngắn và trạng thái rõ ràng:** Mọi thao tác lưu cấu hình, copy MCP, đẩy job hoặc bị FSM chặn (`done -> todo`) phải có toast phản hồi rõ ràng. Trạng thái kết nối MCP trên Sidebar tự cập nhật định kỳ không gây giật bố cục.
- **Bảo mật dữ liệu cuộc họp khi chụp ảnh & kiểm thử:** **Bắt buộc chạy cờ `--fixtures`** (`rattle_hub/tests/fixtures/`) khi chụp ảnh hoặc chạy kiểm thử tự động. Tuyệt đối không chụp ảnh, commit hay đưa nội dung biên bản thật trong `Output/` vào báo cáo.

## Chọn skill theo công việc

Đọc `SKILL.md` của skill được chọn. Trên máy hiện tại các skill thiết kế nằm dưới `C:/Users/ADMIN/.codex/skills/` và `C:/Users/ADMIN/.gemini/config/skills/`. Dùng Ponytail full từ `C:/Users/ADMIN/.gemini/config/skills/ponytail/SKILL.md` (hoặc `C:/Users/ADMIN/.agents/skills/ponytail/SKILL.md`) cho công việc lập trình. Không cần chạy hết mọi skill cho mỗi thay đổi.

| Skill | Cách áp dụng cho Transcrible Hub (Native Rust) |
|---|---|
| [UI/UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) · `ui-ux-pro-max` | Đo số cú click để hoàn tất Onboarding 3 bước, copy cấu hình MCP, chạy gỡ băng 1 file audio và lọc/cập nhật trạng thái Action Item. |
| [Antialgorithm](https://github.com/mankidev/antialgorithm) · `antialgorithm` | Khi cần ý tưởng mới, xuất phát từ trải nghiệm phòng họp thật, băng ghi âm, timeline biên bản và nhịp check-in hàng tuần. |
| [Taste](https://github.com/leonxlnx/taste-skill) · `design-taste-frontend` | Kiểm tra trục căn, khoảng trắng và tỷ lệ cột giữa cửa sổ tiêu chuẩn (`1160×740`) và cửa sổ thu gọn (`860×560`). |
| [Emil](https://github.com/emilkowalski/skills) · `emil-design-eng` | Phản hồi nút copy MCP, chuyển tab Sidebar, đổi trạng thái Action Item (FSM) và thanh toast. Thử bấm liên tục. |
| [Impeccable](https://github.com/pbakaus/impeccable) · `impeccable` | Đánh giá phân cấp thị giác giữa khối phân tích AI (MCP) và biên bản gốc `.txt`, độ dễ đọc tiếng Việt dài và thứ tự thao tác. |
| [Unslop Anything](https://github.com/erkamyaman/unslop-anything) · `unslop-anything` | Soi ảnh chụp màn hình để phát hiện thẻ thừa, chữ chồng lấn, tràn cột hoặc chi tiết lạc phong cách trước khi đổi thiết kế. |
| [Web Interface Guidelines](https://github.com/vercel-labs/web-interface-guidelines) · `web-design-guidelines` | Kiểm tra bàn phím, nhãn form, thông báo trạng thái MCP/worker, độ tương phản màu và focus. |
| [Humanizer](https://github.com/blader/humanizer) · `humanizer` | Biên tập câu chữ giao diện tiếng Việt/Anh cho tự nhiên, ngắn gọn; giữ đúng thuật ngữ (`MCP`, `Action Item`, `[không nghe rõ]`, tên model ASR). |
| [Logo Design](https://github.com/kaankiziltug/logo-design-skill) · `logo-design` | Đối chiếu monogram `TH`, icon file `.exe`, dấu hiệu nhận diện và chỉ báo trạng thái MCP trên Sidebar. |

Có thể tham khảo [Spacing Skill](https://github.com/buidangminh23/spacing-skill) cho nhịp chữ và vùng chạm. Kiểm tra nơi cài trước khi gọi. Khi cần đối chiếu thêm, dùng [Awesome DESIGN.md](https://github.com/VoltAgent/awesome-design-md) cho cách ghi quy chuẩn, [Refero](https://styles.refero.design/) cho bố cục bảng việc/timeline, [shadcn/ui](https://ui.shadcn.com/) cho hành vi dropdown/dialog và [Motion Primitives](https://motion-primitives.com/docs) cho chuyển trạng thái. Ưu tiên component tự vẽ trong [theme.rs](src/theme.rs).

## Kiểm tra local

Chạy tại `rattle_hub/`. Luôn đóng tiến trình `transcrible-hub.exe` cũ trước khi build release để tránh lỗi khóa file Windows (`os error 5`).

```powershell
# 1. Kiểm tra git & build release không cảnh báo
git rev-parse --show-toplevel
git status -sb
Stop-Process -Name "transcrible-hub" -Force -ErrorAction SilentlyContinue
cargo test
cargo build --release

# 2. Mở kiểm tra từng màn hình trên dữ liệu mẫu (fixtures)
.\target\release\transcrible-hub.exe --fixtures --tab 1
.\target\release\transcrible-hub.exe --fixtures --tab 2
.\target\release\transcrible-hub.exe --fixtures --tab 3
.\target\release\transcrible-hub.exe --fixtures --tab 4

# 3. Kiểm tra cổng MCP (--stdio và --headless)
'{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | .\target\release\transcrible-hub.exe --stdio --fixtures
```

- **Kiểm tra trực quan (Visual Audit):** Chụp cửa sổ `transcrible-hub.exe --fixtures` cho cả 4 tab ở kích thước mặc định (`1160×740`) và kích thước nhỏ (`860×560`), kiểm tra dấu tiếng Việt, căn mép thẻ, không tràn chữ, không chồng lấn widget.
- **Quy tắc bàn giao:** Ghi rõ tab đã sửa, kết quả `cargo test` + `cargo build --release`, lỗi đã phát hiện từ ảnh chụp trước khi sửa, xác nhận đã hết lỗi sau khi sửa, và nêu rõ phần chưa kiểm chứng (nếu có).
