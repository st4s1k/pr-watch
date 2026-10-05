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

# Walks every visible element that has its own text, finds what it sits on (the first opaque background below it;
# a gradient counts with each of its colour stops, also a "fill" border-image; see-through layers are blended over it) and returns the ones
# under 4.5:1 (3:1 for large text: 24px, or 18.66px bold).
SCAN_JS = r"""
(() => {
  const parse = c => {
    const m = String(c).match(/rgba?\(([^)]+)\)/); if (!m) return null;
    const p = m[1].split(/[ ,\/]+/).filter(Boolean).map(Number);
    return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1];
  };
  const blend = (top, under) => { const a = top[3];
    return [0, 1, 2].map(i => top[i] * a + under[i] * (1 - a)).concat([1]); };
  const lum = c => { const ch = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2]); };
  const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const hex = c => "#" + c.slice(0, 3).map(v => Math.round(v).toString(16).padStart(2, "0")).join("") + (c[3] < 1 ? `@${c[3].toFixed(2)}` : "");
  const stopsOf = image => {               // colour stops of every gradient but tiny dots (stars)
    if (!image || image === "none") return [];
    const out = []; let depth = 0, start = 0; const parts = [];
    for (let i = 0; i < image.length; i++) {
      if (image[i] === "(") depth++; else if (image[i] === ")") depth--;
      else if (image[i] === "," && depth === 0) { parts.push(image.slice(start, i)); start = i + 1; }
    }
    parts.push(image.slice(start));
    for (const part of parts) {
      if (!/gradient\(/.test(part)) continue;
      const size = part.match(/radial-gradient\(\s*([\d.]+)px\s+([\d.]+)px/);
      if (size && Number(size[1]) < 10) continue;
      for (const m of part.matchAll(/rgba?\([^)]+\)/g)) out.push(parse(m[0]));
    }
    return out;
  };
  const path = el => { const bits = [];
    for (let e = el; e && e !== document.body && bits.length < 6; e = e.parentElement) {
      let s = e.tagName.toLowerCase();
      if (e.id) { s += "#" + e.id; bits.unshift(s); break; }
      if (e.classList.length) s += "." + [...e.classList].slice(0, 2).join(".");
      bits.unshift(s);
    }
    return bits.join(" > "); };
  const backgrounds = el => {              // the possible colours right under el's text
    const layers = [];
    let base = null;
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      const color = parse(s.backgroundColor);
      const stops = stopsOf(s.backgroundImage).concat(/fill/.test(s.borderImageSlice) ? stopsOf(s.borderImageSource) : []);
      const opaqueStops = stops.filter(c => c[3] >= 1);
      if (opaqueStops.length && opaqueStops.length === stops.length) { base = opaqueStops; layers.push({stops: []}); break; }
      if (stops.length) layers.push({stops: stops.filter(c => c[3] > 0)});
      if (opaqueStops.length) { base = opaqueStops.concat(color && color[3] >= 1 ? [color] : []); break; }
      if (color && color[3] >= 1) { base = [color]; break; }
      if (color && color[3] > 0) layers.push({color});
    }
    if (!base) base = [[255, 255, 255, 1]];
    let out = base;
    for (let i = layers.length - 1; i >= 0; i--) {
      const l = layers[i];
      if (l.color) out = out.map(c => blend(l.color, c));
      if (l.stops && l.stops.length) out = out.concat(...l.stops.map(s => out.map(c => blend(s, c))));
    }
    return out;
  };
  const hits = [];
  const els = [...document.querySelectorAll("body *")];
  for (const el of els) {
    if (["SCRIPT", "STYLE", "svg", "path", "circle", "OPTION"].includes(el.tagName)) continue;
    const field = el.matches("input[type=text], input[type=number], input[type=search], input[type=password], textarea") && el.value;
    const text = field ? el.value : [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join("").trim();
    if (!text) continue;
    if (!el.getClientRects().length) continue;
    const s = getComputedStyle(el);
    if (s.visibility === "hidden") continue;
    let opacity = 1;
    for (let e = el; e; e = e.parentElement) opacity *= Number(getComputedStyle(e).opacity);
    if (opacity < 0.05) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const fg = parse(s.color);
    const size = parseFloat(s.fontSize), weight = Number(s.fontWeight) || 400;
    const need = size >= 24 || (size >= 18.66 && weight >= 700) ? 3 : 4.5;
    const disabled = !!el.closest("button:disabled, [aria-disabled=true], .switch.dim, .switch.busy, .presets.busy, body.stale");
    let worst = null;
    for (const bg of backgrounds(el)) {
      const text = blend([fg[0], fg[1], fg[2], fg[3] * opacity], bg);
      const value = ratio(text, bg);
      if (!worst || value < worst.value) worst = {value, bg};
    }
    if (worst && worst.value < need)
      hits.push({path: path(el), text: text.slice(0, 50), color: hex(fg) + (opacity < 1 ? ` x${opacity.toFixed(2)}` : ""),
                 background: hex(worst.bg), ratio: Math.round(worst.value * 100) / 100, need, size, weight, disabled});
  }
  return hits;
})()
"""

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
