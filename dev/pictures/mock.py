#!/usr/bin/python3
"""mock.py <folder>: builds and shoots a mockup sheet with the dashboard's real styles, then opens it.

The styles are the page's own, put together as its server does (pagecss.py): the tokens, common.css inside the
page's @layer base, every part's styles; so a mockup of a part looks like the part (a link's colour, a button's height).

<folder> holds body.html (the sheet's markup) and optionally extra.css; writes <folder>/<name>.html and <name>.png
(<name> = the folder's name), the PNG at 144 dpi so Preview shows it at real size. In body.html, %SPIN%, %ROBOT%,
%CHECK% and %POWER% become the page's icons, %CARET% a › that turns when its card has class "open".
Options: --repo DIR (default the clone these tools are in; its dashboard/ is read), --theme springnight, --width 2280,
--height 1100 (CSS px; the shot is 2x), --no-open. Shot by headless Chrome (chrome.py)."""
import argparse
import os
import re
import subprocess

import chrome
import pagecss

# the clone these tools are in: this folder's ../.. (PR_WATCH_REPO names another, a test's own)
REPO = os.environ.get("PR_WATCH_REPO") or os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

CARET = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 3.5 10.5 8 6 12.5"/></svg>'
POWER = ('<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">'
         '<path d="M8 1.8v6"/><path d="M4.6 4a5.2 5.2 0 1 0 6.8 0"/></svg>')
SHEET = """
body { background: #0c0e10 !important; background-image: none !important; padding: 24px; }
.msheet { display: flex; gap: 28px; align-items: flex-start; flex-wrap: wrap; }
.mcol { display: flex; flex-direction: column; gap: 10px; width: 720px; flex: none; }
.mlab { color: #c9cfd1; font-weight: 600; font-size: 14px; }
.mframe { padding: 22px 22px 8px; border-radius: 12px;
  background: radial-gradient(900px 500px at 8% -12%, rgba(109,179,63,.10), transparent 65%), linear-gradient(180deg, #1f2428 0%, #16191c 100%); }
.new .caret { flex: none; color: var(--muted); display: inline-flex; } .new .caret svg { width: 13px; height: 13px; }
.open > .top .caret svg { transform: rotate(90deg); }
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("folder")
    ap.add_argument("--repo", default=REPO)
    ap.add_argument("--theme", default="springnight")
    ap.add_argument("--width", type=int, default=2280)
    ap.add_argument("--height", type=int, default=1100)
    ap.add_argument("--no-open", action="store_true")
    ap.add_argument("--plain", action="store_true", help="only body.html and extra.css: no dashboard styles, no theme")
    a = ap.parse_args()
    folder = os.path.abspath(a.folder)
    name = os.path.basename(folder)
    dash = os.path.join(a.repo, "dashboard")
    index = open(os.path.join(dash, "index.html")).read()
    style = pagecss.style(dash)                                      # as the page: common.css inside its @layer base
    icon = lambda k: re.search(r"  %s: '([^']*)'" % k, index).group(1)
    body = open(os.path.join(folder, "body.html")).read()
    for key, value in (("%SPIN%", icon("spinner")), ("%ROBOT%", icon("robot")), ("%CHECK%", icon("check")),
                       ("%CARET%", CARET), ("%POWER%", POWER)):
        body = body.replace(key, value)
    extra_path = os.path.join(folder, "extra.css")
    extra = open(extra_path).read() if os.path.exists(extra_path) else ""
    html_path, png = os.path.join(folder, name + ".html"), os.path.join(folder, name + ".png")
    css = extra if a.plain else f"{style}\n{SHEET}\n{extra}"
    open(html_path, "w").write(f'<!doctype html><html data-theme="{a.theme}"><head><meta charset="utf-8"><title>{name}</title>'
                               f"<style>{css}</style></head><body>{body}</body></html>")
    chrome.shoot(html_path, png, a.width, a.height)
    print(png)
    if not a.no_open:
        subprocess.run(["open", png])


main()
