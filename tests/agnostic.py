"""DECISIONS, "PR Watch knows only the tools it runs on": shipped code, skills and docs name no repo's language or build
tool by itself, and no team's ticket key. found() names every break, file and line, for test_architecture's guard.
A paragraph may name the tools of a repo only beside those of another language ("examples in more than one language");
the tables that must know a tool (TABLES) are exempt. The dev tools, the tests, the presets (data), the history files
and the plugins beside the app are out of reach by design."""
import json
import os
import re
import subprocess

SHIPPED = ("bin", "dashboard", "launchd", "skills", "docs", "rust", "app", "install.sh", "uninstall.sh",
           "config.example.json", "README.md", "ARCHITECTURE.md")
TABLES = ("bin/guard/buildcommands.py", "bin/guard/buildprocs.py", "bin/cards/ticketkey.py",   # ticketkey: words that are no ticket
          "rust/features/libfile/src/caches.rs", "rust/features/check/src/ticket.rs",
          "rust/features/guard/src/builds.rs", "rust/core/src/session/env.rs")
SKIPPED = ("dashboard/vendor/", "skills/writing-std/references/")
JVM = r"\b(?:java|kotlin|groovy|maven|mvnw?|gradlew?|surefire|junit|kafka)\b|\.(?:java|kt)\b|\bpom\.xml\b"
FOREIGN = re.compile(JVM + r"|\b(?:npm|yarn|pnpm|node_modules|pytest|tox)\b|\bgo (?:build|test|vet)\b", re.I)
KINDS = [re.compile(kind, re.I) for kind in (
    JVM,
    r"\b(?:npm|yarn|pnpm|node_modules)\b|\.ts\b",
    r"\b(?:pytest|tox)\b|\.venv\b|\bpyproject\.toml\b",
    r"\bgo (?:build|test|vet)\b|\bgo's\b|\bgo\.mod\b|\.go\b",
    r"\bcargo\b",
    r"\bdotnet\b|\.cs\b")]                       # no .py, .js or python: PR Watch's own, they let anything pass
PRESETS = "presets/default-presets.json"


def found(repo):
    """["bin/x.py:12: maven", …] for every shipped file of `repo` that breaks the rule."""
    listed = subprocess.run(["git", "-C", repo, "ls-files", "--", *SHIPPED], capture_output=True, text=True, check=True)
    team = team_keys(repo)
    hits = []
    for path in listed.stdout.split("\n"):
        if not path or "/tests/" in path or path.startswith(SKIPPED):
            continue
        try:
            with open(os.path.join(repo, path), encoding="utf-8") as source:
                text = source.read()
        except (OSError, UnicodeDecodeError):            # deleted, not yet staged; a picture, a font
            continue
        hits += named(text, path, None if path in TABLES else FOREIGN, team)
    return hits


def team_keys(repo):
    """The regex of the presets' Jira team prefixes ("ABC" of "ABC-Team"), or None without presets: the public copy
    has none. Read from the file, so this test names no company string itself."""
    try:
        with open(os.path.join(repo, PRESETS), encoding="utf-8") as source:
            teams = json.load(source)["presets"]
    except (OSError, ValueError, KeyError):
        return None
    prefixes = sorted({team["jira_team"].split("-")[0] for team in teams if team.get("jira_team")})
    return re.compile(r"\b(?:" + "|".join(map(re.escape, prefixes)) + r")-\d+\b", re.I) if prefixes else None


def named(text, path, foreign=FOREIGN, team=None):
    """The breaks in one file's `text`: a team's ticket key anywhere, and per paragraph (split on blank lines) the first
    word of a repo's tool when fewer than two languages' tools are named in it."""
    hits = []
    if team:
        hits += [f"{path}:{text.count(chr(10), 0, hit.start()) + 1}: {hit.group()}" for hit in team.finditer(text)]
    if foreign is None:
        return hits
    line = 1
    for part in re.split(r"(\n[ \t]*\n)", text):
        word = foreign.search(part)
        if word and sum(1 for kind in KINDS if kind.search(part)) < 2:
            hits.append(f"{path}:{line + part.count(chr(10), 0, word.start())}: {word.group()}")
        line += part.count("\n")
    return hits
