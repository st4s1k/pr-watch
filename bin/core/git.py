"""git, as PR Watch's code runs it: in its own clones (<state_dir>/checkouts/…, never your folder: a rebase's
worktree, a pass's folder, the conflict check) and in the reference folders (bin/refs.py). In your own checkout only
contains() reads, nothing writes (bin/pullnote.py: whether your session's copy has a push).

run() answers (code, output, error) and never raises; must() raises in git's words. credentials() is git's environment
for an https origin, gh as its login; AUTH holds the clone's at hand (use()), for a push and for the file contents a
partial clone fetches as it reads them. unattended() never waits for a person (no terminal, no password prompt) and is
stopped with what it started after its time; ask_origin() talks to origin that way, once more with gh's login for an
https origin; fetch_head() fetches a PR's head, a fork's too. own_clone() makes PR Watch's clone of a repo
(clone_folder()), with git's own tidy-up off there (auto_gc_off()); tidy() runs it when PR Watch says
(bin/clonetidy.py). No stand-in: a test runs git in a folder of its own."""
from __future__ import annotations

import os
import re
import shutil
import signal
import subprocess
import sys
from typing import Any, Callable, Dict, Mapping, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.github import remote_address  # noqa: E402
from core.log import one_line  # noqa: E402

AUTH: Dict[str, str] = {}                              # git's environment for the clone at hand: gh as the credential
                                                       # helper of an https origin (use())
FETCH_TIMEOUT = int(os.environ.get("PR_WATCH_FETCH_TIMEOUT") or 60)   # s a call to origin waits at most
# only the default branch, into refs/remotes/origin/<it> (the refspec is added): never another branch (a big library
# has many, a shallow folder would take their history), a local branch (--refmap= ignores the folder's own
# remote.origin.fetch, which may name one), a tag, a submodule or FETCH_HEAD (the person may merge theirs)
FETCH = ("fetch", "--quiet", "--no-tags", "--no-recurse-submodules", "--refmap=", "--no-write-fetch-head", "origin")
GH_HELPER = ("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential")
# git's own tidy-up (gc), off in PR Watch's clones: no fetch starts it, neither one of PR Watch's nor one a read starts
# for a file's contents (auto_gc_off())
AUTO_GC_OFF = {"gc.auto": "0", "maintenance.auto": "false"}
# tidy(): git's own limit of loose objects (its limit of 50 packs stays), in the foreground: over before what comes next
TIDY = ("-c", "gc.auto=6700", "-c", "gc.autoDetach=false", "gc", "--auto", "--quiet")
TIDY_TIMEOUT = 600                                     # s: a big clone's first tidy-up may take minutes


def run(where: str, *args: str, env: Optional[Mapping[str, str]] = None, timeout: float = 300) -> Tuple[int, str, str]:
    """(return code, output, error) of one git command in `where`, with AUTH; 124 after `timeout` s."""
    try:
        done = subprocess.run(["git", "-C", where, *args], capture_output=True, text=True, timeout=timeout,
                              env={**os.environ, **AUTH, **(env or {})})
    except subprocess.TimeoutExpired:
        return 124, "", f"git {args[0]} took over {timeout} s"
    return done.returncode, done.stdout.strip(), done.stderr.strip()


def must(where: str, *args: str, env: Optional[Mapping[str, str]] = None) -> str:
    """The output of one git command in `where`; raises RuntimeError in git's words when it fails."""
    code, out, err = run(where, *args, env=env)
    if code:
        raise RuntimeError(f"git {args[0]}: {one_line(err or out, 200)}")
    return out


def credentials(where: str, repo: Mapping[str, str]) -> Dict[str, str]:
    """git's environment in pr-watch's clone: an https origin gets gh as its credential helper (for the push, and for
    the file contents its partial clone fetches as a rebase reads them), as the updater's fetch does."""
    url = run(where, "remote", "get-url", "origin")[1]
    if not url.startswith("https://"):
        return {}
    return {"GH_HOST": repo["host"], "GIT_CONFIG_COUNT": "2", "GIT_CONFIG_KEY_0": "credential.helper",
            "GIT_CONFIG_VALUE_0": "", "GIT_CONFIG_KEY_1": "credential.helper",
            "GIT_CONFIG_VALUE_1": "!gh auth git-credential"}


def use(where: str, repo: Mapping[str, str]) -> None:
    """AUTH: the credentials of this clone (another repo's may be set)."""
    AUTH.clear()
    AUTH.update(credentials(where, repo))


def unattended(folder: str, *args: str, timeout: float = 30, codes: Sequence[int] = (0,)) -> Tuple[int, bytes]:
    """Runs git in one folder: (exit code, output bytes). No terminal and no password prompt, so it never waits for a
    person; after `timeout` s it is stopped with what it started (ssh, the https helper). Raises RuntimeError, in
    git's own words, on an exit code not in `codes`."""
    proc = subprocess.Popen(["git", "-C", folder, *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, env=dict(os.environ, GIT_TERMINAL_PROMPT="0"),
                            start_new_session=True)
    try:
        out, err = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.communicate()
        raise RuntimeError(f"no answer in {timeout} s") from None
    if proc.returncode not in codes:
        raise RuntimeError(said(err.decode(errors="replace")) or "git failed")
    return proc.returncode, out


def text(folder: str, *args: str) -> str:
    return unattended(folder, *args)[1].decode(errors="replace").strip()


def has(folder: str, commit: str) -> bool:
    """True when this commit (a sha or a ref) is in the folder."""
    return unattended(folder, "rev-parse", "--verify", "--quiet", commit + "^{commit}", codes=(0, 1))[0] == 0


def contains(folder: str, commit: str, top: str = "HEAD") -> bool:
    """True when `top` in the folder is this commit or comes after it; False when git cannot tell (one it lacks)."""
    try:
        return unattended(folder, "merge-base", "--is-ancestor", commit, top, timeout=5, codes=(0, 1, 128))[0] == 0
    except RuntimeError:
        return False


def said(message: str) -> str:
    """git's message in plain words: its first line, without "fatal: " or "error: ", a long quoted path or URL cut
    in its middle so the reason after it stays."""
    for line in message.splitlines():
        line = re.sub(r"^(fatal|error): ", "", line.strip())
        line = re.sub(r"'([^']{16})[^']{25,}([^']{40})'", r"'\1…\2'", line)
        if line:
            return line[:200]
    return ""


def fetchable(path: str) -> str:
    """origin's URL; raises when there is none, or (the test sandbox) when it is not a local folder."""
    url = text(path, "remote", "get-url", "origin")      # where the fetch really goes (insteadOf applied)
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith(("/", "file://")):
        raise RuntimeError("fetch skipped: origin is not a local folder (test sandbox)")
    return url


def ask_origin(path: str, url: str, *args: str) -> bytes:
    """git that talks to origin (refs.py's ASK_HEAD, FETCH): its output. An https remote that finds no login is tried
    once more with gh as the credential helper, as the updater does. Raises "fetch failed: <why>"."""
    try:
        return unattended(path, *args, timeout=FETCH_TIMEOUT)[1]
    except RuntimeError as failure:
        if not url.startswith("https://"):
            raise RuntimeError(f"fetch failed: {failure}") from None
    try:
        return unattended(path, *GH_HELPER, *args, timeout=FETCH_TIMEOUT)[1]
    except RuntimeError as failure:
        raise RuntimeError(f"fetch failed: {failure}") from None


def pr_ref(number: int) -> str:
    """Where a clone keeps PR `number`'s head (fetch_head())."""
    return f"refs/remotes/origin/pr/{int(number)}"


def fetch(where: str, what: str, env: Optional[Mapping[str, str]] = None) -> bool:
    """git fetch of `what` from origin: True when fetched. Never asks for a password, and gives up after
    FETCH_TIMEOUT, as the clone's own fetch does. env: git's login (credentials()), when AUTH does not hold it."""
    return run(where, "fetch", "--quiet", "--no-tags", "origin", what,
               env=dict(env or {}, GIT_TERMINAL_PROMPT="0"), timeout=FETCH_TIMEOUT)[0] == 0


def fetch_head(where: str, number: int, env: Optional[Mapping[str, str]] = None) -> bool:
    """PR `number`'s head (a fork's too) fetched into pr_ref(): True when fetched."""
    return fetch(where, f"+refs/pull/{int(number)}/head:{pr_ref(number)}", env)


def clone_folder(state_dir: str, repo_name: str) -> str:
    """PR Watch's own clone of a repo: <state_dir>/checkouts/<name>, never your folder."""
    return os.path.join(state_dir, "checkouts", repo_name)


def own_clone(gh_text: Callable[..., str], repo: Mapping[str, Any], where: str) -> None:
    """PR Watch's own clone of `repo` in `where` (clone_folder()): made the first time (gh repo clone through
    `gh_text`), without file contents until they are read; git's own tidy-up off in it, also in one made before
    (auto_gc_off())."""
    if not os.path.exists(os.path.join(where, ".git")):
        shutil.rmtree(where, ignore_errors=True)       # a clone that broke off halfway
        os.makedirs(os.path.dirname(where), exist_ok=True)
        gh_text(repo["host"], "repo", "clone", repo["repo"], where, "--", "--filter=blob:none", "--quiet",
                timeout=600)
    auto_gc_off(where)


def auto_gc_off(where: str) -> None:
    """git's own tidy-up off in the clone (AUTO_GC_OFF, in its .git/config: its worktrees share it), written only where
    it differs. Why: the clone fetches each old file's contents as a search reads it (git log -S, git log -p, git
    blame), and any fetch may start git's tidy-up, which packs the clone again and writes a new commit-graph under that
    search. A pass's git log -S stopped so on 2026-10-12: "fatal: You are attempting to fetch …, which is in the commit
    graph file but not in the object database" (its clone had 33 packs, near git's limit of 50)."""
    found = run(where, "config", "--local", "--get-regexp", r"^(gc\.auto|maintenance\.auto)$")[1]
    have = dict(line.split(" ", 1) for line in found.splitlines() if " " in line)
    for key, value in AUTO_GC_OFF.items():
        if have.get(key) != value:
            run(where, "config", "--local", key, value)


def tidy(where: str) -> None:
    """git's tidy-up in the clone now, in the foreground, when it is over git's own limits (gc --auto: 50 packs, 6700
    loose objects); nothing when not. Raises RuntimeError in git's words, or after TIDY_TIMEOUT, stopped then with
    the repack it started."""
    unattended(where, *TIDY, timeout=TIDY_TIMEOUT)


def session_repo(config: Mapping[str, Any], folder: Optional[str]) -> Optional[Dict[str, Any]]:
    """The watched repo whose clone `folder` is in (any subfolder or worktree of it counts: its origin names the
    repo), when "Show waiting PRs when you start Claude" (session_list) is on; else None. One git call, no network."""
    if not config.get("session_list") or not folder:
        return None
    try:
        url = subprocess.run(["git", "-C", folder, "remote", "get-url", "origin"], capture_output=True, text=True,
                             timeout=5).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    address = remote_address(url) if url.strip() else None
    for repo in config["repos"] if address else []:
        if (repo["host"].lower(), repo["repo"].lower()) == address:
            return repo
    return None
