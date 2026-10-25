#!/usr/bin/python3
"""Measures a mockup. Two kinds of argument, mixed freely:

    measure.py <page.html> [--width 1100] [--height 1400] 'FROM=>TO' ... 'GROUP_A<>GROUP_B' ...
    measure.py - 'box:...<>box:...'          (boxes only: no page, no Chrome)
    measure.py --self-test

FROM=>TO  pointer path: the centre-to-centre distance in CSS px, the target's size, Fitts's index of difficulty
          (bits) and whether the target meets WCAG 2.5.8 (24 x 24 CSS px).
A<>B      grouping (Law of proximity): the gap between the two groups divided by the largest gap inside either
          group (each item to its nearest neighbour). It passes at 2 or more.

FROM, TO and a group are a CSS selector, or text:<words> for the visible element whose whole text is <words>, else the
smallest one containing them (for example 'text:criterion 9=>text:Ask ›'). A group's items are its visible children,
or 'SELECTOR >> ITEM_SELECTOR' to pick them (for example '#your-turn >> .card<>#author-turn >> .card').
A group can also be its items' boxes read off a picture: 'box:x,y,w,h;x,y,w,h'. The ratio needs no halving on a
2x PNG.
The page runs in headless Chrome ($CHROME, else the headless shell in ~/.cache), its scripts included. A temporary
copy sits next to the page (so its relative links work) and is removed at the end.
Exit codes: 0 ok · 1 self-test failed · 2 usage · 3 page not found · 4 Chrome gave no result.
"""
import contextlib
import io
import json
import math
import os
import subprocess
import sys
import tempfile

CHROME = os.environ.get("CHROME") or os.path.expanduser("~/.cache/chrome-headless-shell/current")
MIN_RATIO = 2.0

PROBE = r"""<script>window.addEventListener("load", () => setTimeout(() => {
  const find = q => {
    if (!q.startsWith("text:")) return document.querySelector(q);
    const words = q.slice(5).trim(); let best = null;
    for (const el of document.body.querySelectorAll("*")) {
      const r = el.getBoundingClientRect();
      const t = (el.textContent || "").trim();
      if (!r.width || !r.height || !t.includes(words)) continue;
      const exact = t === words;                    // an element whose whole text is the words wins over a sentence
      if (!best || exact > best.exact || exact === best.exact && r.width * r.height < best.r.width * best.r.height)
        best = {el, r, exact};
    }
    return best && best.el;
  };
  const box = el => { const r = el.getBoundingClientRect();
    return {x: r.left + r.width / 2 + scrollX, y: r.top + r.height / 2 + scrollY, w: r.width, h: r.height}; };
  const items = q => { const [g, sub] = q.split(" >> "); const G = find(g.trim()); if (!G) return null;
    return [...(sub ? G.querySelectorAll(sub.trim()) : G.children)].map(e => e.getBoundingClientRect())
      .filter(r => r.width && r.height)
      .map(r => ({l: r.left + scrollX, t: r.top + scrollY, r: r.right + scrollX, b: r.bottom + scrollY})); };
  const pairs = PAIRS.map(([a, b]) => { const A = find(a), B = find(b);
    return {from: a, to: b, missing: [A ? null : a, B ? null : b].filter(Boolean), A: A && box(A), B: B && box(B)}; });
  const groups = Object.fromEntries(GROUPS.map(q => [q, items(q)]));
  const pre = document.createElement("pre"); pre.id = "ux-measure-out";
  const m = ["UX", "MEASURE"].join(""); pre.textContent = m + JSON.stringify({pairs, groups}) + m;
  document.body.appendChild(pre);
}, 300));</script>"""


def edge_gap(a, b):
    """The shortest distance between two boxes' edges; 0 when they touch or overlap."""
    dx = max(0, b["l"] - a["r"], a["l"] - b["r"])
    dy = max(0, b["t"] - a["b"], a["t"] - b["b"])
    return math.hypot(dx, dy)


def union(items):
    return {"l": min(i["l"] for i in items), "t": min(i["t"] for i in items),
            "r": max(i["r"] for i in items), "b": max(i["b"] for i in items)}


def inside_gap(items):
    """The loosest spacing inside a group: the largest gap from an item to its nearest neighbour."""
    if len(items) < 2:
        return None
    return max(min(edge_gap(a, b) for j, b in enumerate(items) if j != i) for i, a in enumerate(items))


def grouping_line(name, a_items, b_items):
    between = edge_gap(union(a_items), union(b_items))
    insides = [g for g in (inside_gap(a_items), inside_gap(b_items)) if g is not None]
    if not insides:
        return f"{name}: between {between:.0f} px; no inside gap: a group needs two items"
    inside = max(insides)
    ratio = between / inside if inside else math.inf
    verdict = f"meets {MIN_RATIO:g} (proximity)" if ratio >= MIN_RATIO else "under 2: the groups read as one"
    return f"{name}: between {between:.0f} px, inside {inside:.0f} px, ratio {ratio:.1f}, {verdict}"


def parse_boxes(spec):
    """'box:x,y,w,h;x,y,w,h' -> item boxes, or None when the spec is malformed."""
    out = []
    for part in spec[4:].split(";"):
        try:
            x, y, w, h = (float(v) for v in part.split(","))
        except ValueError:
            return None
        if w < 0 or h < 0:
            return None
        out.append({"l": x, "t": y, "r": x + w, "b": y + h})
    return out


def run_chrome(page, pairs, groups, width, height):
    html = open(page, encoding="utf-8").read()
    probe = PROBE.replace("PAIRS", json.dumps(pairs)).replace("GROUPS", json.dumps(groups))
    html = html.replace("</body>", probe + "</body>") if "</body>" in html else html + probe
    fd, tmp = tempfile.mkstemp(prefix=".ux-measure-", suffix=".html", dir=os.path.dirname(page))
    profile = tempfile.mkdtemp(prefix="ux-measure-chrome-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(html)
        dom = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--use-mock-keychain", "--password-store=basic",
                              f"--user-data-dir={profile}", f"--window-size={width},{height}",
                              "--virtual-time-budget=5000", "--dump-dom", "file://" + tmp],
                             capture_output=True, text=True, timeout=60).stdout
    finally:
        os.remove(tmp)
        subprocess.run(["rm", "-rf", profile])
    parts = dom.split("UXMEASURE")
    if len(parts) < 3:
        return None
    return json.loads(parts[1].replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))


def main(argv):
    args, pairs, groups, width, height = list(argv), [], [], 1100, 1400
    if not args or args[0] in ("-h", "--help"):
        print(__doc__); return 0 if args else 2
    if args[0] == "--self-test":
        return self_test()
    page = args.pop(0)
    while args:
        a = args.pop(0)
        if a in ("--width", "--height") and args:
            if a == "--width": width = int(args.pop(0))
            else: height = int(args.pop(0))
        elif "<>" in a:
            groups.append([s.strip() for s in a.split("<>", 1)])
        elif "=>" in a:
            pairs.append(a.split("=>", 1))
        else:
            print(f"not a FROM=>TO or A<>B argument: {a}", file=sys.stderr); return 2
    if not pairs and not groups:
        print("give at least one 'FROM=>TO' or 'A<>B'", file=sys.stderr); return 2
    specs = [s for g in groups for s in g]
    for s in specs:
        if s.startswith("box:") and parse_boxes(s) is None:
            print(f"a box is x,y,w,h, items split by ';': {s}", file=sys.stderr); return 2
    page_specs = sorted({s for s in specs if not s.startswith("box:")})
    found = {s: parse_boxes(s) for s in specs if s.startswith("box:")}
    result = {"pairs": [], "groups": {}}
    if pairs or page_specs:
        if page == "-":
            print("'-' (no page) takes only box: groups", file=sys.stderr); return 2
        page = os.path.abspath(page)
        if not os.path.isfile(page):
            print(f"page not found: {page}", file=sys.stderr); return 3
        result = run_chrome(page, pairs, page_specs, width, height)
        if result is None:
            print("Chrome gave no result (page error, or no load event)", file=sys.stderr); return 4
    found.update(result["groups"])
    for row in result["pairs"]:
        if row["missing"]:
            print(f"{row['from']} => {row['to']}: not found: {', '.join(row['missing'])}"); continue
        A, B = row["A"], row["B"]
        d = math.hypot(B["x"] - A["x"], B["y"] - A["y"])
        w = min(B["w"], B["h"])                       # the narrower side is the one the pointer must hit
        fid = math.log2(d / w + 1) if w else float("inf")
        ok = "meets 24 px" if B["w"] >= 24 and B["h"] >= 24 else "under 24 px: check the spacing exception"
        print(f"{row['from']} => {row['to']}: {d:.0f} px, target {B['w']:.0f}x{B['h']:.0f} px, "
              f"ID {fid:.1f} bits, {ok}")
    for a, b in groups:
        name = f"{a} <> {b}"
        missing = [s for s in (a, b) if not found.get(s)]
        if missing:
            print(f"{name}: not found, or no visible items: {', '.join(missing)}"); continue
        print(grouping_line(name, found[a], found[b]))
    return 0


def self_test():
    """Checks the grouping sums on known boxes, then one page through Chrome when Chrome is there."""
    def run(argv):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = main(argv)
        return code, buf.getvalue()

    cards = "box:0,0,100,50;0,58,100,50"                          # two cards 8 px apart, ending at y 108
    cases = [
        (["-", f"{cards}<>box:0,140,100,50;0,198,100,50"], "between 32 px, inside 8 px, ratio 4.0, meets 2"),
        (["-", f"{cards}<>box:0,120,100,50;0,178,100,50"], "between 12 px, inside 8 px, ratio 1.5, under 2"),
        (["-", "box:0,0,100,50<>box:0,80,100,50"], "no inside gap"),
        (["-", "box:0,0,50,50;50,0,50,50<>box:0,70,100,50"], "inside 0 px, ratio inf, meets 2"),
        (["-", "box:0,0,100<>box:0,80,100,50"], None),            # malformed: usage error
    ]
    failed = 0
    for argv, want in cases:
        code, out = run(argv)
        ok = (code == 2) if want is None else (code == 0 and want in out)
        failed += not ok
        print(("ok   " if ok else "FAIL ") + " ".join(argv[1:]) + (f"\n     got: {out.strip()}" if not ok else ""))
    if not os.path.exists(CHROME):
        print(f"Chrome part skipped: no Chrome at {CHROME}")
    else:
        d = tempfile.mkdtemp(prefix="ux-measure-test-")
        page = os.path.join(d, "page.html")
        card = '<div style="height:50px;margin-bottom:8px"></div><div style="height:50px"></div>'
        with open(page, "w", encoding="utf-8") as f:
            f.write(f'<!doctype html><html><body style="margin:0"><section id="a" style="margin-bottom:32px">{card}'
                    f'</section><section id="b">{card}</section>'
                    '<button id="go" style="width:30px;height:30px">Go</button></body></html>')
        try:
            code, out = run([page, "#a<>#b", "#a >> div<>#b >> div", "#a=>text:Go"])
        finally:
            subprocess.run(["rm", "-rf", d])
        ok = code == 0 and out.count("ratio 4.0, meets 2") == 2 and "meets 24 px" in out
        failed += not ok
        print(("ok   " if ok else "FAIL ") + "page through Chrome" + (f"\n     got: {out.strip()}" if not ok else ""))
    print("self-test passed" if not failed else f"self-test: {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
