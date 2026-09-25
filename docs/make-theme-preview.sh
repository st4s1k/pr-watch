#!/bin/bash
# Builds docs/themes.png, the README's first picture: the same fixture dashboard in Light, Dark and Cosmic Purple,
# cut into three labelled diagonal slices.
#   docs/make-theme-preview.sh [out.png [dir]]   default: docs/themes.png; dir also gets the three single shots
# How: a sandbox (tests/sandbox.py: a throwaway HOME, the fake gh and the fake launchctl, so nothing reaches GitHub
# or launchd) runs one watcher cycle and the dashboard; headless Chrome takes three shots (?theme=light|dark|cosmic);
# an HTML page lays them over each other, cut with CSS clip-path polygons; Chrome shoots that page. No image
# libraries. Needs Google Chrome (CHROME=/path/to/chrome for another one). Chrome runs with its own profile folder
# in the sandbox, a mock keychain and basic password storage, so macOS never asks for the keychain.
set -euo pipefail
cd "$(dirname "$0")/.." || exit 1
PY=/usr/bin/python3
W=1240; H=900                                          # one shot; the seams run from 44% / 77% at the top to 23% / 56%

if [ "${1:-}" != --in-sandbox ]; then
  out=${1:-docs/themes.png}
  case "$out" in /*) ;; *) out="$PWD/$out" ;; esac
  chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
  [ -x "$chrome" ] || { echo "no Chrome at $chrome (set CHROME=...)"; exit 1; }
  keep=${2:-}
  [ -z "$keep" ] || { mkdir -p "$keep"; keep=$(cd "$keep" && pwd); }
  exec "$PY" tests/sandbox.py -- "$0" --in-sandbox "$out" "$chrome" "$keep"
fi
out=$2; chrome=$3; keep=${4:-}
work="$HOME/preview"; mkdir -p "$work"

# a watcher that is installed and ran once: the chip says OK, Recent has the cycle's lines
FAKE_LAUNCHCTL_NO_RUN=1 ./install.sh --no-app --no-wait > "$work/install.out" 2>&1 || { cat "$work/install.out"; exit 1; }
"$PY" -c 'import json, os
path = os.environ["PR_WATCH_CONFIG"]; config = json.load(open(path)); config["title"] = "PR watch"
json.dump(config, open(path, "w"), indent=2)'
"$PY" bin/pr-watchd.py > "$work/cycle.out" 2>&1 || true

"$PY" dashboard/server.py > "$work/server.out" 2>&1 &
server=$!
trap 'kill $server 2> /dev/null; wait $server 2> /dev/null' EXIT
url=""
for _ in $(seq 1 150); do                              # the server prints its URL first
  url=$(grep -Eo 'http://127\.0\.0\.1:[0-9]+/\?t=[A-Za-z0-9_-]+' "$work/server.out" | head -1 || true)
  [ -n "$url" ] && break; sleep 0.2
done
[ -n "$url" ] || { echo "the dashboard did not start:"; cat "$work/server.out"; exit 1; }
for _ in $(seq 1 150); do                              # and the cards are loaded
  curl -s "${url/\/?t=//api/status?t=}" | grep -q '"loading": false' && break; sleep 0.2
done

shoot() {                                              # shoot <url> <png> [more Chrome flags]
  local page=$1 png=$2 pid; shift 2
  "$chrome" --headless=new --use-mock-keychain --password-store=basic --user-data-dir="$work/chrome" \
    --no-first-run --no-default-browser-check --disable-default-apps --disable-extensions --disable-sync \
    --disable-background-networking --disable-component-update --metrics-recording-only \
    --hide-scrollbars --force-device-scale-factor=1 --window-size=$W,$H --virtual-time-budget=6000 \
    --force-prefers-reduced-motion \
    "$@" --screenshot="$png" "$page" > "$work/chrome.out" 2>&1 &
  pid=$!
  for _ in $(seq 1 300); do                            # Chrome says when the file is written, but may not exit
    grep -q "bytes written to file" "$work/chrome.out" && break
    kill -0 $pid 2> /dev/null || break; sleep 0.2
  done
  kill $pid 2> /dev/null; wait $pid 2> /dev/null || true
  grep -q "bytes written to file" "$work/chrome.out" && [ -s "$png" ] || { echo "Chrome made no $png:"; cat "$work/chrome.out"; exit 1; }
}
shoot "$url&theme=light" "$work/light.png"
shoot "$url&theme=dark" "$work/dark.png" --force-dark-mode
shoot "$url&theme=cosmic" "$work/cosmic.png"

cat > "$work/slices.html" << 'HTML'
<!DOCTYPE html>
<meta charset="utf-8">
<style>
html, body { margin: 0; background: #0e0a24; }
.stage { position: relative; width: 1240px; height: 900px; overflow: hidden;
  font: 650 15px/1 -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", sans-serif; }
.stage img { position: absolute; inset: 0; width: 1240px; height: 900px; }
.light  { clip-path: polygon(0 0, 44% 0, 23% 100%, 0 100%); }
.dark   { clip-path: polygon(44% 0, 77% 0, 56% 100%, 23% 100%); }
.cosmic { clip-path: polygon(77% 0, 100% 0, 100% 100%, 56% 100%); }
svg { position: absolute; inset: 0; }
.label { position: absolute; bottom: 24px; transform: translateX(-50%); padding: 9px 16px; border-radius: 999px;
  letter-spacing: -.005em; white-space: nowrap; box-shadow: 0 6px 20px rgba(0,0,0,.28); }
.label.l { left: 150px; background: #ffffff; color: #16181d; box-shadow: 0 0 0 1px #e3e6ea, 0 6px 20px rgba(0,0,0,.14); }
.label.d { left: 505px; background: #171a21; color: #e7e9ee; box-shadow: 0 0 0 1px #343a46, 0 6px 20px rgba(0,0,0,.4); }
.label.c { left: 975px; background: linear-gradient(135deg, #7c3aed, #b021c9); color: #ffffff;
  box-shadow: 0 0 0 1px rgba(233,213,255,.35), 0 6px 24px rgba(124,58,237,.45); }
</style>
<div class="stage">
  <img class="light" src="light.png" alt=""><img class="dark" src="dark.png" alt=""><img class="cosmic" src="cosmic.png" alt="">
  <svg viewBox="0 0 1240 900" aria-hidden="true">
    <g stroke-linecap="square">
      <line x1="545.6" y1="0" x2="285.2" y2="900" stroke="rgba(0,0,0,.28)" stroke-width="6"/>
      <line x1="954.8" y1="0" x2="694.4" y2="900" stroke="rgba(0,0,0,.28)" stroke-width="6"/>
      <line x1="545.6" y1="0" x2="285.2" y2="900" stroke="#ffffff" stroke-width="2.5"/>
      <line x1="954.8" y1="0" x2="694.4" y2="900" stroke="#ffffff" stroke-width="2.5"/>
    </g>
  </svg>
  <span class="label l">Light</span><span class="label d">Dark</span><span class="label c">Cosmic Purple</span>
</div>
HTML
shoot "file://$work/slices.html" "$work/themes.png"
mkdir -p "$(dirname "$out")"
cp "$work/themes.png" "$out"
[ -z "$keep" ] || cp "$work/light.png" "$work/dark.png" "$work/cosmic.png" "$keep/"
echo "wrote $out"
