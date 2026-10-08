#!/usr/bin/python3
"""side-by-side.py <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted mockup, in one
picture, each at its real size with its name above it: "Built" on the left, "Mockup" on the right, each with its file
and its width in CSS px.

A build that changes the look puts this picture in its commit, in tests/looks/ (runner/prompt.md; ship.py refuses
the item without one). The maintainer, 2026-10-08: "the styles don't match ... I like the mockup style it's cleaner,
more modern". A picture at 144 dpi counts as a 2x shot (mock.py, page-shots.py), one at 72 dpi or with no dpi as 1x
(shoot.py); --built-scale 2 or --mockup-scale 2 for a 2x shot with no dpi (some older mockups). Shot by headless
Chrome (chrome.py): no window."""
import argparse
import base64
import html
import os
import struct

import chrome

PNG = b"\x89PNG\r\n\x1a\n"
PAD, GAP, LABEL = 24, 32, 28                 # CSS px: around the pair, between the two, each name's line
LETTER = 8                                   # CSS px: wider than the name's average letter, so it fits on one line
STYLE = """body { margin: 0; background: #0c0e10; color: #c9cfd1; font: 600 14px/20px -apple-system, system-ui, sans-serif; }
.pair { display: flex; gap: %dpx; align-items: flex-start; padding: %dpx; }
figure { margin: 0; flex: none; display: flex; flex-direction: column; gap: 8px; }
figcaption { white-space: nowrap; } img { display: block; }""" % (GAP, PAD)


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


def figure(title, png, scale):
    """One side: its name line, then the picture at its CSS size, the PNG inside the page; as wide as the wider."""
    width, height = size(png, scale)
    name = f"{title} · {os.path.basename(png)} · {width} px wide"
    wide = max(width, len(name) * LETTER)
    source = "data:image/png;base64," + base64.b64encode(read(png)).decode()
    return (f'<figure style="width:{wide}px"><figcaption>{html.escape(name)}</figcaption>'
            f'<img src="{source}" style="width:{width}px;height:{height}px"></figure>'), wide, height


def sheet(built, mockup, built_scale=None, mockup_scale=None):
    """The page and its size in CSS px: (html, width, height)."""
    left, right = figure("Built", built, built_scale), figure("Mockup", mockup, mockup_scale)
    page = (f'<!doctype html><html><head><meta charset="utf-8"><title>side by side</title><style>{STYLE}</style>'
            f'</head><body><div class="pair">{left[0]}{right[0]}</div></body></html>')
    return page, PAD * 2 + GAP + left[1] + right[1], PAD * 2 + LABEL + max(left[2], right[2])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("built", help="the shot of the part as built")
    ap.add_argument("mockup", help="the accepted mockup's picture")
    ap.add_argument("--out", required=True, help="the picture to write, e.g. ../pr-watch-dev/tests/looks/<item>.png")
    ap.add_argument("--built-scale", type=int, help="the built shot's scale, when its dpi does not say it")
    ap.add_argument("--mockup-scale", type=int, help="the mockup's scale, when its dpi does not say it")
    a = ap.parse_args()
    page, width, height = sheet(a.built, a.mockup, a.built_scale, a.mockup_scale)
    out = os.path.abspath(a.out)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    page_path = os.path.join(os.path.dirname(out), f".{os.path.basename(out)}.html")
    try:
        with open(page_path, "w") as written:
            written.write(page)
        chrome.shoot(page_path, out, width, height)
    finally:
        os.remove(page_path)                 # only the picture stays
    print(out)


if __name__ == "__main__":
    main()
