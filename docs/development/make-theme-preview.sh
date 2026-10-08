#!/bin/bash
# Builds docs/using/themes/themes.png, the README's first picture: the same fixture dashboard in every theme (THEMES
# below, without Auto), cut into labelled diagonal slices that meet edge to edge: no lines on the seams, only a slight
# shadow to the right of each, as if each slice lay on the next.
#   docs/development/make-theme-preview.sh [--version vX.Y.Z] [out.png [dir]]
#                             default: docs/using/themes/themes.png, and the newest release tag here; dir also gets
#                             the single shots. The header shows that version, as a release shows it (v1.2.0): never a commit.
# How: docs/development/make-screenshots.sh --themes takes one shot per theme (its sandbox, fixtures and fixed moment,
# so a run gives the same picture again when nothing on the page changed: see there); an HTML page lays them over each
# other (the last whole at the back, each one to its left cut with a CSS clip-path polygon and laid on top, so each
# seam is one cut edge over a picture, never the page background, and its drop shadow falls on the slice to its
# right); Chrome shoots that page, without the GPU (the same pixels every time). No image libraries. Needs Google
# Chrome (CHROME=/path/to/chrome for another one). Chrome runs with its own profile folder in a temp folder, a mock
# keychain and basic password storage, so macOS never asks for the keychain.
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
PY=/usr/bin/python3
W=1240; H=900                                          # one shot, and the whole picture
# id|label|label style, left to right. A new theme is one more line; the slices share the width evenly.
THEMES='light|Light|background: #ffffff; color: #16181d; box-shadow: 0 0 0 1px #e3e6ea, 0 6px 20px rgba(0,0,0,.14);
githublight|GitHub Light|background: #1a7f37; color: #ffffff; box-shadow: 0 0 0 1px rgba(255,255,255,.5), 0 6px 20px rgba(26,127,55,.35);
ocean|Ocean Breeze|background: linear-gradient(135deg, #0077b8, #1d63ed); color: #ffffff; box-shadow: 0 0 0 1px rgba(255,255,255,.4), 0 6px 22px rgba(0,98,160,.35);
spring|Spring|background: linear-gradient(135deg, #6db33f, #5fa134); color: #0d1a08; box-shadow: 0 0 0 1px rgba(255,255,255,.5), 0 6px 20px rgba(95,161,52,.35);
springnight|Spring Night|background: #23292d; color: #e8eded; box-shadow: 0 0 0 1.5px #6db33f, 0 6px 20px rgba(0,0,0,.45);
steampunk|Steampunk|background: linear-gradient(135deg, #343c40, #2a3135); color: #e6ecef; box-shadow: 0 0 0 1.5px #d89841, 0 6px 20px rgba(0,0,0,.5);
githubdark|GitHub Dark|background: #151b23; color: #f0f6fc; box-shadow: 0 0 0 1.5px #4493f8, 0 6px 20px rgba(0,0,0,.45);
dark|Dark|background: #171a21; color: #e7e9ee; box-shadow: 0 0 0 1px #343a46, 0 6px 20px rgba(0,0,0,.4);
cosmic|Cosmic|background: linear-gradient(135deg, #5b63c9, #715cb4); color: #ffffff; box-shadow: 0 0 0 1px rgba(214,218,255,.35), 0 6px 24px rgba(91,99,201,.4);'

version=(); args=()
while [ $# -gt 0 ]; do
  case "$1" in
    --version) version=(--version "${2:?--version needs vX.Y.Z}"); shift ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    -*) echo "unknown option $1 (see docs/development/make-theme-preview.sh --help)"; exit 2 ;;
    *) args+=("$1") ;;
  esac
  shift
done
out=${args[0]:-docs/using/themes/themes.png}
case "$out" in /*) ;; *) out="$PWD/$out" ;; esac
keep=${args[1]:-}
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
[ -x "$chrome" ] || { echo "no Chrome at $chrome (set CHROME=...)"; exit 1; }
work=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-preview.XXXXXX")
trap 'rm -rf "$work"' EXIT

# one shot per theme: <id>.png (it prints each one with the version its header shows)
ids=$(cut -d '|' -f 1 <<< "$THEMES" | paste -s -d , -)
CHROME=$chrome docs/development/make-screenshots.sh ${version[@]+"${version[@]}"} --themes "$ids" "$work"

# the slices: seam k sits at k/n of the width on average, leaning by SLANT% of the width from top to bottom
THEMES="$THEMES" "$PY" - "$W" "$H" > "$work/slices.html" << 'PY'
import html, os, sys
width, height = int(sys.argv[1]), int(sys.argv[2])
themes = [line.split("|", 2) for line in os.environ["THEMES"].strip().splitlines()]
n = len(themes)
slant = 90 / n                                         # how far a seam leans, in % of the width: 18 for 5 slices,
                                                       # less for more, so the first and last stay wide at the labels
top = [100 * k / n + slant / 2 for k in range(n + 1)]
bottom = [100 * k / n - slant / 2 for k in range(n + 1)]
top[0] = bottom[0] = 0; top[n] = bottom[n] = 100
label_y = (height - 42) / height                       # where the labels sit, as a share of the height
size, pad = (15, "9px 16px") if n <= 7 else (13, "7px 12px")   # more slices, narrower: smaller labels keep apart
print(f"""<!DOCTYPE html>
<meta charset="utf-8">
<style>
html, body {{ margin: 0; background: #121428; }}
.stage {{ position: relative; width: {width}px; height: {height}px; overflow: hidden;
  font: 650 {size}px/1 -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", sans-serif; }}
.stage img {{ position: absolute; inset: 0; width: {width}px; height: {height}px; }}
.over {{ position: absolute; inset: 0; filter: drop-shadow(4px 0 12px rgba(0,0,0,.13)); }}
.label {{ position: absolute; bottom: 24px; transform: translateX(-50%); padding: {pad}; border-radius: 999px;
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
    x = max(5, min(95, sum(seams) / 2))                 # the middle of the slice at the labels' height
    print(f'  <span class="label" style="left: {x:.2f}%; {html.escape(style)}">{html.escape(name)}</span>')
print("</div>")
PY

# Chrome shoots that page (HOME in the temp folder too, so it leaves nothing in yours)
HOME=$work "$chrome" --headless=new --use-mock-keychain --password-store=basic --user-data-dir="$work/chrome" \
  --no-first-run --no-default-browser-check --disable-default-apps --disable-extensions --disable-sync \
  --disable-background-networking --disable-component-update --metrics-recording-only \
  --hide-scrollbars --force-device-scale-factor=1 --window-size=$W,$H --virtual-time-budget=6000 \
  --force-prefers-reduced-motion --disable-gpu --screenshot="$work/themes.png" "file://$work/slices.html" > "$work/chrome.out" 2>&1 &
pid=$!
for _ in $(seq 1 300); do                              # Chrome says when the file is written, but may not exit
  grep -q "bytes written to file" "$work/chrome.out" && break
  kill -0 $pid 2> /dev/null || break; sleep 0.2
done
kill $pid 2> /dev/null || true; wait $pid 2> /dev/null || true  # the headless shell has often exited by now
grep -q "bytes written to file" "$work/chrome.out" && [ -s "$work/themes.png" ] \
  || { echo "Chrome made no themes.png:"; cat "$work/chrome.out"; exit 1; }
mkdir -p "$(dirname "$out")"
cp "$work/themes.png" "$out"
if [ -n "$keep" ]; then
  mkdir -p "$keep"
  for id in ${ids//,/ }; do cp "$work/$id.png" "$keep/"; done
fi
echo "wrote $out"
