#!/usr/bin/env python3
"""Reproducible worker benchmark: drives the real worker over its pipes at real-time pace.

Speech is synthesised locally with macOS voices and never stored in the repository. Synthetic
speech measures latency and vocabulary handling; it does not predict accuracy on human speech.
Usage: python benchmarks/run.py MODEL_ID [--fast]
"""

import argparse
import json
import platform
import subprocess
import sys
import tempfile
import threading
import time
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODELS = {
    "Darwin": Path.home() / "Library/Application Support/app.phutloei.desktop/models",
    "Windows": Path.home() / "AppData/Local/app.phutloei.desktop/models",
}
RATE, STEP = 16_000, 640  # 40 ms packets


def synthesise(phrases, folder):
    """Return PCM with a 1.2 s pause after each phrase, plus the end time of each phrase."""
    pcm, ends = b"\0\0" * (RATE // 2), []
    for i, p in enumerate(phrases):
        path = folder / f"{i}.wav"
        subprocess.run(
            ["say", "-v", p["voice"], "-o", path, "--data-format=LEI16@16000", p["say"]], check=True
        )
        with wave.open(str(path)) as w:
            pcm += w.readframes(w.getnframes())
        ends.append(len(pcm) / 2 / RATE)
        pcm += b"\0\0" * int(RATE * 1.2)
    return pcm, ends


class Client:
    def __init__(self):
        python = ROOT / "engines/ai-worker/.venv/bin/python"
        self.t0 = time.perf_counter()
        self.proc = subprocess.Popen(
            [python, "-m", "phutloei_worker", "--models-dir", MODELS[platform.system()],
             "--catalog", ROOT / "models/manifests/catalog.json"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        )
        self.events, self.cond = [], threading.Condition()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stdout:
            with self.cond:
                self.events.append((time.perf_counter(), json.loads(line)))
                self.cond.notify_all()

    def send(self, payload=b"", **msg):
        self.proc.stdin.write(json.dumps(msg).encode() + b"\n" + payload)
        self.proc.stdin.flush()

    def wait(self, timeout=60, **match):
        def find():
            return next(((t, e) for t, e in self.events if match.items() <= e.items()), None)

        with self.cond:
            if not self.cond.wait_for(find, timeout):
                sys.exit(f"timed out waiting for {match}")
            t, e = find()
        if e["type"] == "response" and not e["ok"]:
            sys.exit(e["message"])
        return t, e

    def usage(self):
        out = subprocess.run(["ps", "-o", "rss=,time=", "-p", str(self.proc.pid)],
                             capture_output=True, text=True).stdout.split()
        parts = [float(x) for x in out[1].split(":")]
        return int(out[0]) / 1024, sum(v * 60**i for i, v in enumerate(reversed(parts)))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("model")
    parser.add_argument("--fast", action="store_true", help="skip real-time pacing")
    args = parser.parse_args()
    phrases = json.loads((ROOT / "benchmarks/phrases.json").read_text("utf-8"))
    vocabulary = {
        s: e["written"]
        for f in (ROOT / "vocabulary").glob("*.json")
        for e in json.loads(f.read_text("utf-8"))["entries"]
        for s in e["spoken"]
    }
    with tempfile.TemporaryDirectory() as folder:
        pcm, ends = synthesise(phrases, Path(folder))

    c = Client()
    ready, _ = c.wait(type="ready")
    c.send(type="configure", id=1, config={"model": args.model, "vocabulary": vocabulary})
    c.send(type="load", id=2)
    loaded, _ = c.wait(type="response", id=2)
    c.send(type="start", id=3, session="b")
    c.wait(type="response", id=3)
    _, cpu0 = c.usage()
    begin = time.perf_counter()
    for n, i in enumerate(range(0, len(pcm), STEP * 2)):
        chunk = pcm[i : i + STEP * 2]
        c.send(chunk, type="audio", session="b", bytes=len(chunk))
        if not args.fast:
            time.sleep(max(0, begin + (n + 1) * STEP / RATE - time.perf_counter()))
    c.send(type="stop", session="b")
    done, _ = c.wait(type="session_end", session="b")
    rss, cpu1 = c.usage()
    audio_s = len(pcm) / 2 / RATE

    segments = [(t - begin, e) for t, e in c.events if e["type"] == "segment"]
    text = " ".join(e["text"] for _, e in segments)
    terms = [t for p in phrases for t in p["terms"]]
    hits = [t for t in terms if t.lower() in text.lower()]
    report = {
        "model": args.model, "platform": platform.platform(), "machine": platform.machine(),
        "worker_start_ms": round((ready - c.t0) * 1000), "model_load_ms": round((loaded - ready) * 1000),
        "audio_s": round(audio_s, 1), "segments": len(segments), "phrases": len(phrases),
        "compute_realtime_factor": round((done - begin) / audio_s, 3) if args.fast else None,
        "cpu_percent_of_one_core": None if args.fast else round(100 * (cpu1 - cpu0) / (done - begin), 1),
        "rss_mb": round(rss),
        "finalize_ms_max": max((e["finalize_ms"] for _, e in segments), default=None),
        "terms_correct": f"{len(hits)}/{len(terms)}", "terms_missed": [t for t in terms if t not in hits],
        "transcript": [e["text"] for _, e in segments],
    }
    if not args.fast and len(segments) == len(ends):
        lag = [round((t - end) * 1000) for (t, _), end in zip(segments, ends)]
        report["speech_end_to_commit_ms"] = lag
    print(json.dumps(report, ensure_ascii=False, indent=2))
    c.send(type="shutdown")


if __name__ == "__main__":
    main()
