"""bin/prw in a checkout: PR Watch's own commands in Rust (rust/prw). Built with cargo when this Mac has it, else the
newest release's prebuilt binary (`prw-<tag>` and its `.sha256`, attached by bin/release.sh), its SHA-256 checked.
Run by install.sh (`update.py prw`). The app has its own, built into it by bin/build-app.sh. A binary newer than every
file under rust/ (target/ aside) is left as it is."""
from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from typing import List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402
from updates import appreleases  # noqa: E402

NAME = "prw"


def get(repo_dir: str) -> str:
    """bin/prw in `repo_dir`, made current; returns one line saying what was done, else raises RuntimeError with why."""
    target = os.path.join(repo_dir, "bin", NAME)
    if current(repo_dir, target):
        return f"bin/{NAME} is up to date"
    tool = cargo()
    return build(tool, repo_dir, target) if tool else download(repo_dir, target)


def current(repo_dir: str, target: str) -> bool:
    """Whether `target` exists and is newer than every file of rust/ (what cargo builds in target/ is no source)."""
    if not os.path.isfile(target):
        return False
    built = os.path.getmtime(target)
    return all(os.path.getmtime(path) <= built for path in sources(os.path.join(repo_dir, "rust")))


def sources(folder: str) -> List[str]:
    found: List[str] = []
    for top, folders, names in os.walk(folder):
        folders[:] = [one for one in folders if one != "target"]
        found += [os.path.join(top, name) for name in names]
    return found


def cargo() -> Optional[str]:
    """Cargo's path: on the PATH, else where rustup puts it (a Mac that never opened a new shell after it)."""
    found = os.environ.get("CARGO") or shutil.which("cargo") \
        or os.path.join(os.path.expanduser("~"), ".cargo", "bin", "cargo")
    return found if os.path.isfile(found) else None


def build(tool: str, repo_dir: str, target: str) -> str:
    """`cargo build --release` in rust/, its binary copied to `target`."""
    with tempfile.TemporaryDirectory(prefix=".prw-build-") as scratch:      # not in rust/: kept versions copy a checkout
        done = subprocess.run([tool, "build", "--release", "--locked", "-p", "prw", "--manifest-path",
                               os.path.join(repo_dir, "rust", "Cargo.toml")], capture_output=True, text=True,
                              env={**os.environ, "CARGO_TARGET_DIR": scratch})
        if done.returncode:
            raise RuntimeError(f"cargo build failed: {done.stderr.strip()[-400:]}")
        put(os.path.join(scratch, "release", NAME), target)
    return f"bin/{NAME} built with cargo"


def download(repo_dir: str, target: str) -> str:
    """The newest release's prebuilt, checked against its .sha256, put at `target`."""
    tag, place = tag_of(repo_dir), upstream(repo_dir)
    if not tag or not place:
        raise RuntimeError("no release tag or no GitHub remote here to download bin/prw from")
    host, repo = place
    name = f"{NAME}-{tag}"
    with tempfile.TemporaryDirectory(prefix=".prw-") as folder:
        for asset in (name, name + ".sha256"):
            try:
                github.gh_run(host, ["release", "download", tag, "-R", f"{host}/{repo}", "-p", asset, "-D", folder,
                                     "--clobber"], timeout=300)
            except (OSError, RuntimeError, subprocess.SubprocessError) as failure:
                raise RuntimeError(f"could not download {asset} of {tag}: {failure}") from None
        wanted = (appreleases.read_file(os.path.join(folder, name + ".sha256")).split() or [""])[0].lower()
        with open(os.path.join(folder, name), "rb") as source:
            if hashlib.sha256(source.read()).hexdigest() != wanted:
                raise RuntimeError(f"{name} does not match its SHA-256; nothing was installed")
        put(os.path.join(folder, name), target)
    return f"bin/{NAME} downloaded from {tag}"


def put(source: str, target: str) -> None:
    """`source` at `target` in one step, executable (a session may call it right then)."""
    spare = target + ".new"
    shutil.copyfile(source, spare)
    os.chmod(spare, 0o755)
    os.replace(spare, target)


def tag_of(repo_dir: str) -> str:
    """The newest release tag of this checkout ("" when it has none)."""
    done = subprocess.run(["git", "-C", repo_dir, "describe", "--tags", "--abbrev=0"], capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else ""


def upstream(repo_dir: str) -> Optional[Tuple[str, str]]:
    """(host, owner/repo) of this checkout's origin, None for a local folder."""
    done = subprocess.run(["git", "-C", repo_dir, "remote", "get-url", "origin"], capture_output=True, text=True)
    return appreleases.place(done.stdout.strip())
