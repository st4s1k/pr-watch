"""Runs the pictures' Swift tools (readwords.swift, blurboxes.swift): each is built once into
~/.cache/pr-watch-pictures/, named by its source's hash, and run from there (swift reading the script builds it again
each run: 17 s, not 10).
SWIFT_TOOLS names a folder with them as programs instead: the tests' fakes."""
import hashlib
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.expanduser("~/.cache/pr-watch-pictures")


class Failed(Exception):
    """The tool could not be built, or stopped with an error."""


def program(name):
    """The tool's program: the fake one, else the built one, built now when its source changed."""
    if os.environ.get("SWIFT_TOOLS"):
        return os.path.join(os.environ["SWIFT_TOOLS"], name)
    source = os.path.join(HERE, name + ".swift")
    with open(source, "rb") as code:
        built = os.path.join(CACHE, f"{name}-{hashlib.sha1(code.read()).hexdigest()[:12]}")
    if not os.access(built, os.X_OK):
        os.makedirs(CACHE, exist_ok=True)
        part = f"{built}.{os.getpid()}"              # two builds at once each write their own, then one wins
        made = subprocess.run(["swiftc", "-O", source, "-o", part], capture_output=True, text=True)
        if made.returncode:
            raise Failed(f"{name}.swift does not build: {made.stderr.strip()[-800:]}")
        os.replace(part, built)
    return built


def run(name, *args, given=""):
    """The tool's output; given goes to its input."""
    done = subprocess.run([program(name), *args], input=given, capture_output=True, text=True)
    if done.returncode:
        raise Failed(f"{name}: {(done.stderr or done.stdout).strip()[-800:]}")
    return done.stdout
