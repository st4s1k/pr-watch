"""The real words a picture still shows. It reads the picture's words (readwords.swift: the Mac's own text reading,
headless) and finds a team's ticket key (XYZ-4672; the gallery's API- and ABC- keys aside) and each real word
neutral.py swaps: the word lists', PR Watch's config's, and the logins and names in its authors.json. PR Watch's
tracked files keep no real names, and a picture's words count: found 2026-10-13, redrawn tests/looks/ pictures kept a
teammate's login in a mockup half, and real data in 11 built halves. side-by-side.py refuses a picture that shows one,
or blurs the built half's (--blur-built); ship.py checks a build's tests/looks/ pictures (runner/namecheck.py)."""
import json
import re

import neutral
import swifttool

CAPTION = r"(?<![A-Za-z])Mockup\s*[·•∙]"       # side-by-side.py's name line over the mockup, where that half starts
BUILT, MOCKUP, WHOLE = "the built half", "the mockup half", "the picture"
UNREAD = """its name line "Mockup · …" did not read, so its other words may not have either"""
ROUNDS = 3                                     # a blur can make the word beside it read as another (API-12 as APT-12)
Failed = swifttool.Failed


def pattern(pairs):
    """One regular expression for the real words and the mockup's name line, read alike by Python and Swift (ICU)."""
    kept = "|".join(sorted(neutral.KEPT))
    found = [rf"(?<![\w-])(?!(?:{kept})-)[A-Z][A-Z0-9]{{1,9}}-\d+(?!\w)"]   # a key neutral.swap swaps
    reals = sorted({real.lower() for real, made in pairs if real.lower() != made.lower()}, key=lambda w: (-len(w), w))
    if reals:                                  # a word neutral.swap swaps, in any case, whole
        found.append(r"(?i:(?<![A-Za-z0-9])(?:" + "|".join(re.escape(word) for word in reals) + r")(?![A-Za-z0-9]))")
    return "|".join(found + [CAPTION])


def is_caption(word):
    return re.fullmatch(CAPTION, word["word"]) is not None


def half(word, edge):
    """The half a word is in, by its middle: the built one left of the edge; with no edge, the whole picture."""
    if edge is None:
        return WHOLE
    return BUILT if word["x"] + word["w"] / 2 < edge else MOCKUP


def box(word, edge):
    """The word's box for blurboxes.swift, cut at the edge: the mockup half stays as drawn."""
    return f'{word["x"]},{word["y"]},{max(1, min(word["w"], int(edge - word["x"])))},{word["h"]}'


def read(png, pairs, edge):
    """The real words the picture shows, from the top, and the edge: the one given, which needs the mockup's name line
    to read (else Failed), or that line's left, the top one; None when the picture has none."""
    found = [json.loads(line) for line in swifttool.run("readwords", png, given=pattern(pairs)).splitlines()
             if line.strip()]
    captions = sorted((word["y"], word["x"]) for word in found if is_caption(word))
    if edge is not None and not captions:
        raise Failed(UNREAD)
    edge = edge if edge is not None else captions[0][1] if captions else None
    return sorted((word for word in found if not is_caption(word)), key=lambda word: (word["y"], word["x"])), edge


def check(png, pairs, edge=None, blur=False):
    """The real words the picture shows: [(word, half)], each once, from the top. edge: where the mockup half starts,
    in device px, for a picture side-by-side.py has just drawn: its name line ("Mockup · …") must read, else the
    reading failed (Failed). With no edge, the name line's left; a picture with none is one part (a shot from before
    the build) and is read whole. blur: the built half's words are blurred, and the picture read again, until none
    is left, at most ROUNDS times."""
    words, edge = read(png, pairs, edge)
    for _ in range(ROUNDS if blur and edge is not None else 0):
        built = [word for word in words if half(word, edge) == BUILT]
        if not built:
            break
        swifttool.run("blurboxes", png, *(box(word, edge) for word in built))
        words, edge = read(png, pairs, edge)
    shown = {}
    for word in words:                         # a word read in two tiles is named once
        shown.setdefault((word["word"].lower(), half(word, edge)), word["word"])
    return [(word, where) for (_, where), word in shown.items()]


def said(shown, picture):
    """What a refusal says: the picture, then each real word and its half."""
    return f"{picture} still shows real words, and PR Watch's tracked files keep none:\n" + \
        "\n".join(f"  {word}, in {where}" for word, where in shown)
