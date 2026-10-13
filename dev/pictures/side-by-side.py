#!/usr/bin/python3
"""side-by-side.py <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted mockup, in one
picture, each at its real size with its name above it: "Built" on the left, "Mockup" on the right, each with its file
and its width in CSS px.

A build that changes the look puts this picture in its commit, in tests/looks/ (runner/prompt.md; ship.py refuses
the item without one). The maintainer, 2026-10-08: "the styles don't match ... I like the mockup style it's cleaner,
more modern". A picture at 144 dpi counts as a 2x shot (mock.py, page-shots.py), one at 72 dpi or with no dpi as 1x
(shoot.py); --built-scale 2 or --mockup-scale 2 for a 2x shot with no dpi (some older mockups). Shot by headless
Chrome (chrome.py): no window.

The mockup is drawn again from its page with neutral names (neutral.py): tests/looks/ is in PR Watch's tracked files,
and those keep no real names (found 2026-10-13). Its page is the .html beside the picture (mock.py writes both), or
--mockup-page. Give the whole accepted picture; --mockup-clip X,Y,W,H shows a part of it (CSS px). A picture with
no page is refused, unless --as-drawn: you read every word in it and none is a real name.
--redraw W: the first picture is an earlier side-by-side picture. Its built half stays as it is, cut as its name line
"Built · <file> · W px wide" says (--built-name <file> when it is not built.png); the mockup half is drawn again (for
the pictures made before neutral names).
The finished picture's words are read (realwords.py: Vision, headless) and it is refused while either half shows a
real word: a team's ticket key, a word of the word lists or the config, a login or name in PR Watch's authors.json;
each is named with its half (found 2026-10-13: 11 built halves shot from real data). --blur-built blurs the built
half's instead, as neutral.py blurs a screenshot. The picture is written only once it is shot and checked: a failed
run keeps the old one."""
import argparse
import base64
import html
import os
import re
import struct
import urllib.parse

import chrome
import neutral
import realwords

PNG = b"\x89PNG\r\n\x1a\n"
PAD, GAP, LABEL = 24, 32, 28                 # CSS px: around the pair, between the two, each name's line
LETTER = 8                                   # CSS px: wider than the name's average letter, so it fits on one line
STYLE = """body { margin: 0; background: #0c0e10; color: #c9cfd1; font: 600 14px/20px -apple-system, system-ui, sans-serif; }
.pair { display: flex; gap: %dpx; align-items: flex-start; padding: %dpx; }
figure { margin: 0; flex: none; display: flex; flex-direction: column; gap: 8px; }
figcaption { white-space: nowrap; } img { display: block; }""" % (GAP, PAD)
NO_PAGE = """side-by-side.py: {mockup} has no page beside it ({page}), so its names cannot be made neutral, and PR Watch
keeps no real names in its tracked files. Give the page it was shot from: --mockup-page
mockups/<folder>/<folder>.html. Or, once you have read every word in the picture and none is a real name (a ticket
key other than API- or ABC-, a person, the company, a repo): --as-drawn."""
REAL = """side-by-side.py: {said}
A word in the built half: shoot the part from the gallery's data, or --blur-built blurs it. A word in the mockup half:
put it in pictures/neutral-words.local.txt ("real = neutral"), so it is swapped. Nothing was written."""


def read(png):
    with open(png, "rb") as picture:
        return picture.read()


def size(png, scale=None):
    """(width, height) in CSS px: the PNG's pixels over its scale, the one given, else 2 at 144 dpi and 1 with no dpi
    (its pHYs chunk)."""
    data = read(png)
    if data[:8] != PNG:
        raise SystemExit(f"{png}: not a PNG")
    width, height = struct.unpack(">II", data[16:24])
    at = 8
    while not scale and at + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        if kind == b"pHYs":
            per_metre, _, unit = struct.unpack(">IIB", data[at + 8:at + 17])
            scale = max(1, round(per_metre * 0.0254 / 72)) if unit == 1 else 1   # unit 1: pixels per metre
        if kind in (b"pHYs", b"IDAT"):       # pHYs comes before the image data, or not at all
            break
        at += 12 + length
    return round(width / (scale or 1)), round(height / (scale or 1))


def shown(png, width, height, part):
    """The picture at its CSS size, the PNG inside the page; only part (x, y, w, h) of it when given."""
    picture = (f'<img src="data:image/png;base64,{base64.b64encode(read(png)).decode()}" '
               f'style="width:{width}px;height:{height}px')
    if not part:
        return picture + '">'
    x, y, w, h = part
    return f'<div style="width:{w}px;height:{h}px;overflow:hidden">{picture};margin:-{y}px 0 0 -{x}px"></div>'


def side_width(name, width):
    """A side's width: its picture's, or its name line's when that is wider."""
    return max(width, len(name) * LETTER)


def figure(title, png, scale=None, named=None, clip=None, note="", pairs=()):
    """One side: its name line (the file named, png's by default, with neutral names), then the picture or its clip;
    as wide as the wider. (html, width, height), the height with the name line."""
    width, height = size(png, scale)
    x, y, w, h = clip or (0, 0, width, height)
    if min(x, y) < 0 or min(w, h) <= 0 or x + w > width or y + h > height:
        raise SystemExit(f"--mockup-clip {x},{y},{w},{h} is not inside the mockup ({width} x {height} px)")
    name = f"{title} · {neutral.swap(os.path.basename(named or png), pairs)} · {w} px wide{note}"
    wide = side_width(name, w)
    return (f'<figure style="width:{wide}px"><figcaption>{html.escape(name)}</figcaption>'
            f'{shown(png, width, height, clip)}</figure>'), wide, LABEL + h


def kept(png, width, built_name):
    """The built half of an earlier side-by-side picture as it is: its name line and its shot, as wide as figure() drew
    them."""
    full, high = size(png)
    wide = side_width(f"Built · {built_name} · {width} px wide", width)
    if width <= 0 or PAD + wide > full:
        raise SystemExit(f"--redraw {width}: {os.path.basename(png)} is {full} px wide")
    return f'<figure style="width:{wide}px">{shown(png, full, high, (PAD, PAD, wide, high - 2 * PAD))}</figure>', \
        wide, high - 2 * PAD


def sheet(left, right):
    """The page and its size in CSS px: (html, width, height)."""
    page = (f'<!doctype html><html><head><meta charset="utf-8"><title>side by side</title><style>{STYLE}</style>'
            f'</head><body><div class="pair">{left[0]}{right[0]}</div></body></html>')
    return page, PAD * 2 + GAP + left[1] + right[1], PAD * 2 + max(left[2], right[2])


def neutral_copy(mockup, page, scale, pairs, shot):
    """Shoots the mockup's page again into shot, at the mockup's size, with neutral names (neutral.py)."""
    width, height = size(mockup, scale)
    with open(page, errors="replace") as source:
        text = neutral.page(source.read(), pairs)
    base = f'<base href="file://{urllib.parse.quote(os.path.dirname(os.path.abspath(page)))}/">'   # its own files
    text, found = re.subn(r"<head\b[^>]*>", lambda m: m.group(0) + base, text, count=1, flags=re.I)
    with open(shot + ".html", "w") as written:
        written.write(text if found else base + text)
    chrome.shoot(shot + ".html", shot, width, height)


def checked(png, built_width, width, pairs, blur):
    """Stops the run while the shot picture shows a real word; blur: the built half's are blurred first. The halves
    meet halfway across the gap, in the picture's device px."""
    edge = (PAD + built_width + GAP / 2) * size(png, 1)[0] / width
    try:
        shown = realwords.check(png, pairs, edge, blur)
    except realwords.Failed as e:
        raise SystemExit(f"side-by-side.py: the picture's words could not be read, so real names cannot be ruled "
                         f"out: {e}. Nothing was written.")
    if shown:
        raise SystemExit(REAL.format(said=realwords.said(shown, "The picture")))


def clip_of(text):
    if not text:
        return None
    parts = text.split(",")
    if len(parts) != 4 or not all(re.fullmatch(r"\d+", part.strip()) for part in parts):
        raise SystemExit(f"--mockup-clip {text}: give X,Y,W,H in CSS px, e.g. 0,60,750,1400")
    return tuple(int(part) for part in parts)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("built", help="the shot of the part as built; with --redraw, the earlier side-by-side picture")
    ap.add_argument("mockup", help="the accepted mockup's picture, whole")
    ap.add_argument("--out", required=True, help="the picture to write, e.g. ../pr-watch-work/dev/tests/looks/<item>.png")
    ap.add_argument("--built-scale", type=int, help="the built shot's scale, when its dpi does not say it")
    ap.add_argument("--mockup-scale", type=int, help="the mockup's scale, when its dpi does not say it")
    ap.add_argument("--mockup-page", help="the page the mockup was shot from, when it is not beside the picture")
    ap.add_argument("--mockup-clip", help="X,Y,W,H in CSS px: the part of the mockup to show")
    ap.add_argument("--as-drawn", action="store_true", help="the mockup as it is: every word read, no real name")
    ap.add_argument("--redraw", type=int, metavar="W", help="keep the built half (W px wide) of the first picture")
    ap.add_argument("--built-name", default="built.png", help="with --redraw: the file its built half's name names")
    ap.add_argument("--blur-built", action="store_true", help="blur the real words the built half shows")
    ap.add_argument("--config", default=neutral.CONFIG, help="PR Watch's config, for its real words")
    a = ap.parse_args()
    clip = clip_of(a.mockup_clip)
    for picture in (a.built, a.mockup):      # both PNGs, before anything is written
        size(picture)
    page = a.mockup_page or os.path.splitext(a.mockup)[0] + ".html"
    if not a.as_drawn and not os.path.isfile(page):
        raise SystemExit(NO_PAGE.format(mockup=a.mockup, page=os.path.basename(page)) if not a.mockup_page
                         else f"side-by-side.py: --mockup-page {page}: no such file")
    out = os.path.abspath(a.out)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    temp = os.path.join(os.path.dirname(out), f".{os.path.basename(out)}")
    pairs = neutral.pairs(a.config)
    try:
        if a.as_drawn:
            right = figure("Mockup", a.mockup, a.mockup_scale, clip=clip, pairs=pairs)
        else:
            neutral_copy(a.mockup, page, a.mockup_scale, pairs, temp + ".mockup.png")
            right = figure("Mockup", temp + ".mockup.png", named=a.mockup, clip=clip, note=" · names made neutral",
                           pairs=pairs)
        left = (kept(a.built, a.redraw, a.built_name) if a.redraw
                else figure("Built", a.built, a.built_scale, pairs=pairs))
        sheet_page, width, height = sheet(left, right)
        with open(temp + ".html", "w") as written:
            written.write(sheet_page)
        chrome.shoot(temp + ".html", temp + ".png", width, height)
        checked(temp + ".png", left[1], width, pairs, a.blur_built)
        os.replace(temp + ".png", out)       # only now: with --redraw, out is the picture read
    finally:
        for made in (temp + ".html", temp + ".png", temp + ".png.blur.png", temp + ".mockup.png",
                     temp + ".mockup.png.html"):
            if os.path.exists(made):
                os.remove(made)              # only the picture stays
    print(out)


if __name__ == "__main__":
    main()
