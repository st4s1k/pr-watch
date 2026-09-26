#!/bin/bash
# Builds docs/themes.png, the README's first picture: the same fixture dashboard in every theme (THEMES below,
# without Auto), cut into labelled diagonal slices that meet edge to edge: no lines on the seams, only a slight
# shadow to the right of each, as if each slice lay on the next.
#   docs/make-theme-preview.sh [out.png [dir]]   default: docs/themes.png; dir also gets the single shots
# How: a sandbox (tests/sandbox.py: a throwaway HOME, the fake gh and the fake launchctl, so nothing reaches GitHub
# or launchd) runs one watcher cycle and the dashboard; headless Chrome takes one shot per theme (?theme=<id>);
# an HTML page lays them over each other (the last whole at the back, each one to its left cut with a CSS clip-path
# polygon and laid on top, so each seam is one cut edge over a picture, never the page background, and its drop
# shadow falls on the slice to its right); Chrome shoots that page. No image
# libraries. Needs Google Chrome (CHROME=/path/to/chrome for another one). Chrome runs with its own profile folder
# in the sandbox, a mock keychain and basic password storage, so macOS never asks for the keychain.
set -euo pipefail
cd "$(dirname "$0")/.." || exit 1
PY=/usr/bin/python3
W=1240; H=900                                          # one shot, and the whole picture
# id|label|label style, left to right. A new theme is one more line; the slices share the width evenly.
THEMES='light|Light|background: #ffffff; color: #16181d; box-shadow: 0 0 0 1px #e3e6ea, 0 6px 20px rgba(0,0,0,.14);
ocean|Ocean Breeze|background: linear-gradient(135deg, #0077b8, #1d63ed); color: #ffffff; box-shadow: 0 0 0 1px rgba(255,255,255,.4), 0 6px 22px rgba(0,98,160,.35);
steampunk|Steampunk|background: linear-gradient(135deg, #343c40, #2a3135); color: #e6ecef; box-shadow: 0 0 0 1.5px #d89841, 0 6px 20px rgba(0,0,0,.5);
dark|Dark|background: #171a21; color: #e7e9ee; box-shadow: 0 0 0 1px #343a46, 0 6px 20px rgba(0,0,0,.4);
cosmic|Cosmic Purple|background: linear-gradient(135deg, #7c3aed, #b021c9); color: #ffffff; box-shadow: 0 0 0 1px rgba(233,213,255,.35), 0 6px 24px rgba(124,58,237,.45);'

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
stamp() {                                              # the last check is now: every shot's chip says "OK · just now"
  "$PY" -c 'import os, sys, time; sys.path.insert(0, "bin"); import prwatch
config = prwatch.load(); at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
with open(os.path.join(config["state_dir"], ".pr-watchd.last"), "w") as last:
    last.write(at + "\n")
health = prwatch.read_health(config); health.update(startedAt=at, finishedAt=at, lastGoodAt=at)
prwatch.write_json(prwatch.health_path(config), health)'
}
ids=()
while IFS='|' read -r id _; do
  flags=(); [ "$id" = dark ] && flags=(--force-dark-mode)
  stamp
  shoot "$url&theme=$id" "$work/$id.png" ${flags[@]+"${flags[@]}"}
  ids+=("$id")
done <<< "$THEMES"

# the slices: seam k sits at k/n of the width on average, leaning by SLANT% of the width from top to bottom
THEMES="$THEMES" "$PY" - "$W" "$H" > "$work/slices.html" << 'PY'
import html, os, sys
width, height = int(sys.argv[1]), int(sys.argv[2])
themes = [line.split("|", 2) for line in os.environ["THEMES"].strip().splitlines()]
n, slant = len(themes), 18                             # slant: how far a seam leans, in % of the width
top = [100 * k / n + slant / 2 for k in range(n + 1)]
bottom = [100 * k / n - slant / 2 for k in range(n + 1)]
top[0] = bottom[0] = 0; top[n] = bottom[n] = 100
label_y = (height - 42) / height                       # where the labels sit, as a share of the height
print(f"""<!DOCTYPE html>
<meta charset="utf-8">
<style>
html, body {{ margin: 0; background: #0e0a24; }}
.stage {{ position: relative; width: {width}px; height: {height}px; overflow: hidden;
  font: 650 15px/1 -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", sans-serif; }}
.stage img {{ position: absolute; inset: 0; width: {width}px; height: {height}px; }}
.over {{ position: absolute; inset: 0; filter: drop-shadow(4px 0 12px rgba(0,0,0,.13)); }}
.label {{ position: absolute; bottom: 24px; transform: translateX(-50%); padding: 9px 16px; border-radius: 999px;
  letter-spacing: -.005em; white-space: nowrap; }}
</style>
<div class="stage">""")
for k in reversed(range(n)):                           # the last whole at the back, each one to its left on top
    id_ = themes[k][0]
    if k == n - 1:
        print(f'  <img src="{id_}.png" alt="">')
    else:                                              # cut at its right seam; the shadow falls on the next slice
        clip = f"clip-path: polygon(0 0, {top[k + 1]}% 0, {bottom[k + 1]}% 100%, 0 100%)"
        print(f'  <div class="over"><img src="{id_}.png" alt="" style="{clip}"></div>')
for k, (id_, name, style) in enumerate(themes):
    seams = [t + (b - t) * label_y for t, b in ((top[k], bottom[k]), (top[k + 1], bottom[k + 1]))]
    x = max(8, min(92, sum(seams) / 2))                 # the middle of the slice at the labels' height
    print(f'  <span class="label" style="left: {x:.2f}%; {html.escape(style)}">{html.escape(name)}</span>')
print("</div>")
PY
shoot "file://$work/slices.html" "$work/themes.png"
mkdir -p "$(dirname "$out")"
cp "$work/themes.png" "$out"
if [ -n "$keep" ]; then for id in "${ids[@]}"; do cp "$work/$id.png" "$keep/"; done; fi
echo "wrote $out"
