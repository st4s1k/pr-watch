#!/usr/bin/env python3
"""Shared config and helpers for every pr-watch script.

The config file is $PR_WATCH_CONFIG, or config.json next to this repo's bin/ folder. In the desktop app (this
folder is PR Watch.app/Contents/Resources/pr-watch) it is ~/Library/Application Support/PR Watch/config.json, and
the state folder is by default the state/ folder next to it: the app itself is swapped whole by an update.

As a command (used by the shell scripts):
    prwatch.py config-path               the config file this copy reads (also before it exists)
    prwatch.py get <key>                 print a top-level value (paths expanded; a list of plain values
                                         prints one per line; repo_dir = this repo)
    prwatch.py services                  the repo part of every watched repo (owner/<this>), one per line
    prwatch.py repos                     one line per repo: <name> <host> <owner/repo> <stale-main guard on|off>
    prwatch.py set-blocker <name> <true|false>   the Stale-main guard of one repo (config key "blocker")
    prwatch.py set-session-list <true|false>   "Show waiting PRs when you start Claude" (install.sh --session-list)
    prwatch.py set-auto-review <true|false> [<name>]   automatic review on/off: everywhere, or for one repo
    prwatch.py set-auto-review-hours <from> <to> | on | off   the working hours, local time, 24 h ("08:00 19:00"),
                                         or their switch (off: always working; the times stay)
    prwatch.py auto-review               one line on automatic review: on/off, hours, limits, today's count
    prwatch.py session-repo <folder>     the watched repo a Claude session opened in <folder> works on (its git
                                         origin, host and owner/name, is a watched repo), with session_list on;
                                         exit 1 and nothing printed otherwise (session-start.sh: the user-level hook)
    prwatch.py hosts                     every GitHub host the config uses, one per line
    prwatch.py watcher-elsewhere         the other copy of pr-watch (a checkout, or the app) this config's
                                         LaunchAgent runs; nothing when it runs this copy, or is not installed
    prwatch.py notify <text> [<url>] [<group>] [<subtitle>]   one macOS notification (the desktop app's
                                         own in an app install; else terminal-notifier when installed, so a
                                         click opens <url>; else osascript)
    prwatch.py notify-test               one test notification
    prwatch.py examples                  the config keys that still hold the made-up example values
    prwatch.py pause-write <seconds>     write the pause file (0 = until resumed); prints when it ends
    prwatch.py pause-clear               remove the pause file
    prwatch.py pause-state               "since <iso> until <iso|resume>" while paused, else nothing
    prwatch.py off-write [<since>] | off-clear | off-state   the Shut down marker: write it, remove it, or
                                         print its "since <iso>" while the watcher is off (nothing when on)
    prwatch.py wait-idle [<seconds>]     waits (45 s) for a running check or update step to end; exit 1: still runs
    prwatch.py last-end                  when the last check ended (a stamp), else nothing
    prwatch.py guard-holds               the PRs the Stale-main guard holds now, read from GitHub, one per line
                                         ("web#80<tab><title>"); a repo that could not be read goes to stderr
    prwatch.py release-holds <why> [<name>#<pr> ...]   dismiss the guard's holds (only on the PRs listed, when
                                         given), never a real finding; DRY_RUN=1 says what it would dismiss
    prwatch.py stop-running [--except <pid>] [--leave-app] [--purge]   the uninstall's stop: this install's app
                                         (told, so it removes its login item; --purge: its settings too) and every
                                         dashboard server of it (but that pid; --leave-app: not the app, it runs the
                                         uninstall and quits by itself)
    prwatch.py still-running [--except <pid>] [--leave-app]   what of this install still runs, and why; "Nothing
                                         of PR Watch is running any more." (exit 0) when nothing does
    prwatch.py errors [all]              the errors not acknowledged yet (all: every one), newest first, as the
                                         dashboard's Errors panel lists them (<state_dir>/errors.log)
    prwatch.py report <source> <severity> <message> [<fix hint> [<detail file>]]   one error into errors.log,
                                         as report() does it, for a shell script (bin/release.sh); also before
                                         the config exists (then into the default state folder, if it is there)
    prwatch.py health                    the health self-check, one line each (watcher, repos, gh logins, state
                                         folder, config, updates), as the Errors panel's Health section shows it;
                                         a problem found goes to errors.log. Exit 1 when a line is red

The Stale-main guard ("blocker" in config.json; "stale_main_guard" is read as the same key) holds a PR
until its checks have run on the latest default branch.

Automatic review ("auto_review" in config.json, per-repo "auto_review": false to exclude a repo) decides
for each new event whether a coding-agent session should start a review pass ("auto") or only tell
you ("notify only (<reason>)"): off, repo off, outside the working hours, over max_lines, or max_per_day
reached. The "auto" decisions are counted per local day in <state_dir>/review-count.json.

The working hours ("working_hours" {on, from, to}, local time, 08:00-19:00 by default; a config from before reads
auto_review.hours, and Save moves it) are optional: off (a new install's default; a config with hours but no "on"
has them on) means always working, at any hour. On, they are the whole checker's: inside them the watcher checks every
check_interval; outside every after_hours_interval (default 1 h; 0: none until the hours start), with no
notifications but critical ones. Such a check still holds and releases for the Stale-main guard, and queues
background reviews for the morning.
With auto_review.background (on by default) the watcher starts that session itself, in tmux (bin/background.py);
repos[].folder is the local clone it runs in (optional).

Environment: PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one); PR_WATCH_NOTIFIER_LOG writes
notifications to that file instead of showing them; PR_WATCH_NO_SYSTEM_NOTIFIER=1 ignores a
terminal-notifier outside PATH, and the desktop app's own notifications; PR_WATCH_NOW (a stamp, or a file
holding one) fixes the clock of claims, the watch owner, the working hours, when an update look or retry is due and
when the next check is (tests; the hours read it in the local time zone, TZ).
"""
import contextlib
import fcntl
import hashlib
import json
import os
import plistlib
import random
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import zipfile
from datetime import date, datetime, timedelta, timezone

sys.dont_write_bytecode = True                         # `prwatch.py health` imports setup: no __pycache__ in an app

REPO_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP_PART = os.path.join("Contents", "Resources", "pr-watch")


def app_of(folder):
    """The .app this copy of pr-watch sits in (<app>/Contents/Resources/pr-watch), or None: a git checkout."""
    app, _, rest = folder.rpartition(os.sep + APP_PART)
    return app if app.endswith(".app") and not rest else None


APP = app_of(REPO_DIR)
APP_SUPPORT = os.path.join(os.path.expanduser("~"), "Library", "Application Support", "PR Watch")
DEFAULTS = {
    "title": "PR watch",
    "github_host": "github.com",
    "me": "",
    "state_dir": "~/Library/Application Support/PR Watch/state" if APP else "~/.pr-watch",
    "check_interval": 60,
    "working_hours": {"on": False, "from": "08:00", "to": "19:00"},   # off: always working
    "after_hours_interval": 3600,
    "notifications": True,
    "label": "local.pr-watch",
    "jira_site": "",
    "jira_team": "",
    "tickets_dir": "~/tickets",
    "reference_repos": [],
    "approval_skip_checks": [],
    "update_check_interval": 21600,
    "update_branch": "",
    "auto_update": False,
    "session_list": False,
    "phone_access": False,                              # Open on your phone, on the same Wi-Fi (phone.py)
    "auto_review": {},
    "errors": {},
    "repos": [],
    "review_level": "full",                             # what a review may do: LEVELS; rules may set it per repo, author
    "auto_approve": False,                              # a pass that finds nothing outstanding approves by itself
    "groups": {},                                       # {name: [login, ...]}: named sets of authors, used in rules
    "rules": [],                                        # [{repo?, author? or group?, review_level?, auto_approve?}]
}
AUTO_DEFAULTS = {"enabled": True, "max_lines": None, "max_per_day": None, "background": True, "session_minutes": 30,
                 "stay_open_minutes": 30, "quiet_minutes": 5, "model": "", "effort": ""}   # model, effort: "": Claude Code's
ERRORS_DEFAULTS = {"still_failing_minutes": 30}        # an error that goes on notifies again this often (0: never)
HHMM = re.compile(r"^([01]?[0-9]|2[0-3]):([0-5][0-9])$")
HOURS_RULE = "a time of day, 24 h (HH:MM, e.g. 08:00)"
LINES = re.compile(r"\((\d+) lines?\)")
PATH_KEYS = ("state_dir", "tickets_dir")
GUARD = "Stale-main guard"
GUARD_HINT = "Holds a PR until its checks have run on the latest main."
STAMP = "%Y-%m-%dT%H:%M:%SZ"
LAUNCHCTL = os.environ.get("PR_WATCH_LAUNCHCTL") or "launchctl"
PAUSE_FILE = ".pr-watchd.paused"
OFF_FILE = ".pr-watchd.off"                            # Shut down: the watcher is out of launchd until Power on
CHECK_NOW_FILE = ".pr-watchd.check-now"                # Check now asked for a check: the start that checks takes it
                                                       # (in Manual only such a start checks)
DONE_FILE = ".pr-watchd.done"                          # when the last check ended: the next is due check_interval later
ALONE_FILE = ".pr-watchd.update-step"                  # when the update step last ran alone (paused, Manual)
LOOK_FILE = ".pr-watchd.release-look"                  # when the watcher last looked for a new release
                                                       # (release_look_due)
QUIET_FILE = ".pr-watchd.quiet-step"                   # when a background pass last started alone, at the end of
                                                       # a PR's quiet wait (quiet_due)
TICK = 10                                              # the LaunchAgent starts the watcher this often (not Manual): a
                                                       # due check starts at most 10 s late, and launchd starts a job
                                                       # no more often anyway (its default ThrottleInterval, which
                                                       # holds a kickstart too: Check now waits up to 10 s for it)
RELEASE_LOOK = 300                                     # the quick look for a new release (update.quick_check) this
                                                       # often, at the first start after the Mac wakes too
UPDATE_TICK = 300                                      # the update step alone runs this often, in Manual (the
                                                       # LaunchAgent starts the watcher this often) and paused (the
                                                       # shortest update_check_interval: no look, and no retry 30 min
                                                       # after a failed one, comes more than 5 min late)
HEALTH_FILE = "health.json"
PR_LINE = re.compile(r"^(?P<name>[A-Za-z0-9_-]+) PR (?P<number>\d+)\b")
# The guard's own requests, word for word up to the first full stop (guard_plan writes them). A person's
# finding that only starts the same way ("Checks ran against the old schema only.") is not one of them.
GUARD_ASK = re.compile(r"^(Checks ran against \S+@[0-9a-f]{7}; \S+ is now [0-9a-f]{7}\. "
                       r"|The branch conflicts with \S+ \(now [0-9a-f]{7}\), so no checks have run on [0-9a-f]{7}\. "
                       r"|Checks have not run on [0-9a-f]{7} against \S+@[0-9a-f]{7} yet\. )")
# A review lock of the pr-review skill, by its exact format: the claim "reviewing: starting.", the heading
# review-status.py writes while the pass runs ("### 🟡 reviewing: step 4 of 6, Find"), or the one of the finished
# table it pushes at the end ("### 🟢 reviewed: all 6 steps done"). A finding that only uses the word ("While
# reviewing the footer I found ...") is not one.
LOCK_HEAD = re.compile(r"(?:reviewing:|###[ \t]+[^\w\s]+[ \t]+review(?:ing|ed):)")
FINISHED_HEAD = re.compile(r"###[ \t]+[^\w\s]+[ \t]+reviewed:")
DECISIVE = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")   # the review states GitHub counts; COMMENTED is not one
# The guard's plain comment on a PR your own change request blocks ("note"), hidden at its end: one per push.
NOTE_MARK = "<!-- pr-watch:stale-main {head} -->"
NOTE_SEEN = re.compile(r"<!-- pr-watch:stale-main ([0-9a-f]{40}) -->")
NO_BLOCK_FILE = ".pr-watchd.no-block"
FIRST_LOOK = "notify only (first look)"                # the first cycle over a repo: nothing is auto-reviewed
OUTSIDE = "notify only (outside "                      # outside the working hours: a background pass waits for them
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sept Oct Nov Dec".split()   # as the pages write them, in any language
WEEKDAYS = "Mon Tue Wed Thu Fri Sat Sun".split()


def now():
    return datetime.now(timezone.utc).strftime(STAMP)


def parse_stamp(text):
    return datetime.strptime(text, STAMP).replace(tzinfo=timezone.utc)


now_iso, parse_iso = now, parse_stamp


def when(stamp, now=None):
    """A time as every page says it, in local time: "14:41" today, "yesterday 14:41" ("tomorrow 08:00"), "Sat 14:41"
    within a week, then "26 Sept 14:41" (with the year when it is another). The dashboard's when() is the same rule."""
    moment, today = parse_stamp(stamp).astimezone(), (now or clock()).astimezone()
    days, at = (today.date() - moment.date()).days, moment.strftime("%H:%M")
    if not days:
        return at
    if abs(days) == 1:
        return ("yesterday " if days > 0 else "tomorrow ") + at
    if abs(days) < 7:
        return f"{WEEKDAYS[moment.weekday()]} {at}"
    year = f" {moment.year}" if moment.year != today.year else ""
    return f"{moment.day} {MONTHS[moment.month - 1]}{year} {at}"


def config_path():
    default = os.path.join(APP_SUPPORT if APP else REPO_DIR, "config.json")
    return os.path.expanduser(os.environ.get("PR_WATCH_CONFIG") or default)


SETUP_HINT = ("open PR Watch: its setup page writes it" if APP else
              "double-click \"Install PR Watch.command\", or ./install.sh in a terminal")


def load(allow_missing=False):
    """The config with defaults filled in. allow_missing: no config file yet (the setup wizard) gives the defaults."""
    path = config_path()
    try:
        with open(path) as source:
            raw = json.load(source)
    except OSError:
        if not allow_missing:
            sys.exit(f"pr-watch: no config at {path}. Run the setup: {SETUP_HINT}.")
        raw = {}
    return expand(raw)


def expand(raw):
    """A raw config (as saved) with the defaults filled in, paths expanded and every repo entry complete. A key left
    out, null or empty takes its default, as in the dashboard's Settings."""
    raw = {key: value for key, value in raw.items() if not key.startswith("_")   # "_help" and friends
           and value not in (None, "")}
    config = dict(DEFAULTS, **raw)
    for key in PATH_KEYS:
        config[key] = os.path.expanduser(config[key])
    config["reference_repos"] = [os.path.expanduser(path) for path in config["reference_repos"]]
    review = {key: value for key, value in (config["auto_review"] or {}).items()
              if value is not None and key != "hours"}  # the working hours before they were the whole checker's
    config["auto_review"] = dict(AUTO_DEFAULTS, **review)
    config["working_hours"] = dict({end: hhmm(hours_of(raw).get(end)) or DEFAULTS["working_hours"][end]
                                    for end in ("from", "to")}, on=hours_on(raw))
    errors = config["errors"] if isinstance(config["errors"], dict) else {}
    config["errors"] = dict(ERRORS_DEFAULTS, **{key: value for key, value in errors.items() if value not in (None, "")})
    config["repos"] = [repo_entry(config, entry) for entry in config["repos"]]
    return config


def reread(config, repo=None):
    """`config` with its switches read again from config.json, as they are now: a check takes a while, and a switch
    may have changed since `config` was read. Only the switches: automatic review's settings, the working hours,
    the review level, Approve by itself, the groups and the rules, and each repo's Auto review (a repo no longer there is left out); the rest (the state folder, a repo's names)
    stays as the cycle began with it. As it was when config.json does not read (gone, half written). With repo:
    (config, that repo's entry, by its name, or None when it is no longer watched)."""
    try:
        now = load()
    except (SystemExit, Exception):
        now = config
    switches = {entry["name"]: entry.get("auto_review", True) for entry in now["repos"]}
    own = {entry["name"]: {key: entry.get(key) for key in RULE_KEYS} for entry in now["repos"]}
    fresh = dict(config, auto_review=now["auto_review"], working_hours=now["working_hours"],
                 **{key: now.get(key) for key in RULE_KEYS + ("groups", "rules")},
                 repos=[dict(entry, auto_review=switches[entry["name"]], **own[entry["name"]])
                        for entry in config["repos"] if entry["name"] in switches])
    if repo is None:
        return fresh
    return fresh, next((entry for entry in fresh["repos"] if entry["name"] == repo["name"]), None)


def hours_of(raw):
    """The working hours as saved: "working_hours", or from a config before it, "auto_review.hours" ({} for none)."""
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    for hours in (raw.get("working_hours"), review.get("hours")):
        if isinstance(hours, dict) and hours:
            return hours
    return {}


def hours_on(raw):
    """Whether the working hours are on: their "on" as saved; without one, on when hours are saved (a config from
    before the switch keeps working as it did), else off (a new install: always working)."""
    hours = hours_of(raw)
    return hours["on"] if isinstance(hours.get("on"), bool) else any(str(hours.get(end) or "").strip()
                                                                     for end in ("from", "to"))


def hours_moved(raw):
    """A raw config with the working hours of a config from before (auto_review.hours) under "working_hours", and
    their switch ("on") as it is in force, as Settings shows them and Save writes them."""
    if not isinstance(raw, dict) or not hours_of(raw):
        return raw
    review = raw.get("auto_review")
    moved = dict(raw)
    if isinstance(review, dict) and "hours" in review:
        moved["auto_review"] = {key: value for key, value in review.items() if key != "hours"}
    moved["working_hours"] = dict(hours_of(raw), on=hours_on(raw))
    return moved


def hhmm(text):
    """A 24-hour time of day ("8:05" or "08:05") as "08:05"; None when it is not one."""
    found = HHMM.match(text.strip()) if isinstance(text, str) else None
    return f"{int(found.group(1)):02d}:{found.group(2)}" if found else None


def repo_entry(config, entry):
    """A repo with every optional field filled from the top level."""
    owner_repo = entry["repo"]
    return {
        "repo": owner_repo,
        "name": entry.get("name") or owner_repo.split("/")[-1],
        "host": entry.get("host") or config["github_host"],
        "me": entry.get("me") or config["me"],
        "blocker": guard_of(entry),
        "auto_review": entry.get("auto_review", True),
        **{key: entry[key] for key in RULE_KEYS if entry.get(key) is not None},   # this repo's own review settings
        "folder": os.path.expanduser(entry["folder"]) if entry.get("folder") else None,   # the local clone, optional
    }


REMOTE = re.compile(r"^(?:[a-z+]+://)?(?:[^@/]+@)?([^/:]+)(?::\d+)?[:/](.+?)(?:\.git)?/*$", re.I)


def remote_address(url):
    """(host, owner/name) of a git remote, lower case: https://host/o/n.git, git@host:o/n, ssh://git@host:22/o/n;
    None for anything else (a local path)."""
    found = REMOTE.match(url.strip())
    if not found or "/" not in found.group(2) or url.strip().startswith(("/", ".", "file:")):
        return None
    return found.group(1).lower(), found.group(2).strip("/").lower()


def session_repo(config, folder):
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


LEVELS = [["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]]
LEVEL_NAMES = dict(LEVELS)
RULE_KEYS = ("review_level", "auto_approve")            # the per-PR settings a rule may set


def rule_repo(rule, repo):
    """True when the rule's repo part is this repo (owner/name, its short name or host/owner/name, any case)."""
    given = str(rule.get("repo") or "").strip().lower()
    return given in (repo["repo"].lower(), repo["name"].lower(), f"{repo['host']}/{repo['repo']}".lower())


def rule_author(config, rule):
    """(the logins a rule's author part names, lower case; its name on a card): a group's members and its name, or
    one login; (None, None) for a rule on anyone."""
    if str(rule.get("group") or "").strip():
        members = (config.get("groups") or {}).get(rule["group"].strip())
        return {str(login).strip().lower() for login in members or [] if str(login).strip()}, rule["group"].strip()
    if str(rule.get("author") or "").strip():
        return {rule["author"].strip().lower()}, rule["author"].strip()
    return None, None


def pr_settings(config, repo, author):
    """The per-PR settings (RULE_KEYS) of a PR by `author` in `repo` (its entry), resolved in layers, most specific
    wins: global (config.json's own keys) < the repo (its entry's keys, then rules on that repo) < the author (rules
    on a login or a group, any repo) < repo and author; within a layer, the later rule wins. Each reader calls this
    one. With "why": {key: what decided it, "global", "api", "Other team" or "api · Other team"}."""
    level = config.get("review_level") if config.get("review_level") in LEVEL_NAMES else "full"
    settings, why = {"review_level": level, "auto_approve": bool(config.get("auto_approve"))}, {}
    login = str(author or "").strip().lower()
    layers = [(1, repo["name"], {key: repo[key] for key in RULE_KEYS if repo.get(key) is not None})]
    for rule in config.get("rules") or []:
        if not isinstance(rule, dict):
            continue
        if str(rule.get("repo") or "").strip() and not rule_repo(rule, repo):
            continue
        logins, name = rule_author(config, rule)
        if logins is not None and login not in logins:
            continue
        on_repo = bool(str(rule.get("repo") or "").strip())
        layer = (1 if on_repo else 0) + (2 if logins is not None else 0)
        if layer:
            layers.append((layer, " · ".join(part for part in (repo["name"] if on_repo else "", name) if part), rule))
    for _, name, rule in sorted(layers, key=lambda layer: layer[0]):   # sorted() keeps the order within a layer
        for key in RULE_KEYS:
            value = rule.get(key)
            if key == "review_level" and value in LEVEL_NAMES or key == "auto_approve" and isinstance(value, bool):
                settings[key], why[key] = value, name
    return dict(settings, why={key: why.get(key, "global") for key in RULE_KEYS})


def guard_of(entry):
    """The Stale-main guard switch of a raw repo entry: "blocker", or its alias "stale_main_guard"; on by default."""
    return bool(entry.get("blocker", entry.get("stale_main_guard", True)))


def find_repo(config, key):
    """A repo by short name or owner/repo."""
    for repo in config["repos"]:
        if key in (repo["name"], repo["repo"], f"{repo['host']}/{repo['repo']}"):
            return repo
    sys.exit(f"pr-watch: unknown repo {key}; known: {', '.join(r['name'] for r in config['repos'])}")


# ---------- launchd ----------

# ---------- outside commands ----------

def outside(command, timeout=60, **options):
    """Runs a command of another program (launchctl, ps, open, codesign, …) and returns its finished process. Never
    raises for the program itself: one that is not there answers exit 127, one that runs past `timeout` s is
    stopped and answers exit 124, each with its reason in stderr, so a caller that reads the exit code goes on."""
    options = dict({"capture_output": True, "text": True}, **options)
    try:
        return subprocess.run(command, timeout=timeout, **options)
    except subprocess.TimeoutExpired:
        why = f"{os.path.basename(str(command[0]))}: no answer in {round(timeout)} s"
        return subprocess.CompletedProcess(command, 124, "" if options.get("text") else b"",
                                           why if options.get("text") else why.encode())
    except OSError as failure:                         # not installed, not runnable
        why = f"{os.path.basename(str(command[0]))}: {failure.strerror or failure}"
        return subprocess.CompletedProcess(command, 127, "" if options.get("text") else b"",
                                           why if options.get("text") else why.encode())


def launchctl(*args):
    """launchctl, or the fake one the tests put in PR_WATCH_LAUNCHCTL; 30 s at most (outside)."""
    return outside([LAUNCHCTL, *args], timeout=30)


def agent_loaded(label):
    return launchctl("print", f"gui/{os.getuid()}/{label}").returncode == 0


def agents_dir():
    return os.path.join(os.path.expanduser("~"), "Library", "LaunchAgents")


def job_of(plist):
    """What a pr-watch LaunchAgent plist runs: {label, repoDir, where (the app, or the folder), config, stateDir},
    or None (no such file, or not a pr-watch watcher)."""
    try:
        with open(plist, "rb") as source:
            job = plistlib.load(source)
        script = str(job["ProgramArguments"][-1])
    except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError, plistlib.InvalidFileException):
        return None
    if not script.endswith("/bin/pr-watchd.py"):
        return None
    folder = os.path.dirname(os.path.dirname(script))
    out = job.get("StandardOutPath")
    return {"label": job.get("Label"), "repoDir": folder, "where": app_of(folder) or folder,
            "config": (job.get("EnvironmentVariables") or {}).get("PR_WATCH_CONFIG"),
            "stateDir": os.path.dirname(out) if out else None}


def watcher_elsewhere(config):
    """The job of this config's LaunchAgent when it runs another copy of pr-watch (another checkout, or the app
    next to a checkout), else None: then the watcher reads that copy's config and runs its code, not this one's."""
    job = job_of(os.path.join(agents_dir(), config["label"] + ".plist"))
    return job if job and os.path.realpath(job["repoDir"]) != os.path.realpath(REPO_DIR) else None


DASHBOARDS = ".dashboard-pids"                           # <state_dir>/.dashboard-pids/<pid>: each server of this install


def processes():
    """{pid: command line} of this user's processes that run (not the ones that ended and wait for their parent)."""
    done = outside(["ps", "-xo", "pid=,stat=,command="], timeout=20)
    found = {}
    for line in done.stdout.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[0].isdigit() and not parts[1].startswith("Z"):
            found[int(parts[0])] = parts[2]
    return found


def dashboard_pids(state_dir, running=None):
    """The dashboard servers of this install that still run: each one a server writes into <state_dir>/.dashboard-pids,
    and the one in .dashboard.json (a server from before that folder)."""
    running = processes() if running is None else running
    pids = set()
    try:
        pids |= {int(name) for name in os.listdir(os.path.join(state_dir, DASHBOARDS)) if name.isdigit()}
    except OSError:
        pass
    try:
        with open(os.path.join(state_dir, ".dashboard.json")) as source:
            pids.add(int(json.load(source)["pid"]))
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return sorted(pid for pid in pids if "dashboard/server.py" in running.get(pid, ""))


def app_bundles(config):
    """The app of this install: the one it runs in, or a checkout's Desktop app."""
    return [APP] if APP else [os.path.join(os.path.expanduser("~"), "Desktop", config["title"] + ".app")]


def app_pids(config, running=None):
    running = processes() if running is None else running
    marks = [bundle + "/Contents/MacOS/" for bundle in app_bundles(config)]
    return sorted(pid for pid, command in running.items() if any(command.startswith(mark) for mark in marks))


def stop_pids(pids, wait=5.0, first=signal.SIGTERM):
    """`first` (SIGTERM), then SIGKILL for what still runs after `wait` s. Returns the pids that stopped."""
    for pid in pids:
        try:
            os.kill(pid, first)
        except OSError:
            pass
    ends = time.time() + wait
    left = list(pids)
    while left and time.time() < ends:
        time.sleep(0.1)
        left = [pid for pid in left if pid in processes()]
    for pid in left:
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass
    if left:
        time.sleep(0.3)
    running = processes()
    return [pid for pid in pids if pid not in running]


def stop_running(config, but=None, leave_app=False, purge=False):
    """The uninstall's stop: this install's app (it would start its dashboard again) and every dashboard server of this
    install but `but` (the one that runs the uninstall: it stops once it answered). One line per thing stopped. The
    app gets SIGUSR1 (SIGUSR2 with purge: its own settings go too): it removes its login item, then quits."""
    lines = []
    if not leave_app:
        pids = app_pids(config)
        for pid in stop_pids(pids, first=signal.SIGUSR2 if purge else signal.SIGUSR1):
            lines.append(f"quit the app (pid {pid})")
    pids = [pid for pid in dashboard_pids(config["state_dir"]) if pid != but]
    for pid in stop_pids(pids):
        lines.append(f"stopped the dashboard (pid {pid})")
    folder, running = os.path.join(config["state_dir"], DASHBOARDS), processes()
    for name in (os.listdir(folder) if os.path.isdir(folder) else []):   # a killed one could not take its pid out
        if not name.isdigit() or int(name) not in running:
            with contextlib.suppress(OSError):
                os.remove(os.path.join(folder, name))
    return lines


def still_running(config, but=None, leave_app=False):
    """What of this install still runs after an uninstall, one line each with why; [] when nothing does. `but`: the
    dashboard that runs the uninstall; leave_app: the app runs it (both stop once the result is shown)."""
    import background                                   # it imports this module: here, not at the top
    running = processes()
    left = []
    if agent_loaded(config["label"]):
        left.append(f"The watcher's job {config['label']}: launchd did not remove it "
                    f"(launchctl bootout gui/{os.getuid()}/{config['label']})")
    records = background.load(background.home(config, "sessions.json"), {})
    names = sorted({record.get("name") for record in records.values() if record.get("name")})   # not the timer: one
    # name for every install on this Mac (end-all closes this one's)
    for name in names:
        server = background.server_of(name)
        if server:
            left.append(f"The review session {name}: tmux did not close it (tmux -L {server} kill-session -t {name})")
    for pid in dashboard_pids(config["state_dir"], running):
        if pid != but:
            left.append(f"A dashboard (pid {pid}): it did not stop (kill {pid})")
    if not leave_app:
        for pid in app_pids(config, running):
            left.append(f"The app (pid {pid}): it did not quit (quit it from its menu-bar menu)")
    return left


def left_there(away):
    """What an update or a settings change says instead of rewriting a LaunchAgent that runs another copy
    (watcher_elsewhere): only Install and Run it from here move the watcher."""
    return f"watcher runs {away['where']}: left there; Run it from here moves it"


def other_install():
    """The job of another copy's watcher whose config.json is there, to import from; None when there is none."""
    try:
        names = sorted(os.listdir(agents_dir()))
    except OSError:
        return None
    for name in names:
        job = job_of(os.path.join(agents_dir(), name)) if name.endswith(".plist") else None
        if job and os.path.realpath(job["repoDir"]) != os.path.realpath(REPO_DIR) and job["config"] \
                and os.path.isfile(job["config"]):
            return job
    return None


# ---------- the watcher's schedule ----------

def tick_due():
    """Whether a start of the LaunchAgent's tick (PR_WATCH_TICK=1: every TICK s; Manual: every UPDATE_TICK) has
    anything to do. It runs every 10 s, so it reads config.json and one small file, nothing more. A PR check is due
    check_interval after the end of the last one (DONE_FILE; none yet, or one in the future: due), and at once when
    Check now asked for one (CHECK_NOW_FILE). Outside the working hours after_hours_interval after it (Off: none),
    and between two the update step alone, every UPDATE_TICK (ALONE_FILE). Paused, the start runs the update step
    alone, every UPDATE_TICK (ALONE_FILE). In Manual every start runs: pr-watchd.py decides (only Check now checks).
    In the hours between two checks, the update step alone when the quick look for a new release is due
    (release_look_due). Shut down (off_state): nothing, also no update step.
    A config.json it cannot read, or a check_interval that is not a number: nothing, quietly (the Health panel's
    Config line says what is wrong)."""
    try:
        config = load()
        every = int(config["check_interval"])
    except (Exception, SystemExit):                     # SystemExit: no config.json
        return False
    if off_state(config):                               # Shut down: nothing at all until Power on
        return False
    now = clock()
    if not every:
        return True
    state = config["state_dir"]
    if pause_state(config):
        return not recent(state, ALONE_FILE, UPDATE_TICK, now)
    if os.path.exists(os.path.join(state, CHECK_NOW_FILE)):
        return True
    if after_hours(config, now):                        # the slow check, and the update step alone between two
        return not after_hours_idle(config, now) or not recent(state, ALONE_FILE, UPDATE_TICK, now)
    return not recent(state, DONE_FILE, every, now) or quiet_due(config, now) or release_look_due(config, now)


def quiet_minutes(config):
    """auto_review.quiet_minutes as a whole number, 0 or more (0: never wait); one that is not a number: its default."""
    try:
        return max(0, int(config["auto_review"].get("quiet_minutes")))
    except (TypeError, ValueError):
        return AUTO_DEFAULTS["quiet_minutes"]


def quiet_until(config, entry):
    """When a queued PR's background pass may start while it waits for its author (its entry's "wait": some of the
    reviewer's comments were open and unanswered at its event): quiet_minutes after its newest event (its "at"), and
    never later than 3 x quiet_minutes after the event that started the wait (the wait's "since"). None when it need
    not wait: no wait, quiet_minutes 0, Review now (asked), its one more try after its time limit (retried)."""
    quiet, wait = quiet_minutes(config), entry.get("wait")
    if not quiet or not isinstance(wait, dict) or entry.get("asked") or entry.get("retried"):
        return None
    try:
        return min(parse_stamp(entry["at"]) + timedelta(minutes=quiet),
                   parse_stamp(wait["since"]) + timedelta(minutes=3 * quiet))
    except (KeyError, TypeError, ValueError):
        return None


def release_look_due(config, now=None):
    """True when the quick look for a new release is due: updates are on (update_check_interval) and the last look
    (LOOK_FILE) is RELEASE_LOOK old, less 30 s (a start a few seconds early still looks). A Mac that slept past it
    looks at the first start after it wakes: launchd starts a job whose interval passed in sleep at the wake."""
    try:
        every = int(config.get("update_check_interval") or 0)
    except (TypeError, ValueError):
        return False
    return every > 0 and not recent(config["state_dir"], LOOK_FILE, RELEASE_LOOK - 30, now or clock())


def quiet_due(config, now):
    """True when a queued PR's quiet wait ended since the last check and since the last start step alone: the tick
    then starts it (pr-watchd.py), not the next check, which may be an hour away. Not in Manual or paused (only
    Check now, or Resume and a check, starts it then)."""
    state = config["state_dir"]
    try:
        with open(os.path.join(state, "background", "queue.json")) as source:
            entries = json.load(source)
    except (OSError, ValueError):
        return False
    marks = [parse_stamp(stamp) for stamp in (mark_of(state, DONE_FILE), mark_of(state, QUIET_FILE)) if stamp]
    since = max(marks) if marks else None
    for entry in entries if isinstance(entries, list) else []:
        end = quiet_until(config, entry) if isinstance(entry, dict) else None
        if end and end <= now and (since is None or end > since):
            return True
    return False


def interval_of(config):
    """check_interval as the chip and the Health panel show it: one that is not a number (config.json edited by hand)
    counts as its default, so they stay up. The watcher checks nothing then (tick_due): setup.stops_at_start says so."""
    try:
        return int(config["check_interval"])
    except (TypeError, ValueError):
        return DEFAULTS["check_interval"]


def ask_check(config):
    """Asks the watcher for a PR check at its next tick (10 s), as Check now does (CHECK_NOW_FILE), e.g. when a review
    pass ended, so the watcher's facts follow it at once. Only while it checks by itself: never paused, shut down, in
    Manual (only Check now checks then) or outside the working hours (the slow check, or none, is theirs), unless a
    PR asked for with Review now waits in line: what you press runs now. True when asked."""
    if off_state(config) or pause_state(config) or not interval_of(config) or (after_hours(config)
                                                                               and not asked_in_line(config)):
        return False
    try:
        with open(os.path.join(config["state_dir"], CHECK_NOW_FILE), "a"):
            return True
    except OSError:
        return False


def asked_in_line(config):
    """True when a PR asked for with Review now waits in line for a background pass (<state_dir>/background/
    queue.json, bin/background.py)."""
    try:
        with open(os.path.join(config["state_dir"], "background", "queue.json")) as source:
            entries = json.load(source)
    except (OSError, ValueError):
        return False
    return isinstance(entries, list) and any(isinstance(entry, dict) and entry.get("asked") for entry in entries)


def after_hours_every(config):
    """after_hours_interval: seconds between PR checks outside the working hours (0: Off, none until they start). One
    that is not a number counts as its default."""
    try:
        return max(0, int(config.get("after_hours_interval")))
    except (TypeError, ValueError):
        return DEFAULTS["after_hours_interval"]


def after_hours(config, now=None):
    """True outside the working hours at `now` (default: the clock), in the local time zone."""
    return not working_hours(config, (now or clock()).astimezone())["active"]


def check_every(config, now=None):
    """The seconds between two PR checks in force at `now`: check_interval in the working hours, after_hours_interval
    outside them (None: Off, no check until they start). 0 is Manual (only Check now checks), day and night."""
    every = interval_of(config)
    if every and after_hours(config, now):
        return after_hours_every(config) or None
    return every


def after_hours_idle(config, now=None):
    """True outside the working hours when no slow check is due: Off, or the last check ended less than
    after_hours_interval ago. A start of the tick then runs the update step alone (pr-watchd.py)."""
    now = now or clock()
    if not after_hours(config, now):
        return False
    every = after_hours_every(config)
    return not every or recent(config["state_dir"], DONE_FILE, every, now)


def hours_edge(config, now=None, began=True):
    """began: when the working hours in force at `now` began; else the next time they start. UTC; None when that is
    not so (outside them, or inside them for the next start) or when they are all day or off."""
    local = (now or clock()).astimezone()
    hours = working_hours(config, local)
    if not hours["on"] or hours["from"] == hours["to"] or hours["active"] != began:
        return None
    hour, minute = map(int, hours["from"].split(":"))
    edge = local.replace(tzinfo=None, hour=hour, minute=minute, second=0, microsecond=0)   # a wall-clock time
    if began and edge > local.replace(tzinfo=None):
        edge -= timedelta(days=1)
    elif not began and edge <= local.replace(tzinfo=None):
        edge += timedelta(days=1)
    return edge.astimezone().astimezone(timezone.utc)  # its own offset: a day that changes the clocks is right


def checks_due_since(config, stamp, now=None):
    """How far back checks are counted as due, for "late": the later of `stamp` (the last check) and the start of
    the working hours in force (the first check of the morning follows a long night). A stamp, or None."""
    began = hours_edge(config, now)
    began = began.strftime(STAMP) if began else None
    return max(filter(None, (stamp, began)), default=None)


def next_check(config, now=None):
    """Outside the working hours: when the next PR check starts (a stamp): after_hours_interval after the end of the
    last one, at the latest the start of the hours (Off: that start). None inside them and in Manual."""
    now = now or clock()
    if not interval_of(config) or not after_hours(config, now):
        return None
    start = hours_edge(config, now, began=False)
    every, end = after_hours_every(config), last_end(config)
    slow = parse_stamp(end) + timedelta(seconds=every) if every and end else now if every else None
    return min(filter(None, (slow, start))).strftime(STAMP)


def mark_of(state_dir, name):
    """The stamp in one of the watcher's marks (".pr-watchd.last": when the last check started; DONE_FILE: when it
    ended), or None."""
    try:
        with open(os.path.join(state_dir, name)) as mark:
            stamp = mark.read().strip()
        parse_stamp(stamp)
        return stamp
    except (OSError, ValueError):
        return None


def last_end(config):
    """When the last check ended (DONE_FILE, written also after one that broke); from a version without that mark,
    when the last one finished (health.json). None before the first."""
    return mark_of(config["state_dir"], DONE_FILE) or read_health(config).get("finishedAt")


def recent(state_dir, name, seconds, now):
    """True while mark `name` is less than `seconds` old (one in the future is not: the clock was set back)."""
    stamp = mark_of(state_dir, name)
    return bool(stamp) and 0 <= (now - parse_stamp(stamp)).total_seconds() < seconds


# ---------- pause ----------

def pause_path(config):
    return os.path.join(config["state_dir"], PAUSE_FILE)


def pause_state(config, raw=False):
    """{"since", "until"} while paused (until None = until resumed), else None. A timed pause that has run
    out is None (raw=True returns it anyway, so the watcher can clear it)."""
    try:
        with open(pause_path(config)) as held:
            info = json.load(held)
    except (OSError, ValueError):
        return None
    info = {"since": info.get("since"), "until": info.get("until")}
    if not raw and info["until"]:
        try:
            if parse_stamp(info["until"]) <= clock():
                return None
        except ValueError:
            return None
    return info


paused = pause_state


def set_paused(config, seconds=0):
    """Writes the pause file; seconds > 0 is a timed pause. Returns its end, or None (until resumed)."""
    os.makedirs(config["state_dir"], exist_ok=True)
    until = None
    if seconds and int(seconds) > 0:
        until = (datetime.now(timezone.utc) + timedelta(seconds=int(seconds))).strftime(STAMP)
    write_json(pause_path(config), {"since": now(), "until": until})
    return until


def clear_paused(config):
    try:
        os.remove(pause_path(config))
        return True
    except OSError:
        return False


# ---------- shut down (off until Power on) ----------

def off_path(config):
    return os.path.join(config["state_dir"], OFF_FILE)


def off_state(config):
    """{"since"} while the watcher is shut down (Shut down on the dashboard: out of launchd, disabled, also after a
    restart), else None. Pause stops only the PR checks; off stops everything, updates too."""
    try:
        with open(off_path(config)) as off:
            info = json.load(off)
    except (OSError, ValueError):
        return None
    return {"since": info.get("since") if isinstance(info, dict) else None}


def set_off(config, since=None):
    os.makedirs(config["state_dir"], exist_ok=True)
    write_json(off_path(config), {"since": since or now()})


def wait_idle(config, seconds):
    """Waits up to `seconds` for a running check (and an update step) to end: each holds its lock file for its whole
    run. Shut down writes its marker first, so a check that runs skips what is left of it (paused_meanwhile) and ends
    soon; stopping it in the middle could leave a review started with no record, or an update half applied.
    Returns True when none runs."""
    end = time.time() + seconds
    while True:
        busy = False
        for name in (".pr-watchd.lock", ".update.lock"):
            try:
                with open(os.path.join(config["state_dir"], name)) as lock:
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    fcntl.flock(lock, fcntl.LOCK_UN)
            except BlockingIOError:
                busy = True
            except OSError:                             # no lock file: nothing of that kind ran here yet
                pass
        if not busy or time.time() >= end:
            return not busy
        time.sleep(0.5)


def clear_off(config):
    try:
        os.remove(off_path(config))
        return True
    except OSError:
        return False


# ---------- health (written by the watcher at the end of each cycle) ----------

def health_path(config):
    return os.path.join(config["state_dir"], HEALTH_FILE)


def read_health(config):
    """What the watcher's last cycle found: startedAt, finishedAt, lastGoodAt, badSince, repos, logins."""
    return read_state(health_path(config), state_dir=config["state_dir"])


def write_text(path, text):
    """Writes a file whole or not at all: a new file next to it, then renamed over it, so a reader (or a crash, or a
    full disk) never leaves half a file. Each writer has its own temporary file. Raises OSError (a read-only folder,
    a full disk); the old file then stays as it was."""
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    tmp = os.path.join(folder, f".{os.path.basename(path)}.{random.getrandbits(48):012x}.tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o666)   # the umask decides, as open() did before
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as out:
            out.write(text)
        os.replace(tmp, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.remove(tmp)
        raise


def write_json(path, data):
    write_text(path, json.dumps(data, indent=1, sort_keys=True))


def sweep_temp(folder, older=3600, now=None):
    """Removes the temporary files write_text left in `folder` (".<name>.<random>.tmp") when its process was killed
    mid-write (a repo's read stopped at its time limit): those older than `older` seconds. Returns how many."""
    gone, now = 0, now or time.time()
    try:
        names = os.listdir(folder)
    except OSError:
        return 0
    for name in names:
        path = os.path.join(folder, name)
        try:
            if name.startswith(".") and name.endswith(".tmp") and now - os.path.getmtime(path) > older:
                os.remove(path)
                gone += 1
        except OSError:
            pass
    return gone


STATE_SOURCE = "state"                                 # the Errors panel's source of a broken state file


def read_state(path, default=None, kind=dict, state_dir=None):
    """A state file of pr-watch's own (JSON), or `default` ({}) when it is not there. One that does not parse, or
    is not a `kind`, is broken: it is kept as <file>.broken (the one before replaced), the caller starts again from
    `default` and writes a new one at its next save, and the Errors panel says so once (a warning: nothing of yours
    is lost, the file only remembers what pr-watch saw). One that cannot be read (no permission) is an error there,
    and left where it is."""
    default = {} if default is None else default
    try:
        with open(path, encoding="utf-8") as saved:
            data = json.load(saved)
        if isinstance(data, kind):
            return data
        why = f"it holds a {type(data).__name__}, not a {kind.__name__}"
    except FileNotFoundError:
        return default
    except ValueError as failure:                      # not JSON (UnicodeDecodeError is one too)
        why = f"it is not valid JSON ({one_line(failure, 120)})"
    except OSError as failure:
        report(STATE_SOURCE, "error", f"{os.path.basename(path)} cannot be read: {failure.strerror or failure}",
               detail=path, fix_hint=f"Give your user read and write access to {os.path.dirname(path)}.",
               state_dir=state_dir)
        return default
    kept = path + ".broken"
    try:
        os.replace(path, kept)
    except FileNotFoundError:                          # another reader kept it a moment ago
        return default
    except OSError as failure:
        kept = f"not kept ({failure.strerror or failure})"
    report(STATE_SOURCE, "warning", f"{os.path.basename(path)} was broken and was started again",
           detail=f"{path}: {why}; kept as {kept}",
           fix_hint="Nothing to do: pr-watch rebuilds it at its next check. The broken copy is kept next to it "
                    "for a bug report (Support bundle).", state_dir=state_dir)
    return default


RATE_LIMIT = re.compile(r"(?i)rate limit|http 429\b|too many requests|abuse detection")


def failure_kind(text):
    """"auth" (gh not logged in), "rate" (the login's GitHub rate limit is used up: 403 or 429), "forbidden" (any
    other 403: no access, or SSO not authorised for the token), "repo" (the repo is not there, or this login cannot
    see it), "refused" (422: GitHub would not take the change), "down" (GitHub answers 502/503/504: its side),
    "offline" (this Mac cannot reach the host: a timeout, a refused or reset connection, a DNS failure; the VPN or
    the network) or "error" (anything else), from an error text. The command in front of it ("gh api
    repos/acme/saml-gw: ") is left out: a repo's name is no answer."""
    low = GH_COMMAND.sub("", one_line(text)).lower()
    if RATE_LIMIT.search(low):
        return "rate"
    if any(word in low for word in ("not logged in", "gh auth login", "authentication", "http 401", "bad credentials",
                                    "requires authentication")):
        return "auth"
    if any(word in low for word in ("http 403", "saml", "resource not accessible", "must have admin rights")):
        return "forbidden"
    if any(word in low for word in ("could not resolve to a", "http 404", "repository not found")):
        return "repo"                                   # GraphQL "Could not resolve to a Repository", REST 404
    if any(word in low for word in ("http 422", "unprocessable entity", "validation failed")):
        return "refused"
    if any(word in low for word in ("http 502", "http 503", "http 504", "bad gateway", "service unavailable",
                                    "gateway timeout")):
        return "down"
    if any(word in low for word in ("could not resolve host", "connection", "connecting", "timeout", "timed out",
                                    "network", "no such host", "unreachable", "dial tcp", "tls handshake", "eof",
                                    "deadline exceeded")):
        return "offline"
    return "error"


def unreachable_text(host, since=None):
    """What an "offline" failure says: the host this Mac cannot reach, and what to check."""
    return f"Can't reach {host} from this Mac" + (f" since {since}" if since else "") + " · check the VPN or the network"


NETWORK = "network"                                    # the Errors panel's source of a host this Mac cannot reach


def network_failure(failure, host, place, detail=None, state_dir=None, at=None):
    """A failure on the way to `host` ("offline": the network or the VPN; "down": GitHub's 5xx) is one record for
    every repo and the update check that meet it (report's group "<kind>:<host>"), naming them; `place` is the
    one that met it now. Returns True when it was one (recorded), False for any other failure (the caller reports
    it as before)."""
    text = one_line(failure)
    kind = failure_kind(text)
    if kind not in ("offline", "down", "rate"):
        return False
    severity, hint, link = failure_advice(text, host)
    message = unreachable_text(host) if kind == "offline" else f"GitHub down on {host}" if kind == "down" \
        else f"GitHub's rate limit used up on {host}"
    report(NETWORK, severity, message, detail=detail or f"{place}: {text}", fix_hint=hint, link=link,
           state_dir=state_dir, at=at, repo=place, recovers=True, group=f"{kind}:{host}")
    return True


def network_recovered(host, state_dir=None, at=None):
    """`host` answered: its "can't reach", "GitHub down" and "rate limit" records work again."""
    for kind in ("offline", "down", "rate"):
        recovered(NETWORK, "", state_dir=state_dir, at=at, group=f"{kind}:{host}")


REPO_MISSING = "repo not found or no access"          # what a "repo" failure says on the chip and the banner


def failure_advice(text, host="github.com", repo_url=None):
    """(severity, fix hint, link) for a failed GitHub call, by its kind (failure_kind): what the Errors panel says."""
    if str(text).startswith("gh is logged in as "):        # login_problem's wrong login, not its "cannot tell who"
        return ("critical", "Set Your login in ⚙ Settings to the account gh uses, or log gh in as yours "
                            "(⚙ Settings → Re-run setup → Log in). Nothing is posted until they match.", None)
    kind = failure_kind(text)
    if kind == "auth":
        return ("critical", f"Log gh in to {host}: ⚙ Settings → Re-run setup → Log in "
                            f"(or gh auth login --hostname {host}).", None)
    if kind == "rate":
        return ("warning", "Nothing to do: GitHub limits the calls of one login per hour, and the checks go on by "
                           "themselves once it resets. A longer check interval uses fewer.", None)
    if kind == "forbidden":
        return ("error", "Your login may not do this here: check its access to the repo on GitHub, and for an "
                         "organisation with SSO, authorise gh's token (gh auth refresh).", repo_url)
    if kind == "repo":
        return "error", "Check the repo's name in ⚙ Settings, and that your login can open it on GitHub.", repo_url
    if kind == "refused":
        return ("error", "GitHub would not take this change (the PR may have moved on); the next check looks "
                         "again.", repo_url)
    if kind == "offline":
        return "warning", "Check the VPN or the network; it is tried again at the next check.", None
    if kind == "down":
        return ("warning", "Nothing to do: it is tried again at the next check.",
                "https://www.githubstatus.com" if host == "github.com" else None)
    return "error", "It is tried again at the next check.", repo_url


# ---------- errors: one record per distinct error, in <state_dir>/errors.log (the dashboard's Errors panel) ----------

ERRORS_FILE = "errors.log"
ERRORS_MAX = 256 * 1024                                # bytes; above it the oldest records move to errors.log.1
SEVERITIES = ("info", "warning", "error", "critical")
REOPEN_AFTER = timedelta(hours=1)                      # an acknowledged error this long gone comes back when it recurs
                                                       # (unless its caller says when it works again: recovered())
DETAIL_MAX = 4000
SECRETS = (                                            # blanked out before anything is written
    (re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{16,}|github_pat_\w{20,}|xox[abpr]-[A-Za-z0-9-]{10,})"), "<secret>"),
    (re.compile(r"(?i)\b(authorization:\s*(?:token|bearer|basic)\s+)\S+"), r"\1<secret>"),
    (re.compile(r"(?i)\b(bearer\s+)[\w.~+/=-]{12,}"), r"\1<secret>"),
    (re.compile(r"(?i)(\b[a-z][a-z0-9+.-]*://)[^/\s:@]+:[^/\s@]+@"), r"\1<secret>@"),     # user:password@host
    (re.compile(r"(?i)([?&](?:t|token|access_token|key|password|secret|sig)=)[^&#\s]+"), r"\1<secret>"),
    (re.compile(r'(?i)((?:\b|_)(?:password|passwd|secret|token|api[_-]?key)"?\s*[=:]\s*"?)[^\s,;&"]+'),
     r"\1<secret>"),                                   # token: x, GH_TOKEN=x, {"token": "x"}
)
VARYING = (                                            # what changes from one time an error happens to the next
    (re.compile(r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d(?::\d\d(?:\.\d+)?)?Z?"), "<time>"),
    (re.compile(r"\b\d\d?:\d\d(?::\d\d)?\b"), "<time>"),
    (re.compile(r"(?i)\brequest[ _-]?id\b[\s:=]*[\w:-]+"), "request id <id>"),
    (re.compile(r"(?i)\b[0-9a-f]{4,}(?::[0-9a-f]{4,}){3,}\b"), "<id>"),       # GraphQL's "Please include `D2E4:…`"
    (re.compile(r"(?i)\b(?=[0-9a-f-]*\d)[0-9a-f]{7,}(?:-[0-9a-f]+)*\b"), "<id>"),       # commits, uuids
    (re.compile(r"(?<!HTTP )\b\d+\b"), "#"),             # PR numbers, counts, seconds; an HTTP status stays
)


def redact(text):
    for pattern, blank in SECRETS:
        text = pattern.sub(blank, text)
    return text


def error_key(source, message, repo=None):
    """What makes two errors the same: the source, the repo it is about (whole: svc-1 and svc-2 are two repos) and
    the message without its numbers, ids and times, so "gh api repos/acme/web/pulls/77/reviews: HTTP 502" and
    ".../pulls/81/reviews: HTTP 502" are one error."""
    text = " ".join(str(message).split())
    for pattern, same in VARYING:
        text = pattern.sub(same, text)
    return f"{source}|" + (f"{repo}|" if repo else "") + text.lower()


def group_key(source, group):
    """The key of a group's one record (report): whole, as a host's name keeps its numbers (ghe-1 and ghe-2)."""
    return f"{source}|group|{str(group).lower()}"


def errors_path(state_dir, older=False):
    return os.path.join(state_dir, ERRORS_FILE + (".1" if older else ""))


TEXTS = ("id", "key", "source", "severity", "message", "detail", "fixHint", "link", "firstSeen", "lastSeen",
         "recoveredAt", "acknowledgedAt", "notice", "noticeAt", "failingSince")   # a record's text fields (or null)


def well_formed(record):
    """A record as report() writes it: an id, a lastSeen stamp (and noticeAt, when there is one), a whole count, text
    where text belongs."""
    try:
        return isinstance(record, dict) and bool(record.get("id")) and isinstance(record.get("count", 0), int) \
            and all(isinstance(record.get(field), (str, type(None))) for field in TEXTS) \
            and bool(parse_stamp(record["lastSeen"])) \
            and (not record.get("noticeAt") or bool(parse_stamp(record["noticeAt"])))
    except (KeyError, TypeError, ValueError):
        return False


def read_errors(state_dir, older=False):
    """The records of errors.log (errors.log.1 with older=True), oldest first. A line that does not parse, or is
    not a record as report() writes it (a bad byte, a hand edit), is skipped: it never stops the panel or report()."""
    try:
        with open(errors_path(state_dir, older), errors="replace") as source:
            lines = source.readlines()
    except (OSError, ValueError):
        return []
    records = []
    for line in lines:
        try:
            record = json.loads(line)
        except ValueError:
            continue
        if well_formed(record):
            records.append(record)
    return records


def save_lines(path, records):
    """JSON lines, written whole and then put in place (a reader never sees half a file), readable by this user only."""
    fd = os.open(path + ".tmp", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as out:
        out.writelines(json.dumps(record, sort_keys=True) + "\n" for record in records)
    os.replace(path + ".tmp", path)


def write_errors(state_dir, records):
    """errors.log, oldest first. Above ERRORS_MAX the oldest records (acknowledged ones first) go to errors.log.1,
    which they replace, until errors.log is at most half of it."""
    records = sorted(records, key=lambda record: record["lastSeen"])
    sizes = [len(json.dumps(record, sort_keys=True)) + 1 for record in records]
    if sum(sizes) > ERRORS_MAX:
        order = sorted(range(len(records)), key=lambda i: (not records[i].get("acknowledged"), records[i]["lastSeen"]))
        left, moved = sum(sizes), set()
        for i in order:
            if left <= ERRORS_MAX // 2:
                break
            moved.add(i)
            left -= sizes[i]
        save_lines(errors_path(state_dir, older=True), [record for i, record in enumerate(records) if i in moved])
        records = [record for i, record in enumerate(records) if i not in moved]
    save_lines(errors_path(state_dir), records)


# The plist's guard (launchd/pr-watch.plist.template) writes this record itself when the scripts are gone (the app in the
# Trash): no Python of pr-watch is left to run. Its key and id are report()'s for it (tests/test_install.py checks).
SCRIPTS_GONE = "The watcher stopped: its scripts are gone (was PR Watch moved to the Trash without Uninstall?)"
SCRIPTS_GONE_MARK = ".scripts-gone"


def scripts_back(state_dir):
    """The watcher runs again after its guard said its scripts were gone: that record (one line per time they went,
    as the guard only appends) becomes one, marked recovered, and the guard may say it again the next time."""
    marker = os.path.join(state_dir, SCRIPTS_GONE_MARK)
    if not os.path.exists(marker):
        return
    key = error_key("watcher", SCRIPTS_GONE)

    def fold(records):
        same = [record for record in records if record.get("key") == key]
        if len(same) > 1:
            same[0].update(count=sum(int(record.get("count") or 1) for record in same), lastSeen=same[-1]["lastSeen"],
                           detail=same[-1].get("detail"), acknowledged=False, acknowledgedAt=None)
            records[:] = [record for record in records if record.get("key") != key or record is same[0]]
    change_errors(state_dir, fold)
    recovered("watcher", SCRIPTS_GONE, state_dir=state_dir)
    with contextlib.suppress(OSError):
        os.remove(marker)


def change_errors(state_dir, change):
    """change(records) on errors.log under its lock, then the records written back: two processes (the watcher and
    the dashboard) never lose each other's. Returns what change returned, or None when the state folder is gone
    (uninstall --purge: it is not made again here) or the lock stayed taken for 5 s."""
    if not state_dir or not os.path.isdir(state_dir):
        return None
    with open(errors_path(state_dir) + ".lock", "a") as lock:
        for _ in range(100):
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                time.sleep(0.05)
        else:
            return None
        records = read_errors(state_dir)
        result = change(records)
        write_errors(state_dir, records)
        return result


def report(source, severity, message, detail=None, fix_hint=None, link=None, state_dir=None, at=None, repo=None,
           recovers=False, quiet=False, group=None):
    """Records one error in <state_dir>/errors.log (the dashboard's Errors panel) and returns its record, or None
    when it could not be written. Never raises: a failure to report must not stop what failed.

    One record per distinct error (error_key: the source, the repo, and the message without its numbers, ids and
    times): a repeat counts up, moves lastSeen and keeps the newest message, detail, fix hint and link. source: the
    part that failed ("watcher", "dashboard", "updates", "reference repos", "settings", "background job", "setup",
    "team presets", "background reviews", "review passes", "health"); severity: info, warning, error or critical;
    repo: the name of the repo it is about, if any. Tokens and passwords are blanked out first. The record returned
    has "new": True for an error not seen before, or one that happens again after it stopped. Such a comeback is no
    longer acknowledged, unless it was announced and is back before it stayed fixed STAYS_FIXED (fixing: the same
    stretch). It stopped when recovered() was called for it; or, when the caller never calls recovered()
    (recovers=False), when an hour went by without it. recovers=True: only recovered() says so, as a check every
    hour or a Mac asleep is not a stop.

    An error or critical one is also announced (next_notice): a notification the first time in each stretch, and
    "still failing" every errors.still_failing_minutes while it goes on; announce_recovered() says it works again
    once it stayed fixed STAYS_FIXED, so an error that comes and goes stays one stretch. The record keeps the last
    announcement (notice, noticeAt), written under the same lock as the count, so the watcher and the dashboard
    never announce one event twice; the dashboard shows it as a toast too. A critical error of the health check
    that errors.log cannot take is announced all the same (unwritten). quiet=True: recorded, not announced (an
    automatic update that failed is tried again by itself 30 min later, without a notification).

    group: one record for one failure met in several places (network_failure: "offline:<host>"), whatever the
    message: `repo` then names the place, and the record lists the places of this stretch after its message."""
    try:
        at = at or clock().strftime(STAMP)
        config = settings_or_defaults()
        state_dir = state_dir or config["state_dir"]
        message = one_line(redact(str(message or "(no message)")))
        detail = redact(str(detail)).strip() if detail else None
        if detail and len(detail) > DETAIL_MAX:
            detail = "…" + detail[-DETAIL_MAX:]              # a traceback ends with what matters
        key = group_key(source, group) if group else error_key(source, message, repo)
        fields = {"severity": severity if severity in SEVERITIES else "error", "message": message, "detail": detail,
                  "fixHint": one_line(redact(fix_hint)) if fix_hint else None, "lastSeen": at,
                  "link": redact(link) if isinstance(link, str) and re.match(r"https?://", link) else None}

        def add(records):
            record = next((found for found in records if found.get("key") == key), None)
            if record is None:
                record = {"id": hashlib.sha1(key.encode()).hexdigest()[:12], "key": key, "source": source,
                          "count": 0, "firstSeen": at, "acknowledged": False, "acknowledgedAt": None}
                records.append(record)
                new = True
            else:                                       # it stopped: recovered since, or quiet for an hour
                new = (record.get("recoveredAt") or "") >= record["lastSeen"] \
                    or not recovers and parse_stamp(at) - parse_stamp(record["lastSeen"]) > REOPEN_AFTER
            if new and not fixing(record, at):          # a new stretch: announced afresh, and no longer acknowledged
                record.update(acknowledged=False, acknowledgedAt=None, notice=None, noticeAt=None, failingSince=at,
                              places=[])
            record.update(fields, count=int(record.get("count") or 0) + 1, recoveredAt=None)
            if group:
                places = record.get("places")
                places = [place for place in places if isinstance(place, str)] if isinstance(places, list) else []
                record["places"] = places + [repo] if repo and repo not in places else places
                if record["places"]:
                    record["message"] = f"{message} ({', '.join(record['places'])})"
            notice = None if quiet else next_notice(record, at, config)
            if notice:
                record.update(notice=notice, noticeAt=at)
            return dict(record, new=new, announce=bool(notice) and not same_cause(records, record))
        try:
            record = change_errors(state_dir, add)
        except OSError:                                 # errors.log cannot be written: read-only folder, full disk
            return unwritten(key, source, fields, at, state_dir, config)
        if record and record["announce"]:
            announce(record, state_dir, config)
        return record
    except Exception:                                   # reporting never breaks the caller
        return None


def recovered(source, message, state_dir=None, at=None, repo=None, prefix=False, but=None, group=None):
    """The error `message` of `source` (about `repo`) works again (the watcher saw that step run fine): its record
    says since when, and once acknowledged it comes back the next time it happens. prefix=True: every error of
    `source` whose message starts with `message`, but the one whose message is `but` (a part that fails in another
    way now). group: the record of that group (report), whatever the message. One that was announced is announced
    again once it stays fixed (announce_recovered). Never raises."""
    key = group_key(source, group) if group else error_key(source, one_line(redact(str(message))), repo)
    kept = error_key(source, one_line(redact(str(but))), repo) if but else None

    def matches(found):
        return (found.startswith(key) if prefix else found == key) and found != kept

    def mark(records):
        when = at or clock().strftime(STAMP)
        for record in records:
            if matches(record.get("key") or "") and not record.get("recoveredAt"):
                record["recoveredAt"] = when
    try:
        for found in [found for found in UNWRITTEN if matches(found)]:
            del UNWRITTEN[found]
        state_dir = state_dir or settings_or_defaults()["state_dir"]
        if any(matches(record.get("key") or "") and not record.get("recoveredAt")
               for record in read_errors(state_dir)):   # nothing to mark: no lock, no write
            change_errors(state_dir, mark)
    except Exception:                                   # reporting never breaks the caller
        pass


# ---------- announcing errors: a notification, and a toast on the dashboard ----------

NOTICE_SEVERITIES = ("error", "critical")              # a warning or an info shows only in the Errors panel
SAME_CAUSE = timedelta(minutes=10)                     # errors with one cause announced this close: one notification
STAYS_FIXED = timedelta(minutes=10)                    # an announced error fixed this long is announced as working
                                                       # again; one back before that goes on in the same stretch
GH_COMMAND = re.compile(r"^gh [^:]*: ")                # what gh() puts in front of a failure: "gh pr list: "
UNWRITTEN = {}                                         # error key -> its last announcement, for a critical error of
                                                       # the health check errors.log could not take (this process)


def fixing(record, at):
    """True while an announced error works again but has not stayed so STAYS_FIXED: "works again" is not said
    yet, and if it happens again now, that is the same stretch (no new "failed", "still failing" keeps its time)."""
    return record.get("notice") in ("failing", "still") and bool(record.get("recoveredAt")) \
        and parse_stamp(at) - parse_stamp(record["recoveredAt"]) < STAYS_FIXED


def announce_recovered(state_dir=None, at=None):
    """Announces "works again" for each announced error that stayed fixed STAYS_FIXED since recovered() said so.
    The watcher calls it after each check, the dashboard's health check every 5 min. Never raises."""
    at = at or clock().strftime(STAMP)

    def fixed(record):
        return record.get("notice") in ("failing", "still") and bool(record.get("recoveredAt")) \
            and not fixing(record, at)

    def mark(records):
        told = []
        for record in records:
            if fixed(record):
                record.update(notice="recovered", noticeAt=at)
                if not same_cause(records, record):
                    told.append(dict(record))
        return told
    try:
        config = settings_or_defaults()
        state_dir = state_dir or config["state_dir"]
        if any(fixed(record) for record in read_errors(state_dir)):   # nothing to say: no lock, no write
            for record in change_errors(state_dir, mark) or []:
                announce(record, state_dir, config)
    except Exception:                                   # reporting never breaks the caller
        pass


def unwritten(key, source, fields, at, state_dir, config):
    """A critical error of the health check that errors.log cannot take (the state folder read-only, the disk full)
    is announced all the same: the first time, then "still failing" as a recorded one. Its last announcement is kept
    in this process (the dashboard runs the health check every 5 min, and its State folder line names the cause);
    recovered() forgets it. Not the watcher's: each check is a new process, and would announce it again. Returns
    None: nothing is recorded."""
    if fields["severity"] != "critical" or source != "health":
        return None
    last = UNWRITTEN.get(key)
    every = still_failing_minutes(config)
    if last and not (every and parse_stamp(at) - parse_stamp(last["noticeAt"]) >= timedelta(minutes=every)):
        return None
    record = dict(fields, id=hashlib.sha1(key.encode()).hexdigest()[:12], key=key, source=source, noticeAt=at,
                  notice="still" if last else "failing", failingSince=last["failingSince"] if last else at)
    UNWRITTEN[key] = record
    announce(record, state_dir, config)
    return None


def settings_or_defaults():
    """The config, or the defaults when config.json cannot be read (reporting that must still work)."""
    try:
        return load(allow_missing=True)
    except Exception:
        return expand({})


def still_failing_minutes(config):
    try:
        return max(0, int(config["errors"]["still_failing_minutes"]))
    except (KeyError, TypeError, ValueError):
        return ERRORS_DEFAULTS["still_failing_minutes"]


def next_notice(record, at, config):
    """What to announce about a record just counted: "failing" (not announced yet in this stretch), "still" (still
    failing still_failing_minutes after the last announcement; not once acknowledged: you know), or None. Only an
    error or critical one."""
    if record.get("severity") not in NOTICE_SEVERITIES:
        return None
    if record.get("notice") in (None, "recovered") or not record.get("noticeAt"):
        if "notice" not in record and record.get("acknowledged"):   # from before notifications, acknowledged: you know
            return None
        return "failing"
    every = still_failing_minutes(config)
    if record.get("acknowledged") or not every:
        return None
    return "still" if parse_stamp(at) - parse_stamp(record["noticeAt"]) >= timedelta(minutes=every) else None


def cause(record):
    """What errors must share to be one notification: gh logged out on a host, or GitHub down (their fix hint names
    the host); else the same failure in another step or repo, whatever gh command met it ("web watch failed: gh pr
    list: X", "web: GitHub read failed: gh api repos/acme/web: X"). A fix hint that fits any error ("It is tried
    again at the next check.") joins nothing."""
    message = record.get("message") or ""
    if failure_kind(message) in ("auth", "down", "offline") and record.get("fixHint"):
        return record["fixHint"]
    return error_key("", GH_COMMAND.sub("", message.split(" failed: ", 1)[-1]))


def same_cause(records, record):
    """True when another error with the same cause and severity got the same announcement in the last 10 minutes:
    gh logged out fails every repo's steps at once, and one notification says it. The record still keeps its
    announcement (the dashboard's toast counts them all)."""
    same = (cause(record), record.get("severity"), record.get("notice"))
    at = parse_stamp(record["noticeAt"])
    return any(other is not record and other.get("noticeAt")
               and (cause(other), other.get("severity"), other.get("notice")) == same
               and abs(at - parse_stamp(other["noticeAt"])) <= SAME_CAUSE for other in records)


def notice_text(record):
    """(text, subtitle) of a record's announcement: the notification and the dashboard's toast."""
    name, message = record.get("severity", "error").capitalize(), record["message"]
    if record.get("notice") == "recovered":                 # "web watch failed: HTTP 500" -> "web watch works again"
        failed = message.split(" failed", 1)[0] if " failed" in message else None
        return (f"{failed} works again" if failed else f"Fixed: {message}"), f"Recovered · {record['source']}"
    if record.get("notice") == "still":                     # its time as said when it is sent (noticeAt)
        since = when(record.get("failingSince") or record["firstSeen"], parse_stamp(record["noticeAt"]))
        return f"Still failing since {since}: {message}", f"{name} · {record['source']}"
    return message, f"{name} · {record['source']}"


def notifications_on(config, state_dir=None):
    """The Notifications switch: config "notifications", and no .pr-watchd.no-notify in the state folder."""
    return bool(config.get("notifications", True)) and not os.path.exists(
        os.path.join(state_dir or config["state_dir"], ".pr-watchd.no-notify"))


def announce(record, state_dir, config):
    """One notification for a record's announcement, while the Notifications switch is on and in the working hours
    (at the announcement's time); a critical error also with it off, and at night. None while paused (Pause: no
    notifications until you resume). A newer one about the same error replaces the older (terminal-notifier's
    group); a click opens its link."""
    here = dict(config, state_dir=state_dir or config["state_dir"])
    if pause_state(here) or off_state(here):           # off: as Pause, no notification at all
        return
    when = parse_stamp(record["noticeAt"]) if record.get("noticeAt") else None
    if record.get("severity") != "critical" and (not notifications_on(config, state_dir)
                                                 or after_hours(config, when)):
        return                                         # outside the working hours only a critical one
    text, subtitle = notice_text(record)
    notify(config, text, url=record.get("link"), group=f"pr-watch-error-{record['id']}", subtitle=subtitle)


def notices(state_dir, since):
    """The announcements made since `since` (a stamp), oldest first: the dashboard's toasts."""
    found = [record for record in read_errors(state_dir) if (record.get("noticeAt") or "") > since]
    return [{"id": record["id"], "notice": record["notice"], "at": record["noticeAt"],
             "severity": record.get("severity"), "text": notice_text(record)[0]}
            for record in sorted(found, key=lambda record: record["noticeAt"])]


def acknowledge(state_dir, ids=None, at=None):
    """Acknowledges the records with these ids (None: every open one). Returns how many it acknowledged."""
    at = at or clock().strftime(STAMP)

    def mark(records):
        done = 0
        for record in records:
            if not record.get("acknowledged") and (ids is None or record["id"] in ids):
                record.update(acknowledged=True, acknowledgedAt=at)
                done += 1
        return done
    return change_errors(state_dir, mark) or 0


def resolved(record):
    """True once a record needs nothing from you: acknowledged, or working again (recovered)."""
    return bool(record.get("acknowledged") or record.get("recoveredAt"))


def errors_summary(state_dir):
    """{"open": how many records are open (not resolved), "worst": their highest severity or None}: the Errors
    badge."""
    ranks = [SEVERITIES.index(record["severity"]) if record.get("severity") in SEVERITIES else 2
             for record in read_errors(state_dir) if not resolved(record)]
    return {"open": len(ranks), "worst": SEVERITIES[max(ranks)] if ranks else None}


def error_text(record):
    """One record as plain text: Copy details on the dashboard, and `prwatch.py errors`."""
    lines = [f"[{record.get('severity')}] {record.get('source')}: {record.get('message')}",
             ("once" if record.get("count") == 1 else f"{record.get('count')} times")
             + f", first seen {record.get('firstSeen')}, last seen {record.get('lastSeen')}"
             + (f", recovered {record['recoveredAt']}" if record.get("recoveredAt") else "")
             + (f", acknowledged {record['acknowledgedAt']}" if record.get("acknowledged") else "")]
    if record.get("fixHint"):
        lines.append(f"Fix: {record['fixHint']}")
    if record.get("link"):
        lines.append(f"Link: {record['link']}")
    if record.get("detail"):
        lines += ["Detail:", record["detail"]]
    return "\n".join(lines)


# ---------- support bundle: what a bug report needs, in one zip ----------

SUPPORT_DIR = "support"                                # <state_dir>/support/: the bundles made, the newest 5 kept
SUPPORT_KEEP = 5
SUPPORT_TAIL = 512 * 1024                              # bytes of each log's end that go in
SUPPORT_LOGS = ("errors.log", "errors.log.1", "events.log", "actions.log", "settings.log", "dashboard.out",
                "pr-watchd.out")
SUPPORT_STATE = ("health.json", "update.json", "refs.json", "review-count.json")


def support_bundle(config, about=None, at=None):
    """Writes <state_dir>/support/pr-watch-support-<time>.zip and returns its path: about.json (`about`, e.g. the
    version, with this Mac's macOS and Python), the end of each log, the state files the Errors panel and the chip
    are made from, the broken copies read_state kept, and config.json. Every text goes through redact() first, so
    no token or password leaves the Mac; no review record, PR text or session goes in. Older bundles past the
    newest SUPPORT_KEEP are removed."""
    import platform
    state_dir = config["state_dir"]
    folder = os.path.join(state_dir, SUPPORT_DIR)
    os.makedirs(folder, exist_ok=True)
    stamp = (at or clock()).strftime("%Y%m%d-%H%M%S")
    path, again = os.path.join(folder, f"pr-watch-support-{stamp}.zip"), 1
    while os.path.exists(path):                        # two in the same second (the Mac and the phone)
        again += 1
        path = os.path.join(folder, f"pr-watch-support-{stamp}-{again}.zip")
    facts = dict(about or {}, made=(at or clock()).strftime(STAMP), macos=platform.mac_ver()[0] or platform.platform(),
                 python=platform.python_version(), stateDir=state_dir, config=config_path())
    files = [(name, os.path.join(state_dir, name), True) for name in SUPPORT_LOGS] \
        + [(name, os.path.join(state_dir, name), False) for name in SUPPORT_STATE] \
        + [(name, os.path.join(state_dir, name), False) for name in sorted(os.listdir(state_dir))
           if name.endswith(".broken")] \
        + [("config.json", config_path(), False)]
    fd, tmp = tempfile.mkstemp(prefix=".pr-watch-support-", suffix=".tmp", dir=folder)
    os.close(fd)
    try:
        with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as bundle:
            bundle.writestr("about.json", redact(json.dumps(facts, indent=1, sort_keys=True, default=str)))
            for name, source, tail in files:
                try:
                    with open(source, "rb") as found:
                        cut = tail and os.path.getsize(source) > SUPPORT_TAIL
                        if cut:
                            found.seek(os.path.getsize(source) - SUPPORT_TAIL)
                        text = found.read().decode("utf-8", "replace")
                        if cut:                        # from the first whole line: never half a token redact()
                            text = text.partition("\n")[2]          # cannot know
                except OSError:                        # not written yet, or not readable: left out
                    continue
                bundle.writestr(name, redact(text))
        os.replace(tmp, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.remove(tmp)
        raise
    os.chmod(path, 0o600)                              # the logs name your repos and PRs: yours only
    made = sorted(name for name in os.listdir(folder) if name.startswith("pr-watch-support-") and name.endswith(".zip"))
    for old in made[:-SUPPORT_KEEP]:
        with contextlib.suppress(OSError):
            os.remove(os.path.join(folder, old))
    return path


# ---------- gh ----------

def gh_env(host):
    env = dict(os.environ)
    env["GH_HOST"] = host
    return env


def one_line(text, limit=300):
    """An error text on one line (gh prints hints on extra lines; a log keeps one line per entry)."""
    return " ".join(str(text).split())[:limit]


# A failure on the way to GitHub, not an answer from it: tried again. "dial tcp …: i/o timeout", a reset, a DNS
# failure, gh's "error connecting to", GitHub's 502/503/504.
TRANSIENT = re.compile(r"timeout|timed out|deadline exceeded|connection reset|connection refused|no such host"
                       r"|could not resolve host|\beof\b|error connecting to|network is unreachable|dial tcp"
                       r"|http 50[234]\b", re.I)
NEVER_SENT = re.compile(r"dial tcp|no such host|could not resolve host|connection refused|error connecting to"
                        r"|network is unreachable|tls handshake", re.I)   # the request never reached GitHub
READS = {("pr", "list"), ("pr", "view"), ("pr", "diff"), ("pr", "checks"), ("pr", "status"), ("release", "list"),
         ("release", "view"), ("release", "download"), ("run", "list"), ("run", "view"), ("repo", "view"),
         ("auth", "status")}                           # gh commands that change nothing (api: by its method)
sleep = time.sleep                                     # the wait between tries; the tests replace it
UNREACHED = {}                                         # host -> when a call to it failed after all its tries
UNREACHED_FOR = 60                                     # seconds the other calls to that host try once: a cycle of
                                                       # many calls does not wait 14 s for each
# One check of the watcher gives up on a host at the first call that cannot reach it: host -> that call's error, and
# every later call to that host in the same check fails at once with it (no wait, no retries). None: not in a check
# (the dashboard, a pass). The watcher sets it for its check; its watch-prs.py gets PR_WATCH_GIVE_UP=1.
OUT_OF_REACH = {} if os.environ.get("PR_WATCH_GIVE_UP") == "1" else None


def transient(text):
    """True when a gh failure is the network's, worth another try: never a 4xx, a GraphQL error answer or bad JSON."""
    text = str(text)
    return bool(TRANSIENT.search(text)) and not re.search(r"(?i)http 4\d\d\b|graphql:", text)


def out_of_reach(text):
    """True when a failure says this Mac cannot reach the host (a timeout, a refused or reset connection, a DNS
    failure), not an answer from GitHub (a 5xx is GitHub's side: it answers, and fast). The command in front of it
    ("gh api graphql: ") is not read as a GraphQL answer."""
    text = GH_COMMAND.sub("", one_line(text))
    return transient(text) and failure_kind(text) == "offline"


def give_up(host, text):
    """In a check of the watcher (OUT_OF_REACH): a call to `host` failed on the network; the check's later calls to it
    fail at once with this error. Never for a rate limit: GraphQL's and the REST API's are separate, so the other
    calls may still answer."""
    if OUT_OF_REACH is not None and host not in OUT_OF_REACH and out_of_reach(text):
        OUT_OF_REACH[host] = one_line(text)


def reach(host):
    """Raises the error of the call that could not reach `host` earlier in this check of the watcher."""
    if OUT_OF_REACH and host in OUT_OF_REACH:
        raise RuntimeError(OUT_OF_REACH[host])


def is_write(args):
    """True when a gh call may change something on GitHub: an api call that is not a GET (gh posts when it has
    fields), a GraphQL mutation, any command not in READS."""
    args = [str(arg) for arg in args]
    if args[:1] != ["api"]:
        return tuple(args[:2]) not in READS
    method, fields, query, body = None, False, "", False
    for i, arg in enumerate(args):
        following = args[i + 1] if i + 1 < len(args) else ""
        if arg in ("-X", "--method"):
            method = following.upper()
        elif re.match(r"-X\w|--method=", arg):         # -XPOST, --method=POST
            method = re.sub(r"^(-X|--method=)", "", arg).upper()
        elif arg in ("-f", "-F", "--field", "--raw-field"):
            fields = True
            query = following[6:] if following.startswith("query=") else query
        elif re.match(r"-[fF]\w|--(raw-)?field=", arg):  # -fbody=x, --field=body=x
            fields = True
            value = re.sub(r"^(-[fF]|--(raw-)?field=)", "", arg)
            query = value[6:] if value.startswith("query=") else query
        elif arg == "--input" or arg.startswith("--input="):
            fields = body = True                          # a body read from a file: what it asks is unknown
    if "graphql" in args[1:2]:
        return body or not query or bool(re.match(r"\s*mutation\b", query))
    return (method or ("POST" if fields else "GET")) != "GET"


def backoff():
    """The waits before the 2nd, 3rd and 4th try: 2, 4 and 8 s, each ±25 %. PR_WATCH_BACKOFF: the first one
    (the tests: 0)."""
    try:
        first = float(os.environ.get("PR_WATCH_BACKOFF", 2))
    except ValueError:
        first = 2.0
    return [first * 2 ** i * random.uniform(0.75, 1.25) for i in range(3)]


def gh_run(host, args, payload=None, timeout=120):
    """Runs gh against one GitHub host and returns its finished process. A call that fails on the network
    (transient) is tried again after about 2, 4 and 8 s: a read always, a write only when it never reached GitHub
    (NEVER_SENT; one that timed out after it was sent may have landed: the next check sees what is there). The
    timeout counts for all the tries; one that runs out is a network failure too. In a check of the watcher, a host
    out of reach is given up on (OUT_OF_REACH). Raises RuntimeError with gh's error when the last try fails."""
    reach(host)
    deadline, waits = time.monotonic() + timeout, backoff()
    if time.monotonic() - UNREACHED.get(host, -UNREACHED_FOR) < UNREACHED_FOR:
        waits = []                                     # just out of reach after all its tries: once, then the error
    write = is_write(args)
    while True:
        try:
            result = subprocess.run(["gh", *args], input=payload, capture_output=True, text=True, env=gh_env(host),
                                    timeout=max(1.0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:              # no answer in time: nothing is left for another try
            UNREACHED[host] = time.monotonic()
            failure = f"gh {' '.join(args[:2])}: timed out after {round(timeout)} s"
            give_up(host, failure)
            raise RuntimeError(failure) from None
        if result.returncode == 0:
            UNREACHED.pop(host, None)
            return result
        failure = result.stderr
        again = transient(failure) and not (write and not NEVER_SENT.search(failure))
        if not again or not waits or time.monotonic() + waits[0] >= deadline:
            if again:                                  # out of tries on the network: the host is out of reach
                UNREACHED[host] = time.monotonic()
            failure = f"gh {' '.join(args[:2])}: {one_line(failure)}"
            give_up(host, failure)
            raise RuntimeError(failure)
        sleep(waits.pop(0))


def gh(host, *args, payload=None, timeout=120):
    """Runs gh against one GitHub host and returns parsed JSON (or None for an empty answer); gh_run's retries."""
    result = gh_run(host, args, payload=payload, timeout=timeout)
    if not result.stdout.strip():
        return None
    try:
        return json.loads(result.stdout)
    except ValueError:                                 # half an answer, an HTML error page: one plain line
        raise RuntimeError(f"gh {' '.join(args[:2])}: GitHub's answer is not JSON: "
                           f"{one_line(result.stdout, 120)}") from None


def gh_text(host, *args, timeout=30):
    """Runs gh against one host and returns its plain output (for --jq answers that are not JSON); gh_run's retries."""
    return gh_run(host, args, timeout=timeout).stdout.strip()


def gh_login(host, timeout=20):
    """The login gh posts as on this host: `gh api user --jq .login`. Raises when gh is not logged in there."""
    login = gh_text(host, "api", "user", "--jq", ".login", timeout=timeout)
    if not login:
        raise RuntimeError(f"gh gave no login for {host}")
    return login


def login_problem(host, me, what="posted"):
    """None when gh posts as `me` on `host`; otherwise one line saying why nothing may be posted there."""
    try:
        login = gh_login(host)
    except Exception as failure:
        return f"cannot tell who gh is logged in as on {host}: {one_line(failure, 160)}"
    if login != me:
        return f"gh is logged in as {login}, not {me}: nothing {what} on {host}"
    return None


def pr_url(repo, number):
    """A PR's page; `repo` is a repo entry ({"host", "repo"})."""
    return f"https://{repo['host']}/{repo['repo']}/pull/{number}"


# ---------- the Stale-main guard: one decision, shared by the watcher and the dashboard's preview ----------

def guard_active(config):
    """The top switch: off while <state_dir>/.pr-watchd.no-block exists."""
    return not os.path.exists(os.path.join(config["state_dir"], NO_BLOCK_FILE))


def is_guard_ask(review):
    """True for a review (or a review body) the Stale-main guard wrote; never for a person's finding."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(GUARD_ASK.match(body or ""))


def is_finished_lock(review):
    """True for a lock whose pass finished (review-status.py --final): its body starts "### 🟢 reviewed:". The
    latest one stays shown on the PR as the record of what the review did; a stopped pass's lock never says it."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(FINISHED_HEAD.match((body or "").lstrip()))


def is_lock(review):
    """True for a review (or a review body) that is a pr-review lock, by its exact format (LOCK_HEAD): running or
    finished, it is scaffolding, never a finding."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(LOCK_HEAD.match((body or "").lstrip()))


# The six steps of a review pass: the lock names them (review-status.py) and the reviewing card reads them.
REVIEW_STEPS = [
    ("Lock", "Holds the merge while the review runs"),
    ("Ticket", "Reads the story and its acceptance criteria"),
    ("Code", "Reads every changed file at the PR head"),
    ("Find", "Looks for problems and tries to disprove each one"),
    ("Comments", "Posts one comment per problem, on its line, with a fix"),
    ("Verdict", "Posts the verdict and takes the lock off"),
]


def stop_status_loops(status):
    """Stops the review-status.py loops that push this status file to a lock (never a --final), and waits until they
    and a gh call each may have started are gone, so none can land over the finished body. A loop start-pass started
    leads its own process group: the whole group goes. Returns how many loops there were."""
    listed = outside(["ps", "-axo", "pid=,command="], timeout=20).stdout
    pids = []
    for line in listed.splitlines():
        pid, _, command = line.strip().partition(" ")
        if pid.isdigit() and "review-status.py" in command and f" {status} " in f"{command} " \
                and "--final" not in command.split():
            pids.append(int(pid))
    groups = []
    for pid in pids:
        try:
            if os.getpgid(pid) == pid:                    # its own group (start-pass): its gh call goes with it
                os.killpg(pid, signal.SIGTERM)
                groups.append(pid)
            else:                                         # a loop a session started itself: that process only
                os.kill(pid, signal.SIGTERM)
        except OSError:
            pass
    end = time.time() + 5
    while time.time() < end and any(_running(pid, pid in groups) for pid in pids):
        time.sleep(0.05)
    return len(pids)


def _running(pid, group):
    """True while the process (or, with `group`, any process of its group) is there and not a zombie."""
    listed = outside(["ps", "-axo", "pid=,pgid=,stat="], timeout=20).stdout
    for line in listed.splitlines():
        found = line.split()
        if len(found) == 3 and int(found[1 if group else 0]) == pid and not found[2].startswith("Z"):
            return True
    return False


def read_review_status(path):
    """A pass's status file: line 1 "<step number> <what is happening>", line 2, optional, what it waits for.
    (step or None, detail, waiting); raises OSError without the file. The lock and the reviewing card both read it."""
    with open(path) as status_file:
        line = status_file.readline().strip().rstrip(".")
        waiting = status_file.readline().strip()
    number, _, detail = line.partition(" ")
    if number.isdigit() and 1 <= int(number) <= len(REVIEW_STEPS):
        return int(number), detail, waiting
    return None, line, waiting


def by_time(reviews):
    return sorted(reviews, key=lambda r: (r.get("submitted_at") or "", r["id"]))


def standing_hold(reviews, me):
    """The guard's request that blocks the PR now, or None. GitHub counts only a reviewer's latest decisive
    review (APPROVED, CHANGES_REQUESTED, DISMISSED): it blocks when it is one of the guard's requests."""
    decisive = [r for r in by_time(reviews) if r["user"]["login"] == me and r["state"] in DECISIVE]
    if decisive and decisive[-1]["state"] == "CHANGES_REQUESTED" and is_guard_ask(decisive[-1]):
        return decisive[-1]
    return None


def open_finding(reviews, login):
    """`login`'s own change request that the author still has to fix, or None: `login`'s latest decisive
    review, with the Stale-main guard's holds left out (standing or dismissed: they say nothing about the
    code), is a CHANGES_REQUESTED that is not a review lock. A hold posted on top of it, or dismissed on top
    of it, does not hide it."""
    decisive = [r for r in by_time(reviews) if r["user"]["login"] == login and r["state"] in DECISIVE
                and not is_guard_ask(r)]
    last = decisive[-1] if decisive else None
    return last if last and last["state"] == "CHANGES_REQUESTED" and not is_lock(last) else None


def note_text(body, head):
    """The guard's note as posted: the words a hold would have, then the hidden marker of this head."""
    return f"{body}\n\n{NOTE_MARK.format(head=head)}"


def note_at(comments, me, head):
    """`me`'s note on this head among a PR's issue comments (the marker in its body), or None."""
    for comment in comments or []:
        found = NOTE_SEEN.search(comment.get("body") or "")
        if found and found.group(1) == head and (comment.get("user") or {}).get("login") == me:
            return comment
    return None


def pr_comments(repo, number, timeout=120):
    """Every issue comment on one PR (its conversation), page by page; `repo` is a repo entry."""
    found = []
    for page in range(1, 31):
        batch = gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{number}/comments?per_page=100&page={page}",
                   timeout=timeout) or []
        found += batch
        if len(batch) < 100:
            break
    return found


def stale_words(pr, runs, branch, head_of_branch):
    """Why a PR must wait for the latest `branch`, in the words of a hold, and its short reason: (body, why), or
    (None, None) when its checks ran on the latest `branch` (or on none yet) and it does not conflict."""
    head, latest = pr["headRefOid"], head_of_branch[:7]
    bases = [run["pull_requests"][0]["base"]["sha"] for run in runs if run.get("pull_requests")]
    base = bases[0] if bases else None                     # newest run first
    if pr.get("mergeable") == "CONFLICTING":
        return (f"The branch conflicts with {branch} (now {latest}), so no checks have run on {head[:7]}. "
                f"Rebase on {branch} and push so they run."), "merge conflicts"
    if base and base != head_of_branch:
        return (f"Checks ran against {branch}@{base[:7]}; {branch} is now {latest}. "
                f"Rebase on {branch} and push so they run again."), f"CI on old {branch}"
    return None, None


def guard_plan(pr, reviews, runs, branch, head_of_branch, me, unblocked_head=None, comments=None):
    """What the guard does with one open PR now. The watcher acts on it; the "Will block now" preview lists
    the PRs whose action is "hold" or "replace", so the preview and the watcher cannot disagree.

    pr: gh pr list fields number, author, isDraft, baseRefName, headRefOid, mergeable. reviews: every review
    on the PR. runs: its pull_request workflow runs, newest first. comments: the PR's issue comments, or a
    function that reads them (called only when a note is due), or None (not read: a due note is "note").
    Returns {"action", "why", "body", "asks", "drop", "noted"}:
      skip     not the guard's business (own PR, draft, other base, unblocked at this head, a live review lock,
               your own change request with nothing to add, an old hold of ours on top of it, or its note
               already left at this head)
      note     your own change request blocks it, and its checks ran on an old branch (or it conflicts): one
               plain comment says so (body + note_text's marker), once per push. Never a hold on top of your
               own change request and never a release from under it: GitHub counts only your latest review,
               so a hold on top would lift your finding when it is dismissed
      already  one of our requests already says it, word for word, and still blocks (older copies: in "drop")
      replace  our request no longer blocks (a later approval or dismissal of ours), or its words no longer hold
               (a rebase fixed the conflict, the head or the branch moved): dismiss it, post the new words.
               A hold whose conflict a rebase fixed, with no check on the latest branch yet, becomes "Checks have
               not run on <head> against <branch>@<sha> yet": one hold at a time, never an old one left standing
      hold     post a request
      release  checks ran on the latest branch and it merges clean (a hold that stands: also while GitHub has not
               worked out the merge yet), or our old requests block nothing any more
               (a later review of ours): dismiss them
      fine     nothing to do
    drop: the requests of ours to dismiss and fold away. noted: our earlier note at this head (an issue
    comment), when the plan found one."""
    number, head = pr["number"], pr["headRefOid"]
    plan = {"action": "skip", "why": None, "body": None, "asks": [], "drop": [], "noted": None}
    if pr["author"]["login"] == me or pr.get("isDraft") or pr.get("baseRefName") != branch:
        return dict(plan, why="not watched: own PR, draft, or not into " + branch)
    if unblocked_head and unblocked_head == head:
        return dict(plan, why="unblocked from the dashboard at this head")
    mine = [r for r in by_time(reviews) if r["user"]["login"] == me]
    requests = [r for r in mine if r["state"] == "CHANGES_REQUESTED"]
    # GitHub counts only a reviewer's latest review: an APPROVED or DISMISSED one after a request cancels its
    # block (a COMMENTED one does not). So "blocked" means our latest such review is a request.
    decisive = [r for r in mine if r["state"] in DECISIVE]
    blocked = bool(decisive) and decisive[-1]["state"] == "CHANGES_REQUESTED"
    if any(is_lock(r) for r in requests):
        return dict(plan, why="a review pass holds it (live lock)")
    asks = [r for r in requests if is_guard_ask(r)]
    bases = [run["pull_requests"][0]["base"]["sha"] for run in runs if run.get("pull_requests")]
    base = bases[0] if bases else None                     # newest run first
    latest = head_of_branch[:7]
    body, why = stale_words(pr, runs, branch, head_of_branch)
    finding = open_finding(reviews, me)
    if finding:                                            # a comment at most: no hold on top, no release
        blocks = f"your own change request {finding['id']} blocks it"
        if not body:
            return dict(plan, why=f"{blocks}: the guard adds and removes nothing")
        if standing_hold(reviews, me):                     # an old hold of ours on top of it already says it
            return dict(plan, body=body, why=f"{blocks}: {why}, and our old hold on top of it already says so")
        noted = note_at(comments() if callable(comments) else comments, me, head)
        if noted:
            return dict(plan, body=body, noted=noted, why=f"{blocks}: {why} already noted in a comment at this head")
        return dict(plan, action="note", body=body, why=f"{blocks}: {why}, so a comment says it (no hold on top)")
    standing = asks[-1] if asks and blocked else None      # our latest decisive review, when it is one of these
    if not body and standing and base != head_of_branch:
        # its words no longer hold (the rebase fixed the conflict), but no check has run on the latest branch yet
        body = f"Checks have not run on {head[:7]} against {branch}@{latest} yet. The hold goes once they have."
        why = f"no checks on {head[:7]} against the latest {branch} yet"
    plan.update(body=body, asks=asks)
    if body and standing and (standing.get("body") or "").strip() == body:
        return dict(plan, action="already", drop=asks[:-1], why=f"already blocked: {standing['body'][:90]}")
    if body and asks:
        return dict(plan, action="replace", drop=asks,
                    why=why if not standing else f"{why}; the hold's words no longer held")
    if body:
        return dict(plan, action="hold", why=why)
    if asks and base == head_of_branch and (pr.get("mergeable") == "MERGEABLE"
                                            or standing and pr.get("mergeable") == "UNKNOWN"):
        # a hold that stands is never left with words that no longer hold: right after a push GitHub may not have
        # worked out the merge yet (UNKNOWN), but it runs a PR's checks only when it merges clean, so checks on
        # this head against the latest branch say it does
        return dict(plan, action="release", drop=asks, why=f"checks now run on {branch} {latest}")
    if asks and not blocked:
        return dict(plan, action="release", drop=asks, why="our old holds block nothing (a later review of ours)")
    return dict(plan, action="fine", why=f"fine: CI on {branch}@{(base or 'none')[:7]}, latest {latest}, "
                                         f"{pr.get('mergeable')}")


def guard_holds(repos):
    """The PRs where one of the guard's requests blocks now, in these repos (entries as in load()["repos"]),
    read with gh, posting nothing: what "Also release the PRs it blocked?" lists before the guard goes off
    or the watcher is removed. A hold on top of your own change request is left out (releasing it would
    lift your finding). Returns ([{"repo", "number", "title", "url"}], [errors])."""
    from concurrent.futures import ThreadPoolExecutor

    def one(repo):
        host = repo["host"]
        prs = gh(host, "pr", "list", "-R", repo["repo"], "--state", "open", "--json", "number,title,url,author") or []
        found = []
        for pr in sorted(prs, key=lambda p: p["number"]):
            if pr["author"]["login"] == repo["me"]:
                continue
            reviews = gh(host, "api", f"repos/{repo['repo']}/pulls/{pr['number']}/reviews?per_page=100") or []
            # a hold on top of your own change request is not listed: dismissing it would lift your finding
            if standing_hold(reviews, repo["me"]) and not open_finding(reviews, repo["me"]):
                found.append({"repo": repo["name"], "number": pr["number"], "title": pr["title"],
                              "url": pr.get("url") or pr_url(repo, pr["number"])})
        return found

    holds, errors = [], []
    with ThreadPoolExecutor(max_workers=max(1, min(8, len(repos)))) as pool:
        futures = [(repo, pool.submit(one, repo)) for repo in repos]
        for repo, future in futures:
            try:
                holds += future.result()
            except Exception as failure:
                errors.append(f"{repo['name']}: {one_line(failure, 160)}")
    return holds, errors


def guard_asks_on(repo, number):
    """What Unblock and release need to know about one PR, read now: (the guard's requests of ours on it,
    whether a review lock of ours is on it, our own open change request or None)."""
    reviews = gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100", timeout=60) or []
    mine = [r for r in reviews if r["user"]["login"] == repo["me"] and r["state"] == "CHANGES_REQUESTED"]
    return [r for r in mine if is_guard_ask(r)], any(is_lock(r) for r in mine), open_finding(reviews, repo["me"])


def dismiss_reviews(repo, number, reviews, message, source=None, state_dir=None):
    """Dismisses these reviews of one PR, and with a `source` folds each one away as well (fold_review: a failure
    to fold goes to errors.log under that source). Returns the failures to dismiss, ["<id>: <why>"]."""
    failures = []
    for review in reviews:
        try:
            gh(repo["host"], "api", "-X", "PUT",
               f"repos/{repo['repo']}/pulls/{number}/reviews/{review['id']}/dismissals",
               "-f", "event=DISMISS", "-f", f"message={message}", timeout=60)
        except RuntimeError as failure:
            failures.append(f"{review['id']}: {failure}")
            continue
        if source:
            fold_review(repo, number, review, source, state_dir)
    return failures


# ---------- folding reviews away, resolving threads: a pass's GraphQL steps, as plain pr-watch commands ----------
# (a background session runs in don't-ask mode, and Claude Code refused the raw `gh api graphql` mutation there)
PR_NODES = """query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } }
    comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }"""
MINIMIZE = ("mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: OUTDATED}) "
            "{ minimizedComment { isMinimized } } }")
RESOLVE = "mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { isResolved } } }"
FOLD_HINT = ("It blocks nothing (it is dismissed); it only shows in full on the PR. Fold it there: its ··· menu → "
             "Hide → Outdated. The end of the next pass on that PR tries again.")
GUARD_FOLD_HINT = ("It blocks nothing (it is released); it only shows in full on the PR. Fold it there: its ··· menu "
                   "→ Hide → Outdated, or run: watch-prs.py tidy <repo>.")
TIDY_ROUND = "1"                                       # the sweep after an update runs once per round (.pr-watchd.tidied)


def minimize(repo, node):
    """Folds one review or comment away on GitHub (minimizeComment, as outdated): its text stays, a click opens it."""
    gh(repo["host"], "api", "graphql", "-f", f"query={MINIMIZE}", "-f", f"id={node}", timeout=60)


def resolve_thread(repo, thread):
    """Resolves one review thread (its GraphQL id, PRRT_...)."""
    gh(repo["host"], "api", "graphql", "-f", f"query={RESOLVE}", "-f", f"id={thread}", timeout=60)


def fold_review(repo, number, review, source, state_dir=None):
    """Folds away one review of ours just dismissed (a released hold or lock; its REST node_id). Never raises: a
    failure goes to errors.log under `source` with the PR's link. Returns True when it was folded."""
    try:
        node = review.get("node_id") or gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews/"
                                           f"{review['id']}", "--jq", "{node: .node_id}", timeout=60)["node"]
        minimize(repo, node)
        return True
    except Exception as failure:
        guard = is_guard_ask(review)
        report(source, "warning", f"{repo['name']} PR {number}: released {'hold' if guard else 'review lock'} "
                                  f"{review['id']} not folded away: {one_line(failure, 200)}",
               fix_hint=GUARD_FOLD_HINT if guard else FOLD_HINT, link=pr_url(repo, number), state_dir=state_dir,
               repo=repo["name"])
        return False


def fold_nodes(repo, number, notes=None):
    """Folds away, on one PR, what of `me`'s pr-watch scaffolding no longer holds and is still shown in full: dismissed
    review locks (all but the latest finished one: the record of what the last pass did stays shown; an older
    finished one, or a stopped pass's lock, folds) and dismissed Stale-main guard holds, and, with `notes` (a function: does the guard's note at this
    head still hold?), the guard's plain comments that no longer do. By their exact formats only: never a lock or
    hold that still blocks, a finding, a person's comment, or someone else's. The caller checks the login. Returns
    {"locks", "holds", "notes"}: the ids folded; raises when GitHub fails."""
    owner, name = repo["repo"].split("/")
    found = gh(repo["host"], "api", "graphql", "-f", f"query={PR_NODES}", "-f", f"owner={owner}",
               "-f", f"name={name}", "-F", f"number={number}", timeout=60)["data"]["repository"]["pullRequest"]
    mine = lambda node: (node.get("author") or {}).get("login") == repo["me"] and not node["isMinimized"]
    folded = {"locks": [], "holds": [], "notes": []}
    finished = [node["databaseId"] for node in found["reviews"]["nodes"]
                if (node.get("author") or {}).get("login") == repo["me"] and is_finished_lock(node)]
    latest = max(finished, default=None)
    for node in found["reviews"]["nodes"]:
        if node["databaseId"] == latest:
            continue
        if mine(node) and node["state"] == "DISMISSED" and (is_lock(node) or is_guard_ask(node)):
            minimize(repo, node["id"])
            folded["locks" if is_lock(node) else "holds"].append(node["databaseId"])
    for node in (found.get("comments") or {}).get("nodes", []) if notes else []:
        seen = NOTE_SEEN.search(node.get("body") or "")
        if mine(node) and seen and not notes(seen.group(1)):
            minimize(repo, node["id"])
            folded["notes"].append(node["databaseId"])
    return folded


def fold_locks(repo, number):
    """`me`'s dismissed review locks and guard holds on one PR still shown in full (an older pass's finished table, a
    lock a stopped pass left, a hold a pass released), folded away (fold_nodes; the latest finished table stays). Nothing while gh posts as someone else. Returns (the ids folded, why
    nothing was tried or None); raises when GitHub fails."""
    problem = login_problem(repo["host"], repo["me"], "folded away")
    if problem:
        return [], problem
    folded = fold_nodes(repo, number)
    return folded["locks"] + folded["holds"], None


def fold_finished(repo, number, source, state_dir=None):
    """The safety net at the end of every pass (watch-prs.py release, a stopped pass): fold_locks(), never raising.
    A failure goes to errors.log with the PR's link. Returns (how many were folded, why not or None)."""
    try:
        folded, problem = fold_locks(repo, number)
    except Exception as failure:
        report(source, "warning", f"{repo['name']} PR {number}: finished review lock not folded away: {failure}",
               fix_hint=FOLD_HINT, link=pr_url(repo, number), state_dir=state_dir, repo=repo["name"])
        return 0, f"lock not folded away: {one_line(failure, 160)}"
    return len(folded), f"lock not folded away: {problem}" if problem else None


def tidy(repo, state_dir=None, checked=False):
    """The sweep (once after an update, and `watch-prs.py tidy <repo>`): on every open PR of one repo, folds away
    `me`'s released holds, released review locks, and the guard's plain comments that no longer hold (a push came
    after one, or its checks ran on the latest branch and it does not conflict). Only pr-watch's own, by their
    exact formats; nothing that still holds; nothing while gh posts as someone else (checked: the caller knows it
    does). A PR that fails goes to errors.log (source: the Stale-main guard) with its link; the others go on.
    Returns (lines saying what was folded, the failures, why nothing was tried or None)."""
    if not checked:
        problem = login_problem(repo["host"], repo["me"], "folded away")
        if problem:
            return [], [], problem
    host = repo["host"]
    branch = gh(host, "api", f"repos/{repo['repo']}", "--jq", "{b: .default_branch}")["b"]
    head_of_branch = gh(host, "api", f"repos/{repo['repo']}/branches/{branch}", "--jq", "{sha: .commit.sha}")["sha"]
    prs = gh(host, "pr", "list", "-R", repo["repo"], "--state", "open", "--json",
             "number,author,headRefOid,mergeable") or []
    lines, failures = [], []
    for pr in sorted(prs, key=lambda p: p["number"]):
        if pr["author"]["login"] == repo["me"]:
            continue

        def holds(noted, pr=pr):                          # a note at this head: does its reason still stand?
            if noted != pr["headRefOid"]:
                return False
            runs = (gh(host, "api", f"repos/{repo['repo']}/actions/runs?head_sha={noted}&event=pull_request"
                                    f"&per_page=20", timeout=60) or {}).get("workflow_runs", [])
            return stale_words(pr, runs, branch, head_of_branch)[0] is not None
        try:
            folded = fold_nodes(repo, pr["number"], notes=holds)
        except Exception as failure:
            failures.append(f"PR {pr['number']}: {one_line(failure, 200)}")
            report(GUARD, "warning", f"{repo['name']} PR {pr['number']}: stale guard messages not folded away: "
                                     f"{one_line(failure, 200)}", fix_hint=GUARD_FOLD_HINT,
                   link=pr_url(repo, pr["number"]), state_dir=state_dir, repo=repo["name"])
            continue
        what = [f"{len(ids)} {kind[:-1] if len(ids) == 1 else kind}" for kind, ids in
                (("released holds", folded["holds"]), ("released locks", folded["locks"]),
                 ("old notes", folded["notes"])) if ids]
        if what:
            lines.append(f"{repo['name']} PR {pr['number']}: folded away " + ", ".join(what))
    return lines, failures, None


def log_action(state_dir, line, name="actions.log"):
    """One line in <state_dir>/actions.log (or `name`). Never raises: the folder may be gone (uninstall --purge)."""
    try:
        with open(os.path.join(state_dir, name), "a") as log:
            log.write(f"{now()} {one_line(line, 1000)}\n")
    except OSError:
        pass


def release_holds(repos, only=None, why="guard turned off", state_dir=None, dry=False, by="the dashboard"):
    """Dismisses the Stale-main guard's holds in these repos (entries as in load()["repos"]): only on the PRs
    in `only` ({"web#80", ...}: what a dialog or a prompt listed) when given, else on every PR it holds there
    now. Never a real finding, never a hold on top of your own change request (that would lift it), never
    during a review, never while gh posts as someone else. Returns [short results]."""
    by_name = {repo["name"]: repo for repo in repos}
    if only is None:
        targets = [(hold["repo"], hold["number"]) for hold in guard_holds(repos)[0]]
    else:
        targets = []
        for item in sorted({str(item) for item in only}):
            name, _, number = item.partition("#")
            if name in by_name and number.isdigit():
                targets.append((name, int(number)))
    done, logins = [], {}
    for name, number in targets:
        repo = by_name[name]
        who = (repo["host"], repo["me"])
        if who not in logins:                             # another account would dismiss under its own name
            logins[who] = login_problem(repo["host"], repo["me"], "dismissed")
            if logins[who]:
                done.append("not released: " + logins[who])
        if logins[who]:
            continue
        try:
            holds, locked, finding = guard_asks_on(repo, number)
            if locked or not holds:
                continue
            if finding:
                done.append(f"kept {name} #{number}: your own change request is under the hold")
                continue
            if dry:
                done.append(f"would release {name} #{number}")
                continue
            failures = dismiss_reviews(repo, number, holds, f"released: {why}", GUARD, state_dir)
            if state_dir:
                log_action(state_dir, f"{name} PR {number}: released from {by} ({why})")
            done.append(f"released {name} #{number}" + (" (partly failed)" if failures else ""))
        except Exception as failure:
            done.append(f"{name} #{number}: release failed ({str(failure)[:80]})")
    return done


def would_block(plan):
    """The short reason a plan posts a new hold ("CI on old main", "merge conflicts"), or None."""
    return plan["why"] if plan["action"] in ("hold", "replace") else None


def guard_preview(repos, unblocked=None):
    """The PRs the guard would hold now in these repos (entries as in load()["repos"]), read with gh, posting
    nothing. Returns ([{"repo", "number", "title", "url", "why"}], [errors])."""
    from concurrent.futures import ThreadPoolExecutor
    unblocked = unblocked or {}

    def one(repo):
        host = repo["host"]
        branch = gh(host, "api", f"repos/{repo['repo']}", "--jq", "{b: .default_branch}")["b"]
        head_of_branch = gh(host, "api", f"repos/{repo['repo']}/branches/{branch}", "--jq", "{sha: .commit.sha}")["sha"]
        prs = gh(host, "pr", "list", "-R", repo["repo"], "--state", "open", "--json",
                 "number,title,url,author,isDraft,baseRefName,headRefOid,mergeable") or []
        found = []
        for pr in sorted(prs, key=lambda p: p["number"]):
            if pr["author"]["login"] == repo["me"] or pr["isDraft"] or pr["baseRefName"] != branch:
                continue
            reviews = gh(host, "api", f"repos/{repo['repo']}/pulls/{pr['number']}/reviews?per_page=100") or []
            runs = (gh(host, "api", f"repos/{repo['repo']}/actions/runs?head_sha={pr['headRefOid']}"
                                    "&event=pull_request&per_page=20") or {}).get("workflow_runs", [])
            plan = guard_plan(pr, reviews, runs, branch, head_of_branch, repo["me"],
                              unblocked.get(f"{repo['name']}#{pr['number']}"))
            if would_block(plan):
                found.append({"repo": repo["name"], "number": pr["number"], "title": pr["title"],
                              "url": pr.get("url") or pr_url(repo, pr["number"]), "why": would_block(plan)})
        return found

    holds, errors = [], []
    with ThreadPoolExecutor(max_workers=max(1, min(8, len(repos)))) as pool:
        futures = [(repo, pool.submit(one, repo)) for repo in repos]
        for repo, future in futures:
            try:
                holds += future.result()
            except Exception as failure:
                errors.append(f"{repo['name']}: {one_line(failure, 160)}")
    return holds, errors


# ---------- plain words for log lines ----------

def describe(text, source="event"):
    """A log line (without its time) in plain short words, for notifications, toasts and the timeline.
    Returns {"short", "kind", "name", "number"}; kind: new, push, reply, resolved, main, held, released,
    replaced, failed, recovered, update, other."""
    found = PR_LINE.match(text)
    name, number = (found.group("name"), int(found.group("number"))) if found else (None, None)
    tag = f"{name} #{number}" if found else ""
    rest = text.split(": ", 1)[1] if ": " in text else text
    rest = rest.split(" · review: ")[0]
    if text.startswith("pr-watch "):
        if "refused" in text or "failed" in text.split(":")[0]:
            return {"short": "Update not installed: " + rest, "kind": "failed", "name": None, "number": None}
        if text.startswith("pr-watch resumed"):
            return {"short": "Pause ended: watching again", "kind": "other", "name": None, "number": None}
        if " updated " in text or text.startswith("pr-watch updated") or "auto-updated" in text:
            short = re.sub(r"^pr-watch (auto-)?updated (\w+) -> (\w+).*", r"Updated \2 → \3", text)
            return {"short": short, "kind": "update", "name": None, "number": None}
        return {"short": text.replace("pr-watch update available", "New version available"), "kind": "update",
                "name": None, "number": None}
    if source == "action":
        body = text.split(": ", 1)[1] if ": " in text else text
        if " still failing since " in text and not found:   # the watcher's reminder, at most every 30 min
            step = text.split(" still failing since ")[0]
            return {"short": step.replace(" ", ": ", 1) + " still failing", "kind": "failed",
                    "name": step.split()[0], "number": None}
        if " recovered (failing since " in text and not found:
            step = text.split(" recovered (failing since ")[0]
            return {"short": step.replace(" ", ": ", 1) + " works again", "kind": "recovered",
                    "name": step.split()[0], "number": None}
        if " failed: " in text and not found:
            step = text.split(" failed: ")[0]
            return {"short": step.replace(" ", ": ", 1) + " failed", "kind": "failed", "name": step.split()[0],
                    "number": None}
        if found and body.startswith("background review "):   # bin/background.py: started, finished, stopped, failed
            what = re.split(r" \(tmux |; ", body[len("background review "):])[0]
            return {"short": f"{tag}: review {what}" + (" in the background" if what == "started" else ""),
                    "kind": "failed" if what.startswith(("failed", "not started", "stopped: over", "may be waiting"))
                    else "other",
                    "name": name, "number": number}
        if body.startswith("request changes"):
            why = "conflicts with main" if "conflicts with" in body else "checks ran on old main"
            return {"short": f"{tag} held: {why}", "kind": "held", "name": name, "number": number}
        if body.startswith("comment: "):                  # the guard's note on a PR your own finding blocks
            why = "conflicts with main" if "conflicts with" in body else "checks ran on old main"
            return {"short": f"{tag} noted in a comment: {why}", "kind": "other", "name": name, "number": number}
        if "cancelled its block" in body:
            return {"short": f"{tag}: old hold replaced", "kind": "replaced", "name": name, "number": number}
        if "unblocked from the dashboard" in body:
            return {"short": f"{tag} released: unblocked by you", "kind": "released", "name": name, "number": number}
        released = re.search(r"released from .+? \((.+)\)$", body)   # "(guard turned off)", "(watcher removed)"
        if released:
            why = released.group(1)
            return {"short": f"{tag} released: {why}", "kind": "released", "name": name, "number": number}
        if body.startswith("dismiss"):
            return {"short": f"{tag} released: checks now on latest main", "kind": "released", "name": name,
                    "number": number}
        if "failed" in body:
            return {"short": f"{tag}: {body[:80]}", "kind": "failed", "name": name, "number": number}
        return {"short": text, "kind": "other", "name": name, "number": number}
    if not found:
        return {"short": text, "kind": "other", "name": None, "number": None}
    if rest.startswith("new PR by "):
        who = rest[len("new PR by "):].split(":")[0]
        return {"short": f"{tag}: new PR by {who}", "kind": "new", "name": name, "number": number}
    if rest.startswith("pushed"):
        return {"short": f"{tag}: new push", "kind": "push", "name": name, "number": number}
    if rest.startswith("new replies or reviews from "):
        who = rest[len("new replies or reviews from "):]
        return {"short": f"{tag}: reply from {who}", "kind": "reply", "name": name, "number": number}
    if re.search(r" resolved (your comment on |\d+ of your comments$)", rest):
        return {"short": f"{tag}: {rest}", "kind": "resolved", "name": name, "number": number}
    if " moved to " in rest and "after the approval" in rest:
        branch = rest.split(" moved to ")[0]
        return {"short": f"{tag}: {branch} moved after your approval", "kind": "main", "name": name,
                "number": number}
    return {"short": f"{tag}: {rest}", "kind": "other", "name": name, "number": number}


ACTIVITY_KINDS = ("hold", "note", "release", "unblock", "review", "update", "config")   # the Activity panel's filter
SETTINGS_LOG = "settings.log"                          # one line per save of config.json that changed something,
                                                       # and per other change of this install: a team preset, an
                                                       # import, the watcher moved here (SETTINGS_LINES)
SETTINGS_LINES = ("team preset", "settings imported from ", "watcher moved here from ")
LINK_AT_END = re.compile(r" · (https?://\S+)$")         # what the watcher posted or dismissed, when GitHub names it:
                                                       # "... · https://github.com/acme/api/pull/7#pullrequestreview-9"


def activity(text):
    """What one line of actions.log or settings.log (without its time) did under your name, for the Activity panel:
    {"kind" (one of ACTIVITY_KINDS), "name", "number", "short", "link" (the review or comment posted, when the line
    names it)}; None for a line that is not such an action (a failing step, a refused update, a background review
    that could not start or may wait for an answer). "review": a background review session (bin/background.py)
    started, finished, stopped or closed; one that stopped or failed also dismissed its "reviewing" lock."""
    found = LINK_AT_END.search(text)
    link = found.group(1) if found else None
    text = LINK_AT_END.sub("", text)
    if text.startswith("config changed: "):
        return {"kind": "config", "name": None, "number": None, "link": None,
                "short": "Settings changed: " + text[len("config changed: "):]}
    if text.startswith(SETTINGS_LINES):                 # "team preset saved: Payments": ⚙ Settings has it too
        return {"kind": "config", "name": None, "number": None, "link": None, "short": text[:1].upper() + text[1:]}
    updated = re.match(r"^pr-watch (auto-)?updated (\S+) -> (\S+)( \(app\))?", text)
    if updated:
        how = "Updated by itself" if updated.group(1) else "Updated"
        app = " (the app)" if updated.group(4) else ""
        return {"kind": "update", "name": None, "number": None, "link": None,
                "short": f"{how} {updated.group(2)} → {updated.group(3)}{app}"}
    pr = PR_LINE.match(text)
    if not pr or ": " not in text:
        return None
    name, number, body = pr.group("name"), int(pr.group("number")), text.split(": ", 1)[1]
    why = "conflicts with main" if "conflicts with" in body else "checks ran on old main"
    released = re.search(r"released from (.+?) \((.+)\)$", body)
    if body.startswith("background review "):          # "started (tmux pr-watch-web-77)", "finished; tmux ..."
        what = re.split(r" \(tmux |; ", body[len("background review "):])[0]
        if what.startswith(("not started", "may be waiting", "dropped from")):
            return None
        kind, short = "review", f"review {what}" + (" in the background" if what == "started" else "")
    elif body.startswith("request changes"):
        kind, short = "hold", f"held: {why}"
    elif body.startswith("comment: "):
        kind, short = "note", f"noted in a comment: {why}"
    elif "unblocked from the dashboard" in body:
        kind, short = "unblock", "unblocked by you"
    elif released:
        kind, short = "release", f"released: {released.group(2)} (from {released.group(1)})"
    elif body.startswith("dismiss") and "cancelled its block" in body:
        kind, short = "release", "old hold dismissed: a new one replaces it"
    elif body.startswith("dismiss"):
        kind, short = "release", "released: checks now on latest main"
    else:
        return None
    return {"kind": kind, "name": name, "number": number, "short": f"{name} #{number} {short}", "link": link}


def config_changes(old, new, values=False):
    """The keys a save of config.json changes, compared as the watcher reads them (a default written out is no
    change; a repo by its own keys): "check_interval", "working_hours.from", "repos.web.blocker",
    "repos.web added". values: (key, old value, new value) each instead (None, None for a repo added or removed)."""
    before, after = expand(old), expand(new)
    changes = []

    def walk(one, two, path):
        for key in sorted(set(one) | set(two)):
            if key == "repos" and not path:
                continue
            if isinstance(one.get(key), dict) and isinstance(two.get(key), dict):
                walk(one[key], two[key], f"{path}{key}.")
            elif one.get(key) != two.get(key):
                changes.append((path + key, one.get(key), two.get(key)))
    walk(before, after, "")
    own = {"github_host": None, "me": None}             # a repo's own keys: a new top-level "me" is one change
    olds = {repo["repo"]: repo for repo in (repo_entry(own, entry) for entry in old.get("repos") or [])}
    news = {repo["repo"]: repo for repo in (repo_entry(own, entry) for entry in new.get("repos") or [])}
    for full in sorted(set(olds) | set(news), key=lambda full: (news.get(full) or olds[full])["name"]):
        one, two = olds.get(full), news.get(full)
        if not one or not two:
            changes.append((f"repos.{(two or one)['name']} {'added' if two else 'removed'}", None, None))
            continue
        changes += [(f"repos.{two['name']}.{field}", one.get(field), two[field]) for field in sorted(two)
                    if one.get(field) != two[field]]
    return changes if values else [key for key, *_ in changes]


def change_text(key, old, new):
    """One change for settings.log: "repos.auth.auto_review: true → false", "repos.web added"."""
    if key.endswith((" added", " removed")):
        return key

    def shown(value):
        text = json.dumps(value) if isinstance(value, (bool, list, dict)) or value is None else str(value)
        return text if len(text) <= 40 else text[:39] + "…"
    return f"{key}: {shown(old)} → {shown(new)}"


def short_event(name, line):
    """("api", "PR 209 (291 lines): new replies or reviews from james") -> ("api #209: reply from james", 209)."""
    said = describe(f"{name} {line}")
    return said["short"], said["number"]


def example_values(raw):
    """The keys of a raw config that still hold the made-up values of config.example.json."""
    try:
        with open(os.path.join(REPO_DIR, "config.example.json")) as source:
            example = json.load(source)
    except (OSError, ValueError):
        return []
    left = []
    example_logins = {example.get("me")} | {r.get("me") for r in example.get("repos", []) if r.get("me")}
    example_hosts = {r.get("host") for r in example.get("repos", []) if r.get("host")} - {"github.com"}
    example_repos = {r.get("repo") for r in example.get("repos", [])}
    if raw.get("me") in example_logins:
        left.append("me")
    if raw.get("github_host") in example_hosts:
        left.append("github_host")
    for index, repo in enumerate(raw.get("repos") or []):
        if repo.get("repo") in example_repos or repo.get("host") in example_hosts or repo.get("me") in example_logins:
            left.append(f"repos.{index}")
    return left


def example_hosts():
    """The made-up hosts of config.example.json (never offered as a fix)."""
    try:
        with open(os.path.join(REPO_DIR, "config.example.json")) as source:
            example = json.load(source)
    except (OSError, ValueError):
        return set()
    return {r.get("host") for r in example.get("repos", []) if r.get("host")} - {"github.com"}


# ---------- notifications ----------

def notifier():
    """terminal-notifier when installed (a click opens the PR), else None (osascript)."""
    found = shutil.which("terminal-notifier")
    if found:
        return found
    if os.environ.get("PR_WATCH_NO_SYSTEM_NOTIFIER") == "1":
        return None
    for folder in ("/opt/homebrew/bin", "/usr/local/bin"):   # launchd's PATH may not have it
        path = os.path.join(folder, "terminal-notifier")
        if os.access(path, os.X_OK):
            return path
    return None


def app_notifier():
    """The desktop app itself (<app>/Contents/MacOS/PR Watch --notify) in an app install, else None."""
    if not APP or os.environ.get("PR_WATCH_NO_SYSTEM_NOTIFIER") == "1":
        return None
    path = os.path.join(APP, "Contents", "MacOS", "PR Watch")
    return path if os.access(path, os.X_OK) else None


def given(*options):
    """The command-line options that have a value: given(("-open", url), ...) -> ["-open", url, ...]."""
    return [part for flag, value in options if value for part in (flag, value)]


def applescript_text(text):
    """A string literal AppleScript reads (it knows only \\ and \" escapes, so no \\uXXXX)."""
    return '"' + str(text).replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ") + '"'


NOTIFY_SOURCE = "notifications"                        # the Errors panel's source of a notification that failed
APP_OFF = "notifications for PR Watch are off: turn them on in System Settings → Notifications → PR Watch"


def notify(config, text, url=None, group=None, subtitle=None):
    """One macOS notification. In an app install the app posts it in its own name, once macOS asked; else
    terminal-notifier. With either, a click opens `url`, and a newer one with the same `group` replaces the older;
    otherwise osascript (a click opens Script Editor). Returns the sender used, or "off": the person turned the
    app's notifications off, so no other sender shows it either."""
    title = config.get("title") or DEFAULTS["title"]
    log = os.environ.get("PR_WATCH_NOTIFIER_LOG")
    if log:
        with open(log, "a") as out:
            out.write(json.dumps({"title": title, "text": text, "url": url, "group": group,
                                  "subtitle": subtitle}) + "\n")
        return "log"
    senders = []
    app = app_notifier()
    if app:
        senders.append(("app", [app, "--notify", "--title", title, "--message", text,
                                *given(("--subtitle", subtitle), ("--url", url), ("--group", group))]))
    tool = notifier()
    if tool:
        senders.append(("terminal-notifier", [tool, "-title", title, "-message", text,
                                              *given(("-subtitle", subtitle), ("-open", url), ("-group", group))]))
    failures = []
    for name, command in senders:
        done = outside(command, timeout=20)
        if done.returncode == 0:
            return name
        if name == "app" and done.returncode == 3:
            return "off"
        failures.append(f"{name}: {one_line(done.stderr or done.stdout or f'exit {done.returncode}', 160)}")
    script = f"display notification {applescript_text(text)} with title {applescript_text(title)}"
    if subtitle:
        script += f" subtitle {applescript_text(subtitle)}"
    done = outside(["osascript", "-e", script], timeout=20)
    if done.returncode == 0:
        return "osascript"
    failures.append(f"osascript: {one_line(done.stderr or done.stdout or f'exit {done.returncode}', 160)}")
    # a warning: it never notifies itself (no loop); in the Errors panel until an hour goes by without one
    report(NOTIFY_SOURCE, "warning", "A notification could not be shown", detail="\n".join([text, *failures]),
           fix_hint="Check System Settings → Notifications for PR Watch (or Script Editor); what it said is in "
                    "Details here, and in the logs.", state_dir=config.get("state_dir"))
    return "none"


# ---------- automatic review, config files ----------

def lines_in(text):
    """The PR size in an event line ("PR 47 (215 lines): pushed ..."), or None."""
    found = LINES.search(text or "")
    return int(found.group(1)) if found else None


def count_file(config):
    return os.path.join(config["state_dir"], "review-count.json")


def auto_today(config):
    """How many events got an automatic review today (local day)."""
    try:
        with open(count_file(config)) as counts:
            return int(json.load(counts).get(date.today().isoformat(), 0))
    except (OSError, ValueError):
        return 0


def count_auto(config):
    """Adds one automatic review to today's count (keeps a week)."""
    os.makedirs(config["state_dir"], exist_ok=True)
    path = count_file(config)
    with open(path + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            with open(path) as current:
                counts = json.load(current)
        except (OSError, ValueError):
            counts = {}
        today = date.today().isoformat()
        counts[today] = int(counts.get(today, 0)) + 1
        week_ago = (date.today() - timedelta(days=7)).isoformat()
        counts = {day: n for day, n in counts.items() if day >= week_ago}
        with open(path + ".tmp", "w") as out:
            json.dump(counts, out, indent=1, sort_keys=True)
        os.replace(path + ".tmp", path)
    return counts[today]


def working_hours(config, now=None):
    """The working hours at `now` (local time; default: the clock in the local time zone):
    {"on", "from", "to", "window" ("08:00–19:00", "all day" when both ends are the same, "always" when off),
    "active", "text" ("active now", "paused until 08:00", "paused until tomorrow 08:00", "all day", "always")}. A
    window may run across midnight (22:00–06:00). Off: always active; from and to are kept for when they go on."""
    start, end = (hhmm(hours_of(config).get(end)) or DEFAULTS["working_hours"][end] for end in ("from", "to"))
    if not hours_on(config):
        return {"on": False, "from": start, "to": end, "window": "always", "active": True, "text": "always"}
    at = (now or clock().astimezone()).strftime("%H:%M")
    if start == end:
        active = True
    elif start < end:
        active = start <= at < end
    else:
        active = at >= start or at < end
    text = ("all day" if start == end else "active now" if active
            else "paused until " + ("tomorrow " if at >= start else "") + start)    # the next start is tomorrow
    return {"on": True, "from": start, "to": end, "window": "all day" if start == end else f"{start}–{end}",
            "active": active, "text": text}


def review_decision(config, repo, lines, done_today=None, now=None, hours=True):
    """(auto, text) for one event: ("auto") or ("notify only (<reason>)"). Nothing is counted here. hours False:
    a Review now, which the working hours never hold."""
    settings = config["auto_review"]
    if not settings.get("enabled", True):
        return False, "notify only (off)"
    if not repo.get("auto_review", True):
        return False, "notify only (repo off)"
    window = working_hours(config, now)
    if hours and not window["active"]:
        return False, f"{OUTSIDE}{window['window']})"
    max_lines = settings.get("max_lines")
    if max_lines and lines is not None and lines > int(max_lines):
        return False, f"notify only (over {int(max_lines)} lines)"
    max_per_day = settings.get("max_per_day")
    if max_per_day:
        done = auto_today(config) if done_today is None else done_today
        if done >= int(max_per_day):
            return False, f"notify only (daily limit {int(max_per_day)} reached)"
    return True, "auto"


def auto_review_line(config):
    settings = config["auto_review"]
    if not settings.get("enabled", True):
        return "Automatic review: off (events only notify you)"
    hours = working_hours(config)
    window = hours["text"] if hours["window"] in ("all day", "always") else f"{hours['window']} ({hours['text']})"
    parts = ["Automatic review: on", window]
    if settings.get("max_lines"):
        parts.append(f"PRs up to {int(settings['max_lines'])} lines")
    if settings.get("max_per_day"):
        parts.append(f"{auto_today(config)} / {int(settings['max_per_day'])} today")
    off = [repo["name"] for repo in config["repos"] if not repo.get("auto_review", True)]
    if off:
        parts.append("off in " + ", ".join(off))
    return " · ".join(parts)


def set_auto_review_hours(start, end, by=None, on=None):
    """Writes working_hours to config.json (an older auto_review.hours goes; the watcher reads it on its next
    cycle); an empty end takes its default; on (True/False) switches them, None keeps the switch as it is. Off keeps
    the two times for when they go on again. Returns (ok, message); a wrong time writes nothing."""
    given = {"from": start, "to": end}
    hours = {key: hhmm(value) if str(value or "").strip() else DEFAULTS["working_hours"][key]
             for key, value in given.items()}
    wrong = [str(given[key]).strip() for key in ("from", "to") if not hours[key]]
    if wrong:
        return False, f"Not saved: {wrong[0]} is not {HOURS_RULE}"
    raw = read_raw()
    if isinstance(on, bool) or "on" in hours_of(raw):   # left out: as it is (hours saved before the switch are on)
        hours["on"] = on if isinstance(on, bool) else hours_on(raw)
    if isinstance(raw.get("auto_review"), dict):
        raw["auto_review"] = {key: value for key, value in raw["auto_review"].items() if key != "hours"}
    raw["working_hours"] = hours
    save_config(raw, by=by)
    hours = working_hours(expand(raw))
    if not hours["on"]:
        return True, "Working hours: off, always working"
    return True, f"Working hours: {hours['window']} ({hours['text']})"


def review_state_file(config, repo):
    return os.path.join(config["state_dir"], "review", f"{repo['name']}.json")


# ---------- one session per review pass (watch-prs.py claim|release|heartbeat writes these) ----------
CLAIM_TTL = timedelta(hours=2)                         # a claim older than this is taken over
OWNER_SILENCE = timedelta(minutes=3)                   # a watch owner silent this long hands over


def clock():
    """Now, or the tests' clock PR_WATCH_NOW: an ISO stamp, or a file holding one (a running process then
    sees the time move when the test rewrites the file)."""
    fixed = os.environ.get("PR_WATCH_NOW")
    if fixed and os.path.isfile(fixed):
        with open(fixed) as source:
            fixed = source.read().strip()
    return parse_stamp(fixed) if fixed else datetime.now(timezone.utc)


def claims_dir(config):
    return os.path.join(config["state_dir"], "claims")


def claim_file(name, number, head):
    return f"{name}.{number}.{head[:7].lower()}.json"


def fresh(entry, key, limit, now=None):
    """True while entry[key] (an ISO stamp) is younger than limit."""
    try:
        return (now or clock()) - parse_stamp(entry[key]) < limit
    except (KeyError, TypeError, ValueError):
        return False


def live_claims(config, now=None):
    """{(repo name, pr number): claim} for every claim inside its 2 h; the newest per PR."""
    found = {}
    try:
        names = sorted(os.listdir(claims_dir(config)))
    except OSError:
        return found
    for name in names:
        try:
            with open(os.path.join(claims_dir(config), name)) as source:
                claim = json.load(source)
            key = (claim["repo"], int(claim["pr"]))
        except (OSError, ValueError, KeyError, TypeError):
            continue
        if fresh(claim, "at", CLAIM_TTL, now) and claim["at"] >= found.get(key, {}).get("at", ""):
            found[key] = claim
    return found


def owner_path(config):
    return os.path.join(config["state_dir"], "watch-owner.json")


def watch_owner(config, now=None):
    """The session that follows the events: {session, pid, heartbeat, live}, or None."""
    try:
        with open(owner_path(config)) as source:
            owner = json.load(source)
    except (OSError, ValueError):
        return None
    if not isinstance(owner, dict) or not owner.get("session"):
        return None
    return dict(owner, live=fresh(owner, "heartbeat", OWNER_SILENCE, now))


def save_config(raw, backup=False, by=None):
    """Writes config.json atomically; with backup, the previous version goes to config.json.bak first. What changed
    goes to settings.log, each key with its old and new value and who wrote it ("config changed: check_interval:
    60 → 300, repos.web.blocker: true → false (dashboard: Settings)"; by, else PR_WATCH_BY, else the script's
    name): the dashboard's Activity panel. Not to actions.log: a review session's Monitor wakes on each of its
    lines, and Recent lists them. Automatic review switched off (for a repo, or everywhere) also takes the PRs that
    wait for a background pass there off the line (drop_from_line)."""
    path = config_path()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    try:
        old = read_raw()
    except (OSError, ValueError):
        old = None
    if backup and os.path.exists(path):
        with open(path) as current, open(path + ".bak.tmp", "w") as bak:
            bak.write(current.read())
        os.replace(path + ".bak.tmp", path + ".bak")
    with open(path + ".tmp", "w") as out:
        json.dump(raw, out, indent=2)
        out.write("\n")
    os.replace(path + ".tmp", path)
    try:
        changed = config_changes(old, raw, values=True) if isinstance(old, dict) else []
    except Exception:                                   # a hand-edited old file: the save counts, the list does not
        changed = []
    if changed:
        by = by or os.environ.get("PR_WATCH_BY") or os.path.basename(sys.argv[0] or "") or "a script"
        config, said = expand(raw), ", ".join(change_text(*one) for one in changed)
        said = said if len(said) <= 900 else said[:899] + "…"   # the line's end (who) stays: lines stop at 1000
        log_action(config["state_dir"], f"config changed: {said} ({by})", SETTINGS_LOG)
        off = {key for key, before, after in changed if before is not False and after is False}
        if "auto_review.enabled" in off:
            drop_from_line(config, None, "automatic review is off")
        for repo in config["repos"]:
            if f"repos.{repo['name']}.auto_review" in off:
                drop_from_line(config, repo["name"], f"Auto review is off for {repo['name']}")


def drop_from_line(config, name, why):
    """The PRs waiting for a background pass (<state_dir>/background/queue.json, bin/background.py) taken off the
    line: of repo `name` except the ones asked for with Review now (you asked: they still start), or with name None
    every one (automatic review off: none may start). A running pass is left alone. One actions.log line per PR."""
    path = os.path.join(config["state_dir"], "background", "queue.json")
    if not os.path.exists(path):
        return
    with open(path + ".lock", "w") as lock:             # background.locked: one writer at a time
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            with open(path) as source:
                entries = json.load(source)
        except (OSError, ValueError):
            return
        if not isinstance(entries, list):
            return
        gone = [entry for entry in entries if isinstance(entry, dict)
                and (name is None or (entry.get("repo") == name and not entry.get("asked")))]
        if gone:
            write_json(path, [entry for entry in entries if entry not in gone])
    for entry in gone:
        log_action(config["state_dir"], f"{entry.get('repo')} PR {entry.get('pr')}: background review dropped from "
                                        f"the line: {why}")


def read_raw():
    with open(config_path()) as source:
        return json.load(source)


def gh_path():
    """The gh the watcher should run, found like install.sh finds it: the caller's PATH first, then Homebrew's
    usual places (a bare launchd environment lacks them)."""
    found = shutil.which("gh")
    if found:
        return found
    for candidate in ("/opt/homebrew/bin/gh", "/usr/local/bin/gh"):
        if os.access(candidate, os.X_OK):
            return candidate
    return "/opt/homebrew/bin/gh"


def render_plist(config, repo_dir=REPO_DIR):
    """The LaunchAgent plist for this config (same template install.sh uses; same gh as install.sh). A start every
    TICK s, which checks PRs only when a check is due (tick_due): the interval counts from the end of the last check,
    so a long check never has the next one start right after it, and a new check_interval needs no reload (the tick
    reads it). Manual (check_interval 0): no check at load, and a StartInterval of UPDATE_TICK whose starts only do
    the update step (pr-watchd.py checks PRs only in a start Check now asked for), so only Check now checks. Only
    the label, a path, or Manual or not change the plist.
    Why a tick in the one LaunchAgent, not a second agent or a timer in the dashboard: install, update, a move to
    another copy and uninstall already handle this job, and the dashboard and the app do not always run."""
    gh_found = gh_path()
    every = int(config["check_interval"])
    values = {
        "__LABEL__": config["label"], "__REPO_DIR__": repo_dir, "__INTERVAL__": str(TICK if every else UPDATE_TICK),
        "__RUN_AT_LOAD__": "true" if every else "false",
        "__PATH__": f"{os.path.dirname(gh_found)}:/usr/bin:/bin:/usr/sbin:/sbin", "__HOME__": os.path.expanduser("~"),
        "__USER__": os.environ.get("USER") or os.getlogin(), "__CONFIG__": config_path(),
        "__STATE_DIR__": config["state_dir"],
    }
    with open(os.path.join(repo_dir, "launchd", "pr-watch.plist.template")) as template:
        text = template.read()
    for key, value in values.items():
        text = text.replace(key, value)
    return text


def print_health():
    """`prwatch.py health`: the health check, one line each, what it found recorded in errors.log. A config.json that
    does not parse gives only its own line: the others need it. Returns the exit code: 1 when a line is red."""
    import setup                                        # setup.py holds the checks (and Settings' validate)
    try:
        config = load()
    except Exception:                                   # does not parse, or not an object
        lines = [setup.config_line()]
    else:
        lines = setup.health(config, fresh=True)
        setup.health_report(lines, config["state_dir"])
    for line in lines:
        print(f"{setup.HEALTH_WORDS[line['level']]:<5} {line['name']}: {line['text']}")
        if line["level"] != "green" and line.get("fix"):
            print(f"      fix: {line['fix']}")
    return 1 if any(line["level"] == "red" for line in lines) else 0


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    action = sys.argv[1]
    if action == "config-path":                        # also before the config exists (install.sh, build-app.sh)
        print(config_path())
        return
    if action == "report":                             # never fails the script that reports
        hint, detail = (sys.argv[5:6] or [None])[0], None
        if len(sys.argv) > 6:
            try:
                with open(sys.argv[6], errors="replace") as source:
                    detail = source.read()
            except OSError:
                pass
        report(sys.argv[2], sys.argv[3], sys.argv[4], detail, hint or None)
        return
    if action == "health":
        sys.exit(print_health())
    config = load()
    if action == "session-repo":                       # every Claude session start runs it: fast, and silent when not
        repo = session_repo(config, sys.argv[2] if len(sys.argv) > 2 else os.getcwd())
        if not repo:
            sys.exit(1)
        print(repo["name"])
        return
    if action == "get":
        key = sys.argv[2]
        value = REPO_DIR if key == "repo_dir" else config[key]
        if isinstance(value, list) and all(isinstance(item, str) for item in value):
            for item in value:
                print(item)
        else:
            print(json.dumps(value) if isinstance(value, (list, dict, bool)) else value)
    elif action == "services":
        for repo in config["repos"]:
            print(repo["repo"].split("/")[-1])
    elif action == "repos":
        for repo in config["repos"]:
            print(repo["name"], repo["host"], repo["repo"], "on" if repo["blocker"] else "off")
    elif action == "auto-review":
        print(auto_review_line(config))
    elif action == "set-session-list":
        raw = read_raw()
        raw["session_list"] = sys.argv[2] == "true"
        save_config(raw)
    elif action == "set-auto-review":
        value = sys.argv[2] == "true"
        raw = read_raw()
        if len(sys.argv) > 3:
            name = sys.argv[3]
            hits = [r for r in raw["repos"] if r.get("name") == name or r["repo"] == name]
            if not hits:
                sys.exit(f"unknown repo {name}")
            if value:
                hits[0].pop("auto_review", None)          # on is the default
            else:
                hits[0]["auto_review"] = False
            save_config(raw)
            print(f"Automatic review {'on' if value else 'off'} for {name}")
        else:
            raw["auto_review"] = dict(raw.get("auto_review") or {}, enabled=value)
            save_config(raw)
            print(f"Automatic review {'on' if value else 'off'}")
    elif action == "set-auto-review-hours":
        switch = sys.argv[2:] in (["on"], ["off"])
        if len(sys.argv) != 4 and not switch:
            sys.exit("usage: prwatch.py set-auto-review-hours <from> <to> | on | off   (local time, 24 h, e.g. 08:00 19:00)")
        if switch:
            hours = working_hours(config)
            ok, message = set_auto_review_hours(hours["from"], hours["to"], on=sys.argv[2] == "on")
        else:
            ok, message = set_auto_review_hours(sys.argv[2], sys.argv[3])
        print(message, file=sys.stdout if ok else sys.stderr)
        sys.exit(0 if ok else 1)
    elif action == "hosts":
        for host in sorted({repo["host"] for repo in config["repos"]} | {config["github_host"]}):
            print(host)
    elif action == "watcher-elsewhere":
        away = watcher_elsewhere(config)
        if away:
            print(away["where"])
    elif action == "set-blocker":
        name, value = sys.argv[2], sys.argv[3] == "true"
        with open(config_path()) as source:
            raw = json.load(source)
        hits = [r for r in raw["repos"] if r.get("name") == name or r["repo"] == name]
        if not hits:
            sys.exit(f"unknown repo {name}")
        hits[0]["blocker"] = value
        hits[0].pop("stale_main_guard", None)             # the alias would disagree with the written key
        save_config(raw)
        print(f"{GUARD} {'on' if value else 'off'} for {name}")
    elif action == "notify":
        args = sys.argv[2:] + [None] * 4
        notify(config, args[0], url=args[1] or None, group=args[2] or None, subtitle=args[3] or None)
    elif action == "notify-test":
        sender = notify(config, "Notifications work: one for each new PR event.", subtitle="Test",
                        group="pr-watch-test")
        print(f"no test notification: {APP_OFF}" if sender == "off" else "test notification sent" + (
            " (allow Script Editor in System Settings → Notifications)" if sender == "osascript" else f" ({sender})"))
    elif action == "pause-write":
        until = set_paused(config, int(sys.argv[2]) if len(sys.argv) > 2 else 0)
        print(until or "resume")
    elif action == "pause-clear":
        clear_paused(config)
    elif action == "off-write":
        set_off(config, sys.argv[2] if len(sys.argv) > 2 else None)
    elif action == "wait-idle":
        sys.exit(0 if wait_idle(config, int(sys.argv[2]) if len(sys.argv) > 2 else 45) else 1)
    elif action == "off-clear":
        clear_off(config)
    elif action == "off-state":
        off = off_state(config)
        if off:
            print(f"since {off['since']}")
    elif action == "pause-state":
        held = pause_state(config)
        if held:
            print(f"since {held['since']} until {held['until'] or 'resume'}")
    elif action == "last-end":
        end = last_end(config)
        if end:
            print(end)
    elif action == "guard-holds":
        holds, errors = guard_holds(config["repos"])
        for hold in holds:
            print(f"{hold['repo']}#{hold['number']}\t{hold['title']}")
        for error in errors:
            print(f"could not read {error}", file=sys.stderr)
    elif action in ("stop-running", "still-running"):
        but = int(sys.argv[sys.argv.index("--except") + 1]) if "--except" in sys.argv else None
        leave_app = "--leave-app" in sys.argv
        if action == "stop-running":
            for line in stop_running(config, but, leave_app, purge="--purge" in sys.argv):
                print(line)
        else:
            left = still_running(config, but, leave_app)
            print("Still running:\n" + "\n".join("  " + line for line in left) if left
                  else "Nothing of PR Watch is running any more.")
            sys.exit(1 if left else 0)
    elif action == "release-holds":
        why = sys.argv[2] if len(sys.argv) > 2 else "guard turned off"
        for line in release_holds(config["repos"], sys.argv[3:] or None, why, config["state_dir"],
                                  dry=os.environ.get("DRY_RUN") == "1",
                                  by=os.environ.get("PR_WATCH_RELEASE_BY") or "the terminal"):
            print(line)
    elif action == "examples":
        for key in example_values(read_raw()):
            print(key)
    elif action == "errors":
        shown = [record for record in reversed(read_errors(config["state_dir"]))
                 if sys.argv[2:3] == ["all"] or not record.get("acknowledged")]
        print("\n\n".join(error_text(record) for record in shown) or "no errors")
    else:
        sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
