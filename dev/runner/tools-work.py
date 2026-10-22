#!/usr/bin/python3
"""tools-work.py: the tools' own queue (work.md) as the tools runner (runner/tools-runner.sh) changes it.

  tools-work.py first <work.md|->                        the first item of its "## Queue (in order)": its bold title
                                                         (one that runs onto its next line read whole); nothing: empty
  tools-work.py text <work.md|->                         that item's whole text, title and body, its words on one
                                                         line: what the runner counts its builds by; nothing: empty
  tools-work.py unread <work.md|->                       the first line of its Queue that starts no item it can read
                                                         and belongs to none (not "1. **<title>** ..."); nothing: none
  tools-work.py done <work.md> <title> <sha> <summary> [<item file>]
                                                         the item out of the Queue, at the end of "## Done" with its
                                                         commit and a paragraph of what it did; the title and tag from
                                                         <item file> (dev/queue/tools/) when no Queue item has the title
  tools-work.py park <work.md> <title> <why> <branch> [<item file>]
                                                         the item out of the Queue, under "## Waiting for the
                                                         maintainer" (made after the Queue when missing) with why, the
                                                         branch kept for a look ("none": nothing was committed) and its
                                                         own text, to put it back by hand once settled; the text from
                                                         <item file> (dev/queue/tools/) when no Queue item has the title
  tools-work.py unqueue <work.md>                        the "## Queue (in order)" and its items taken out: the queue is
                                                         the folder dev/queue/tools/ (runner/queuedir.py)

The item is the Queue's numbered block whose bold title is <title> (its full stop or not). The Queue is renumbered
(runner/queuefile.py). done and park exit 1 when no Queue item has that title; done still writes its Done entry (the
item built is done, wherever its line went meanwhile) and exits 0 when work.md has no Queue at all; park writes nothing
unless it has the item's file."""
import datetime
import os
import re
import sys
import textwrap

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

WIDTH = 120                                          # work.md's lines, as the maintainer writes them
DONE, WAITING = "Done", "Waiting for the maintainer"


def same(a, b):
    return a.rstrip(".") == b.rstrip(".")


def first_block(text):
    """The first Queue item it can read, as written, or None."""
    if queuefile.MARK["queue"] not in text:
        return None
    return next(filter(queuefile.readable, queuefile.read(text, "queue")[2]), None)


def first(text):
    """The first Queue item's bold title, or ""."""
    block = first_block(text)
    return queuefile.readable(block) if block else ""


def whole(text):
    """The first Queue item's whole text, its words on one line, or "": an item built in parts keeps its title and
    writes "Part N built" in its text, so the runner counts its builds by this (2026-10-08: the one-look item stopped
    the runner as "no progress" after two parts shipped)."""
    block = first_block(text)
    return " ".join(" ".join(block).split()) if block else ""


def unread(text):
    """The first line of the Queue the runner cannot read as an item, or "": a line not indented that starts no item
    with a bold title (a bullet whose title never closes, "**title**" with no number) or sits in none (2026-10-08: six
    items queued as bullets waited six hours while the runner said "the tools' queue is empty")."""
    if queuefile.MARK["queue"] not in text:
        return ""
    _, intro, items, _ = queuefile.read(text, "queue")
    lines = intro + [line for b in items for line in (b[1:] if queuefile.readable(b) else b)]
    return next(filter(queuefile.outside, lines), "")


def take(text, title):
    """(<text> without the Queue item titled <title>, that item's block or None)."""
    if queuefile.MARK["queue"] not in text:
        return text, None
    head, intro, items, tail = queuefile.read(text, "queue")
    found = next((b for b in items if same(queuefile.readable(b), title)), None)
    if found is None:
        return text, None
    intro, items = queuefile.without(intro, items, found)
    return queuefile.write(head, intro, items, tail, "queue"), found


def tag(block):
    """" *(S · bug)*" of an item's block, or ""."""
    m = queuefile.TAG.search(" ".join(block))
    return f" *({m.group(1)} · {m.group(2)})*" if m else ""


def own_text(block):
    """An item's words after its title and tag, on one line."""
    words = " ".join(line.strip() for line in block if line.strip())
    words = re.sub(r"^(?:\d+\. )?" + queuefile.BOLD, "", words, count=1).strip()
    return queuefile.TAG.sub("", words, count=1).strip()


def entry(words):
    """A bullet of work.md, wrapped as the maintainer writes them."""
    return "\n".join(textwrap.wrap(" ".join(words.split()), WIDTH, subsequent_indent="  ",
                                   break_long_words=False, break_on_hyphens=False))


def add(text, header, bullet):
    """<bullet> at the end of the section <header>; a section missing is made after the Queue (no Queue: before Done, else at
    the end)."""
    mark = f"## {header}\n"
    if mark not in text:
        # a section made after the Queue; the queue is a folder now: before Done
        at = (text.find("\n## ", text.index(queuefile.MARK["queue"]) + 1) if queuefile.MARK["queue"] in text
              else text.find(f"\n## {DONE}\n"))
        if at < 0:
            return text.rstrip("\n") + f"\n\n{mark}\n{bullet}\n"
        return text[:at + 1] + f"{mark}\n{bullet}\n\n" + text[at + 1:]
    start = text.index(mark) + len(mark)
    end = text.find("\n## ", start)
    end = len(text) if end < 0 else end + 1
    kept = text[start:end].rstrip("\n")
    return text[:start] + (kept + "\n" if kept.strip() else "\n") + bullet + "\n" + ("\n" if end < len(text) else "") + text[end:]


def from_file(item_file):
    """An item's block read from its file in the queue folder ("1. " before its bold title, as a Queue item has), or None."""
    if item_file and os.path.exists(item_file):
        with open(item_file) as f:
            return ("1. " + f.read().strip()).split("\n")
    return None


def done(text, title, sha, summary, item_file=""):
    rest, block = take(text, title)
    block = block or from_file(item_file)
    head = f"- **{queuefile.title(block)}**{tag(block)}" if block else f"- **{title}**"
    return add(rest, DONE, entry(f"{head} {sha}: {summary}")), block is not None


def park(text, title, why, branch, item_file=""):
    rest, block = take(text, title)
    if block is None:                                  # the queue is a folder: the item's own file
        rest, block = text, from_file(item_file)
    if block is None:
        return text, False
    when = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    kept = (f"Its branch: {branch} (git log -p origin/main..{branch})." if branch != "none"
            else "Nothing was committed.")
    words = (f"- **{queuefile.title(block)}**{tag(block)} Parked by the tools runner on {when}: {why.rstrip('.')}. {kept} "
             f"Back into the queue (runner/queue-add.py --lane tools) once settled. The item: {own_text(block)}")
    return add(rest, WAITING, entry(words)), True


def unqueue(text):
    """<text> without the Queue section: its header, intro and items, up to the next "## " header."""
    mark = queuefile.MARK["queue"]
    if mark not in text:
        return text
    start = text.index(mark)
    end = text.find("\n## ", start)
    return text[:start] + (text[end + 1:] if end >= 0 else "")


def main(args):
    if args[:1] == ["unqueue"] and len(args) == 2:
        text = open(args[1]).read()
        if unqueue(text) != text:
            with open(args[1], "w") as f:
                f.write(unqueue(text))
        return
    if args[:1] in (["first"], ["text"], ["unread"]) and len(args) == 2:
        text = sys.stdin.read() if args[1] == "-" else open(args[1]).read()
        print({"first": first, "text": whole, "unread": unread}[args[0]](text))
        return
    if not (args[:1] in (["done"], ["park"]) and len(args) in (5, 6)):
        sys.exit(__doc__)
    path, title = args[1], args[2]
    with open(path) as f:
        text = f.read()
    new, found = (done if args[0] == "done" else park)(text, title, *args[3:])
    if new != text:
        with open(path, "w") as f:
            f.write(new)
    if not found and not (args[0] == "done" and queuefile.MARK["queue"] not in text):   # no Queue: the folder has the item
        sys.exit(f"tools-work.py {args[0]}: no Queue item is titled {title!r}")


if __name__ == "__main__":
    main(sys.argv[1:])
