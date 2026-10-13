#!/usr/bin/python3
"""page-shots.py <out dir> NAME=PATH[|JS] [...]: screenshots of any pr-watch page in the sandbox, no tokens.

Run from a pr-watch folder (a worktree at the version to show). The sandbox (tests/sandbox.py: temp HOME, fake gh and
launchctl) installs it, runs one watcher cycle and the dashboard; Chrome (tests/browser.py) opens each PATH (e.g. "/",
"/logs", "/panel", with the token added) and, when given, runs JS after the page has its data, then shoots
<out>/<NAME>.png at --width x --height (CSS px, 2x). Options: --theme springnight, --width 1240, --height 900,
--open (open the shots in Preview)."""
import argparse
import base64
import os
import subprocess
import sys
import time

REPO = os.getcwd()
if not os.path.exists(os.path.join(REPO, "tests", "browser.py")):
    sys.exit("run this from a pr-watch folder (tests/browser.py not found)")
sys.path.insert(0, os.path.join(REPO, "tests"))
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out")
    ap.add_argument("shots", nargs="+", help="NAME=PATH or NAME=PATH|JS")
    ap.add_argument("--theme", default="springnight")
    ap.add_argument("--width", type=int, default=1240)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--open", action="store_true")
    ap.add_argument("--clip", default="", help="x,y,w,h in CSS px: shoot only that part of the page")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    box, page, written = Sandbox(), None, []
    try:
        env = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        done = box.run(["./install.sh", "--no-app", "--no-wait"], env=env)
        if done.returncode:
            sys.exit("install failed:\n" + done.stdout + done.stderr)
        try:
            box.run(["/usr/bin/python3", "bin/pr-watchd.py"], env=env, timeout=90)
        except subprocess.TimeoutExpired:
            pass
        proc, base, token = box.start_server(env=env)
        page = browser.Browser(box, width=a.width, height=a.height)
        page.call("Emulation.setDeviceMetricsOverride", {"width": a.width, "height": a.height, "deviceScaleFactor": 2,
                                                         "mobile": False})
        for spec in a.shots:
            name, rest = spec.split("=", 1)
            path, _, js = rest.partition("|")
            sep = "&" if "?" in path else "?"
            hash_ = ""
            if "#" in path:
                path, hash_ = path.split("#", 1)
                hash_ = "#" + hash_
            page.open(f"{base}{path}{sep}t={token}&theme={a.theme}{hash_}")
            try:                                          # the page's first read of GitHub done (no "Reading GitHub…")
                page.wait("typeof state !== 'undefined' && state && !state.loading && (state.repos || []).length > 0", timeout=60)
            except Exception:
                pass
            time.sleep(1.5)
            if js:
                page.js(js)
                time.sleep(1)
            shot = {"format": "png"}
            if a.clip.startswith(("#", ".", "[")):      # an element: its box with 14 px around it
                x, y, w, h = page.js("(r => [r.x - 14, r.y - 14, r.width + 28, r.height + 28])"
                                     f"(document.querySelector({a.clip!r}).getBoundingClientRect())")
                shot["clip"] = {"x": max(0, x), "y": max(0, y), "width": w, "height": h, "scale": 1}
            elif a.clip:
                x, y, w, h = (int(v) for v in a.clip.split(","))
                shot["clip"] = {"x": x, "y": y, "width": w, "height": h, "scale": 1}
            data = page.call("Page.captureScreenshot", shot, timeout=60)["data"]
            out = os.path.join(a.out, name + ".png")
            open(out, "wb").write(base64.b64decode(data))
            written.append(out)
    finally:
        if page:
            page.close()
        box.close()
    for out in written:
        subprocess.run(["sips", "-s", "dpiWidth", "144", "-s", "dpiHeight", "144", out], stdout=subprocess.DEVNULL)
        print(out)
    if a.open:
        subprocess.run(["open"] + written)


main()
