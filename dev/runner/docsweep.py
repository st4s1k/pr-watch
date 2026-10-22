#!/usr/bin/python3
"""docsweep.py: the daily docs sweep's record and its queue items (the maintainer, 2026-10-13: "dont forget a docs sweep
periodically to keep everything up to date, images docs etc"; the session itself: runner/ts/docsweep.ts).

  docsweep.py begin                                  the sweep starts: state/docsweep.json afresh; prints {"from": the
                                                     newest release the last finished sweep saw, "upto": the newest
                                                     now} ('' none); after one that did not finish, its "from" again
  docsweep.py drift <page> <old> <new> <vX.Y.Z>      the session found a page that no longer matches the app: it still
                                                     says <old>; it is <new> since that release
  docsweep.py picture <page> <picture> <vX.Y.Z>      a picture on <page> that shows an old look (both from the repo root)
  docsweep.py queue [--unfinished]                   after the session: one docs item per lane ("Docs sweep: <pages>.",
                                                     S, M over 4 pages), a bullet per page with its drifts and its
                                                     pictures to re-shoot in it; PR Watch's pages through queue-add.py,
                                                     the tools' (dev/) through queue-add.py --lane tools. A page a
                                                     waiting sweep item names (its queue, Waiting for the maintainer)
                                                     is left; when a sweep item of the lane waits in its queue, the
                                                     new pages fold into it: it goes out (its file deleted, or a
                                                     removal file) and the one new item holds both, every Confirmed
                                                     line kept. --unfinished: the session did not end READY,
                                                     so the next sweep starts from this one's "from". Prints what it
                                                     did, in one line for queue.log

A page with a drift lists every picture it shows for re-shooting, each at its size now, with the README-pictures
tooling, never by hand. Pages and pictures are read as they are on PR Watch's origin/main. It changes no page itself.
state/docsweep.json: {"at": ISO, "from", "upto", "finished", "drifts": [{page, old, new, version}], "pictures": [{page,
picture, version}], "queued": [page], "waiting": [page], "failed": [{page, why}]}."""
import datetime
import glob
import json
import os
import re
import struct
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402
import queuedir  # noqa: E402
import queuefile  # noqa: E402
import records  # noqa: E402

RECORD = paths.state("docsweep.json")
EMPTY = {"drifts": [], "pictures": []}
REPO = paths.REPO
QUEUE_ADD = os.path.join(paths.ROOT, "runner", "queue-add.py")
INBOX = os.path.join(paths.ROOT, "inbox")
CONFIRMED = ('Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to '
             'date, images docs etc" (the daily docs sweep queues each page that drifted).')
OURS = (" still says ", " no longer matches the app", " shows an old look")   # the sweep's own titles, after the page
IMAGE = re.compile(r"!\[[^\]]*\]\(\s*<?([^)\s>]+)|<img[^>]*\ssrc=[\"']([^\"']+)")
PICTURE = re.compile(r"\.(png|jpe?g|gif|svg|webp)$", re.I)
RESHOOT = {"queue": "docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh)",
           "tools": "dev/pictures/shoot.py"}


def load():
    return records.load(RECORD, EMPTY)


def on_main(path):
    """The bytes of <path> on PR Watch's origin/main (the clone's own file when git has none there); None: no file."""
    shown = subprocess.run(["git", "-C", REPO, "show", f"origin/main:{path}"], capture_output=True)
    if shown.returncode == 0:
        return shown.stdout
    try:
        with open(os.path.join(REPO, path), "rb") as f:
            return f.read()
    except OSError:
        return None


def newest_release():
    """The newest release tag on PR Watch's main ('' when the clone has none)."""
    for ref in ("origin/main", "HEAD"):
        r = subprocess.run(["git", "-C", REPO, "describe", "--tags", "--abbrev=0", ref], capture_output=True, text=True)
        if r.returncode == 0:
            return r.stdout.strip()
    return ""


def begin():
    last = load()
    releases = {"from": last.get("upto", "") if last.get("finished") else last.get("from", ""), "upto": newest_release()}
    records.save(RECORD, {"at": datetime.datetime.now().isoformat(timespec="seconds"), **releases, "finished": False,
                          "drifts": [], "pictures": [], "queued": [], "waiting": [], "failed": []})
    print(json.dumps(releases))


def tidy(path):
    """A page or picture from the repo root, as the session may have written it: ./README.md, /<repo>/README.md."""
    if os.path.isabs(path):
        path = os.path.relpath(path, REPO)
    return os.path.normpath(path)


def clean(words):
    """Words for a bold title: one line, no star (a "**" would end the bold)."""
    return " ".join(words.replace("*", "").split())


def lane_of(page):
    return "tools" if page.startswith("dev/") else "queue"


def pictures_on(page):
    """The pictures <page> shows that are files on main, from the repo root, in the order it shows them."""
    text = (on_main(page) or b"").decode("utf-8", "replace")
    found = []
    for m in IMAGE.finditer(text):
        link = (m.group(1) or m.group(2)).split("#")[0].split("?")[0]
        if not PICTURE.search(link) or re.match(r"[a-z]+:", link):
            continue
        path = os.path.normpath(os.path.join(os.path.dirname(page), link))
        if path not in found and on_main(path) is not None:
            found.append(path)
    return found


def size_of(picture):
    """"<width> × <height> px" of a PNG on main, or "" when it is not one."""
    head = (on_main(picture) or b"")[:24]
    if head[:8] != b"\x89PNG\r\n\x1a\n" or len(head) < 24:
        return ""
    return "%d × %d px" % struct.unpack(">II", head[16:24])


NEW = "Docs sweep: "
MANY = 4                                               # pages: more is an M


def bullets(page, drifts, pictures, lane):
    """One page's bullet: the page, then each drift and each picture to re-shoot, one level in."""
    lines = [f"- {page}"]
    lines += [f"  - It still says {clean(d['old'])}; it is {clean(d['new'])} since {d['version']}." for d in drifts]
    for p in pictures:
        since = f", its look changed in {p['version']}" if p.get("version") else ""
        size = size_of(p["picture"])
        lines.append(f"  - Re-shoot {p['picture']}{since}: with {RESHOOT[lane]}, at its size"
                     + (f" ({size})" if size else "") + ", never by hand.")
    return lines


def item(pages, day, extra=()):
    """The docs item of one lane's sweep; pages: [(page, its bullet lines)]. S · docs, M over 4 pages. extra: the
    Confirmed lines of a waiting item it replaces that are not ours."""
    names = [p for p, _ in pages]
    lines = [f"**{NEW}{', '.join(names)}.** *({'M' if len(names) > MANY else 'S'} · docs)*",
             f"The docs sweep of {day} found {'this page' if len(names) == 1 else 'these pages'} no longer matching the app."]
    for _, bullet in pages:
        lines += bullet
    lines += ["Change only what drifted; the page's other words stay.", CONFIRMED, *extra]
    return "\n".join(lines) + "\n"


def sweep_pages(text):
    """([(page, its bullet lines)], the Confirmed lines that are not ours) of a waiting docs-sweep item's text, in the
    new form (a bullet per page, its lines one level in) or the old (one page: its title, bullets the page's)."""
    lines = [l.rstrip() for l in text.strip().splitlines()]
    lines = [re.sub(r"^\d+\. ", "", l) if i == 0 else l.strip() if not l.lstrip().startswith("-") else l
             for i, l in enumerate(lines)]
    extra = [l for l in lines if l.startswith("Confirmed:") and not l.startswith(CONFIRMED[:60])]
    title = re.match(queuefile.BOLD, lines[0]).group(1)
    if not title.startswith(NEW):                      # the old form
        page = title.split(" ")[0]
        return [(page, [f"- {page}"] + ["  - " + l.strip()[2:] for l in lines[1:] if l.lstrip().startswith("- ")])], extra
    marks = [l for l in lines[1:] if l.lstrip().startswith("- ")]
    base = min((len(l) - len(l.lstrip()) for l in marks), default=0)    # a Queue item's lines sit 3 in
    pages = []
    for l in marks:
        text = l.strip()[2:]
        if len(l) - len(l.lstrip()) == base:
            pages.append((text, [f"- {text}"]))
        else:
            pages[-1][1].append(f"  - {text}")
    return pages, extra


def is_sweep(title):
    return title.startswith(NEW) or any(o in title for o in OURS)


def pages_of(title):
    """The pages a waiting sweep item's title names."""
    if title.startswith(NEW):
        return [x.strip() for x in title[len(NEW):].rstrip(".").split(", ")]
    return [title.split(" ")[0]]


def tools_work():
    """The tools' work.md as main has it on GitHub (the file here when git has none)."""
    shown = subprocess.run(["git", "-C", paths.ROOT, "show", "origin/main:./work.md"], capture_output=True, text=True)
    if shown.returncode == 0:
        return shown.stdout
    try:
        with open(os.path.join(paths.ROOT, "work.md")) as f:
            return f.read()
    except OSError:
        return ""


def waiting_items(lane, lists=("queue", "waiting")):
    """[(title, text, file path or '')] of <lane>'s runner: the lists asked (its Queue, Waiting for the maintainer) and
    its pending files (the tools': their queue, dev/queue/tools/; the others': the inbox)."""
    if lane == "tools":
        text = tools_work()
        lists = [at for at in lists if at != "queue"]    # the tools' Queue is the folder
        pending = [(queuedir.title_of(t), t, queuedir.path_of("tools", n)) for n, t in queuedir.items("tools")]
    else:
        shown = subprocess.run(["git", "-C", paths.work("dev"), "show", "HEAD:WORK.md"], capture_output=True, text=True)
        text, pending = shown.stdout, []
        for path in sorted(glob.glob(os.path.join(INBOX, "*.item"))):
            with open(path) as f:
                body = f.read()
            m = re.match(r"\s*\*\*(.+?)\*\*", " ".join(body.split()))
            pending.append((m.group(1) if m else "", body, path))
    found = []
    for at in lists:
        if queuefile.MARK[at] in text:
            found += [(queuefile.readable(b), "\n".join(b), "") for b in queuefile.read(text, at)[2]]
    return found + pending


def waiting_titles(lane):
    """The titles <lane>'s runner still has: its Queue, its inbox's pending items and Waiting for the maintainer."""
    return [t for t, _, _ in waiting_items(lane)]


def waiting_sweep(lane):
    """The docs-sweep item <lane> still has in its Queue or its inbox (not Waiting for the maintainer): {title, text,
    path} (path: the inbox file of one not applied yet, '' for one in the list), or None."""
    for title, text, path in waiting_items(lane, ("queue",)):
        if is_sweep(title):
            return {"title": title, "text": text, "path": path}
    return None


def still_queued(page, titles):
    return any(is_sweep(t) and page in pages_of(t) for t in titles)


def put(lane, text):
    """<text> queued in <lane>'s queue: '' when it went in, else why not."""
    name = "docs-sweep"
    os.makedirs(paths.SESSIONS, exist_ok=True)
    path = os.path.join(paths.SESSIONS, name + ".item")
    with open(path, "w") as f:
        f.write(text)
    r = subprocess.run([sys.executable, QUEUE_ADD, name, path, "--force", *(["--lane", "tools"] if lane == "tools" else [])],
                       capture_output=True, text=True)
    return "" if r.returncode == 0 else (r.stderr.strip().splitlines() or [f"queue-add.py exit {r.returncode}"])[-1]


def retire(lane, old):
    """The waiting sweep item <old> goes out, the new one holds it: its file deleted (the tools': on the `queue` branch
    too), or a removal file (its title without the final period) in the inbox. Returns what undoes it."""
    if lane == "tools":
        name = os.path.basename(old["path"])[:-5]
        queuedir.remove("tools", name)
        queuedir.save(f"dropped: {old['title']}")
        return lambda: (queuedir.add("tools", name, old["text"]), queuedir.save(f"added: {old['title']}"))
    if old["path"]:
        os.remove(old["path"])
        return lambda: open(old["path"], "w").write(old["text"])
    path = records.write_new(INBOX, "remove-docs-sweep", ".txt", old["title"].rstrip(".") + "\n")
    return lambda: os.remove(path)


def queue(finished):
    record = load()
    drifts, named = record.get("drifts", []), record.get("pictures", [])
    pages = []
    for e in drifts + named:
        if e["page"] not in pages:
            pages.append(e["page"])
    day = (record.get("at") or datetime.date.today().isoformat())[:10]
    titles = {}
    queued, waiting, failed = [], [], []
    fresh = {}                                         # lane -> [(page, bullet lines)] of this sweep
    for page in pages:
        lane = lane_of(page)
        if lane not in titles:
            titles[lane] = waiting_titles(lane)
        if still_queued(page, titles[lane]):
            waiting.append(page)
            continue
        its = [d for d in drifts if d["page"] == page]
        pictures = []
        for p in [p for p in named if p["page"] == page] + [{"page": page, "picture": p, "version": ""}
                                                            for p in (pictures_on(page) if its else [])]:
            if p["picture"] not in [q["picture"] for q in pictures]:   # every picture of a page that drifted, once
                pictures.append(p)
        fresh.setdefault(lane, []).append((page, bullets(page, its, pictures, lane)))
    for lane, new in fresh.items():
        old = waiting_sweep(lane)                      # one waits: this sweep's pages fold into it
        kept, extra = sweep_pages(old["text"]) if old else ([], [])
        undo = retire(lane, old) if old else None      # first: queue-add counts the place without the old item
        why = put(lane, item(kept + new, day, extra))
        if why and undo:
            undo()                                     # the new one did not go in: the old stays
        for page, _ in new:
            if why:
                failed.append({"page": page, "why": why})
            else:
                queued.append(page)
    record.update(queued=queued, waiting=waiting, failed=failed, finished=finished)
    records.save(RECORD, record)
    print(summary(record))


def summary(r):
    queued, waiting, failed = r.get("queued", []), r.get("waiting", []), r.get("failed", [])
    if not (queued or waiting or failed):
        return "nothing drifted"
    parts = [f"{len(queued)} queued" + (f": {', '.join(queued)}" if queued else "")]
    if waiting:
        parts.append(f"{len(waiting)} already queued: {', '.join(waiting)}")
    if failed:
        parts.append(f"{len(failed)} not queued: " + "; ".join(f"{x['page']} ({x['why']})" for x in failed))
    return " · ".join(parts)


def main(args):
    if args == ["begin"]:
        begin()
    elif args[:1] == ["drift"] and len(args) == 5:
        page = tidy(args[1])
        records.append(RECORD, EMPTY, "drifts", {"page": page, "old": args[2], "new": args[3], "version": args[4]})
        print(f"drift on {page}")
    elif args[:1] == ["picture"] and len(args) == 4:
        page, picture = tidy(args[1]), tidy(args[2])
        records.append(RECORD, EMPTY, "pictures", {"page": page, "picture": picture, "version": args[3]})
        print(f"picture to re-shoot on {page}: {picture}")
    elif args in (["queue"], ["queue", "--unfinished"]):
        queue(finished=len(args) == 1)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
