"""The picture word tests' shared parts (test_realwords.py, test_lookmatch.py): made-up readwords and blurboxes in a
temp folder, in place of the Swift tools (SWIFT_TOOLS), so no test reads a picture for real. The made-up reader takes
the picture's lines from lines.json: [{"text", "x", "y", "w", "h"}] in device px, each letter as wide; it finds the
pattern it is given with Python's re, as Swift's would. The made-up blur drops each line it touches, so its words no
longer read (with FAKE_BLUR_KEEPS, none), and writes what it was asked in blurred."""
import json
import os

READER = """#!/usr/bin/python3
import json, os, re, sys
if os.environ.get("FAKE_READ_FAIL"):
    sys.exit("Vision is not there")
pattern = re.compile(sys.stdin.read().strip())
with open(os.path.join(os.environ["FAKE_WORDS"], "read"), "a") as log:
    log.write(sys.argv[1] + "\\n")
path = os.path.join(os.environ["FAKE_WORDS"], "lines.json")
for line in json.load(open(path)) if os.path.isfile(path) else []:
    letter = line["w"] / len(line["text"])
    for m in pattern.finditer(line["text"]):
        print(json.dumps({"word": m.group(0), "x": round(line["x"] + letter * m.start()), "y": line["y"],
                          "w": round(letter * (m.end() - m.start())), "h": line["h"]}))
"""
BLUR = """#!/usr/bin/python3
import json, os, sys
with open(os.path.join(os.environ["FAKE_WORDS"], "blurred"), "a") as log:
    log.write(" ".join(sys.argv[1:]) + "\\n")
if os.environ.get("FAKE_BLUR_KEEPS"):
    sys.exit(0)                                    # a word the blur cannot hide
boxes = [[int(n) for n in given.split(",")] for given in sys.argv[2:]]
path = os.path.join(os.environ["FAKE_WORDS"], "lines.json")
def touched(line, box):
    x, y, w, h = box
    return x < line["x"] + line["w"] and line["x"] < x + w and y < line["y"] + line["h"] and line["y"] < y + h
kept = [line for line in json.load(open(path)) if not any(touched(line, box) for box in boxes)]
json.dump(kept, open(path, "w"))
"""


def fake_tools(folder):
    """The made-up tools in folder/swift; the environment that uses them."""
    tools = os.path.join(folder, "swift")
    os.makedirs(tools, exist_ok=True)
    for name, code in (("readwords", READER), ("blurboxes", BLUR)):
        with open(os.path.join(tools, name), "w") as out:
            out.write(code)
        os.chmod(os.path.join(tools, name), 0o755)
    return {"SWIFT_TOOLS": tools, "FAKE_WORDS": folder}


NAME_LINE = ("Mockup · mock.png", 612, 48)                 # every side-by-side picture has it; the reader reads it


def lines(folder, *rows, name_line=True):
    """The words the picture shows: rows of (text, x, y), 10 px a letter and 20 px high; the mockup's name line too."""
    rows = rows + (NAME_LINE,) if name_line else rows
    with open(os.path.join(folder, "lines.json"), "w") as out:
        json.dump([{"text": text, "x": x, "y": y, "w": 10 * len(text), "h": 20} for text, x, y in rows], out)


def logged(folder, name):
    """What the made-up tools were asked: read (each picture read), blurred (each blur's arguments)."""
    path = os.path.join(folder, name)
    if not os.path.isfile(path):
        return []
    with open(path) as source:
        return source.read().splitlines()
