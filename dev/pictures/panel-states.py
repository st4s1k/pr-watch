#!/usr/bin/python3
"""panel-states.py [--theme springnight] [--out DIR] [--rows N]: the real menu-bar panel (/panel, 300 px) in each
state of its top line, as one sheet: <out>/panel-states.png (144 dpi, opened in Preview).

Run from a pr-watch folder (a worktree at the version to show). A sandbox (tests/sandbox.py: temp HOME, fake gh and
launchctl) installs it, runs one watcher cycle and the dashboard; Chrome (tests/browser.py) opens the panel, its reads
are stopped, and each state is set on the page's own `state` and drawn by the page's own code (renderHeader,
renderPanel). No tokens. --rows: how much of the panel under the top line (CSS px, default 120).
--variant NAME=FILE.js (repeatable): a column per variant next to "Now": the file runs once on a fresh page (it may add
CSS and move parts) and may set window.__after(), called after each state is drawn. With variants the sheet is one row
per state, one column per variant."""
import argparse
import base64
import os
import shutil
import subprocess
import sys
import time

REPO = os.getcwd()
if not os.path.exists(os.path.join(REPO, "tests", "browser.py")):
    sys.exit("run this from a pr-watch folder (tests/browser.py not found)")
sys.path.insert(0, os.path.join(REPO, "tests"))
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

M, H = 60000, 3600000
# (caption, JS run on a fresh copy of the first read: S = state, W = S.watcher, N = now in ms)
STATES = [
    ("OK, next check counting down", "S.health={level:'green',kind:'ok',text:'OK'}; W.lastFinished=W.lastEnd=iso(N-20000)"),
    ("Checking", "S.health={level:'green',kind:'ok',text:'OK'}; W.checking=true"),
    ("Checking… slow", "S.health={level:'amber',kind:'slow',text:'Checking… slow',detail:'The check runs long'}; W.checking=true"),
    ("Manual", "S.health={level:'green',kind:'ok',text:'OK'}; W.interval=0; W.lastFinished=W.lastEnd=iso(N-3*H)"),
    ("After hours (slow check)", "S.health={level:'green',kind:'ok',text:'OK'}; W.lastFinished=W.lastEnd=iso(N-20*M);"
     " W.afterHours={every:3600,next:iso(N+40*M),from:'08:00'}"),
    ("Paused for 1 hour", "S.health={level:'grey',kind:'paused',text:'Paused',since:iso(N-10*M),until:iso(N+50*M)}; W.paused=true"),
    ("Paused until resumed, since yesterday", "S.health={level:'grey',kind:'paused',text:'Paused',since:iso(N-15*H)}; W.paused=true"),
    ("Shut down", "S.health={level:'grey',kind:'off',text:'Off',since:iso(N-2*H)}; W.off={since:iso(N-2*H)}; W.running=false"),
    ("Can't reach GitHub (VPN off)", "S.health={level:'red',kind:'offline',text:\"Can't reach github.example.com · check the VPN\","
     "since:iso(N-25*M)}"),
    ("GitHub down", "S.health={level:'red',kind:'down',text:'GitHub down',since:iso(N-40*M)}"),
    ("Just opened: Updating…", "S.health={level:'green',kind:'ok',text:'OK'}; panelOpened=Date.now()"),
    ("Old data (no answer for 10 min)", "S.health={level:'green',kind:'ok',text:'OK'}; S.fetchedAt=iso(N-10*M)"),
    ("Dashboard server stopped", "S.health={level:'green',kind:'ok',text:'OK'}; serverDown=true; lastOk=Date.now()-5*M"),
    ("Picker open", "S.health={level:'green',kind:'ok',text:'OK'}; window.__post = () => openEveryMenu(true)"),
    ("Picker open, working hours on", "S.health={level:'green',kind:'ok',text:'OK'}; S.autoReview = Object.assign({}, S.autoReview,"
     " {hours: {on: true, from: '08:00', to: '19:00', window: '08:00–19:00', afterEvery: 3600, active: true, text: ''}});"
     " window.__post = () => openEveryMenu(true)"),
    ("Picker open, the dashboard's menu pieces", "S.health={level:'green',kind:'ok',text:'OK'};"
     " window.__post = () => { openEveryMenu(true); window.__menu2 && window.__menu2(); }"),
]
SETUP_JS = """(() => {
  window.iso = ms => new Date(ms).toISOString(); window.M = 60000; window.H = 3600000;
  window.__base = JSON.stringify(state);
  load = async () => {}; window.load = load;             // no reads: each state stays as drawn
  return true;
})()"""
APPLY_JS = """(() => {
  state = JSON.parse(window.__base); const S = state, W = S.watcher, N = Date.now();
  if (typeof closeEveryMenu === "function" && !$("everyMenu").hidden) closeEveryMenu(false);
  serverDown = false; panelOpened = 0; S.fetchedAt = iso(N); S.now = iso(N); S.loading = false; S.firstRead = false;
  W.running = true; W.paused = false; W.off = null; W.checking = false; W.asked = false; W.afterHours = null;
  W.interval = 60; W.lastFinished = W.lastEnd = iso(N - 20000);
  %s;
  renderHeader(); renderPanel();
  if (window.__post) { window.__post(); window.__post = null; }
  return true;
})()"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", default="springnight")
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "mockups", "panel-states"))
    ap.add_argument("--rows", type=int, default=120)
    ap.add_argument("--no-open", action="store_true")
    ap.add_argument("--variant", action="append", default=[], help="NAME=FILE.js")
    ap.add_argument("--only", default="", help="state numbers to show, e.g. 1,2,4 (default: all)")
    ap.add_argument("--no-now", action="store_true", help="only the variants: no column of the panel as it is")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    box, page, shots = Sandbox(), None, []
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
        page = browser.Browser(box, width=300, height=520)
        page.call("Emulation.setDeviceMetricsOverride", {"width": 300, "height": 520, "deviceScaleFactor": 2, "mobile": False})
        cols = ([] if a.no_now and a.variant else [("Now", None)]) + [tuple(v.split("=", 1)) for v in a.variant]
        for col, (vname, vfile) in enumerate(cols):
            page.open(f"{base}/panel?t={token}&theme={a.theme}")
            page.wait("typeof state !== 'undefined' && state && state.watcher")
            page.wait("state && !state.loading && (state.repos || []).length > 0", timeout=90)
            time.sleep(0.5)
            page.js(SETUP_JS)
            if vfile:
                page.js(open(vfile).read())
            for i, (caption, js) in enumerate(STATES, 1):
                if a.only and str(i) not in a.only.split(","):
                    continue
                page.js(APPLY_JS % js)
                page.js("window.__after && window.__after()")
                time.sleep(0.4)
                data = page.call("Page.captureScreenshot", {"format": "png", "clip": {"x": 0, "y": 0, "width": 300,
                                  "height": a.rows, "scale": 1}}, timeout=60)["data"]
                os.makedirs(os.path.join(a.out, ".shots"), exist_ok=True)   # the single shots apart: the folder shows the sheet
                path = os.path.join(a.out, ".shots", f"{col}-{i:02d}.png")
                open(path, "wb").write(base64.b64decode(data))
                shots.append((path, caption, vname, i))
    finally:
        if page:
            page.close()
        box.close()
    names = list(dict.fromkeys(v for _, _, v, _ in shots))
    if len(names) == 1:
        cells = "".join(f'<figure><figcaption>{i} · {c}</figcaption><img src=".shots/{os.path.basename(p)}" width="300"></figure>'
                        for p, c, _, i in shots)
        ncol, nrow = 4, (len(shots) + 3) // 4
    else:
        cells = '<div></div>' + "".join(f'<div class="h">{n}</div>' for n in names)
        for i, (caption, _) in enumerate(STATES, 1):
            if a.only and str(i) not in a.only.split(","):
                continue
            cells += f'<div class="c">{i} · {caption}</div>' + "".join(
                f'<img src=".shots/{os.path.basename(p)}" width="300">' for p, _, v, j in shots if j == i)
        ncol, nrow = len(names), len({j for _, _, _, j in shots}) + 1
    html = os.path.join(a.out, "panel-states.html")
    grid = "repeat(4,300px)" if len(names) == 1 else "190px " + " ".join(["300px"] * len(names))
    open(html, "w").write("<!doctype html><meta charset=utf-8><style>body{margin:0;padding:22px;background:#0c0e10;"
                          "font:13px -apple-system,sans-serif;color:#c9cfd1}main{display:grid;grid-template-columns:"
                          + grid + ";gap:14px 22px;align-items:center}figure{margin:0}figcaption{margin:0 0 6px;font-weight:600}"
                          ".h{font-weight:700;font-size:15px}.c{font-weight:600}"
                          "img{display:block;border-radius:10px;box-shadow:0 0 0 1px #3a3d42}</style><main>" + cells + "</main>")
    png = os.path.join(a.out, "panel-states.png")
    rows = nrow
    profile = os.path.join(a.out, ".chrome")
    if os.path.exists(png):
        os.remove(png)
    chrome = subprocess.Popen([browser.CHROME if hasattr(browser, "CHROME") else
                               "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "--headless=new",
                               "--disable-gpu", "--use-mock-keychain", "--password-store=basic", f"--user-data-dir={profile}",
                               "--hide-scrollbars", "--force-device-scale-factor=2",
                               f"--window-size={44 + (4 * 300 + 3 * 26 if len(names) == 1 else 190 + len(names) * 322)},{44 + rows * (a.rows + (30 if len(names) == 1 else 0)) + (rows - 1) * 14 + 30}",
                               f"--screenshot={png}", "file://" + html], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(60):
        if os.path.exists(png) and os.path.getsize(png):
            break
        time.sleep(0.5)
    time.sleep(1)
    chrome.kill()
    subprocess.run(["pkill", "-f", f"user-data-dir={profile}"])
    shutil.rmtree(profile, ignore_errors=True)      # a mockup leaves no Chrome profile
    subprocess.run(["sips", "-s", "dpiWidth", "144", "-s", "dpiHeight", "144", png], stdout=subprocess.DEVNULL)
    print(png)
    if not a.no_open:
        subprocess.run(["open", png])


main()
