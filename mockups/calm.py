#!/usr/bin/python3
"""Ticket board mockup, calm version: no boxes, one line per subtask, details on demand. API-3654 at 12:52."""
import html, os
W = 95
C = dict(t="#bcbec4", d="#6f737a", f="#4e5157", g="#6aab73", b="#56a8f5", a="#e0b45a", w="#dfe1e5")
def s(text, c="t", bold=False):
    return (f'<span style="color:{C[c]}{";font-weight:700" if bold else ""}">{html.escape(text)}</span>', len(text))
def pad(n): return s(" " * n)
def width(r): return sum(n for _, n in r)
def right(left, rgt):
    return left + [pad(W - width(left) - width(rgt))] + rgt
def cells(done, now, total=6):
    return [s("■" * done, "g"), s("■" * now, "b"), s("■" * (total - done - now), "f")]

L = []
L.append(right([s("API-3654  ", "w", True), s("OrderSettled reports the settle generation", "w", True)],
               [s("12:52  ", "d"), s("[ Close ]", "d")]))
L.append([s("ORD-022 · story · on ", "d"), s("feature/API-4272", "d")])
L.append([])
bar = [s("━" * 33, "g"), s("━" * 12, "b"), s("━" * 6, "a"), s("━" * 26, "f")]
L.append(bar + [s("  7 of 16 done", "t")])
L.append([s("planned ✓  ", "d"), s("1 handed over · 1 in review · 1 blocked", "d")])
L.append([])

def sub(key, title, active, cell, state, sc):
    left = [s(key + "  ", "w", True), s(title.ljust(34), "t"), s("●  " if active else "   ", "b")] + cell
    return left + [s("  " + state, sc)]
L.append(sub("API-4271", "schema field · platform", False, cells(5, 0), "PR #353 · waits merge", "a"))
L.append(sub("API-4272", "publish the field", True, cells(3, 1) [:2] + [s("■", "g"), s("■", "f")], "verify · CI running", "b"))
L.append(sub("API-4273", "tests on the ACs", True, cells(3, 0), "blocked: needs 0.1.60", "a"))
L.append([])
acs = [s("ACs  ", "d"), s("○1 ", "a"), s("◐2 ◐3 ◐4 ◐5 ◐6", "t"), s("   0 of 6 met · 5 tests drafted", "d")]
L.append(acs)
L.append([])
L.append([s("Next   ", "d"), s("full reactor → style pass → stage API-4272", "t")])
L.append([s("Waits  ", "d"), s("#353 merge → 0.1.60 in Nexus → API-4273 pushes", "t")])
L.append([])
L.append([s("[ Details ]  [ WORK.md ]  [ PR #152 ]", "d")])
for r in L:
    assert width(r) <= W, (width(r), "".join(h for h, _ in r))
body = "\n".join("".join(h for h, _ in r) for r in L)

# the same, with API-4272 opened
O = L[:9] + [
 [s("          ✓ branch  ✓ code  ✓ tests  ", "d"), s("⠋ verify", "b"), s("  ✓ hand over  ", "d"), s("○ merged", "f")],
 [s("          PR #152 → API-4270 · CI 402668: 4 ✓, 1 running · 1014 tests green locally", "d")],
 [s("          4 of 5 todo · next: full reactor → style pass → stage", "d")],
] + L[9:]
body2 = "\n".join("".join(h for h, _ in r) for r in O)

page = f"""<!doctype html><meta charset="utf-8"><title>ticket board, calm</title>
<style>
body {{ margin: 0; background: #141517; font: 13px/1.45 "JetBrains Mono", "SF Mono", Menlo, monospace; color: {C['t']}; }}
.wrap {{ display: flex; gap: 28px; padding: 24px; flex-wrap: wrap; }}
.term {{ background: #1e1f22; border-radius: 10px; padding: 16px 18px; box-shadow: 0 10px 40px rgba(0,0,0,.5); }}
.cap {{ font: 600 13px -apple-system, sans-serif; color: #9aa0a6; margin: 0 0 10px 4px; }}
pre {{ margin: 0; font: inherit; white-space: pre; }}
</style>
<div class="wrap">
<div><div class="cap">Calm: one line per subtask (95 columns)</div><div class="term"><pre>{body}</pre></div></div>
<div><div class="cap">A click on API-4272 opens its steps</div><div class="term"><pre>{body2}</pre></div></div>
</div>"""
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "calm.html"), "w").write(page)
print("ok")
