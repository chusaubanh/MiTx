# -*- coding: utf-8 -*-
"""Loi xu ly: audio -> transcript tieng Viet co gan ten nguoi noi.

Cac buoc: ffmpeg -> faster-whisper (PhoWhisper-large) -> ECAPA embeddings
-> clustering 2 nguoi -> do cao do F0 gan nhan nam/nu -> format theo SKILL.md.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import unicodedata
from datetime import date
from pathlib import Path

# ctranslate2 tren Windows can cuBLAS/cuDNN tu goc pip nvidia-*;
# phai add_dll_directory truoc khi import faster_whisper
_site = Path(sys.prefix) / "Lib" / "site-packages"
for sub in ("cublas", "cudnn"):
    d = _site / "nvidia" / sub / "bin"
    if d.is_dir():
        os.add_dll_directory(str(d))

import numpy as np  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent   # D:\Gom\Transcrible
INPUT_DIR = ROOT / "Input"
OUTPUT_DIR = ROOT / "Output"
MODELS_DIR = Path(__file__).resolve().parent / "models"


def load_app_config() -> dict:
    """Đọc cấu hình config.json (nếu có)."""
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

FEMALE_LABEL = APP_CONFIG.get("female_label", "Thiều Duyên")
MALE_LABEL = APP_CONFIG.get("male_label", "Anh Phương")
UNCLEAR = "[không nghe rõ]"
UNKNOWN_SPEAKER = "[Chưa xác định]"

# Nguong danh dau do tin cay (avg_logprob cua whisper)
DROP_LOGPROB = -1.0      # duoi nguong nay: thay ca doan bang [khong nghe ro]
FLAG_LOGPROB = -0.7      # duoi nguong nay: giu chu + chen [khong nghe ro] sau doan

SAMPLE_RATE = 16000

_asr_model = None
_ecapa_model = None


def _log(cb, pct, msg):
    if cb:
        cb(pct, msg)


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
    # theo config.json: device=cpu thi thu cpu truoc
    prefer_cpu = APP_CONFIG.get("hardware", {}).get("device") == "cpu"
    order = (("cpu", "int8"), ("cuda", "float16")) if prefer_cpu else (("cuda", "float16"), ("cpu", "int8"))
    for model_id in (ASR_MODEL_ID, ASR_FALLBACK_ID):
        for device, compute in order:
            try:
                _asr_model = WhisperModel(
                    model_id, device=device, compute_type=compute,
                    download_root=str(MODELS_DIR),
                )
                print(f"[pipeline] ASR: {model_id} tren {device}/{compute}", file=sys.stderr)
                return _asr_model
            except Exception as e:  # thu cau hinh tiep theo
                last_err = e
                print(f"[pipeline] khong tai duoc {model_id} ({device}): {e}", file=sys.stderr)
    raise RuntimeError(f"Khong tai duoc model ASR nao: {last_err}")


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

    splits = [0.0]
    curr = 0.0
    while duration - curr > target_chunk_sec * 1.25:  # phan du gop vao doan cuoi
        target = curr + target_chunk_sec
        w_start = max(int((target - search_window_sec) * sr), int(curr * sr) + 10 * sr)
        w_end = min(int((target + search_window_sec) * sr), int(duration * sr) - 10 * sr)
        if w_end <= w_start:
            split_t = target
        else:
            sub = wav[w_start:w_end]
            win_size = int(0.5 * sr)
            step = int(0.1 * sr)
            if len(sub) > win_size:
                energies = [np.mean(sub[i:i + win_size] ** 2) for i in range(0, len(sub) - win_size, step)]
                min_idx = int(np.argmin(energies))
                split_t = (w_start + min_idx * step + win_size // 2) / sr
            else:
                split_t = target
        splits.append(split_t)
        curr = split_t
    splits.append(duration)
    return [(splits[i], splits[i + 1]) for i in range(len(splits) - 1)]


def transcribe_segments(audio_input, duration: float, cache_file: Path = None, progress_cb=None):
    import gc
    import torch
    import soundfile as sf

    if isinstance(audio_input, (str, Path)):
        wav, sr = sf.read(str(audio_input), dtype="float32")
    else:
        wav = audio_input
        sr = SAMPLE_RATE

    model = load_asr()
    chunks = find_split_points(wav, sr, target_chunk_sec=1200.0)

    all_segs = []
    if cache_file and cache_file.exists():
        try:
            cached_data = json.loads(cache_file.read_text(encoding="utf-8"))
            if isinstance(cached_data, list) and cached_data:
                all_segs = cached_data
                _log(progress_cb, None, f"Đã khôi phục {len(all_segs)} đoạn từ checkpoint trước đó...")
        except Exception:
            all_segs = []

    last_cached_end = all_segs[-1]["end"] if all_segs else 0.0

    for idx, (t_start, t_end) in enumerate(chunks):
        if last_cached_end >= t_end - 5.0:
            _log(progress_cb, min(99, t_end / duration * 100) if duration > 0 else None,
                 f"Đoạn {idx + 1}/{len(chunks)} ({int(t_start // 60)}m - {int(t_end // 60)}m) đã có trong cache.")
            continue

        _log(progress_cb, min(99, t_start / duration * 100) if duration > 0 else None,
             f"Bắt đầu nghe phần {idx + 1}/{len(chunks)} ({int(t_start // 60)}m - {int(t_end // 60)}m)...")

        chunk_audio = wav[int(t_start * sr):int(t_end * sr)]
        segments, _info = model.transcribe(
            chunk_audio, language="vi", beam_size=5,
            vad_filter=True,
            vad_parameters={"min_silence_duration_ms": 500},
            condition_on_previous_text=False,
        )

        chunk_segs = []
        for seg in segments:
            text = seg.text.strip()
            if not text:
                continue
            if seg.no_speech_prob > 0.6 and seg.avg_logprob < DROP_LOGPROB:
                continue
            abs_start = round(t_start + seg.start, 2)
            abs_end = round(t_start + seg.end, 2)
            chunk_segs.append({
                "start": abs_start, "end": abs_end, "text": text,
                "logprob": seg.avg_logprob,
            })
            if duration > 0:
                _log(progress_cb, min(99, abs_end / duration * 100),
                     f"Đang nghe... {int(abs_end // 60)}:{int(abs_end % 60):02d}")

        for cs in chunk_segs:
            if not all_segs or cs["start"] >= all_segs[-1]["end"] - 0.5:
                all_segs.append(cs)

        if cache_file:
            try:
                cache_file.parent.mkdir(parents=True, exist_ok=True)
                cache_file.write_text(json.dumps(all_segs, ensure_ascii=False), encoding="utf-8")
            except Exception as e:
                print(f"[pipeline] Lỗi lưu checkpoint: {e}", file=sys.stderr)

        gc.collect()
        if torch.cuda.is_available():
            torch.cuda.empty_cache()

    return all_segs


MAX_EMB_SAMPLES = int(6.0 * SAMPLE_RATE)


def _get_emb(ecapa, a: np.ndarray):
    """Trich xuat speaker embedding an toan, gioi han do dai audio de tranh OOM."""
    import torch
    if len(a) > MAX_EMB_SAMPLES:
        # Lay 6 giay o giua doan de tranh silence o 2 dau va tranh ton bo nho O(T^2)
        start = (len(a) - MAX_EMB_SAMPLES) // 2
        a = a[start:start + MAX_EMB_SAMPLES]
    with torch.no_grad():
        emb = ecapa.encode_batch(torch.from_numpy(a).float().unsqueeze(0))
    return emb.squeeze().cpu().numpy()


def assign_speakers(wav: np.ndarray, segs: list, progress_cb=None):
    """Gom cum van giong 2 nguoi, tra ve nhan cum cho tung doan."""
    from sklearn.cluster import AgglomerativeClustering

    ecapa = load_ecapa()
    embeds, idx_ok = [], []
    for i, s in enumerate(segs):
        a = wav[int(s["start"] * SAMPLE_RATE):int(s["end"] * SAMPLE_RATE)]
        if len(a) < int(0.4 * SAMPLE_RATE):
            continue
        try:
            emb = _get_emb(ecapa, a)
            embeds.append(emb)
            idx_ok.append(i)
        except Exception as e:
            print(f"[assign_speakers] loi embed doan {i}: {e}", file=sys.stderr)
            continue
        if progress_cb and i % 20 == 0:
            _log(progress_cb, None, f"Đang phân biệt người nói... {i + 1}/{len(segs)}")

    if len(embeds) < 2:
        return [0] * len(segs)

    X = np.vstack(embeds)
    X = X / np.maximum(np.linalg.norm(X, axis=1, keepdims=True), 1e-9)
    labels_ok = AgglomerativeClustering(n_clusters=2, metric="cosine",
                                        linkage="average").fit_predict(X)

    # doan qua ngan: gan theo cum gan nhat
    cents = [X[labels_ok == k].mean(axis=0) if np.any(labels_ok == k) else np.zeros(X.shape[1]) for k in (0, 1)]
    labels = []
    j = 0
    for i, s in enumerate(segs):
        if j < len(idx_ok) and idx_ok[j] == i:
            labels.append(int(labels_ok[j])); j += 1
        else:
            a = wav[int(s["start"] * SAMPLE_RATE):int(s["end"] * SAMPLE_RATE)]
            if len(a) < int(0.15 * SAMPLE_RATE):
                labels.append(labels[-1] if labels else 0)
            else:
                try:
                    e = _get_emb(ecapa, a)
                    norm = np.linalg.norm(e)
                    if norm > 0:
                        e = e / norm
                        labels.append(int(np.argmax([e @ c for c in cents])))
                    else:
                        labels.append(labels[-1] if labels else 0)
                except Exception:
                    labels.append(labels[-1] if labels else 0)
    return labels


def cluster_pitch(wav: np.ndarray, segs: list, labels: list, cluster: int,
                  max_seconds: float = 60.0) -> float:
    """Median F0 (Hz) cua mot cum — dung de phan biet giong nam/nu."""
    import librosa
    chunks, total = [], 0.0
    for s, lb in zip(segs, labels):
        if lb != cluster:
            continue
        a = wav[int(s["start"] * SAMPLE_RATE):int(s["end"] * SAMPLE_RATE)]
        chunks.append(a)
        total += len(a) / SAMPLE_RATE
        if total >= max_seconds:
            break
    if not chunks:
        return 0.0
    audio = np.concatenate(chunks)
    f0, voiced, _ = librosa.pyin(audio, fmin=65, fmax=400, sr=SAMPLE_RATE)
    f0 = f0[~np.isnan(f0)]
    return float(np.median(f0)) if len(f0) else 0.0


def digits_cleanup(text: str) -> str:
    """Hau xu ly nhe: 'phan tram' sau chu so -> %, gop 'X phay Y'."""
    text = re.sub(r"(\d+)\s*phần trăm", r"\1%", text)
    text = re.sub(r"(\d+)\s*phẩy\s*(\d+)", r"\1,\2", text)
    return text


def format_transcript(segs, labels, name_of_cluster):
    """Gop luot noi lien tiep cung nguoi, ap nguong [khong nghe ro]."""
    turns = []  # (speaker, [texts])
    for s, lb in zip(segs, labels):
        if s["logprob"] < DROP_LOGPROB:
            text = UNCLEAR
        else:
            text = digits_cleanup(s["text"])
            if s["logprob"] < FLAG_LOGPROB:
                text += f" {UNCLEAR}"
        speaker = name_of_cluster.get(lb, UNKNOWN_SPEAKER)
        if turns and turns[-1][0] == speaker:
            turns[-1][1].append(text)
        else:
            turns.append((speaker, [text]))
    paras = []
    for speaker, texts in turns:
        body = " ".join(texts)
        # nhieu [khong nghe ro] lien nhau -> mot cai
        body = re.sub(r"(\[không nghe rõ\]\s*){2,}", UNCLEAR + " ", body).strip()
        paras.append(f"{speaker}: {body}")
    return "\n\n".join(paras) + "\n"


def resolve_speaker_clusters(segs, labels, f0, speakers=None, audio_name=""):
    """Xác định nhãn người nói cho từng cụm (0 và 1)."""
    if not speakers:
        name_lower = unicodedata.normalize("NFC", audio_name).lower()
        if re.search(r"\b(thuỳ|thùy)\s+linh\b", name_lower):
            speakers = ["Thiều Duyên", "Thuỳ Linh"]
        elif re.search(r"\banh\s+phương\b", name_lower):
            speakers = ["Thiều Duyên", "Anh Phương"]
        else:
            default_spks = APP_CONFIG.get("default_speakers")
            if default_spks and isinstance(default_spks, list) and len(default_spks) > 0:
                speakers = default_spks
            else:
                speakers = [FEMALE_LABEL, MALE_LABEL]

    if speakers and len(speakers) == 1:
        spk = speakers[0]
        return {0: spk, 1: spk}, f"File 1 người nói: {spk}."

    extra_note = ""
    if len(speakers) > 2:
        extra_note = f"Pipeline chỉ phân biệt 2 người — đã dùng 2 tên đầu: {speakers[0]}, {speakers[1]}."
    spk1, spk2 = speakers[0], speakers[1]
    spk_names_lower = [spk1.lower(), spk2.lower()]

    profiles = APP_CONFIG.get("speaker_profiles", {})
    p1_gender = profiles.get(spk1, {}).get("gender", "")
    p2_gender = profiles.get(spk2, {}).get("gender", "")

    is_male_female = (
        (p1_gender == "female" and p2_gender == "male") or
        (p1_gender == "male" and p2_gender == "female") or
        (("thiều duyên" in spk_names_lower or "duyên" in spk_names_lower) and
         ("anh phương" in spk_names_lower or "phương" in spk_names_lower))
    )

    if is_male_female and f0[0] != 0.0 and f0[1] != 0.0 and abs(f0[0] - f0[1]) >= 12:
        hi = 0 if f0[0] > f0[1] else 1
        female_target = spk1 if p1_gender == "female" else (spk2 if p2_gender == "female" else FEMALE_LABEL)
        male_target = spk1 if p1_gender == "male" else (spk2 if p2_gender == "male" else MALE_LABEL)
        name_of_cluster = {hi: female_target, 1 - hi: male_target}
        return name_of_cluster, extra_note

    # Trường hợp 2 nữ (Thiều Duyên & Thuỳ Linh) hoặc F0 không đủ chênh lệch:
    text_0 = " ".join(s["text"] for s, l in zip(segs, labels) if l == 0).lower()
    text_1 = " ".join(s["text"] for s, l in zip(segs, labels) if l == 1).lower()

    if any(k in spk_names_lower for k in ["thuỳ linh", "thùy linh", "linh"]):
        duyen_patterns = [
            r"\bthuỳ linh\b", r"\bthùy linh\b", r"\blinh ơi\b", r"\blinh à\b", r"\blinh nhé\b", r"\blinh\b",
            r"\bchị nghĩ\b", r"\bchị thấy\b", r"\bchị muốn\b", r"\bchị bảo\b", r"\bchị nói\b",
            r"\bchị cho\b", r"\bchị xem\b", r"\bchị check\b", r"\bgửi chị\b", r"\bvới chị\b"
        ]
        linh_patterns = [
            r"\bchị duyên\b", r"\bchị duyên ơi\b", r"\bdạ chị\b", r"\bvâng chị\b", r"\bchị ơi\b",
            r"\bem nghĩ\b", r"\bem làm\b", r"\bem gửi\b", r"\bem thấy\b", r"\bem đã\b", r"\bem đang\b",
            r"\bem có\b", r"\bem báo cáo\b", r"\bem check\b", r"\bcủa em\b"
        ]
        score_0_duyen = sum(len(re.findall(p, text_0)) for p in duyen_patterns) + sum(len(re.findall(p, text_1)) for p in linh_patterns)
        score_1_duyen = sum(len(re.findall(p, text_1)) for p in duyen_patterns) + sum(len(re.findall(p, text_0)) for p in linh_patterns)

        linh_name = next((s for s in (spk1, spk2) if "linh" in s.lower()), spk2)
        duyen_name = spk2 if linh_name == spk1 else spk1
        if score_0_duyen >= score_1_duyen:
            name_of_cluster = {0: duyen_name, 1: linh_name}
        else:
            name_of_cluster = {1: duyen_name, 0: linh_name}
        note = f"Phân định 2 giọng nữ ({duyen_name} & {linh_name}) theo phân tích xưng hô hội thoại (C0={score_0_duyen}, C1={score_1_duyen}). F0: {f0[0]:.0f}Hz vs {f0[1]:.0f}Hz."
        return name_of_cluster, (note + " " + extra_note).strip()

    if f0[0] != 0.0 and f0[1] != 0.0 and abs(f0[0] - f0[1]) >= 12:
        hi = 0 if f0[0] > f0[1] else 1
        name_of_cluster = {hi: spk1, 1 - hi: spk2}
        note = ""
    else:
        name_of_cluster = {0: spk1, 1: spk2}
        note = f"Không phân biệt được giọng chắc chắn qua F0 ({f0[0]:.0f}Hz vs {f0[1]:.0f}Hz) — gán theo thứ tự."
    return name_of_cluster, (note + " " + extra_note).strip()


def run(audio_path, progress_cb=None, speakers=None) -> dict:
    """Xu ly 1 file audio, tra ve dict {text, stats}. Khong tu ghi Output."""
    audio_path = Path(audio_path)
    cache_file = cache_path_for(audio_path.name)
    _log(progress_cb, 0, "Đang chuyển đổi audio...")
    with tempfile.TemporaryDirectory() as td:
        wav_path = Path(td) / "audio.wav"
        convert_to_wav(audio_path, wav_path)

        import soundfile as sf
        wav, sr = sf.read(wav_path, dtype="float32")
        duration = len(wav) / sr

        if duration <= 0:
            return {"text": "", "stats": {"duration": 0, "segments": 0,
                                          "unclear": 0, "note": "Không nhận được lời nói nào."}}

        segs = None
        if cache_file.exists():
            try:
                cached_segs = json.loads(cache_file.read_text(encoding="utf-8"))
                if cached_segs and cached_segs[-1]["end"] >= duration - 30.0:
                    segs = cached_segs
                    _log(progress_cb, 95, f"Đã nạp {len(segs)} đoạn từ cache hoàn chỉnh, bỏ qua ASR...")
            except Exception:
                segs = None

        if segs is None:
            _log(progress_cb, 1, "Đang tải model và bắt đầu nghe...")
            segs = transcribe_segments(wav, duration, cache_file=cache_file, progress_cb=progress_cb)
            if segs and cache_file:
                try:
                    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
                    cache_file.write_text(json.dumps(segs, ensure_ascii=False), encoding="utf-8")
                except Exception:
                    pass

    if not segs:
        return {"text": "", "stats": {"duration": duration, "segments": 0,
                                      "unclear": 0, "note": "Không nhận được lời nói nào."}}

    _log(progress_cb, 99, "Đang phân biệt người nói...")
    labels = assign_speakers(wav, segs, progress_cb)

    f0 = {k: cluster_pitch(wav, segs, labels, k) for k in (0, 1)}
    name_of_cluster, gender_note = resolve_speaker_clusters(
        segs, labels, f0, speakers=speakers, audio_name=audio_path.name
    )

    text = format_transcript(segs, labels, name_of_cluster)

    return {
        "text": text,
        "stats": {
            "duration": duration,
            "segments": len(segs),
            "unclear": text.count(UNCLEAR),
            "f0": {name_of_cluster[k]: round(f0[k]) for k in (0, 1)},
            "note": gender_note,
        },
    }


def output_path_for(audio_name: str) -> Path:
    return OUTPUT_DIR / f"{date.today():%Y-%m-%d}_{Path(audio_name).stem}.txt"


def cache_path_for(audio_name: str) -> Path:
    # dung ten day du (a.m4a != a.mp3)
    return OUTPUT_DIR / f".cache_segs_{Path(audio_name).name}.json"


def clear_cache(audio_name: str):
    """Xoa checkpoint sau khi da luu transcript."""
    try:
        cache_path_for(audio_name).unlink(missing_ok=True)
    except Exception:
        pass


def has_transcript(audio_name: str) -> bool:
    """Co transcript (bat ky ngay) khop chinh xac ten audio chua."""
    if not OUTPUT_DIR.is_dir():
        return False
    pat = re.compile(rf"^\d{{4}}-\d{{2}}-\d{{2}}_{re.escape(Path(audio_name).stem)}$")
    return any(pat.match(p.stem) for p in OUTPUT_DIR.glob("*.txt"))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Cach dung: python pipeline.py <file audio>")
        sys.exit(1)
    out = output_path_for(sys.argv[1])
    if out.exists():
        print(f"Da ton tai, khong ghi de: {out}")
        sys.exit(1)
    res = run(sys.argv[1], progress_cb=lambda p, m: print(f"  {p}% {m}" if p else f"  {m}"))
    out.parent.mkdir(exist_ok=True)
    out.write_text(res["text"], encoding="utf-8")
    clear_cache(Path(sys.argv[1]).name)
    print(f"Da luu: {out}")
    print(res["stats"])
