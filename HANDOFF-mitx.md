# HANDOFF — MiTx (Private, Offline Meeting Suite)

Cập nhật lần cuối: `2026-12-31` · Commit `main`: `0c003d9` · Phiên bản hiện tại: `v0.2.1`

## 1. Mục tiêu
- Xây dựng **MiTx** — ứng dụng desktop đa nền tảng (**Windows & macOS**) thuần Rust (`eframe`/`egui`), hướng tới **người dùng không rành công nghệ**.
- Chức năng đầu cuối: kéo thả ghi âm → gỡ băng ngoại tuyến (mặc định `TinyASR` INT4 ~35 MB không cần Python/GPU; tùy chọn `PhoWhisper Large` CUDA) → thao tác 1-click sau khi gỡ băng → đọc biên bản / tìm kiếm / quản lý việc cần làm (`Smart Radar` + FSM) → kết nối AI Agent qua MCP (12 tools, STDIO & Streamable HTTP).
- Kèm: song ngữ **English (mặc định) + Tiếng Việt**, hiển thị phiên bản & tự động cập nhật 1-click qua GitHub Releases, GitHub Pages giới thiệu sản phẩm chuẩn SEO.
- Repo public: `https://github.com/chusaubanh/MiTx` · Website: `https://chusaubanh.github.io/MiTx/` · Latest Release: `https://github.com/chusaubanh/MiTx/releases/tag/v0.2.1`.

## 2. Đang ở đâu
- **Đã xong và đã kiểm tra:**
  - App desktop thuần Rust tại `mitx/` (`#![forbid(unsafe_code)]`, `cargo test` **19/19 passed**, `cargo build --release` **0 errors, 0 warnings**).
  - Tích hợp `tinyasr = "0.1.0"` (crates.io) trong `mitx/src/asr_tiny.rs`: tự tải `vi.tzf` (39.27 MB), `silero_vad.onnx` (2.10 MB), `tinypar.tpar` (0.77 MB) về `data/models/tinyasr/`. Đã đo thực tế trên clip 30s tiếng Việt (CPU 8 luồng): **1.33s** (~22.5× realtime).
  - Gỡ bỏ `Copy HTTP` / `Copy STDIO` rối rắm ở Bước 2: còn 2 lựa chọn (1: tự gắn AI đang cài; 2: 1 nút `Copy để AI tự kết nối` / `Copy for AI` + `Test connection`), mở khóa Bước 3 chọn engine ngay.
  - Đã thêm nút `Stop` từng lượt + `Stop all` giải phóng hàng chờ (`AtomicBool` cho TinyASR, `taskkill /T /F` cho Python worker) + chặn log muộn ghi đè trạng thái `cancelled`.
  - Đã thêm auto-refresh + toast khi gỡ băng xong, 4 nút 1-click dưới job `Done` (`Read Transcript →`, `Copy Text`, `Summarize with AI`, `Open File`), nút `View` ở Input, nút `Copy transcript` & `Copy AI summary prompt` ở chi tiết cuộc họp.
  - Chế độ portable 100%: giải nén `MiTx.exe` bất kỳ đâu tự tạo `Input/`, `Output/`, `data/` ngay cạnh file exe; mặc định `asr_model = "tinyasr-vi-int4"`.
  - Đã đổi tên dự án hiển thị sang **MiTx**, đổi thư mục `rattle_hub/` → **`mitx/`** (0 tham chiếu `rattle_hub` còn sót trong git, đã cập nhật `~/.gemini/antigravity/mcp_config.json` cục bộ).
  - Song ngữ **EN (mặc định) + VI** trên cả app desktop (`mitx/src/i18n.rs`, nút `VI/EN` ở sidebar + `Ctrl+K`) và website (`docs/index.html`, đã kiểm tra trực quan `1280×840` PASS).
  - Đã thêm `mitx/src/updater.rs` + bump `v0.2.1` (hiển thị dưới sidebar + MCP `serverInfo.version`), tự kiểm tra GitHub Releases khi mở app, nút `Update vX.Y.Z`, `Check updates`, `Update & Restart`, `Release notes`.
  - Đã phát hành Release **`v0.2.1`** (`MiTx-v0.2.1-windows-x64.zip` · `3.15 MB` + `SHA256SUMS.txt`).
  - Đã dọn repo GitHub (48 file tracked, gỡ `app/`, `Agent_Setup_Docs/`, `setup.bat`, `transcribe.bat`, `bridge/`, `web/`, `*.rt` bằng `git rm --cached`; toàn bộ file cục bộ vẫn còn nguyên trên ổ cứng). Đã merge PR #1 (`fix/macos-vietnamese-fonts` trong `mitx/src/theme.rs`).
  - Đã tối ưu GitHub Pages (`docs/index.html`): minify & inline CSS (`14.9 KB`), chuyển 5 ảnh không viền đen sang WebP (`640 KB → 203.3 KB`, -68.2%), preload hero + idle-prefetch. Đo lại từ VN: HTML gzip `19.0 KB` (`0.66s`), hero WebP `55.9 KB` (`0.97s`).
  - Đã đẩy `mitx/MACOS_AGENT_GUIDE.md` (`c37594f`) và cập nhật mô tả/SEO/topics (`0c003d9`) sang **Windows & macOS** (20/20 GitHub topics).
- **Đang dở / chưa kiểm tra:**
  - Sửa lỗi chạy thực tế trên macOS: mới viết hướng dẫn `mitx/MACOS_AGENT_GUIDE.md` và gửi prompt cho AI Agent bên macOS — **chưa kiểm tra** nhánh/PR `fix/macos-support` đã được tạo hay chưa.
  - Auto-update thực tế giữa 2 bản release (ví dụ `v0.2.1 → v0.2.2`): logic parse/semver đã có unit test, **chưa kiểm tra** vòng lặp tải & thay thế `.exe` thật end-to-end.
  - 4 nút sau gỡ băng trên bộ ảnh fixture `queue-light.png`: `tests/fixtures/jobs.json` chưa có file `.txt` khớp trong `tests/fixtures/Output/`, nên ảnh chụp mẫu không hiển thị 4 nút đó (đã kiểm chứng trên logic + unit test `finish_job_and_find_meeting_links_output`).

## 3. Quyết định đã chốt
- **Thuần Native Rust (`eframe`/`egui`), bỏ `anthropics/rattle` WSL2:** bootstrap Rattle mất 4–6h và cần 32 GB RAM, không có thư viện GUI/HTTP/MCP; người dùng yêu cầu app `.exe` thuần native.
- **Dùng `tinyasr = "0.1.0"` từ crates.io (không dùng git dep):** repo git `dkaraush/tinyasr` nặng 2.02 GB làm treo `cargo`. Bản crates.io tải tức thì, hỗ trợ TZF7/Silero VAD v5-v6/TinyPar.
- **Thiết kế Apple Minimalist Light (mặc định) + Dark mode:** người dùng yêu cầu cảm giác app Apple cao cấp, dành cho người không rành kỹ thuật (ẩn toàn bộ traceback kỹ thuật).
- **Bước 2 MCP gom còn 2 lựa chọn, mở khóa Bước 3:** người dùng thắc mắc nút `Copy HTTP` và yêu cầu gom gọn (1: tự gắn AI; 2: copy gửi AI).
- **Có nút `Stop` từng job và `Stop all`:** người dùng yêu cầu để gỡ các lượt kẹt, giải phóng hàng chờ.
- **Sau khi gỡ băng phải có thao tác 1-click ngay:** người dùng chê màn hình "Hoàn tất 100%" quá sơ sài cho người không rành công nghệ.
- **Đổi tên app sang `MiTx`, thư mục `rattle_hub/` → `mitx/`:** người dùng muốn tên gắn với cuộc họp và không còn chữ Rattle (vẫn giữ tên binary `transcrible-hub.exe` trong `Cargo.toml` và key MCP `"transcrible-hub"` để không làm gãy cấu hình cũ).
- **Song ngữ English (mặc định) + Tiếng Việt trên cả app và web:** người dùng yêu cầu rõ.
- **Website GitHub Pages riêng (không chỉ trang Releases):** người dùng muốn web giới thiệu chi tiết, tối ưu SEO, không viền đen quanh ảnh chụp.
- **Chỉ giữ app `MiTx` độc lập trên repo GitHub:** người dùng chê việc đẩy cả pipeline CLI Python cũ lên chung.
- **Định vị `Windows & macOS`:** người dùng nhắc "không còn chỉ windows rồi".
- **Giữ nút xác nhận `Update & Restart` (không tự tắt ngang khi đang chạy):** tránh làm mất dữ liệu lúc người dùng đang gỡ băng.

## 4. Đã thử nhưng hỏng
- **Build `anthropics/rattle` trong WSL2:** tốn RAM/thời gian 4–6h, không hợp mục tiêu desktop app → đã dừng và chuyển sang Rust native (`~/rattle-build` có thể vẫn còn trong WSL2, chưa dọn).
- **`tinyasr = { git = "https://github.com/dkaraush/tinyasr" }` trong `Cargo.toml`:** treo quá 180s vì repo git nặng **2.02 GB** → chuyển sang `tinyasr = "0.1.0"` trên crates.io (tải <1s, API v9 khác API v10 trên `master`: dùng `Models::load(Files{..})` và `Transcription::new(m, audio, langs, beam)` thay vì `load_file`/`push`).
- **Gọi `python` hệ thống (3.14) cho PhoWhisper:** lỗi `ModuleNotFoundError: No module named 'numpy'` → sửa bằng `resolve_python_exe()` ưu tiên Conda `speechlocal` (chỉ dùng nếu chạy cầu nối Python cục bộ).
- **Chụp cửa sổ bằng `CopyFromScreen`:** dính màn hình khóa/cửa sổ YouTube che phía trước → chuyển sang `PrintWindow(hWnd, hdc, 2)`.
- **`PrintWindow` theo `GetWindowRect`:** dính viền đen DWM ~8px của Windows 11 (người dùng chê khó chịu) → sửa bằng cắt theo `DwmGetWindowAttribute(hWnd, 9 /* DWMWA_EXTENDED_FRAME_BOUNDS */)` + lề trong 1px (`crop=(8,1,1280x870)`).
- **Lỗi CSS mobile `390px` trên GitHub Pages:** `<pre>` dài trong `.install-card` đẩy rộng CSS Grid item gây khoảng trắng tràn ngang; `.mcp-list strong { display: block }` bẻ `Copy for AI` thành 3 dòng → sửa bằng `min-width: 0` trên grid children, `.mcp-list li > strong`, `white-space: nowrap` cho inline `code`.
- **`gh repo edit --add-topic` bị HTTP 422:** GitHub giới hạn tối đa 20 topics → đã xóa 2 topic cũ (`windows-app`, `productivity`) để thêm `macos`, `cross-platform`.
- **`ffmpeg -af volumedetect ... 2>&1` trong PowerShell với `$ErrorActionPreference='Stop'`:** stderr info của ffmpeg bị ném thành exception → gọi qua `cmd /c`.
- **Cảnh báo `dead_code` trên `UpdateState::Error(String)`:** đổi sang unit variant `UpdateState::Error` (0 warning, không lộ lỗi kỹ thuật ra UI).

## 5. File quan trọng
*(Toàn bộ đường dẫn tính từ thư mục gốc sau khi clone repo.)*
- `mitx/Cargo.toml` — metadata crate (`version = "0.2.1"`), deps (`eframe`, `flate2`, `tinyasr = "0.1.0"`, `tiny_http`, `sysinfo`, `winresource`).
- `mitx/src/main.rs` — `#![forbid(unsafe_code)]`, MCP HTTP (`127.0.0.1:8765/mcp`) + `--stdio`, `--headless`, `--fixtures`, `--tab`, `--size`, `--dark`, `--lang`, `--bench-tinyasr`, portable path resolver.
- `mitx/src/gui.rs` — toàn bộ 4 màn hình, `Ctrl+K`, Drag & Drop, Pre-Meeting Brief, nút `Stop`/`Stop all`, 4 nút sau gỡ băng, EN/VI, thanh phiên bản & banner Auto-Update.
- `mitx/src/theme.rs` — `Palette::light/dark`, widget Apple Minimalist, `status_label` / `status_pill_lang`, đã merge PR #1 font tiếng Việt macOS.
- `mitx/src/asr_tiny.rs` — engine TinyASR `0.1.0` thuần Rust, tự tải model từ HF, cờ hủy `AtomicBool`, ghi `.txt` + `.raw.txt`.
- `mitx/src/storage.rs` — kho Markdown/JSON, `resolve_python_exe`, `friendly_job_error`, `action_radar`, `cancel_job` / `cancel_all_active_jobs`, `find_meeting_for_audio`, `finish_job_with_output`, mặc định `language: "en"` & `asr_model: "tinyasr-vi-int4"`.
- `mitx/src/i18n.rs` — `Lang::{En, Vi}` (mặc định `En`) + unit test.
- `mitx/src/updater.rs` — check GitHub Releases latest, parse semver, tải ZIP + `Expand-Archive` + `apply_update.cmd` tự thay `.exe` & mở lại.
- `mitx/src/mcp.rs` — 12 MCP tools, `serverInfo.version` lấy từ `CARGO_PKG_VERSION`, trả `None` cho `notifications/*`.
- `mitx/src/mcp_installer.rs` — dò & gắn tự động MCP (Antigravity, Cursor, Claude Desktop) kèm backup `.bak.<epoch>`.
- `mitx/MACOS_AGENT_GUIDE.md` — checklist 7 lỗi macOS + 5 cổng Harness cho AI Agent bên macOS.
- `mitx/HARNESS.md` — quy chuẩn thiết kế & kiểm thử UI trên `--fixtures`.
- `mitx/MCP_AGENT_GUIDE.md` — hướng dẫn chuẩn cho AI Agent kết nối MCP.
- `docs/index.html` — GitHub Pages song ngữ EN/VI, inline CSS minified, WebP + preload/prefetch, SEO + Schema.org (`Windows & macOS`, `0.2.1`).
- `docs/styles.css` — file CSS nguồn (lưu ý: `docs/index.html` đang inline bản minify của file này).
- `docs/screenshots/*.webp` & `*.png` — 5 ảnh `--fixtures` tiếng Anh không viền đen (`.webp` cho web, `.png` cho README & OG tags).
- `.github/workflows/release.yml` — GitHub Actions tự build Windows ZIP + `SHA256SUMS.txt` khi đẩy tag `v*`.
- `README.md` — trang chủ GitHub tiếng Anh chuẩn SEO (`Windows & macOS`).
- `.gitignore` — chặn dữ liệu riêng tư (`/Input/`, `/Output/`, `/data/`, `/config.json`), model, audio, pipeline cũ (`/app/`, `/setup.bat`, `/transcribe.bat`...), prototype cũ (`/mitx/bridge/`, `/mitx/web/`, `/mitx/src/*.rt`).
- `~/.gemini/antigravity/mcp_config.json` — cấu hình MCP cục bộ của Antigravity (ngoài repo).

## 6. Bẫy cần tránh
- **Luôn đóng app trước khi build release trên Windows:** `Stop-Process -Name "transcrible-hub" -Force -ErrorAction SilentlyContinue` để tránh `os error 5 (Access denied)`.
- **Rust 1.99 `float_literal_f32_fallback`:** luôn dùng hậu tố `_f32` cho literal trong `Stroke::new(1.0_f32, ...)` và phép `.round()`.
- **Tuyệt đối KHÔNG `git rebase` qua commit xóa tracking `a1c4c12`:** sẽ làm mất các file cục bộ `app/`, `transcribe.bat`, v.v. trên ổ cứng. Dùng `git merge origin/main` khi đồng bộ nhánh remote.
- **Bảo mật dữ liệu họp:** bắt buộc chạy `--fixtures` khi chụp ảnh/test UI; không bao giờ đọc/đưa nội dung `Output/` thật lên ảnh hay commit. Không xóa/đổi tên file trong `Input/`.
- **Quyền sở hữu thư mục Git trên Windows:** trên máy gặp lỗi `dubious ownership` thì thêm `safe.directory` cho đường dẫn clone vào global git config.
- **Sửa CSS website:** `docs/index.html` đang nhúng trực tiếp CSS minified (`<style>...</style>`), nếu sửa `docs/styles.css` phải minify và đồng bộ lại vào `docs/index.html`.
- **Release tự động:** nhớ tăng `version` trong `mitx/Cargo.toml` trước khi tạo tag `vX.Y.Z` để `updater.rs` so sánh semver đúng (`remote > current`).
- **Tốc độ `*.github.io` tại VN:** TTFB ~0.68–0.77s do ping tới Fastly POP nước ngoài (~200ms), không phải do code nặng.

## 7. Bước tiếp theo
1. **Việc làm ngay đầu tiên:** Chạy `gh pr list --repo chusaubanh/MiTx` và `git fetch origin` để kiểm tra nhánh/PR `fix/macos-support` từ AI Agent bên macOS. Nếu đã có PR: review diff (đảm bảo giữ `#![forbid(unsafe_code)]`, các block `#[cfg(target_os = "windows")]` không bị hỏng), merge về `main` bằng `git merge` (không rebase), chạy `cargo test` & `cargo build --release` trong `mitx/` trên Windows để kiểm chứng 19+ test pass và 0 warning.
2. Kiểm tra `mitx/src/updater.rs` & `.github/workflows/release.yml` sau khi merge macOS: đảm bảo asset name (`windows-x64.zip` / `macos-arm64.zip`) khớp nhau và có job build macOS trên `macos-14`.
3. Bump `mitx/Cargo.toml` lên `0.2.2`, đồng bộ `v0.2.2` trong `README.md` và `docs/index.html`, commit/push, tạo tag `git tag v0.2.2 && git push origin v0.2.2` để GitHub Actions tự build & đăng Release đa nền tảng.
4. Test thực tế vòng đời auto-update: mở bản `v0.2.1` cục bộ, bấm **Check updates** → xác nhận hiện `Update v0.2.2` → bấm **Update & Restart** → xác nhận tự tải, thay thế `transcrible-hub.exe` và mở lại hiện `v0.2.2`.
5. *(Tùy chọn)* Thêm 1 job/lượt gỡ băng hoàn tất có file `.txt` khớp trong `mitx/tests/fixtures/` để ảnh `queue-light.webp` minh họa luôn 4 nút 1-click sau gỡ băng.

## 8. Câu hỏi còn treo
- Có muốn đẩy song song thư mục `docs/` lên **Cloudflare Pages** (miễn phí, POP tại VN) để mở website `< 0.15s` tại Việt Nam không?
- Có muốn chụp thêm bộ ảnh **Dark Mode** cho cả `Action Items`, `Queue`, `Setup & AI` để Tour trên web đổi đồng bộ cả 5 tab theo theme không?
- Có muốn ẩn/bỏ mục `PhoWhisper` khỏi dropdown trong bản `MiTx` độc lập (vì repo GitHub không còn kèm `bridge/win_worker.py`), hay vẫn giữ để dùng với máy có cài pipeline riêng?
- Có muốn dọn `~/rattle-build` cũ trong WSL2 và giảm lại RAM trong `~/.wslconfig` không?
