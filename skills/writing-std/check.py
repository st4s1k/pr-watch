#!/usr/bin/env python3
"""The writing-std check: each sentence over 25 words, and the text's reading grade.

usage: check.py <file> [more files]

A sentence ends at a full stop, a question mark or an exclamation mark, and at a blank line, a heading, a list item
or a table cell; a colon or a semicolon does not end it. Front matter, HTML comments, code blocks, block quotes and
URLs are skipped; a name in backticks and a quote count as one word each. The grade is Flesch-Kincaid's: the school
years a reader needs. Aim for 8 or under. It exits 1 while a sentence is over 25 words, 2 when a file cannot be read.
"""
import re
import sys

USAGE = "usage: check.py <file> [more files]"
LIMIT = 25                                                      # words in a sentence (rule 2)
AIM = 8                                                         # reading grade
FENCE = re.compile(r"^\s*(`{3,}|~{3,})")
ITEM = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+")                  # a list item's marker
ABBREVIATION = re.compile(r"\b(?:[eE]\.g|[iI]\.e|vs|cf)\.|\betc\.(?=,|\s+[a-z(])")   # "etc." may end a sentence
CODE = re.compile(r"`+[^`]*`+")
LINK = re.compile(r"!?\[([^\]]*)\]\([^)]*\)")                   # [words](url): the words stay
URL = re.compile(r"https?://[^\s<>()\[\]]*[^\s<>()\[\].,;:!?'\"]")
QUOTE = re.compile(r"\"[^\"]*\"|“[^”]*”")
END = re.compile(r"[.!?]+[\"'”’)\]*_]*(?=\s|$)")
WORD = re.compile(r"[^\W_]+(?:(?:['’-]|(?<=\d)[.,:](?=\d))[^\W_]+)*")   # v1.10.2, 10:30 and 1,000 are one word
STAND_IN = re.compile(r"q\d+q")                                 # a word that stands for a name in backticks or a quote


def closes(opened, stripped):
    """Whether this line ends what `opened` started: the front matter, a comment, or a fence (as long, or longer)."""
    if opened in ("---", "-->"):
        return stripped == "---" if opened == "---" else "-->" in stripped
    return re.fullmatch(re.escape(opened[0]) + "{%d,}" % len(opened), stripped) is not None


def blocks(text):
    """(line, text) of each run of prose: a paragraph, a list item, a heading or a table cell, with its line breaks."""
    lines, out, start, buffer = text.split("\n"), [], 0, []
    has_front_matter = lines[0].strip() == "---" and any(line.strip() == "---" for line in lines[1:])
    opened = "---" if has_front_matter else None

    def flush():
        if buffer:
            out.append((start, "\n".join(buffer)))
            buffer.clear()

    for number, line in enumerate(lines, 1):
        stripped = line.strip()
        if opened:
            if number > 1 and closes(opened, stripped):
                opened = None
            continue
        fence = FENCE.match(line)
        if fence or stripped.startswith("<!--"):
            flush()
            opened = fence.group(1) if fence else None if "-->" in stripped else "-->"
            continue
        if not stripped or stripped.startswith(">"):
            flush()
            continue
        if stripped.startswith("|"):
            flush()
            out.extend((number, cell) for cell in stripped.strip("|").split("|") if not re.fullmatch(r"[\s:-]*", cell))
            continue
        if stripped.startswith("#"):
            flush()
            out.append((number, stripped.lstrip("#")))
            continue
        if ITEM.match(line):
            flush()
            start, line = number, ITEM.sub("", line)
        elif not buffer:
            start = number
        buffer.append(line)
    flush()
    return out


def keep_lines(text, pattern, replace):
    """`pattern` replaced, each match's line breaks kept so the lines after it keep their numbers."""
    def one(match):
        new = replace(match)
        return new + "\n" * (match.group().count("\n") - new.count("\n"))
    return pattern.sub(one, text)


def plain(text):
    """A block as the reader reads it, and what each stand-in word stands for: a name in backticks and a quote are
    one word each, a link is its words, a URL is nothing."""
    shown = {}

    def stand_in(match, end=""):
        word, original = f"q{len(shown)}q", match.group().replace("\n", " ")
        shown[word] = STAND_IN.sub(lambda inner: shown.get(inner.group(), inner.group()), original)
        return word + end

    text = keep_lines(text, CODE, stand_in)
    text = keep_lines(text, LINK, lambda m: m.group(1))
    text = URL.sub("", text)
    text = keep_lines(text, QUOTE, lambda m: stand_in(m, "." if re.search(r"[.!?][\"”]$", m.group()) else ""))
    return ABBREVIATION.sub(lambda m: m.group().replace(".", ""), text), shown


def sentences(text):
    """(line, words) of each sentence in the text, in order; a stand-in word is shown as the text it stands for."""
    found = []
    for line, block in blocks(text.lstrip("﻿")):
        (block, shown), at = plain(block), 0
        for piece in [*(m.end() for m in END.finditer(block)), len(block)]:
            sentence = block[at:piece]
            words = [shown.get(word, word) for word in WORD.findall(sentence)]
            if words:
                found.append((line + block.count("\n", 0, at + WORD.search(sentence).start()), words))
            at = piece
    return found


def syllables(word):
    """A word's syllables, counted the usual way: groups of vowels, less a silent e at the end. A name in backticks
    or a quote counts as one."""
    if word[:1] in "`\"“":
        return 1
    word = re.sub(r"[^a-z]", "", word.lower())
    count = len(re.findall(r"[aeiouy]+", word))
    base = word[:-1] if word.endswith("es") and not re.search(r"(s|x|z|ch|sh|c|g)es$", word) else word
    if base.endswith("ed") and not re.search(r"([td]|[^aeiouy]l)ed$", base) and count > 1:
        count -= 1
    elif base.endswith("e") and not base.endswith("ee") and not re.search(r"[^aeiouy]le$", base) and count > 1:
        count -= 1
    return max(1, count)


def grade(found):
    """Flesch-Kincaid grade of these sentences, or None when there are no words."""
    words = [word for _, sentence in found for word in sentence]
    if not words:
        return None
    return 0.39 * len(words) / len(found) + 11.8 * sum(map(syllables, words)) / len(words) - 15.59


def long_sentences(found, limit=LIMIT):
    """(line, words) of each sentence over the limit."""
    return [(line, words) for line, words in found if len(words) > limit]


def report(path, text):
    """The lines check.py prints for one file, and whether a sentence is too long."""
    found = sentences(text)
    long = long_sentences(found)
    lines = [f"{path}:{line}: {len(words)} words, starting {' '.join(words[:8])} …" for line, words in long]
    level = grade(found)
    count = f"{len(long)} sentence{'s' if len(long) != 1 else ''} over {LIMIT} words" if long else \
        f"no sentence over {LIMIT} words"
    lines.append(f"{path}: {count}. " + (f"Reading grade {level:.1f} (aim for {AIM} or under)."
                                          if level is not None else "No words to grade."))
    return lines, bool(long)


def main(paths):
    if not paths:
        print(USAGE, file=sys.stderr)
        return 2
    status = 0
    for path in paths:
        try:
            with open(path, encoding="utf-8", errors="replace") as source:
                text = source.read()
        except OSError as error:
            print(f"check.py: cannot read {path} ({error.strerror}). Give the path of a text file.", file=sys.stderr)
            status = 2
            continue
        lines, long = report(path, text)
        print("\n".join(lines))
        status = max(status, 1 if long else 0)
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
