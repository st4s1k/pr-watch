#!/usr/bin/python3
"""docsweep.py: the daily docs sweep's record and its queue items (the maintainer, 2026-10-13: "dont forget a docs sweep
periodically to keep everything up to date, images docs etc"; the session itself: runner/ts/docsweep.ts).

  docsweep.py begin                                  the sweep starts: state/docsweep.json afresh; prints {"from": the
                                                     newest release the last finished sweep saw, "upto": the newest
                                                     now} ('' none); after one that did not finish, its "from" again
  docsweep.py drift <page> <old> <new> <vX.Y.Z>      the session found a page that no longer matches the app: it still
                                                     says <old>; it is <new> since that release
  docsweep.py picture <page> <picture> <vX.Y.Z>      a picture on <page> that shows an old look (both from the repo root)
  docsweep.py queue [--unfinished]                   after the session: one S · docs item per page that drifted, its
                                                     drifts and its pictures to re-shoot in it; PR Watch's pages through
                                                     queue-add.py, the tools' (dev/) through inbox/tools/. A page whose
                                                     sweep item still waits (its queue, its inbox, Waiting for the
                                                     maintainer) is left. --unfinished: the session did not end READY,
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
import groom  # noqa: E402   the tools' work.md on main
import paths  # noqa: E402
import queuefile  # noqa: E402
import records  # noqa: E402

RECORD = paths.state("docsweep.json")
EMPTY = {"drifts": [], "pictures": []}
REPO = paths.REPO
QUEUE_ADD = os.path.join(paths.ROOT, "runner", "queue-add.py")
TOOLS_INBOX = os.path.join(paths.ROOT, "inbox", "tools")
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


def item(page, drifts, pictures, day):
    """The S · docs item of one page: its title, then each drift and each picture to re-shoot."""
    lane = lane_of(page)
    places = len(drifts) + (len(pictures) if not drifts else 0)
    if len(drifts) == 1:
        d = drifts[0]
        title = f"{page} still says {clean(d['old'])}; it is {clean(d['new'])} since {d['version']}."
    elif places > 1:
        title = f"{page} no longer matches the app in {places} places."
    else:
        title = f"{page} shows an old look in {os.path.basename(pictures[0]['picture'])}."
    lines = [f"**{title}** *(S · docs)*", f"The docs sweep of {day} found {page} no longer matches the app."]
    lines += [f"- It still says {clean(d['old'])}; it is {clean(d['new'])} since {d['version']}." for d in drifts]
    for p in pictures:
        since = f", its look changed in {p['version']}" if p.get("version") else ""
        size = size_of(p["picture"])
        lines.append(f"- Re-shoot {p['picture']}{since}: with {RESHOOT[lane]}, at its size"
                     + (f" ({size})" if size else "") + ", never by hand.")
    lines += ["Change only what drifted; the page's other words stay.", CONFIRMED]
    return "\n".join(lines) + "\n"


def waiting_titles(lane):
    """The titles <lane>'s runner still has: its Queue, its inbox's pending items and Waiting for the maintainer."""
    if lane == "tools":
        text, inbox = groom.text_of("tools"), TOOLS_INBOX
    else:
        shown = subprocess.run(["git", "-C", paths.work("dev"), "show", "HEAD:WORK.md"], capture_output=True, text=True)
        text, inbox = shown.stdout, INBOX
    titles = []
    for at in ("queue", "waiting"):
        if queuefile.MARK[at] in text:
            titles += [queuefile.readable(b) for b in queuefile.read(text, at)[2]]
    for path in glob.glob(os.path.join(inbox, "*.item")):
        with open(path) as f:
            m = re.match(r"\s*\*\*(.+?)\*\*", " ".join(f.read().split()))
        titles.append(m.group(1) if m else "")
    return titles


def still_queued(page, titles):
    return any(t.startswith(page + " ") and any(o in t for o in OURS) for t in titles)


def put(page, text):
    """<text> queued in <page>'s queue: '' when it went in, else why not."""
    name = "docs-" + records.slug(page)
    if lane_of(page) == "tools":                       # the tools runner puts it in work.md at its next pass
        records.write_new(TOOLS_INBOX, f"99-{name}", ".item", text)
        return ""
    os.makedirs(paths.SESSIONS, exist_ok=True)
    path = os.path.join(paths.SESSIONS, name + ".item")
    with open(path, "w") as f:
        f.write(text)
    r = subprocess.run([sys.executable, QUEUE_ADD, name, path], capture_output=True, text=True)
    return "" if r.returncode == 0 else (r.stderr.strip().splitlines() or [f"queue-add.py exit {r.returncode}"])[-1]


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
        why = put(page, item(page, its, pictures, day))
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
