# ĐẶC TẢ KỸ THUẬT & MÃ NGUỒN TRANSCRIBLE (SYSTEM BLUEPRINT)

Tài liệu này chứa toàn bộ mã nguồn và cấu trúc chuẩn của hệ thống Transcrible để AI Agent sử dụng khi tạo các file mã nguồn trên máy mới.

---

## 1. Cấu trúc thư mục cần tạo
```text
.
├── config.json               # Cấu hình người nói & phần cứng
├── transcribe.py             # CLI entrypoint
├── transcribe.bat            # Script thực thi trên Windows
├── app/
│   ├── pipeline.py           # Core pipeline ASR & Diarization
│   └── requirements.txt      # Thư viện phụ thuộc
├── Input/                    # Thư mục chứa file ghi âm
└── Output/                   # Thư mục lưu kết quả transcript
```

---

## 2. Nội dung các file cần sinh ra

### File 1: `config.json`
```json
{
  "_comment": "File cấu hình môi trường & người nói cho Transcrible",
  "num_speakers": 2,
  "default_speakers": [
    "<Tên_Người_Nói_1>",
    "<Tên_Người_Nói_2>"
  ],
  "female_label": "<Tên_Người_Nói_1>",
  "male_label": "<Tên_Người_Nói_2>",
  "speaker_profiles": {
    "<Tên_Người_Nói_1>": { "gender": "female", "role": "host" },
    "<Tên_Người_Nói_2>": { "gender": "male", "role": "mentee" }
  },
  "hardware": {
    "device": "cuda",
    "compute_type": "float16"
  },
  "directories": {
    "input": "Input",
    "output": "Output",
    "models": "app/models"
  }
}
```

---

### File 2: `app/requirements.txt`
```text
faster-whisper
speechbrain
librosa
soundfile
scikit-learn
fastapi
uvicorn[standard]
python-multipart
huggingface_hub
nvidia-cublas-cu12
nvidia-cudnn-cu12
torch
torchaudio
numpy
```

---

### File 3: `app/pipeline.py`
```python
# -*- coding: utf-8 -*-
import os, sys, gc, json, re, shutil, subprocess
from pathlib import Path

_site = Path(sys.prefix) / "Lib" / "site-packages"
for sub in ("cu12", "cublas", "cudnn"):
    d = _site / "nvidia" / sub / "bin"
    if d.is_dir():
        os.add_dll_directory(str(d))

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
INPUT_DIR = ROOT / "Input"
OUTPUT_DIR = ROOT / "Output"
MODELS_DIR = Path(__file__).resolve().parent / "models"

def load_app_config() -> dict:
    for candidate in (ROOT / "config.json", Path(__file__).resolve().parent / "config.json"):
        if candidate.is_file():
            try:
                return json.loads(candidate.read_text(encoding="utf-8"))
            except Exception:
                pass
    return {}

APP_CONFIG = load_app_config()
ASR_MODEL_ID = "mad1999/pho-whisper-large-ct2"
ASR_FALLBACK_ID = "Systran/faster-whisper-large-v3"
ECAPA_ID = "speechbrain/spkrec-ecapa-voxceleb"

FEMALE_LABEL = APP_CONFIG.get("female_label", "Người nói 1")
MALE_LABEL = APP_CONFIG.get("male_label", "Người nói 2")
UNCLEAR = "[không nghe rõ]"
UNKNOWN_SPEAKER = "[Chưa xác định]"
DROP_LOGPROB = -1.0
FLAG_LOGPROB = -0.7
SAMPLE_RATE = 16000

_asr_model = None
_ecapa_model = None

def _log(cb, pct, msg):
    if cb: cb(pct, msg)

def convert_to_wav(src: Path, dst: Path):
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-i", str(src),
         "-ac", "1", "-ar", str(SAMPLE_RATE), "-c:a", "pcm_s16le", str(dst)],
        check=True,
    )

def load_asr():
    global _asr_model
    if _asr_model is not None:
        return _asr_model
    from faster_whisper import WhisperModel
    last_err = None
    pref_dev = APP_CONFIG.get("hardware", {}).get("device", "cuda")
    pref_comp = APP_CONFIG.get("hardware", {}).get("compute_type", "float16")
    pairs = [((pref_dev, pref_comp)), (("cuda", "float16")), (("cpu", "int8"))]
    for model_id in (ASR_MODEL_ID, ASR_FALLBACK_ID):
        for device, compute in pairs:
            try:
                _asr_model = WhisperModel(
                    model_id, device=device, compute_type=compute,
                    download_root=str(MODELS_DIR),
                )
                print(f"[pipeline] ASR: {model_id} trên {device}/{compute}", file=sys.stderr)
                return _asr_model
            except Exception as e:
                last_err = e
    raise RuntimeError(f"Không tải được model ASR: {last_err}")

def load_ecapa():
    global _ecapa_model
    if _ecapa_model is not None:
        return _ecapa_model
    from speechbrain.inference.speaker import EncoderClassifier
    from speechbrain.utils.fetching import LocalStrategy
    _ecapa_model = EncoderClassifier.from_hparams(
        source=ECAPA_ID, savedir=str(MODELS_DIR / "ecapa"),
        run_opts={"device": "cpu"},
        local_strategy=LocalStrategy.COPY,
    )
    return _ecapa_model

def find_split_points(wav: np.ndarray, sr: int = SAMPLE_RATE, target_chunk_sec: float = 1200.0, search_window_sec: float = 15.0):
    duration = len(wav) / sr
    if duration <= target_chunk_sec * 1.25:
        return [(0.0, duration)]
    points = [0.0]
    hop = int(0.02 * sr)
    frame_len = int(0.05 * sr)
    sq = wav ** 2
    csum = np.cumsum(np.pad(sq, (frame_len, 0)))
    energy = (csum[frame_len:] - csum[:-frame_len]) / frame_len
    energy = energy[::hop]
    cur = target_chunk_sec
    while cur < duration - target_chunk_sec * 0.4:
        s_sec = max(0.0, cur - search_window_sec)
        e_sec = min(duration, cur + search_window_sec)
        si = int(s_sec * sr / hop)
        ei = int(e_sec * sr / hop)
        if ei > si and si < len(energy):
            best = si + int(np.argmin(energy[si:min(ei, len(energy))]))
            p = round(best * hop / sr, 2)
        else:
            p = round(cur, 2)
        points.append(p)
        cur = p + target_chunk_sec
    points.append(duration)
    return [(points[i], points[i+1]) for i in range(len(points)-1)]

def transcribe_chunks(model, wav: np.ndarray, duration: float, chunks: list, sr: int = SAMPLE_RATE, progress_cb=None):
    all_segs = []
    for idx, (t_start, t_end) in enumerate(chunks):
        _log(progress_cb, min(99, t_start / duration * 100),
             f"Bắt đầu nghe phần {idx + 1}/{len(chunks)} ({int(t_start // 60)}m - {int(t_end // 60)}m)...")
        chunk_audio = wav[int(t_start * sr):int(t_end * sr)]
        segments, _info = model.transcribe(
            chunk_audio, language="vi", beam_size=5, vad_filter=True,
            vad_parameters={"min_silence_duration_ms": 500},
            condition_on_previous_text=False,
        )
        for seg in segments:
            text = seg.text.strip()
            if not text: continue
            if seg.no_speech_prob > 0.6 and seg.avg_logprob < DROP_LOGPROB: continue
            abs_start = round(t_start + seg.start, 2)
            abs_end = round(t_start + seg.end, 2)
            all_segs.append({"start": abs_start, "end": abs_end, "text": text, "logprob": seg.avg_logprob})
            if duration > 0:
                _log(progress_cb, min(99, abs_end / duration * 100), f"Đang nghe... {int(abs_end // 60)}:{int(abs_end % 60):02d}")
        gc.collect()
    return all_segs

def assign_speakers(wav: np.ndarray, segs: list, progress_cb=None):
    from sklearn.cluster import AgglomerativeClustering
    import torch
    ecapa = load_ecapa()
    embeds, idx_ok = [], []
    max_samples = int(6.0 * SAMPLE_RATE)
    for i, s in enumerate(segs):
        a = wav[int(s["start"] * SAMPLE_RATE):int(s["end"] * SAMPLE_RATE)]
        if len(a) < int(0.4 * SAMPLE_RATE): continue
        if len(a) > max_samples:
            st = (len(a) - max_samples) // 2
            a = a[st:st + max_samples]
        try:
            with torch.no_grad():
                e = ecapa.encode_batch(torch.from_numpy(a).float().unsqueeze(0)).squeeze().cpu().numpy()
            embeds.append(e)
            idx_ok.append(i)
        except Exception:
            continue
    if len(embeds) < 2:
        return [0] * len(segs)
    X = np.vstack(embeds)
    X = X / np.linalg.norm(X, axis=1, keepdims=True)
    labels_ok = AgglomerativeClustering(n_clusters=2, metric="cosine", linkage="average").fit_predict(X)
    cents = [X[labels_ok == k].mean(axis=0) if np.any(labels_ok == k) else np.zeros(X.shape[1]) for k in (0, 1)]
    labels, j = [], 0
    for i, s in enumerate(segs):
        if j < len(idx_ok) and idx_ok[j] == i:
            labels.append(int(labels_ok[j])); j += 1
        else:
            labels.append(labels[-1] if labels else 0)
    return labels

def cluster_pitch(wav: np.ndarray, segs: list, labels: list, cluster: int) -> float:
    import librosa
    chunks, total = [], 0.0
    for s, lb in zip(segs, labels):
        if lb != cluster: continue
        a = wav[int(s["start"] * SAMPLE_RATE):int(s["end"] * SAMPLE_RATE)]
        chunks.append(a)
        total += len(a) / SAMPLE_RATE
        if total >= 60.0: break
    if not chunks: return 0.0
    audio = np.concatenate(chunks)
    f0, voiced, _ = librosa.pyin(audio, fmin=65, fmax=400, sr=SAMPLE_RATE)
    f0 = f0[~np.isnan(f0)]
    return float(np.median(f0)) if len(f0) else 0.0

def resolve_speaker_clusters(segs, labels, f0, speakers=None, audio_name=""):
    if not speakers:
        default_spks = APP_CONFIG.get("default_speakers")
        if default_spks and isinstance(default_spks, list) and len(default_spks) > 0:
            speakers = default_spks
        else:
            speakers = [FEMALE_LABEL, MALE_LABEL]

    if speakers and len(speakers) == 1:
        spk = speakers[0]
        return {0: spk, 1: spk}, f"File 1 người nói: {spk}."

    spk1, spk2 = speakers[0], speakers[1]
    profiles = APP_CONFIG.get("speaker_profiles", {})
    p1_g = profiles.get(spk1, {}).get("gender", "")
    p2_g = profiles.get(spk2, {}).get("gender", "")
    
    if f0[0] != 0.0 and f0[1] != 0.0 and abs(f0[0] - f0[1]) >= 12:
        hi = 0 if f0[0] > f0[1] else 1
        f_name = spk1 if p1_g == "female" else (spk2 if p2_g == "female" else FEMALE_LABEL)
        m_name = spk1 if p1_g == "male" else (spk2 if p2_g == "male" else MALE_LABEL)
        return {hi: f_name, 1 - hi: m_name}, ""
    return {0: spk1, 1: spk2}, ""

def format_transcript(segs, labels, name_of_cluster):
    turns = []
    for s, lb in zip(segs, labels):
        txt = s["text"]
        if s["logprob"] < DROP_LOGPROB:
            txt = UNCLEAR
        elif s["logprob"] < FLAG_LOGPROB:
            txt += f" {UNCLEAR}"
        spk = name_of_cluster.get(lb, UNKNOWN_SPEAKER)
        if turns and turns[-1][0] == spk:
            turns[-1][1].append(txt)
        else:
            turns.append((spk, [txt]))
    paras = [f"{spk}: {' '.join(txts)}" for spk, txts in turns]
    return "\n\n".join(paras) + "\n"

def run(audio_path: Path, progress_cb=None, speakers=None) -> dict:
    import soundfile as sf
    _log(progress_cb, 0, "Đang chuyển đổi audio...")
    tmp_wav = audio_path.with_suffix(".tmp.wav")
    try:
        convert_to_wav(audio_path, tmp_wav)
        wav, sr = sf.read(str(tmp_wav), dtype="float32")
    finally:
        if tmp_wav.is_file(): tmp_wav.unlink()

    duration = len(wav) / sr
    _log(progress_cb, 1, "Đang tải model và bắt đầu nghe...")
    model = load_asr()
    chunks = find_split_points(wav, sr)
    segs = transcribe_chunks(model, wav, duration, chunks, sr, progress_cb)

    _log(progress_cb, 99, "Đang phân biệt người nói...")
    labels = assign_speakers(wav, segs, progress_cb)
    f0 = {0: cluster_pitch(wav, segs, labels, 0), 1: cluster_pitch(wav, segs, labels, 1)}
    name_map, note = resolve_speaker_clusters(segs, labels, f0, speakers, audio_path.name)
    text = format_transcript(segs, labels, name_map)
    unclear = text.count(UNCLEAR)
    f0_named = {name_map.get(k, f"C{k}"): int(round(v)) for k, v in f0.items() if v > 0}

    return {
        "text": text,
        "stats": {
            "duration": round(duration, 1),
            "segments": len(segs),
            "unclear": unclear,
            "f0": f0_named,
            "note": note
        }
    }

def output_path_for(audio_name: str) -> Path:
    from datetime import date
    base = Path(audio_name).stem
    return OUTPUT_DIR / f"{date.today().isoformat()}_{base}.txt"
```

---

### File 4: `transcribe.py`
```python
# -*- coding: utf-8 -*-
import argparse, json, sys
from pathlib import Path

if sys.platform == "win32":
    try:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    except Exception: pass

APP_DIR = Path(__file__).resolve().parent / "app"
sys.path.insert(0, str(APP_DIR))
import pipeline

ROOT = pipeline.ROOT
INPUT_DIR = getattr(pipeline, "INPUT_DIR", ROOT / "Input")
OUTPUT_DIR = pipeline.OUTPUT_DIR
AUDIO_EXTS = {".mp3", ".m4a", ".wav", ".aac", ".ogg", ".wma", ".mp4", ".amr", ".flac"}

def get_audio_files():
    files = []
    seen = set()
    if INPUT_DIR.is_dir():
        for p in sorted(INPUT_DIR.iterdir()):
            if p.is_file() and p.suffix.lower() in AUDIO_EXTS and p.name not in seen:
                files.append(p); seen.add(p.name)
    return files

def list_files():
    cfg_spks = getattr(pipeline, "APP_CONFIG", {}).get("default_speakers")
    if cfg_spks:
        print(f"👥 Cấu hình người nói mặc định (config.json): {', '.join(cfg_spks)}\n")
    files = get_audio_files()
    if not files:
        print("Không có file audio nào trong thư mục Input/.")
        return []
    print(f"{'Tên file':<40} {'Kích thước':<12} {'Trạng thái'}")
    print("-" * 70)
    for f in files:
        done = any(f.stem in p.stem for p in OUTPUT_DIR.glob("*.txt")) if OUTPUT_DIR.is_dir() else False
        st = "[Đã gỡ băng]" if done else "[Chưa xử lý]"
        print(f"{f.name:<40} {f'{round(f.stat().st_size/(1024*1024),1)} MB':<12} {st}")
    print("-" * 70)

def process_audio(target: Path, overwrite=False, as_json=False, speakers=None):
    out_file = pipeline.output_path_for(target.name)
    if out_file.exists() and not overwrite:
        print(f"⚠️ Transcript đã tồn tại: {out_file.name}. Dùng --overwrite để ghi đè.")
        return
    def progress_cb(pct, msg):
        pct_str = f"[{pct:5.1f}%]" if pct is not None else " [----] "
        print(f"  {pct_str} {msg}", flush=True)
    res = pipeline.run(target, progress_cb=progress_cb, speakers=speakers)
    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
    out_file.write_text(res["text"], encoding="utf-8")
    print(f"\n✅ Hoàn tất gỡ băng: {target.name} -> {out_file}")

def main():
    parser = argparse.ArgumentParser(description="Transcrible CLI")
    parser.add_argument("audio", nargs="?", help="Tên file audio")
    parser.add_argument("--all", action="store_true", help="Gỡ băng tất cả")
    parser.add_argument("--list", action="store_true", help="Xem danh sách")
    parser.add_argument("--overwrite", action="store_true", help="Ghi đè kết quả")
    parser.add_argument("--speakers", help="Danh sách người nói phân tách bằng dấu phẩy")
    args = parser.parse_args()

    spks = [s.strip() for s in args.speakers.split(",") if s.strip()] if args.speakers else None
    if args.list:
        list_files(); return
    if args.audio:
        p = Path(args.audio)
        if not p.is_file() and (INPUT_DIR / p.name).is_file():
            p = INPUT_DIR / p.name
        process_audio(p, overwrite=args.overwrite, speakers=spks); return
    if args.all:
        for f in get_audio_files():
            process_audio(f, overwrite=args.overwrite, speakers=spks)
        return
    list_files()

if __name__ == "__main__":
    main()
```

---

### File 5: `transcribe.bat`
```cmd
@echo off
setlocal
set PYTHONIOENCODING=utf-8
if exist "%USERPROFILE%\miniconda3\envs\speechlocal\python.exe" (
    set PYTHON="%USERPROFILE%\miniconda3\envs\speechlocal\python.exe"
) else if exist "%USERPROFILE%\miniconda3\envs\transcrible\python.exe" (
    set PYTHON="%USERPROFILE%\miniconda3\envs\transcrible\python.exe"
) else (
    set PYTHON=python
)
%PYTHON% "%~dp0transcribe.py" %*
endlocal
```
