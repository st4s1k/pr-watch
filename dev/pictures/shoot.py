#!/usr/bin/python3
"""Screenshots and a contrast scan of the pr-watch pages, in one sandbox (fake gh, fake launchctl, temp HOME).

Run from the repo (or worktree) folder with /usr/bin/python3:
    /usr/bin/python3 <this file> --theme ocean --state top --state menu --out <dir>
    /usr/bin/python3 <this file> --theme ocean --dark --width 390 --height 844 --state full --out <dir>
    /usr/bin/python3 <this file> --theme ocean --scan              # JSON list of text below the contrast limit

States: top full menu settings dialog focus header-focus toast setup (setup = the setup page and each step), or
"all". Files are <out>/<prefix><theme>[-dark][-<width>]-<state>.png. Every run also prints a line when the page
scrolls sideways, with the elements that stick out on the right.
Nothing reaches GitHub or launchd: tests/sandbox.py gives a throwaway HOME with the fake gh and launchctl, and
Chrome runs through tests/browser.py (mock keychain, basic password store, own profile folder). Both are closed
at the end, also on errors and Ctrl-C.
"""
import argparse
import base64
import json
import os
import subprocess
import sys
import time

REPO = os.getcwd()
if not os.path.exists(os.path.join(REPO, "tests", "browser.py")):
    sys.exit("run this from the pr-watch folder (tests/browser.py not found)")
sys.path.insert(0, os.path.join(REPO, "tests"))
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

ALL = ["top", "full", "menu", "settings", "dialog", "focus", "header-focus", "toast", "setup"]

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "contrast.js")) as source:
    SCAN_JS = source.read()                       # text below 4.5:1

OVERFLOW_JS = r"""
(() => {
  const width = document.documentElement.clientWidth, scroll = document.documentElement.scrollWidth;
  if (scroll <= width) return null;
  const out = [];
  for (const el of document.querySelectorAll("body *")) {
    const r = el.getBoundingClientRect();
    if (r.width && r.right > width + 0.5 && !el.closest("[hidden]")) {
      const parent = el.parentElement && el.parentElement.getBoundingClientRect();
      if (!parent || parent.right <= width + 0.5) out.push((el.id ? "#" + el.id : el.tagName.toLowerCase() + "." + [...el.classList].join(".")) + ` right=${Math.round(r.right)}`);
    }
  }
  return {width, scroll, out: out.slice(0, 12)};
})()
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", default="ocean")
    ap.add_argument("--dark", action="store_true", help="macOS in dark mode")
    ap.add_argument("--width", type=int, default=1240)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--state", action="append", default=[], help=" ".join(ALL) + " or all (repeatable)")
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "shots"))
    ap.add_argument("--prefix", default="")
    ap.add_argument("--scan", action="store_true", help="print text below the contrast limit, as JSON")
    ap.add_argument("--no-cycle", action="store_true", help="skip the one watcher cycle before the dashboard starts")
    ap.add_argument("--update", action="store_true", help="show the header's Update button and auto-update note")
    args = ap.parse_args()
    states = ALL if "all" in args.state else args.state
    if not states and not args.scan:
        states = ["top"]
    bad = [s for s in states if s not in ALL]
    if bad:
        ap.error(f"unknown state(s): {bad}; known: {ALL}")
    if not browser.available():
        sys.exit("Google Chrome not found")
    os.makedirs(args.out, exist_ok=True)
    name = args.prefix + args.theme + ("-dark" if args.dark else "") + (f"-{args.width}" if args.width != 1240 else "")

    box = Sandbox()
    page = None
    written, findings = [], []
    try:
        env = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        installed = box.run(["./install.sh", "--no-app", "--no-wait"], env=env)
        if installed.returncode:
            sys.exit("install failed:\n" + installed.stdout + installed.stderr)
        box.edit_config(lambda c: c.update(title="PR watch"))
        if not args.no_cycle:                             # one watcher cycle: the chip says OK, Recent has lines
            try:
                box.run(["/usr/bin/python3", "bin/pr-watchd.py"], env=env, timeout=90)
            except subprocess.TimeoutExpired:
                print("note: the watcher cycle took over 90 s; going on without it")
        proc, base, token = box.start_server(env=env)
        url = f"{base}/?t={token}&theme={args.theme}"
        page = browser.Browser(box, width=args.width, height=args.height)
        page.dark(args.dark)

        def viewport(height=None):                        # the exact page size, whatever the window adds
            page.call("Emulation.setDeviceMetricsOverride", {"width": args.width, "height": int(height or args.height),
                                                             "deviceScaleFactor": 1, "mobile": False})
        viewport()

        def shot(state, full=False):
            if full:                                      # a window as tall as the page: fixed backgrounds cover it all
                viewport(page.js("document.documentElement.scrollHeight"))
                time.sleep(0.3)
                viewport(page.js("document.documentElement.scrollHeight"))
                time.sleep(0.3)
            data = page.call("Page.captureScreenshot", {"format": "png"}, timeout=60)["data"]
            if full:
                viewport()
            path = os.path.join(args.out, f"{name}-{state}.png")
            with open(path, "wb") as out:
                out.write(base64.b64decode(data))
            written.append(path)

        def scan(state):
            if args.scan:
                for hit in page.js(SCAN_JS) or []:
                    findings.append(dict(hit, state=state))

        def overflow(state):
            found = page.js(OVERFLOW_JS)
            if found:
                print(f"sideways scroll in {state}: page {found['scroll']}px in {found['width']}px; sticking out: {found['out']}")

        def settle():
            time.sleep(0.35)

        def dashboard():
            page.open(url)
            page.wait("document.querySelectorAll('.card').length > 0")
            page.wait("typeof state !== 'undefined' && state && state.watcher")
            if args.update:                               # the 10 s refresh keeps it: renderVersion is wrapped
                page.js("(() => { const plain = renderVersion; renderVersion = function () {"
                        " state.update = Object.assign({localShort: 'abc1234', localDate: new Date().toISOString()},"
                        " state.update, {behind: 3, autoUpdate: true}); plain(); }; renderVersion(); })()")
            settle()

        dashboard()
        overflow("dashboard")
        scan("dashboard")
        if "top" in states:
            shot("top")
        if "full" in states:
            shot("full", full=True)
        if "menu" in states or args.scan:
            page.click("#themeBtn")
            page.wait("!document.getElementById('themeMenu').hidden")
            settle()
            if "menu" in states:
                shot("menu")
            scan("menu")
            page.key("Escape", 27)
        if "header-focus" in states:
            for target in ("versionBtn", "themeBtn", "gearBtn", "coffeeBtn"):
                if not page.js(f"document.getElementById('{target}').getClientRects().length"):
                    continue
                page.js(f"document.getElementById('{target}').focus()")
                page.key("Tab", 9, shift=True)            # out and back in by keyboard: :focus-visible shows
                page.key("Tab", 9)
                settle()
                shot(f"header-focus-{target}")
            page.js("document.activeElement.blur()")
        if "settings" in states or args.scan:
            page.click("#gearBtn")
            page.wait("document.getElementById('settings').classList.contains('open')")
            page.wait("document.querySelectorAll('#cfgForm .field').length > 0")
            settle()
            if "settings" in states:
                shot("settings")
                page.js("document.getElementById('themeRadios').scrollIntoView({block: 'center'})")
                settle()
                shot("settings-theme")
                height = page.js("document.querySelector('#settings .sheet').getBoundingClientRect().height + 90")
                viewport(max(height, args.height))
                settle()
                shot("settings-all")
                viewport()
            scan("settings")
            page.click("#cfgClose")
            page.wait("!document.getElementById('settings').classList.contains('open')")
        if "dialog" in states or "focus" in states or args.scan:
            page.click("#powerBtn")             # Shut down asks first
            page.wait("document.getElementById('dialog').classList.contains('open')")
            settle()
            if "dialog" in states:
                shot("dialog")
            scan("dialog")
            if "focus" in states:
                page.key("Tab", 9)
                settle()
                shot("focus")
            page.key("Escape", 27)
            page.wait("!document.getElementById('dialog').classList.contains('open')")
        if "toast" in states or args.scan:
            page.js("toast('Check done: nothing new since 10:42')")
            settle()
            if "toast" in states:
                shot("toast")
            scan("toast")
            page.js("toast('Action failed: the dashboard did not answer', true)")
            settle()
            if "toast" in states:
                shot("toast-bad")
            scan("toast-bad")
            page.js("document.getElementById('toast').className = 'toast'")
        if "setup" in states or args.scan:
            page.open(f"{base}/setup?t={token}&theme={args.theme}")
            page.wait("typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
            settle()
            overflow("setup")
            steps = page.js("document.querySelectorAll('#stepper [data-step]').length")
            for i in range(steps):
                page.js(f"document.querySelector('#stepper [data-step=\"{i}\"]').click()")
                page.wait(f"document.querySelector('#stepper [data-step=\"{i}\"]').classList.contains('on')")
                time.sleep(0.8)                           # the step may load from the fake gh
                if "setup" in states:
                    shot(f"setup-{i}", full=True)
                scan(f"setup-{i}")
        errors = page.errors()
        if errors:
            print("page errors:", errors)
    finally:
        if page:
            page.close()
        box.close()
    for path in written:
        print(path)
    if args.scan:
        print(json.dumps(findings, indent=1))
        grouped = {}                                      # one line per element and colours, with the states it showed in
        for hit in findings:
            grouped.setdefault((hit["path"], hit["color"], hit["background"]), [hit, []])[1].append(hit["state"])
        for hit, where in grouped.values():
            print(f"{hit['ratio']:5.2f} < {hit['need']}{' (disabled)' if hit['disabled'] else ''}  {hit['path']}  "
                  f"{hit['text']!r}  {hit['color']} on {hit['background']}  in {','.join(where)}")
        print(f"scan: {len(findings)} text(s) below the limit ({sum(1 for f in findings if not f['disabled'])} not disabled)")


if __name__ == "__main__":
    main()
