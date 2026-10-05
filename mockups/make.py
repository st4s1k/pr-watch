#!/usr/bin/python3
"""Renders the ticket board mockup as a terminal would draw it (95 columns), with API-3654's live data of 12:52."""
import html, os

W = 95
C = dict(t="#bcbec4", d="#6f737a", g="#6aab73", G="#5f9e5f", b="#56a8f5", a="#e0b45a", r="#f75464", w="#ffffff",
         v="#c77dbb", B="#2e436e", A="#4a3f22", R="#4d2a2c", T="#2b2d30")


def s(text, c="t", bold=False, bg=None):
    style = f"color:{C[c]}" + (";font-weight:700" if bold else "") + (f";background:{C[bg]}" if bg else "")
    return (f'<span style="{style}">{html.escape(text)}</span>', len(text))


def line(*parts):
    return list(parts)


def width(parts):
    return sum(n for _, n in parts)


def boxed(title, rows, color="d"):
    out = []
    top = [s("╭ ", color), s(title, "d", True), s(" " + "─" * (W - 5 - len(title)) + "╮", color)]
    out.append(top)
    for r in rows:
        pad = W - 4 - width(r)
        if pad < 0:
            raise SystemExit(f"row too wide by {-pad}: {''.join(h for h, _ in r)}")
        out.append([s("│ ", color)] + r + [s(" " * pad + " │", color)])
    out.append([s("╰" + "─" * (W - 2) + "╯", color)])
    return out


def bar(n, done, now=0.0, cdone="g", cnow="b"):
    full = int(n * done)
    part = int(n * now)
    return [s("━" * full, cdone), s("━" * part, cnow), s("─" * (n - full - part), "d")]


L = []
L.append([s("◆ ", "b"), s("API-3654", "w", True), s(" · ORD-022  ", "d"),
          s("OrderSettled reports the settle generation", "t", True), s(" " * 14), s("● ", "g"), s("12:52 ", "d"),
          s("[ Close ]", "t")])
L.append([s("  Story · Medium · parent API-2087 · Jira synced 11:50 · repo orders · on ", "d"), s("feature/API-4272", "b")])
L.append([])

# story pipeline: the skill's steps 1-6, once per story
steps = [("✓", "1 Read", "g"), ("✓", "2 Brief", "g"), ("✓", "3 Architecture", "g"), ("✓", "4 Survey", "g"),
         ("✓", "5 Order", "g"), ("✓", "6 WORK.md", "g")]
row = []
for i, (m, n, c) in enumerate(steps):
    row += [s(m + " ", c), s(n, "t")]
    if i < len(steps) - 1:
        row += [s(" ─ ", "G")]
L += boxed("STORY  ticket-workflow steps 1–6", [
    row,
    [s("Subtasks ", "d"), s("1 handed over", "g"), s(" · ", "d"), s("1 in review", "b"), s(" · ", "d"),
     s("1 drafted, blocked", "a"), s(" · 7 of 16 todo items done", "d")],
    [s("█" * 39, "g"), s("█" * 17, "b"), s("█" * 8, "a"), s("░" * 27, "d")],
])
L.append([])

# subtasks: steps 7-11 each, then merge; several can be active in one session
def ladder(marks):
    out = []
    names = ["Branch", "Code", "Tests", "Verify", "Hand over", "Merged"]
    for i, (m, c) in enumerate(marks):
        out += [s(m + " ", c), s(names[i], "t" if c != "d" else "d")]
        if i < 5:
            out += [s(" ─ ", "G" if c == "g" else "d")]
    return out

sub = []
sub.append([s("API-4271 ", "w", True), s("platform ", "d"), s("optional settleGeneration in the schema", "t"),
            s("        ", "t"), s("waits merge", "a")])
sub.append(ladder([("✓", "g"), ("✓", "g"), ("✓", "g"), ("✓", "g"), ("✓", "g"), ("◷", "a")]))
sub.append([s("  PR #353 · all checks ✓ · Apicurio dry-run ✓ · release 0.1.60 on merge · 3 todo", "d")])
sub.append([])
sub.append([s("API-4272 ", "w", True), s("orders   ", "d"), s("publish settleGeneration from the row", "t"),
            s("     ", "t"), s("● active", "b", True), s(" · checked out", "d")])
sub.append(ladder([("✓", "g"), ("✓", "g"), ("✓", "g"), ("⠋", "b"), ("✓", "g"), ("○", "d")]))
sub.append([s("  PR #152 → API-4270 · CI 402668: 4 ✓ 1 running · 1014 tests green locally · 4 of 5 done", "d")])
sub.append([])
sub.append([s("API-4273 ", "w", True), s("orders   ", "d"), s("tests on the ACs", "t"), s(" " * 26, "t"),
            s("● active", "b", True), s(" · draft", "v")])
sub.append(ladder([("◐", "v"), ("✓", "g"), ("✓", "g"), ("○", "d"), ("○", "d"), ("○", "d")]))
sub.append([s("  patch on 4272 · 1023 tests green · ", "d"), s("push after 0.1.60 is in Nexus", "a"), s(" · 0 of 8", "d")])
L += boxed("SUBTASKS  in build order · steps 7–11", sub)
L.append([])

# stack
st = [[s("main ", "d"), s("◀ ", "d"), s("#149", "b"), s(" ✓ approved ", "g"), s("◀ ", "d"), s("#150", "b"),
       s(" ✓ approved ", "g"), s("◀ ", "d"), s("#152", "b"), s(" ⠋ CI ", "b"), s("◀ ", "d"), s("4273", "v"),
       s(" draft", "v")],
      [s("ORD-020 under it: #149 API-4268, #150 API-4270 change the same code", "d")]]
L += boxed("STACK", st)
L.append([])

# ACs
acs = [("AC 1", "schema declares optional integer", "a", "needs 0.1.60"),
       ("AC 2", "first settle → generation 0", "v", "test drafted"),
       ("AC 3", "amend at 1 → republished with 1", "v", "test drafted"),
       ("AC 4", "replay publishes nothing", "v", "test drafted"),
       ("AC 5", "ce_sequence = order version", "v", "test drafted"),
       ("AC 6", "OrderVoided has no field", "v", "test drafted")]
ar = []
for k, what, c, st_ in acs:
    mark = "◐" if c == "v" else "◌"
    ar.append([s(f"{mark} ", c), s(k + "  ", "w", True), s(what.ljust(36), "t"), s(st_, c)])
ar.append([])
ar.append([s("0 met · 5 drafted · 1 waits a release", "d")])
L += boxed("ACCEPTANCE CRITERIA  0 / 6 met", ar)
L.append([])

# waits and channels
wr = [[s("◷ ", "a"), s("#353 merge", "t", True), s(" → 0.1.60 in Nexus → 4273 bumps the pin and pushes", "t")],
      [s("✓ ", "g"), s("No code blocker", "t"), s(" · 0.1.60 installed locally from 4be82f84 (12:17)", "d")],
      [s("✉ ", "b"), s("api-4271-schema", "t", True), s(" orders ⇄ platform · last 12:21 · nothing waiting", "d")]]
L += boxed("WAITING ON", wr)
L.append([])
L.append([s("  In progress: ", "d"), s("PR #152 → feature/API-4270, 637f1c83; CI run 402668 started by hand", "t")])
L.append([s("  [ Open WORK.md ]  [ Open PR #152 ]  [ Channels ]", "b")])

for row in L:
    if width(row) > W:
        raise SystemExit(f"too wide ({width(row)}): {''.join(h for h, _ in row)}")

body = "\n".join("".join(h for h, _ in r) for r in L)
page = f"""<!doctype html><meta charset="utf-8"><title>ticket board mockup</title>
<style>
body {{ margin: 0; background: #141517; font: 13px/1.3 "JetBrains Mono", "SF Mono", Menlo, monospace; color: {C['t']}; }}
.wrap {{ display: flex; gap: 0; padding: 24px; }}
.term {{ background: #1e1f22; border-radius: 10px; padding: 14px 16px; box-shadow: 0 10px 40px rgba(0,0,0,.5); }}
.cap {{ font: 600 13px -apple-system, sans-serif; color: #9aa0a6; margin: 0 0 10px 4px; }}
pre {{ margin: 0; font: inherit; white-space: pre; }}
</style>
<div class="wrap"><div><div class="cap">Ticket board · the pane at 95 columns · API-3654 live data 12:52 (colours as the terminal draws them)</div>
<div class="term"><pre>{body}</pre></div></div></div>"""
here = os.path.dirname(os.path.abspath(__file__))
open(os.path.join(here, "ticketboard.html"), "w").write(page)
print("ok")
