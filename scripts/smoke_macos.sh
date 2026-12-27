#!/bin/bash
# Starts a packaged app and checks that it and its bundled engine stay up. Usage: smoke_macos.sh APP
set -euo pipefail
app="$1"
codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/phutloei" >/tmp/phutloei-smoke.log 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
for _ in $(seq 40); do
  if grep -q "speech engine .* protocol 1" /tmp/phutloei-smoke.log; then
    sleep 2
    kill -0 $pid
    pgrep -P $pid -f phutloei-worker >/dev/null
    echo "packaged app and engine are running"
    exit 0
  fi
  sleep 0.5
done
cat /tmp/phutloei-smoke.log
echo "the engine did not start" >&2
exit 1
