<div align="center">

<img src="mitx/assets/favicon.svg" width="84" height="84" alt="MiTx — Private Offline Meeting Suite logo" />

# MiTx

### Private, Offline Meeting Suite for Windows & macOS

**Fast local speech-to-text · AI-ready meeting notes · Action-item tracker · Built-in MCP server**  
Turn messy meeting recordings into structured notes, decisions, and follow-ups — 100% on your PC, with zero cloud uploads and zero setup friction.

<p>
  <a href="https://chusaubanh.github.io/MiTx/">
    <img src="https://img.shields.io/badge/Website-chusaubanh.github.io%2FMiTx-18181B?style=for-the-badge&logo=githubpages&logoColor=white" alt="Visit MiTx Website" />
  </a>
  <a href="https://github.com/chusaubanh/MiTx/releases/latest">
    <img src="https://img.shields.io/badge/Download-MiTx%20v0.2.1-2563EB?style=for-the-badge&logo=github&logoColor=white" alt="Download MiTx" />
  </a>
</p>

<p>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Native%20Desktop-18181B?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust" /></a>
  <a href="#two-built-in-speech-recognition-engines"><img src="https://img.shields.io/badge/TinyASR-35%20MB%20INT4-F59E0B?style=flat-square" alt="TinyASR 35 MB INT4" /></a>
  <a href="#ai-assistant-integration-mcp-server"><img src="https://img.shields.io/badge/MCP%20Server-12%20Tools-10B981?style=flat-square" alt="MCP Server 12 Tools" /></a>
  <a href="#privacy--architecture"><img src="https://img.shields.io/badge/forbid(unsafe__code)-100%25%20Safe-0EA5E9?style=flat-square" alt="100% safe Rust" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-6B7280?style=flat-square" alt="MIT License" /></a>
</p>

<br />

<img src="docs/screenshots/meetings-light.png" alt="MiTx — Private Offline Meeting Notes & Transcription Desktop App for Windows and macOS" width="100%" />

</div>

---

## Why MiTx?

Most meeting apps either upload private conversations to someone else's cloud, force you to wrestle with Python environments, or stop at a raw wall of text.

**MiTx** is a complete, **local-first meeting productivity suite** compiled to a lightweight native desktop app for **Windows & macOS**. Built for everyday, non-technical users — just drag a recording onto the window and get clean, searchable meeting minutes with one-click actions to read, copy, summarize with AI, and track every commitment.

### What MiTx Does — End to End

| Stage | Feature |
|---|---|
| **1. Capture** | **Zero-click drag & drop** audio import (`.m4a`, `.mp3`, `.wav`, `.flac`, `.ogg`, `.mp4`, `.webm`). Copies safely into `Input/` without ever renaming or deleting originals. |
| **2. Transcribe** | **Offline speech-to-text** with two built-in engines: ultra-light **TinyASR (35 MB, no GPU/Python)** or **PhoWhisper Large (NVIDIA GPU, highest accuracy)**. |
| **3. Control** | Real-time progress bars with **per-job `Stop`** and **`Stop all`** controls to instantly cancel stuck jobs and free the queue. |
| **4. Act Immediately** | When transcription finishes, MiTx auto-refreshes, notifies you, and surfaces **4 one-click actions**: **Read Transcript →**, **Copy Text**, **Summarize with AI**, and **Open File**. |
| **5. Remember** | **Full-text snippet search** across every transcript, **`Ctrl+K` Spotlight Command Palette**, and contextual **Pre-Meeting Briefs** when filtering by teammate. |
| **6. Follow Through** | Built-in **Action-Item Tracker** with **Smart Radar** alerts (*Overdue by X days*, *Stale / Blocked*) and a strict status state machine. |
| **7. Connect AI** | Native **MCP Server** (`STDIO` + `Streamable HTTP`) with **12 tools** and 1-click auto-setup for **Antigravity**, **Cursor**, and **Claude Desktop**. |

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/meetings-light.png" alt="MiTx Meeting Workspace in Light Mode" /><br />
      <sub><b>Meetings (Light)</b> — AI summary, decisions, speaker turns & instant copy</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/meetings-dark.png" alt="MiTx Meeting Workspace in Dark Mode" /><br />
      <sub><b>Meetings (Dark)</b> — Native-feeling macOS-inspired dark palette</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/queue-light.png" alt="MiTx Offline Transcription Queue" /><br />
      <sub><b>Transcription Queue</b> — Drag & drop import, live progress, Stop & Clear History</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/setup-light.png" alt="MiTx Hardware Diagnostics and One-Click MCP Setup" /><br />
      <sub><b>Setup & AI (MCP)</b> — Hardware scan, 1-click AI pairing & engine picker</sub>
    </td>
  </tr>
</table>

> *All screenshots use synthetic fixture data (`--fixtures`). No real meeting recordings or transcripts are included in this repository.*

---

## Two Built-in Speech Recognition Engines

Pick the engine that matches your computer — **MiTx** runs both offline and switches seamlessly in **Settings & AI → Step 3**.

| Feature | TinyASR Lite (`tinyasr-vi-int4`) | PhoWhisper Large (`pho-whisper-large-ct2`) |
|---|---|---|
| **Runtime** | **Pure Rust** (zero Python, zero Conda) | Optional Python bridge (`setup.bat`) |
| **Model Download** | **~35 MB** INT4 Zipformer *(auto-downloaded on first run)* | ~3 GB (CTranslate2) |
| **Hardware Needed** | **Any CPU** — no GPU required | NVIDIA GPU with ≥ 4 GB VRAM (CUDA) |
| **Measured Speed** *(i5-10400F, 8 CPU threads)* | **1.33s for 30s audio** (~22.5× faster than real time) | Fast with CUDA `fp16` |
| **Timestamps & Formatting** | `[MM:SS]` timestamps, punctuation & TinyPar paragraphs | Full sentence transcript + speaker diarization |
| **Best For** | Weak/office PCs, instant portable use, quick drafts | High-accuracy long meetings with speaker attribution |

---

## Quick Start

### Option 1: Download Portable Release (No Setup Required)

1. Download **`MiTx-v0.2.1-windows-x64.zip`** from the [**Latest Releases page**](https://github.com/chusaubanh/MiTx/releases/latest) *(macOS users: see [`mitx/MACOS_AGENT_GUIDE.md`](mitx/MACOS_AGENT_GUIDE.md) to build natively)*.
2. Make sure **FFmpeg** is available on your machine:
   ```powershell
   # Windows
   winget install Gyan.FFmpeg
   # macOS
   brew install ffmpeg
   ```
3. Unzip anywhere (for example `C:\Tools\MiTx\`) and double-click **`MiTx.exe`**.  
   MiTx automatically creates `Input/`, `Output/`, and `data/` right beside the executable — **100% portable**.
4. Drag & drop any recording onto the window, pick **TinyASR Lite** (the default), and click **Transcribe**.

### Option 2: Build from Source

```powershell
git clone https://github.com/chusaubanh/MiTx.git
cd MiTx/mitx

cargo test
cargo build --release

# Run MiTx using the local workspace
.\target\release\transcrible-hub.exe

# Or launch with clean demo fixtures (never touches Input/ or Output/)
.\target\release\transcrible-hub.exe --fixtures
```

> **Building on macOS?** See [`mitx/MACOS_AGENT_GUIDE.md`](mitx/MACOS_AGENT_GUIDE.md) for the setup guide, macOS fix checklist, and pre-push verification harness for AI agents.

---

## AI Assistant Integration (MCP Server)

**MiTx** ships with a built-in **Model Context Protocol (MCP) server** supporting both **`STDIO`** *(works even when the app window is closed)* and **`Streamable HTTP`** (`http://127.0.0.1:8765/mcp`).

### One-Click Setup
Open **Settings & AI → Step 2**:
1. Click **Auto-install** next to **Antigravity**, **Cursor**, or **Claude Desktop** *(backs up your existing config before merging)*.
2. **Or** click **Copy for AI** and paste the generated prompt directly into any MCP-compatible AI assistant chat.

### Manual `STDIO` Configuration

```json
{
  "mcpServers": {
    "transcrible-hub": {
      "command": "C:\\path\\to\\MiTx\\MiTx.exe",
      "args": ["--stdio"]
    }
  }
}
```

> *When running from a Cargo source build, point `command` to `mitx\target\release\transcrible-hub.exe`.*

### 12 Included MCP Tools

| Category | Tools |
|---|---|
| **Setup & Transcription** | `get_hardware_profile`, `configure_asr`, `list_audio_files`, `start_transcription`, `get_job_status` |
| **Search & Reading** | `list_meetings`, `get_meeting_transcript`, `search_meetings`, `list_action_items` |
| **Write-Back to UI** | `save_meeting_analysis`, `upsert_action_item`, `update_action_item_status` |

See [`mitx/MCP_AGENT_GUIDE.md`](mitx/MCP_AGENT_GUIDE.md) for the full agent protocol.

---

## Privacy & Architecture

- **Local-first by design:** Your audio files, transcripts, summaries, and action items stay on your disk as plain Markdown/TXT and JSON (`Input/`, `Output/`, `data/`).
- **Non-destructive:** Original recordings in `Input/` are never renamed, overwritten, or deleted. Raw transcripts are preserved as `.raw.txt`.
- **Memory-safe Rust:** The desktop crate is compiled with `#![forbid(unsafe_code)]` and passes **16/16 unit tests** covering path traversal protection, action-item FSM rules, MCP JSON-RPC, auto-installer merging, queue cancellation, transcript linking, and EN/VI i18n.
- **No accidental leaks:** `.gitignore` blocks `/Input/`, `/Output/`, `/data/`, `/config.json`, build targets, audio files, and downloaded AI models.

```text
MiTx/
├── .github/workflows/release.yml   # Automated release builds & SHA256SUMS
├── docs/                           # GitHub Pages website (EN/VI) & border-free previews
│   ├── index.html
│   ├── styles.css
│   └── screenshots/
├── mitx/                     # Standalone Native Rust desktop suite (eframe / egui)
│   ├── src/
│   │   ├── main.rs                 # Entry point, portable path resolver, MCP server
│   │   ├── gui.rs                  # Meetings, Action Tracker, Queue, Setup, Ctrl+K
│   │   ├── i18n.rs                 # Bilingual English (default) & Vietnamese support
│   │   ├── theme.rs                # Apple-inspired Light/Dark design system
│   │   ├── asr_tiny.rs             # Pure-Rust TinyASR engine + auto model downloader
│   │   ├── storage.rs              # Markdown/JSON store, queue cancel, Smart Radar
│   │   ├── mcp.rs                  # 12 MCP tools (JSON-RPC 2.0)
│   │   ├── mcp_installer.rs        # Auto-detect & merge AI client configs
│   │   ├── action_fsm.rs           # Action status transition rules
│   │   ├── path_guard.rs           # Path traversal guard
│   │   └── icon.rs                 # Embedded MiTx app icon & brand mark
│   ├── assets/                     # icon.ico & favicon.svg
│   ├── tests/fixtures/             # Clean synthetic demo dataset
│   ├── HARNESS.md                  # Visual & UX verification checklist
│   ├── MACOS_AGENT_GUIDE.md        # macOS AI Agent setup, fixes & harness
│   └── MCP_AGENT_GUIDE.md          # Standard MCP onboarding guide for AI agents
└── LICENSE                         # MIT License
```

---

## FAQ

**Does MiTx work without a dedicated GPU or Python?**  
Yes. MiTx defaults to **TinyASR Lite (`tinyasr-vi-int4`)**, a ~35 MB INT4 speech recognition model running in pure Rust on CPU. On a mid-range Intel i5-10400F, 30 seconds of audio transcribe in **~1.3 seconds**.

**Does MiTx upload my meeting recordings to the cloud?**  
No. All transcription, search, and storage happen locally on your computer. The only network request MiTx makes on its own is downloading the TinyASR model files from Hugging Face the first time you run TinyASR Lite.

**Can I use MiTx with Claude Desktop, Cursor, or Antigravity?**  
Yes. MiTx includes a built-in **MCP Server** with 12 tools. Open **Settings & AI → Step 2** to auto-configure detected clients in one click, or copy the prompt into any MCP-compatible assistant.

**Which languages are supported?**  
The built-in engines currently target **Vietnamese** meeting transcription (`tinyasr-vi-int4` and `PhoWhisper`). Because MiTx is built on [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr) (75 languages), additional language models can be added easily.

---

## Credits

- [**dkaraush/tinyasr**](https://github.com/dkaraush/tinyasr) — Zero-dependency pure-Rust speech recognition & INT4 models.
- [**VinAI PhoWhisper**](https://github.com/VinAIResearch/PhoWhisper) — High-accuracy Vietnamese ASR models.
- [**eframe / egui**](https://github.com/emilk/egui) — Lightweight native Rust GUI framework.

## License

Released under the [**MIT License**](LICENSE) © 2026 [chusaubanh](https://github.com/chusaubanh).
