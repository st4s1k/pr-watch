#!/usr/bin/python3
"""Ticket board mockup v3: aligned columns, disclosure per subtask, details under their own row, one fact per line."""
import html, os
W = 95
C = dict(t="#bcbec4", d="#7a7e85", f="#45484e", g="#6aab73", b="#56a8f5", a="#e0b45a", w="#e6e8eb")
def s(text, c="t", bold=False):
    return (f'<span style="color:{C[c]}{";font-weight:700" if bold else ""}">{html.escape(text)}</span>', len(text))
def width(r): return sum(n for _, n in r)
def right(left, rgt): return left + [s(" " * (W - width(left) - width(rgt)))] + rgt
def label(t, more=""): return [s(t, "d", True)] + ([s("  " + more, "d")] if more else [])

KEY, TITLE, STEPS = 10, 30, 12      # columns: ▸ + key | title | steps | state

def cells(done, now):
    return [s("▰" * done, "g"), s("▰" * now, "b"), s("▱" * (6 - done - now), "f"), s(f" {done}/6 ", "d")]

def row(open_, key, title, active, done, now, state, sc):
    edge = s("▌", "b") if active else s(" ")
    return [edge, s("▾ " if open_ else "▸ ", "d"), s(key.ljust(KEY), "w", True), s(title.ljust(TITLE), "t")] \
        + cells(done, now) + [s("  " + state, sc)]

def build(open4272):
    L = []
    L.append(right([s("API-3654  ", "w", True), s("OrderSettled reports the settle generation", "w", True)],
                   [s("12:52", "d")]))
    L.append([s("ORD-022 · story · 3 subtasks · on feature/API-4272", "d")])
    L.append([])
    L.append([s("━" * 30, "g"), s("━" * 11, "b"), s("━" * 6, "a"), s("━" * 30, "f"), s("   7 of 16 done", "t")])
    L.append([s("■ ", "g"), s("handed over 1   ", "d"), s("■ ", "b"), s("in review 1   ", "d"), s("■ ", "a"),
              s("blocked 1   ", "d"), s("planning ✓", "d")])
    L.append([])
    L.append([s("  ")] + label("SUBTASKS".ljust(KEY + TITLE)) + label("STEPS".ljust(STEPS)) + label("STATE"))
    L.append(row(False, "API-4271", "schema field (platform)", False, 5, 0, "waits merge · PR #353", "a"))
    L.append(row(open4272, "API-4272", "publish the field", True, 3, 1, "verifying · CI running", "b"))
    if open4272:
        ind = " " * (2 + 2 + KEY)
        steps = [("✓", "g", "Branch", "feature/API-4272, from API-4270"),
                 ("✓", "g", "Code", "4 of 5 todo items done"),
                 ("✓", "g", "Tests", "1014 green locally"),
                 ("⠋", "b", "Verify", "CI 402668: 4 passed, 1 running"),
                 ("○", "d", "Hand over", "PR #152 → API-4270, opened 12:40"),
                 ("○", "f", "Merged", "after #150")]
        for m, c, name, what in steps:
            L.append([s(ind), s(m + " ", c), s(name.ljust(11), "t" if c in "gb" else "d"), s(what, "d")])
        L.append([s(ind), s("next  ", "d"), s("full reactor → style pass → stage", "t")])
    L.append(row(False, "API-4273", "tests on the ACs", True, 2, 0, "blocked · needs 0.1.60", "a"))
    L.append([])
    L.append([s("  ")] + label("ACCEPTANCE", "0 of 6 met"))
    L.append([s("  "), s("◐ ", "b"), s("AC 2–6".ljust(8), "t"), s("tests drafted in API-4273".ljust(34), "d")])
    L.append([s("  "), s("○ ", "a"), s("AC 1".ljust(8), "t"), s("schema declares the field".ljust(34), "d"),
              s("needs 0.1.60", "a")])
    L.append([])
    L.append([s("  ")] + label("NEXT ".ljust(7)) + [s("full reactor → style pass → stage API-4272", "t")])
    L.append([s("  ")] + label("WAITS".ljust(7)) + [s("#353 merge → 0.1.60 in Nexus → API-4273 pushes", "t")])
    L.append([])
    L.append([s("  [ WORK.md ]  [ PR #152 ]  [ Channels ]", "d")])
    for r in L:
        assert width(r) <= W, (width(r), "".join(h for h, _ in r))
    return "\n".join("".join(h for h, _ in r) for r in L)

page = f"""<!doctype html><meta charset="utf-8"><title>ticket board v3</title>
<style>
body {{ margin: 0; background: #141517; font: 13px/1.5 "JetBrains Mono", "SF Mono", Menlo, monospace; color: {C['t']}; }}
.wrap {{ display: flex; gap: 28px; padding: 24px; flex-wrap: wrap; align-items: flex-start; }}
.term {{ background: #1e1f22; border-radius: 10px; padding: 16px 18px; box-shadow: 0 10px 40px rgba(0,0,0,.5); }}
.cap {{ font: 600 13px -apple-system, sans-serif; color: #9aa0a6; margin: 0 0 10px 4px; }}
pre {{ margin: 0; font: inherit; white-space: pre; }}
</style>
<div class="wrap">
<div><div class="cap">Collapsed (95 columns)</div><div class="term"><pre>{build(False)}</pre></div></div>
<div><div class="cap">API-4272 opened (▾): its steps under its own row</div><div class="term"><pre>{build(True)}</pre></div></div>
</div>"""
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "calm2.html"), "w").write(page)
print("ok")
