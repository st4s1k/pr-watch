#!/usr/bin/env python3
"""Fetches the writing standards this skill rests on again, from their official sources, and says what changed.

    references/fetch.py              every source that may be copied
    references/fetch.py google       only the folders named

Run it where the skill is built, never in an installed copy: there it would rewrite the files a release ships, and
the next update would clash with them.

Each source gets its folder here: its pages as Markdown and a SOURCE.md with the official address, the date, the
version and the licence. A source that moved, went or changed its licence stops: nothing of it is written, the
reason is printed, and the exit code is 1. The folders of sources that may not be copied (ste100, iso-24495) and the
reading grade are written by hand; this script leaves them alone."""
import datetime
import difflib
import os
import sys

sys.dont_write_bytecode = True                     # no __pycache__ beside the skill's files
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import readers                                     # noqa: E402  (beside this file)
from sources import SOURCES                        # noqa: E402
from web import Stop, web_get                      # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def source_md(source, fetched, today):
    lines = [f"# {source['name']}", "",
             f"- **Official source:** {source['home']}",
             f"- **Fetched:** {today}, by `fetch.py` in the folder above.",
             f"- **Version:** {fetched.version}",
             f"- **Licence:** [{source['licence']}]({source['licence_url']}). {source['licence_note']}",
             f"- **Kept:** {source['kept']}",
             f"- **Changed:** {source['changes']}", "",
             "| File | From |", "|---|---|"]
    lines += [f"| {name} | {url} |" for name, url in fetched.origins]
    return "\n".join(lines) + "\n"


def change(old, new):
    """What happened to one file, or None when nothing did."""
    if old is None:
        return "new"
    if old == new:
        return None
    added = removed = 0
    for kind, old_start, old_end, new_start, new_end in difflib.SequenceMatcher(
            None, old.splitlines(), new.splitlines()).get_opcodes():
        if kind != "equal":
            removed += old_end - old_start
            added += new_end - new_start
    return f"changed (+{added} −{removed} lines)"


def read(path):
    try:
        with open(path, encoding="utf-8") as source:
            return source.read()
    except FileNotFoundError:
        return None


def write(path, text):
    with open(path, "w", encoding="utf-8") as out:
        out.write(text)


def refresh(source, get, root, today):
    """Fetches one source and writes its folder. Returns the lines to print; raises Stop before writing anything."""
    fetched = readers.KINDS[source["kind"]](source, get)
    folder = os.path.join(root, source["folder"])
    os.makedirs(folder, exist_ok=True)
    said, same = [], 0
    for name, text in fetched.files.items():
        what = change(read(os.path.join(folder, name)), text)
        if what:
            said.append(f"{name} {what}")
        else:
            same += 1
        write(os.path.join(folder, name), text)
    for name in sorted(os.listdir(folder)):
        if name.endswith(".md") and name != "SOURCE.md" and name not in fetched.files:
            os.remove(os.path.join(folder, name))
            said.append(f"{name} removed, because the source no longer has it")
    write(os.path.join(folder, "SOURCE.md"), source_md(source, fetched, today))
    return said + ([f"{same} file{'s' * (same != 1)} the same"] if same else [])


def main(argv, get=web_get, root=HERE, today=None):
    today = today or datetime.date.today().isoformat()
    wanted = argv[1:] or [source["folder"] for source in SOURCES]
    unknown = [name for name in wanted if name not in {source["folder"] for source in SOURCES}]
    if unknown:
        print(f"No source is called {', '.join(unknown)}. The sources are "
              f"{', '.join(source['folder'] for source in SOURCES)}.", file=sys.stderr)
        return 2
    failed = 0
    for source in [source for source in SOURCES if source["folder"] in wanted]:
        try:
            said = refresh(source, get, root, today)
        except Stop as why:
            print(f"{source['folder']}: stopped, nothing written. {why}", file=sys.stderr)
            failed = 1
            continue
        print(f"{source['folder']}: " + "; ".join(said) + ".")
    return failed


if __name__ == "__main__":
    sys.exit(main(sys.argv))
