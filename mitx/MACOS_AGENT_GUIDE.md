# macOS AI Agent Guide — Setup, Bug-Fix Checklist & Verification Harness

This document is the **Standard Operating Procedure** for an autonomous AI Agent running on **macOS** (Apple Silicon or Intel) to clone, fix macOS-specific bugs, verify every gate, and push cleanly back to **`https://github.com/chusaubanh/MiTx`**.

---

## 1. Quick Start & Branch Rules

```bash
git clone https://github.com/chusaubanh/MiTx.git
cd MiTx
git checkout -b fix/macos-support
```

**Git safety rules:**
- **Never force-push `main`.** Work on a feature branch (`fix/macos-support`) and run `git pull --rebase origin main` before pushing or opening a PR.
- Keep commits small and descriptive (e.g., `fix(macos): open folders in Finder & detect macOS MCP paths`).
- Never commit `Input/`, `Output/`, `data/`, `mitx/target/`, downloaded models (`.tzf`, `.onnx`, `.tpar`), audio files, or real meeting transcripts.

### Prerequisites Check (Run First)

```bash
rustc --version        # Required: >= 1.85 (tinyasr uses Rust edition = "2024")
cargo --version
xcode-select -p        # If missing: xcode-select --install
which ffmpeg || ls /opt/homebrew/bin/ffmpeg /usr/local/bin/ffmpeg
# If FFmpeg is missing:
#   brew install ffmpeg
```

---

## 2. Known macOS Issues to Fix (File-by-File Audit)

All items below were audited directly against the current Windows-first codebase (`v0.2.1`). Fix every item cleanly **without breaking Windows**.

### Issue 1 — `mitx/Cargo.toml`: Windows-only build dependency
- **Current state:** `winresource = "0.1"` is unconditionally listed under `[build-dependencies]`.
- **Fix:** Move it under a Windows target section so macOS builds cleanly without pulling Windows resource tooling:
  ```toml
  [target.'cfg(windows)'.build-dependencies]
  winresource = "0.1"
  ```
- **Verify:** `mitx/build.rs` already gates `winresource` behind `#[cfg(target_os = "windows")]`.

### Issue 2 — `mitx/src/gui.rs`: Hardcoded `explorer.exe`
- **Current state:** `HubApp::open_in_explorer(path)` spawns `Command::new("explorer.exe").arg(path)`, which fails silently on macOS.
- **Fix:** Replace body with cross-platform opener:
  ```rust
  fn open_in_explorer(path: &std::path::Path) {
      #[cfg(target_os = "windows")]
      let _ = Command::new("explorer.exe").arg(path).spawn();
      #[cfg(target_os = "macos")]
      let _ = Command::new("open").arg(path).spawn();
      #[cfg(all(unix, not(target_os = "macos")))]
      let _ = Command::new("xdg-open").arg(path).spawn();
  }
  ```
  *(This fixes **Open Input Folder**, **Open File**, and **Open transcript** in Finder.)*

### Issue 3 — `mitx/src/mcp_installer.rs`: Windows-only client paths (`USERPROFILE` / `APPDATA`)
- **Current state:** `detect_clients()` reads only `USERPROFILE` and `APPDATA`, so all 3 clients (`Antigravity`, `Cursor`, `Claude Desktop`) show **"Not found"** on macOS.
- **Fix:** Gate Windows paths under `#[cfg(target_os = "windows")]` and add `#[cfg(target_os = "macos")]` using `HOME`:
  - **Antigravity:** `~/.gemini/antigravity/mcp_config.json`
  - **Cursor:** `~/.cursor/mcp.json`
  - **Claude Desktop:** `~/Library/Application Support/Claude/claude_desktop_config.json`
- **Verify:** Add a unit test verifying path resolution / JSON merge on macOS.

### Issue 4 — `mitx/src/storage.rs` & `mitx/src/asr_tiny.rs`: FFmpeg PATH & process kill
- **Current state:**
  - macOS GUI apps launched from Finder often do NOT inherit Homebrew's `/opt/homebrew/bin` or `/usr/local/bin` in `PATH`, causing `ffmpeg` detection & TinyASR decoding to fail.
  - `kill_process_tree(pid)` in `mitx/src/storage.rs` is a no-op on `#[cfg(not(target_os = "windows"))]`, so **Stop** / **Stop all** won't terminate child workers on Unix.
- **Fix:**
  1. Add a small helper `pub fn resolve_ffmpeg_exe() -> PathBuf`:
     - Try `ffmpeg` on `PATH` (or check `which` / run `-version`).
     - Fallback to `/opt/homebrew/bin/ffmpeg`, then `/usr/local/bin/ffmpeg`.
     - Use it in both `scan_hardware_now()` (`storage.rs`) and `transcribe_file()` (`asr_tiny.rs`).
  2. In `kill_process_tree(pid)` (`storage.rs`): add `#[cfg(unix)]` spawning `kill -TERM <pid>` (keep `#[cfg(target_os = "windows")]` `taskkill /PID <pid> /T /F` untouched).
  3. On `storage.rs` hardware scan: skip noisy `nvidia-smi` check on macOS (`#[cfg(not(target_os = "macos"))]`), report `"Apple Silicon / CPU"` or `cpu_name` cleanly, and recommend `"tinyasr-vi-int4"`.

### Issue 5 — `mitx/src/updater.rs`: Windows-only auto-updater
- **Current state:**
  - `parse_release_json` matches only `MiTx-*-windows-x64.zip`.
  - `download_and_apply_update` returns `Err("Auto-install is currently supported on Windows only")` on non-Windows.
- **Fix:**
  1. Select asset suffix by platform:
     - Windows: `"-windows-x64.zip"`
     - macOS Apple Silicon (`target_os = "macos", target_arch = "aarch64"`): `"-macos-arm64.zip"`
     - macOS Intel (`target_os = "macos", target_arch = "x86_64"`): `"-macos-x64.zip"`
  2. Add `#[cfg(target_os = "macos")]` update handler using `unzip -o` and a small detached `sh` script (`sleep 2 && cp ... && chmod +x ... && open/exec ...`), OR if running from a `.app` bundle, open `info.html_url` in the default browser via `open <url>` cleanly so users never hit a cryptic error.
  3. Keep `open_url_in_browser()` working with `Command::new("open").arg(url)` on macOS (currently uses `open`, which is already correct!).
  4. Update/add unit test verifying `parse_release_json` detects the platform-matching archive cleanly.

### Issue 6 — `mitx/src/theme.rs`: Verify Vietnamese diacritics on macOS
- PR #1 (`fix/macos-vietnamese-fonts`) already added macOS system font loading in `theme.rs`.
- **Verify visually** that all Vietnamese diacritics (`ă â đ ê ô ơ ư` + sắc/huyền/hỏi/ngã/nặng, e.g., `Hội họp · Đang vướng · Gỡ băng · Kiểm tra`) render sharply in both **Light** and **Dark** modes with zero tofu boxes (`□`).

### Issue 7 — `.github/workflows/release.yml` (Recommended Bonus)
- Add a `build-macos-arm64` job (`runs-on: macos-14`) alongside `build-windows`:
  - Runs `cargo test --locked` and `cargo build --release --locked` in `mitx/`.
  - Packages `MiTx-<tag>-macos-arm64.zip` (containing `MiTx`, `MCP_AGENT_GUIDE.md`, `LICENSE`, `QUICKSTART.txt`) and appends its checksum to `SHA256SUMS.txt`.
  - Attaches it to the GitHub Release via `softprops/action-gh-release@v2`.

---

## 3. Hard Guardrails (Do Not Break Windows!)

- Keep `#![forbid(unsafe_code)]` at the top of `mitx/src/main.rs`.
- Gate EVERY platform-specific change with `#[cfg(target_os = "windows")]`, `#[cfg(target_os = "macos")]`, or `#[cfg(unix)]`.
- Do NOT remove or alter `mitx/src/main.rs`'s portable path logic or `mitx/src/i18n.rs`'s English default (`Lang::En`).
- Keep **0 compiler errors and 0 warnings** (`cargo test` and `cargo build --release`).
- Always use `--fixtures` when running UI tests or capturing screenshots.

---

## 4. Mandatory Pre-Push Verification Harness

Run **every gate below** before pushing. Do NOT skip a gate or claim completion without reporting its real output.

### Gate 1 — Unit Tests & Release Build (0 Errors, 0 Warnings)
```bash
cd mitx
cargo test
cargo build --release
```
- **Pass criteria:** All existing 19 tests + any new macOS unit tests pass (`0 failed`), and `cargo build --release` finishes with **0 warnings**.

### Gate 2 — Windows Compatibility Sanity Check
- Double-check every `#[cfg(target_os = "windows")]` block you touched (balanced braces, intact imports).
- If `x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu` target isn't installed locally, note that explicitly in your handoff report so CI (`build-windows`) verifies it.

### Gate 3 — Functional Smoke Tests on macOS
1. **MCP `--stdio` handshake** (must return 12 tools):
   ```bash
   printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"macos-harness","version":"1.0"}}}\n{"jsonrpc":"2.0","id":2,"method":"tools/list"}\n' | ./target/release/transcrible-hub --stdio --fixtures
   ```
2. **TinyASR CPU smoke test** (use a temporary 15–20s clip in `/tmp`, never touch real `Input/`):
   ```bash
   ffmpeg -y -f lavfi -i "sine=frequency=440:duration=2" -ar 16000 -ac 1 /tmp/mitx_smoke.wav
   ./target/release/transcrible-hub --bench-tinyasr /tmp/mitx_smoke.wav /tmp/mitx_out
   rm -rf /tmp/mitx_smoke.wav /tmp/mitx_out
   ```
   *(If you have a short speech test clip locally, measure real RTF = `elapsed / audio_seconds` and report it.)*
3. **Interactive UI checks** (`./target/release/transcrible-hub --fixtures`):
   - Click **Open Input Folder** → opens Finder (no silent failure).
   - Click **Check updates** → reports up-to-date (`v0.2.1`) or newer version cleanly (no raw error).
   - Toggle **Dark / Light** and **VI / EN** → crisp styling, zero clipped text.
   - Press **`Cmd+K`** (or `Ctrl+K`) → opens Spotlight Command Palette.

### Gate 4 — Visual Audit on `--fixtures` (Light, Dark, EN, VI)
Capture all 4 tabs at both `1280×840` and minimum size `860×560` using `--fixtures`:
```bash
./target/release/transcrible-hub --fixtures --lang en --tab 1 --size 1280x840 &
PID=$!; sleep 2; screencapture -x /tmp/mitx_mac_tab1.png; kill $PID
./target/release/transcrible-hub --fixtures --lang vi --tab 3 --size 1280x840 &
PID=$!; sleep 2; screencapture -x /tmp/mitx_mac_tab3_vi.png; kill $PID
./target/release/transcrible-hub --fixtures --lang vi --tab 4 --size 860x560 --dark &
PID=$!; sleep 2; screencapture -x /tmp/mitx_mac_tab4_small_dark.png; kill $PID
```
Inspect each screenshot and confirm:
- **Zero tofu boxes (`□`)** on Vietnamese diacritics (`ă â đ ê ô ơ ư`).
- **Zero horizontal clipping / overlapping buttons** at both `1280×840` and `860×560`.
- Clean card alignment & readable contrast in both Light and Dark modes.
- Delete `/tmp/mitx_mac_*.png` after inspection (never commit temp screenshots).

### Gate 5 — Clean Git Push & Handoff Report
```bash
git status -sb                 # Must contain ZERO private/model/audio/target files
git pull --rebase origin main
git push -u origin fix/macos-support
```
Open a PR to `main` (or push directly only if the user explicitly asks), and include this exact **Handoff Report** in your final message:
1. **macOS environment:** chip (`arm64` / `x86_64`), macOS version, `rustc --version`, `ffmpeg` path.
2. **Files changed:** exact list of fixes applied (Issues 1–7).
3. **Harness results:**
   - Gate 1 (`cargo test` count + `cargo build --release` warnings = 0)
   - Gate 2 (Windows `#[cfg]` integrity)
   - Gate 3 (MCP 12 tools, TinyASR smoke test / RTF, Finder open, Check updates, `Cmd+K`)
   - Gate 4 (Visual audit EN/VI, Light/Dark, `1280×840` & `860×560`)
4. **Commit SHA / PR URL** and any remaining caveats.
