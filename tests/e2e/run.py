#!/usr/bin/env python3
"""End-to-end dictation on macOS: real app, real worker, real model, real text insertion.

Speech comes from a file (debug builds only); keystrokes go to TextTarget. The test refuses to
start dictation unless TextTarget is the frontmost app, so it cannot type anywhere else.
Usage: run.py APP TARGET SPEECH.pcm WORKDIR [--scenario basic|focus|secret|cancel|crash|mouse]
`mouse` needs "dictate": "Mouse4" in the settings, and starts and stops with the back button.
"""

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("app")
    parser.add_argument("target")
    parser.add_argument("speech")
    parser.add_argument("work", type=Path)
    parser.add_argument("--scenario", default="basic")
    args = parser.parse_args()
    out = args.work / "target.json"
    out.unlink(missing_ok=True)
    seconds = Path(args.speech).stat().st_size / 32000

    log = (args.work / "app.log").open("w")
    env = {**os.environ, "PHUTLOEI_TEST_AUDIO": args.speech, "RUST_LOG": "warn,phutloei=debug"}
    app = subprocess.Popen([args.app], env=env, stdout=log, stderr=log)
    target = subprocess.Popen([args.target, out], stdin=subprocess.PIPE, text=True)

    def say(command):
        target.stdin.write(command + "\n")
        target.stdin.flush()

    def state():
        return json.loads(out.read_text("utf-8"))

    def control(flag):
        subprocess.run([args.app, flag], env=env, stdout=log, stderr=log, timeout=10, check=True)

    result = {"scenario": args.scenario}
    clipboard = subprocess.run(["pbpaste"], capture_output=True).stdout
    subprocess.run(["pbcopy"], input=b"sentinel")
    try:
        time.sleep(4)
        say("focus secret" if args.scenario == "secret" else "focus a")
        time.sleep(0.5)
        now = state()
        if not (now["active"] and now["key"]):
            sys.exit("TextTarget is not frontmost; refusing to type")
        begin = time.time()
        say("back") if args.scenario == "mouse" else control("--toggle")
        time.sleep(0.2)
        result["still_active_after_start"] = state()["active"]
        timeline, seen = [], ""
        moved = crashed = False
        while time.time() - begin < seconds - 0.3:
            text = state()["a"]
            if text != seen:
                timeline.append([round(time.time() - begin, 2), text[len(seen):]])
                seen = text
            elapsed = time.time() - begin
            if args.scenario == "focus" and not moved and elapsed > 6.5:
                moved = True
                say("focus b")
            if args.scenario == "focus" and moved and 17 < elapsed < 17.2:
                result["while_away"] = state()
                say("focus a")
                time.sleep(0.2)
            if args.scenario == "crash" and not crashed and elapsed > 7:
                crashed = True
                subprocess.run(["pkill", "-9", "-P", str(app.pid)], check=False)
            time.sleep(0.05)
        if args.scenario == "mouse":
            say("back")
        elif args.scenario != "crash":
            control("--cancel" if args.scenario == "cancel" else "--toggle")
        time.sleep(1.2)
        result["still_active_at_menu"] = state()["active"]
        time.sleep(4)
        result |= {"timeline": timeline, "final": state(), "app_alive": app.poll() is None}
    finally:
        target.kill()
        app.terminate()
        app.wait(10)
        result["clipboard_after"] = subprocess.run(["pbpaste"], capture_output=True, text=True).stdout
        subprocess.run(["pbcopy"], input=clipboard)
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
