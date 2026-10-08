"""A build that changes the look shows it next to its mockup. The maintainer, 2026-10-08: "the styles don't match ...
are you using a different style for the mockup? I like the mockup style it's cleaner, more modern". ship.py asks
refusal() with the item's text: an item that names a mockup or an accepted picture (mockups/<name>,
specs/<name>-accepted.png) needs a new or changed tests/looks/*.png in its build, made by pictures/side-by-side.py."""
import os
import re
import subprocess

MOCKUP = re.compile(r"mockups/[\w.-]+|[~\w./-]*-accepted[\w-]*(?:\.\w+)+")   # a mockup's folder, an accepted picture
LOOKS = "tests/looks/"                                                 # not shipped in the app, not a docs picture
PNG = b"\x89PNG\r\n\x1a\n"
RULES = """ship.py: this item names a mockup ({named}). Its commit needs the built part next to that mockup in one
picture, in tests/looks/. Shoot the part at the mockup's width (pictures/shoot.py, or page-shots.py --clip).
Then make the picture:

  ~/Workspace/pr-watch-tools/pictures/side-by-side.py <built.png> <mockup.png> --out {wt}/tests/looks/<item>.png

Look at it and fix every difference, until the two match. Then run ship.py again."""


def changed(wt):
    """The files the build adds or changes, not committed yet: ship.py runs just before the item's one commit. Not
    the branch since origin/main: an item is built on the one before while that one is tested (buildloop.ts)."""
    found = set()
    for args in (["ls-files", "-z", "--others", "--exclude-standard"], ["diff", "-z", "--name-only", "HEAD"]):
        run = subprocess.run(["git", "-C", wt, *args], capture_output=True, text=True)
        if run.returncode == 0:                             # no commit yet: nothing from the diff
            found.update(name for name in run.stdout.split("\0") if name)
    return found


def is_png(path):
    try:
        with open(path, "rb") as picture:
            return picture.read(8) == PNG
    except OSError:                                         # deleted by the build
        return False


def refusal(wt, item):
    """What ship.py says when the item names a mockup and the build has no side-by-side picture, else None."""
    named = sorted(set(MOCKUP.findall(item)))
    if not named:
        return None
    pictures = [name for name in changed(wt)
                if name.startswith(LOOKS) and name.endswith(".png") and is_png(os.path.join(wt, name))]
    return None if pictures else RULES.format(named=", ".join(named), wt=wt)
