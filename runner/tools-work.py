#!/usr/bin/python3
"""tools-work.py: the tools' own queue (work.md) as the tools runner (runner/tools-runner.sh) changes it.

  tools-work.py first <work.md|->                        the first item of its "## Queue (in order)": its bold title
                                                         (one that runs onto its next line read whole); nothing: empty
  tools-work.py done <work.md> <title> <sha> <summary>   the item out of the Queue, at the end of "## Done" with its
                                                         commit and a paragraph of what it did
  tools-work.py park <work.md> <title> <why> <branch>    the item out of the Queue, under "## Waiting for the
                                                         maintainer" (made after the Queue when missing) with why, the
                                                         branch kept for a look ("none": nothing was committed) and its
                                                         own text, to put it back by hand once settled

The item is the Queue's numbered block whose bold title is <title> (its full stop or not). The Queue is renumbered
(runner/queuefile.py). done and park exit 1 when no Queue item has that title; done still writes its Done entry (the
item built is done, wherever its line went meanwhile), park writes nothing."""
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


def first(text):
    """The first Queue item's bold title, or ""."""
    if queuefile.MARK["queue"] not in text:
        return ""
    items = queuefile.read(text, "queue")[2]
    return queuefile.title(items[0]) if items else ""


def take(text, title):
    """(<text> without the Queue item titled <title>, that item's block or None)."""
    if queuefile.MARK["queue"] not in text:
        return text, None
    head, intro, items, tail = queuefile.read(text, "queue")
    found = next((b for b in items if same(queuefile.title(b), title)), None)
    if found is None:
        return text, None
    trail = []                                       # the blank lines that end the list stay at its end
    while items and len(items[-1]) > 1 and not items[-1][-1].strip():
        trail.insert(0, items[-1].pop())
    items = [b for b in items if b is not found]
    if items:
        items[-1] += trail
    return queuefile.write(head, intro, items, tail, "queue"), found


def tag(block):
    """" *(S · bug)*" of an item's block, or ""."""
    m = queuefile.TAG.search(" ".join(block))
    return f" *({m.group(1)} · {m.group(2)})*" if m else ""


def own_text(block):
    """An item's words after its title and tag, on one line."""
    words = " ".join(line.strip() for line in block if line.strip())
    words = re.sub(r"^\d+\. \*\*.+?\*\*", "", words, count=1).strip()
    return queuefile.TAG.sub("", words, count=1).strip()


def entry(words):
    """A bullet of work.md, wrapped as the maintainer writes them."""
    return "\n".join(textwrap.wrap(" ".join(words.split()), WIDTH, subsequent_indent="  ",
                                   break_long_words=False, break_on_hyphens=False))


def add(text, header, bullet):
    """<bullet> at the end of the section <header>; a section missing is made after the Queue (or at the end)."""
    mark = f"## {header}\n"
    if mark not in text:
        at = text.find("\n## ", text.index(queuefile.MARK["queue"]) + 1) if queuefile.MARK["queue"] in text else -1
        if at < 0:
            return text.rstrip("\n") + f"\n\n{mark}\n{bullet}\n"
        return text[:at + 1] + f"{mark}\n{bullet}\n\n" + text[at + 1:]
    start = text.index(mark) + len(mark)
    end = text.find("\n## ", start)
    end = len(text) if end < 0 else end + 1
    kept = text[start:end].rstrip("\n")
    return text[:start] + (kept + "\n" if kept.strip() else "\n") + bullet + "\n" + ("\n" if end < len(text) else "") + text[end:]


def done(text, title, sha, summary):
    rest, block = take(text, title)
    head = f"- **{queuefile.title(block)}**{tag(block)}" if block else f"- **{title}**"
    return add(rest, DONE, entry(f"{head} {sha}: {summary}")), block is not None


def park(text, title, why, branch):
    rest, block = take(text, title)
    if block is None:
        return text, False
    when = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    kept = (f"Its branch: {branch} (git -C ~/Workspace/pr-watch-tools log -p main..{branch})." if branch != "none"
            else "Nothing was committed.")
    words = (f"- **{queuefile.title(block)}**{tag(block)} Parked by the tools runner on {when}: {why.rstrip('.')}. {kept} "
             f"Back into the Queue by hand once settled. The item: {own_text(block)}")
    return add(rest, WAITING, entry(words)), True


def main(args):
    if args[:1] == ["first"] and len(args) == 2:
        print(first(sys.stdin.read() if args[1] == "-" else open(args[1]).read()))
        return
    if not (args[:1] in (["done"], ["park"]) and len(args) == 5):
        sys.exit(__doc__)
    path, title = args[1], args[2]
    with open(path) as f:
        text = f.read()
    new, found = (done if args[0] == "done" else park)(text, title, *args[3:])
    if new != text:
        with open(path, "w") as f:
            f.write(new)
    if not found:
        sys.exit(f"tools-work.py {args[0]}: no Queue item is titled {title!r}")


if __name__ == "__main__":
    main(sys.argv[1:])
