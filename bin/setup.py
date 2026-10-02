#!/usr/bin/env python3
"""Setup helpers shared by install.sh (terminal) and the setup wizard (dashboard/server.py --setup); also the check
of every config.json field (validate: Settings, the setup page) and the health self-check (health: the dashboard's
Errors panel, `prwatch.py health`).

Usage:
    setup.py check [--json]          every dependency: OK / MISSING (with the fix) / OPTIONAL / SKIPPED.
                                     Exit 1 when something required is missing.
    setup.py init                    first run in a terminal: asks the GitHub host, your login and your repos,
                                     writes config.json
    setup.py examples                exit 1 (and say which) when config.json still has the example values
    setup.py logins                  exit 1 when gh is not logged in, or logged in as someone else than "me"
    setup.py readable                exit 1 when a watched repo cannot be read with gh
    setup.py hook [--dry-run]        add pr-watch's one SessionStart hook to ~/.claude/settings.json (backup first,
                                     into <state_dir>/backups/); it lists the waiting PRs in a clone of a watched repo
    setup.py unhook [--dry-run]      take that hook out again
    setup.py clean-repos [--dry-run] [--no-hook]   take what older versions wrote into the repos' folders out (their
                                     hook in .claude/settings.local.json, its backups); with such a hook, session_list
                                     on and the one hook in ~/.claude/settings.json (--no-hook: not; the uninstall)
    setup.py skills [--force] [--dry-run]   install pr-watch's skills for Claude: a copy of each in
                                     <state_dir>/skills, linked from ~/.claude/skills (bin/skillsync.py); a real
                                     folder of that name is left alone (--force: moved to ~/.claude/skill-backups)
    setup.py rules                   the permission rules a coding agent needs, with this install's paths
    setup.py first-check <since> [<timeout s>]   wait for the watcher's first check after <since> (UTC stamp)
    setup.py jira                    ask for your Jira email and API token, save them (mode 600)

Everything here only reads, except: init (config.json), hook, unhook and merge_rules (~/.claude/settings.json,
after a backup into <state_dir>/backups/; merge_rules is Settings' "Add them for me"), clean-repos (only what
pr-watch wrote in a repo's .claude/), skills (<state_dir>/skills, ~/.claude/skills), jira (~/.config/jira/credentials)
and health_report (errors.log). gh is called as the user; nothing is posted.
"""
import errno
import fcntl
import getpass
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from base64 import b64encode
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402
import prwatch  # noqa: E402
import skillsync  # noqa: E402
import update  # noqa: E402

REPO_DIR = prwatch.REPO_DIR
HOME = os.path.expanduser("~")
JIRA_FILE = os.path.join(HOME, ".config", "jira", "credentials")
BREW_PATHS = ("/opt/homebrew/bin", "/usr/local/bin")
GH_DOWNLOAD = "https://cli.github.com"
CLAUDE_DOWNLOAD = "https://docs.claude.com/en/docs/claude-code/setup"
SKILL_WHY = {"pr-review": "how Claude reviews a PR",  # what each skill gives: its line in the Check step says it
             "jira-ticket": "Claude reads the ticket behind a PR",
             "simple-message": "Claude writes plain messages for people out of context",
             "check-reference": "Claude reads your reference repos",
             "open-channel": "two Claude sessions in different repos talk through one shared file"}


def which(name):
    """A tool on PATH, or in Homebrew's usual places (a double-clicked .command may lack them)."""
    return shutil.which(name) or which_in(name, *BREW_PATHS)


def which_in(name, *folders):
    """A tool in one of these folders, or None."""
    for folder in folders:
        path = os.path.join(folder, name)
        if os.access(path, os.X_OK):
            return path
    return None


def agent_env():
    """The environment the LaunchAgent gives gh: no login shell, only HOME, USER and a short PATH."""
    gh = which("gh") or "/opt/homebrew/bin/gh"
    env = {"HOME": HOME, "USER": os.environ.get("USER", ""),
           "PATH": f"{os.path.dirname(gh)}:/usr/bin:/bin:/usr/sbin:/sbin"}
    return env


def run(command, env=None, timeout=30, stdin=None):
    try:
        done = subprocess.run(command, capture_output=True, text=True, env=env, timeout=timeout, input=stdin)
        return done.returncode, (done.stdout or "") + (done.stderr or "")
    except (OSError, subprocess.TimeoutExpired) as failure:
        return 127, str(failure)


# ---------- gh ----------

def gh_hosts():
    """[{host, login}] for every host `gh auth status` knows (logged in)."""
    if not which("gh"):
        return []
    _, out = run([which("gh"), "auth", "status"], timeout=30)
    hosts, current = [], None
    for line in out.splitlines():
        text = line.strip()
        bare = re.match(r"^([A-Za-z0-9.-]+\.[A-Za-z]{2,}(?::\d+)?)$", text)
        if bare:
            current = bare.group(1)
            continue
        found = re.search(r"Logged in to (\S+) (?:account|as) (\S+)", text)
        if found:
            host, login = found.group(1), found.group(2)
            if host not in [h["host"] for h in hosts]:
                hosts.append({"host": host, "login": login})
            continue
        if current and "Logged in" in text and current not in [h["host"] for h in hosts]:
            hosts.append({"host": current, "login": None})
    return hosts


def auth_state(host):
    """How gh stands on one host, checked the way the LaunchAgent runs it: (logged in, scopes ok, scopes text)."""
    gh = which("gh")
    if not gh:
        return False, False, ""
    code, out = run([gh, "auth", "status", "--hostname", host], env=agent_env(), timeout=30)
    if code != 0 or "Logged in" not in out:
        return False, False, ""
    scopes = next((line.strip() for line in out.splitlines() if "scopes" in line.lower()), "")
    ok = "'repo'" in scopes and "read:org" in scopes
    return True, ok, scopes


def login_of(host):
    """(login, None) for the account gh posts as on `host`, or (None, why)."""
    try:
        return prwatch.gh_login(host), None
    except Exception as failure:
        return None, str(failure)[:200]


def readable(host, repo):
    """None when gh can read owner/repo on host, else the error."""
    try:
        prwatch.gh(host, "api", f"repos/{repo}", "--jq", "{n: .full_name}", timeout=20)
        return None
    except Exception as failure:
        return str(failure)[:160]


def can_push(host, repo):
    """True / False (write access), or None when the repo cannot be read."""
    try:
        return bool(prwatch.gh(host, "api", f"repos/{repo}", "--jq", "{p: .permissions.push}", timeout=20)["p"])
    except Exception:
        return None


def list_repos(host):
    """{owner: [{repo, name, private}]} the login can see on `host`: its own, its orgs', where it collaborates."""
    grouped = {}
    try:
        found = prwatch.gh(host, "api", "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,"
                                        "organization_member", timeout=60) or []
    except Exception as failure:
        return {}, str(failure)[:200]
    for repo in found:
        if repo.get("archived"):
            continue
        owner = repo["full_name"].split("/")[0]
        grouped.setdefault(owner, []).append({"repo": repo["full_name"], "name": repo["name"],
                                              "private": bool(repo.get("private"))})
    for owner in grouped:
        grouped[owner].sort(key=lambda r: r["name"].lower())
    return dict(sorted(grouped.items(), key=lambda item: item[0].lower())), None


# ---------- checks ----------

def item(group, state, text, fix=None, action=None, key=None):
    return {"group": group, "state": state, "text": text, "fix": fix, "action": action, "key": key or text}


def checks(raw=None):
    """Every dependency as a list of items: {group, state (ok|missing|optional|skipped), text, fix, action}.
    `action` names a fix the wizard may run itself (brew install, gh login); a fix that is a web address is a
    download page (the desktop app ships without them: gh, Claude Code)."""
    items = []
    brew = which("brew")
    import platform
    if platform.system() == "Darwin":
        items.append(item("required", "ok", f"macOS {platform.mac_ver()[0]} (launchd, notifications)", key="macos"))
    else:
        items.append(item("required", "missing", "macOS", "runs on macOS only", key="macos"))
    if which("osascript"):
        items.append(item("required", "ok", "osascript (notifications)", key="osascript"))
    else:
        items.append(item("required", "missing", "osascript", "part of macOS; check your PATH", key="osascript"))
    if os.access("/usr/bin/python3", os.X_OK):
        items.append(item("required", "ok", f"Python {sys.version.split()[0]} at /usr/bin/python3 (Apple's Command "
                          "Line Tools)", key="python"))
    else:
        items.append(item("required", "missing", "Python 3 at /usr/bin/python3 (Apple's Command Line Tools)",
                          "xcode-select --install", "xcode", key="python"))
    gh = which("gh")
    if gh:
        _, version = run([gh, "--version"])
        words = version.split()
        items.append(item("required", "ok", f"GitHub CLI {words[2] if len(words) > 2 else ''} at {gh}", key="gh"))
    else:
        items.append(item("required", "missing", "GitHub CLI (gh)", "brew install gh" if brew else GH_DOWNLOAD,
                          "brew-gh" if brew else None, key="gh"))
    path = prwatch.config_path()
    if raw is None:
        try:
            raw = prwatch.read_raw()
        except (OSError, ValueError):
            raw = None
    if raw is None:
        items.append(item("required", "missing", "config.json", prwatch.SETUP_HINT, "setup", key="config"))
        if gh:                                            # no config yet: at least one gh login to start from
            known = gh_hosts()
            for entry in known:
                items.append(item("required", "ok", f"gh logged in to {entry['host']} as {entry['login']}",
                                  key=f"login:{entry['host']}"))
            if not known:
                items.append(item("required", "missing", "gh login (github.com, or your Enterprise host)",
                                  "gh auth login --hostname github.com", "login:github.com", key="login:github.com"))
    else:
        items.append(item("required", "ok", f"config at {path}", key="config"))
        items += config_checks(raw, gh)
    items += update_checks(items, gh)
    items += optional_checks(raw, brew)
    return items


def update_checks(items, gh):
    """The desktop app reads its releases with gh on an Enterprise host (github.com answers without a login)."""
    found = update.app_upstream() if prwatch.APP else None
    if not found or found[0] == "github.com" or not gh or any(i["key"] == f"login:{found[0]}" for i in items):
        return []
    host = found[0]
    if auth_state(host)[0]:
        return [item("optional", "ok", f"gh logged in to {host}, where the app's updates are", key=f"login:{host}")]
    return [item("optional", "missing", f"gh login for {host}, where the app's updates are",
                 f"gh auth login --hostname {host}", f"login:{host}", key=f"login:{host}")]


def config_checks(raw, gh):
    items = []
    left = prwatch.example_values(raw)
    if left:
        items.append(item("required", "missing", "config still has example values: " + ", ".join(left),
                          "set them in the setup (Install PR Watch.command), or edit config.json", "setup",
                          key="examples"))
    config = prwatch.load()
    fake_hosts = prwatch.example_hosts()
    example_repos = {config["repos"][int(key.split(".")[1])]["repo"] for key in left if key.startswith("repos.")}
    hosts = {}
    for repo in config["repos"]:
        if repo["repo"] in example_repos or repo["host"] in fake_hosts:
            continue
        hosts.setdefault(repo["host"], set()).add(repo["me"])
    if config["github_host"] not in fake_hosts and "me" not in left and config["me"]:
        hosts.setdefault(config["github_host"], set()).add(config["me"])
    logged = {}
    for host in sorted(hosts):
        if not gh:
            continue
        ok, scopes_ok, scopes = auth_state(host)
        logged[host] = ok
        if not ok:
            items.append(item("required", "missing", f"gh login for {host} (checked the way the watcher runs it)",
                              f"gh auth login --hostname {host}", f"login:{host}", key=f"login:{host}"))
            continue
        if scopes_ok:
            items.append(item("required", "ok", f"gh logged in to {host}, scopes repo + read:org", key=f"login:{host}"))
        else:
            items.append(item("required", "missing", f"gh scopes on {host} ({scopes or 'unknown'})",
                              f"gh auth refresh --hostname {host} --scopes repo,read:org", f"scopes:{host}",
                              key=f"login:{host}"))
        login, error = login_of(host)
        wanted = sorted(w for w in hosts[host] if w)
        if login and wanted and login not in wanted:
            items.append(item("required", "missing", f"gh is logged in as {login} on {host}, not {', '.join(wanted)}",
                              f"set \"me\" to {login} in Settings, or: gh auth login --hostname {host}",
                              key=f"who:{host}"))
        elif login:
            items.append(item("required", "ok", f"gh posts as {login} on {host} (matches \"me\")", key=f"who:{host}"))
    for repo in config["repos"]:
        if repo["repo"] in example_repos or repo["host"] in fake_hosts:
            continue
        if not logged.get(repo["host"]):
            items.append(item("required", "skipped", f"{repo['host']}/{repo['repo']}: not checked, gh is not logged "
                              f"in to {repo['host']}", key=f"repo:{repo['name']}"))
            continue
        push = can_push(repo["host"], repo["repo"])
        if push:
            items.append(item("required", "ok", f"write access to {repo['host']}/{repo['repo']}",
                              key=f"repo:{repo['name']}"))
        elif push is False:
            items.append(item("required", "missing", f"write access to {repo['host']}/{repo['repo']}",
                              "ask a repo admin for write (or triage) access", key=f"repo:{repo['name']}"))
        else:
            items.append(item("required", "missing", f"read access to {repo['host']}/{repo['repo']}",
                              "check the repo name (owner/name), or ask for access", key=f"repo:{repo['name']}"))
    held, away = prwatch.pause_state(config), prwatch.watcher_elsewhere(config)
    if away:                                              # installed from another copy: Install moves it here
        items.append(item("required", "missing", f"watcher runs {away['where']}, not this copy ({config['label']})",
                          "the Install step of the setup" if prwatch.APP else "./install.sh", "install",
                          key="watcher"))
    elif prwatch.off_state(config):                      # shut down by you: a choice, not a missing piece
        items.append(item("required", "ok", f"watcher off ({config['label']}): Power on on the dashboard",
                          key="watcher"))
    elif not prwatch.agent_loaded(config["label"]):      # paused too: a pause of an older version took it out
        items.append(item("required", "missing", f"watcher not loaded ({config['label']})" + (", paused" if held else ""),
                          "./install.sh", "install", key="watcher"))
    elif held:
        items.append(item("required", "ok", f"watcher paused ({config['label']}): Resume on the dashboard",
                          key="watcher"))
    else:
        items.append(item("required", "ok", f"watcher loaded ({config['label']})", key="watcher"))
    return items


def optional_checks(raw, brew):
    items = []
    extras = "the Extras step of the setup"               # the app's copy of install.sh is no place to type in
    if not prwatch.APP:                                   # the app's own notifications open the PR on a click
        if prwatch.notifier():
            items.append(item("optional", "ok", "terminal-notifier: a click on a notification opens the PR",
                              key="notifier"))
        else:
            items.append(item("optional", "optional", "terminal-notifier (a click on a notification opens the PR)",
                              "brew install terminal-notifier", "brew-notifier" if brew else None, key="notifier"))
    site = (raw or {}).get("jira_site") or ""
    email, token, mode = jira_saved()
    old_site = jira_saved(key="JIRA_SITE")[0]
    if email and token and mode == "600" and site:
        items.append(item("optional", "ok", f"Jira: {site} with a token (~/.config/jira/credentials, readable only "
                          "by you)", key="jira"))
    elif email and token and mode == "600" and old_site:   # an older file that still carries the site
        items.append(item("optional", "ok", f"Jira: {old_site} with a token (move the site to jira_site in "
                          "Settings; the file then needs only the email and the token)", key="jira"))
    elif email or token:
        missing = [what for what, have in (("jira_site in config", site), ("JIRA_EMAIL", email), ("JIRA_TOKEN", token),
                                           ("the file readable only by you", mode == "600")) if not have]
        items.append(item("optional", "missing", "Jira incomplete: " + ", ".join(missing),
                          extras if prwatch.APP else f"./install.sh --jira (or {extras})",
                          "setup" if prwatch.APP else None, key="jira"))
    else:
        items.append(item("optional", "optional", "Jira token (Claude reads the ticket behind a PR)",
                          extras if prwatch.APP else f"./install.sh --jira (or {extras})",
                          "setup" if prwatch.APP else None, key="jira"))
    claude = background.tool("claude")                   # also ~/.local/bin, where Claude Code's installer puts it
    if claude:
        _, version = run([claude, "--version"], timeout=15)
        version = version.strip().splitlines()[0] if version.strip() else ""
        if run([claude, "auth", "status"], timeout=30)[0] == 0:
            items.append(item("optional", "ok", f"Claude Code {version}, logged in", key="claude"))
        else:                                             # a background review would wait at its login screen
            items.append(item("optional", "missing", f"Claude Code {version} is not logged in (automatic reviews)",
                              "claude auth login", key="claude"))
    else:
        items.append(item("optional", "optional", "Claude Code (automatic reviews)",
                          "brew install --cask claude-code" if brew else CLAUDE_DOWNLOAD,
                          "brew-claude" if brew else None, key="claude"))
    tmux = background.tool("tmux")
    if tmux:
        _, version = run([tmux, "-V"], timeout=15)
        items.append(item("optional", "ok", f"{version.strip() or 'tmux'}: reviews run in the background", key="tmux"))
    else:
        items.append(item("optional", "optional", "tmux (automatic reviews run in the background, in a session "
                          "you can open)", "brew install tmux", "brew-tmux" if brew else None, key="tmux"))
    for name, linked in skills_state().items():
        if linked:
            items.append(item("optional", "ok", f"skill {name} installed", key=f"skill:{name}"))
        else:
            why = ("reviews in the background need it" if name == "pr-review"
                   and not os.path.isfile(background.skill_file()) else SKILL_WHY.get(name))
            items.append(item("optional", "optional", f"skill {name} not installed" + (f" ({why})" if why else ""),
                              extras if prwatch.APP else f"./install.sh --skills (or {extras})",
                              "setup" if prwatch.APP else None, key=f"skill:{name}"))
    if which("docker"):
        items.append(item("optional", "ok", "Docker (some reviews run extra checks in it)", key="docker"))
    else:
        items.append(item("optional", "optional", "Docker (some reviews run extra checks in it)",
                          "brew install --cask docker", key="docker"))
    return items


def skills_state():
    """{skill name: installed for Claude: ~/.claude/skills/<name> links to its copy in the state folder, or, from an
    older install, into this copy of pr-watch (the next update copies it out)}. A config.json that does not parse:
    as the last good one has them (Re-run setup still opens)."""
    config = prwatch.settings_or_defaults()
    return {name: skillsync.state(config, name) in ("copy", "old") for name in sorted(skillsync.names(REPO_DIR))}


def report(items):
    """The --check text: one line per item, the fix under it. Returns 1 when something required is missing."""
    bad = 0
    for group, heading in (("required", "Required"), ("optional", "Optional (review skills, coding agent)")):
        print(heading)
        for entry in (i for i in items if i["group"] == group):
            label = {"ok": "OK", "missing": "MISSING", "optional": "OPTIONAL", "skipped": "SKIPPED"}[entry["state"]]
            print(f"  {label:<9} {entry['text']}")
            if entry["state"] == "missing":
                print(f"            fix: {entry['fix']}")
                bad = bad or group == "required" or entry["key"] == "jira"
            elif entry["state"] == "optional" and entry["fix"]:
                print(f"            to enable: {entry['fix']}")
    print()
    print("Everything required is in place." if not bad else "Fix the MISSING lines above, then run ./install.sh --check again.")
    return 1 if bad else 0


# ---------- Settings: every field of config.json checked (the dashboard's Settings and setup page) ----------

LABEL_OK = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
HOST_OK = re.compile(r"^[A-Za-z0-9.-]+(:[0-9]+)?$")
REPO_OK = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
NAME_OK = re.compile(r"^[A-Za-z0-9_-]+$")
BRANCH_OK = re.compile(r"^[A-Za-z0-9._/-]+$")
# The rules of the fields Settings checks as you type (GET /api/config sends them) and validate() applies on Save:
# one set, so the page and the server never disagree. "least": a whole number of at least this; "off": 0 too (Manual,
# off, no limit); "most": and at most this; "match": a pattern the text matches; "required": not empty. An empty
# field is its default, which is checked instead. "rule" is what the field says under it when its value breaks it. "choices": [value, label]
# for a field the page shows as a list (empty: Default); its "match" takes only those values.
MODELS = [["sonnet", "Sonnet"], ["opus", "Opus"]]           # claude --model: the aliases of the latest of each
EFFORTS = [["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"]]


def one_of(choices):
    return "^(" + "|".join(re.escape(value) for value, _ in choices) + ")$"


RULES = {
    "github_host": {"match": HOST_OK.pattern, "rule": "a host name, e.g. github.com"},
    "me": {"required": True, "rule": "required"},
    "label": {"match": LABEL_OK.pattern, "rule": "letters, digits, dots, dashes only"},
    "check_interval": {"least": 30, "off": True, "rule": "at least 30 seconds, or Manual"},
    "working_hours.from": {"match": prwatch.HHMM.pattern, "rule": prwatch.HOURS_RULE},
    "working_hours.to": {"match": prwatch.HHMM.pattern, "rule": prwatch.HOURS_RULE},
    "after_hours_interval": {"least": 60, "off": True, "rule": "at least 1 min, or Manual"},
    "errors.still_failing_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "jira_site": {"match": "^https://[^/]", "rule": "starts with https://"},   # and a site after it: Save drops a last /
    "auto_review.max_lines": {"least": 1, "off": True, "rule": "a whole number of 1 or more, or empty for no limit"},
    "auto_review.max_per_day": {"least": 1, "off": True, "rule": "a whole number of 1 or more, or empty for no limit"},
    "auto_review.session_minutes": {"least": 1, "rule": "a whole number of minutes, 1 or more"},
    "auto_review.stay_open_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "auto_review.quiet_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "auto_review.max_wait": {"least": 60, "off": True, "rule": "at least 1 min, or Off"},
    "auto_review.at_once.prs": {"least": 1, "most": prwatch.AT_ONCE_MOST,
                                "rule": f"a whole number from 1 to {prwatch.AT_ONCE_MOST}"},
    "auto_review.at_once.mine": {"least": 1, "most": prwatch.AT_ONCE_MOST,
                                 "rule": f"a whole number from 1 to {prwatch.AT_ONCE_MOST}"},
    "auto_review.model": {"match": one_of(MODELS), "choices": MODELS,
                          "rule": "Default, " + " or ".join(value for value, _ in MODELS)},
    "auto_review.effort": {"match": one_of(EFFORTS), "choices": EFFORTS,
                           "rule": "Default, " + ", ".join(value for value, _ in EFFORTS[:-1]) + " or " + EFFORTS[-1][0]},
    "review_level": {"match": one_of(prwatch.LEVELS), "choices": prwatch.LEVELS,
                     "rule": "Full review, Comments only or Not reviewed"},
    "update_check_interval": {"least": 300, "off": True, "rule": "at least 5 min, or Off"},
    "update_branch": {"match": BRANCH_OK.pattern, "rule": "a branch name, e.g. main or origin/main"},
}


def whole(value):
    """A whole number (5, 5.0 or "5") as an int; None for anything else (True, 5.5, "5 s")."""
    if isinstance(value, bool) or isinstance(value, float) and not value.is_integer():
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def broken(key, value):
    """The rule (RULES) that the value of field `key` breaks, or None. The caller puts in the default for an empty
    value first; the page does the same check as you type."""
    rule = RULES[key]
    text = "" if value is None else str(value).strip()
    if not text:
        return rule["rule"] if rule.get("required") else None
    if "match" in rule:
        return None if re.search(rule["match"], text) else rule["rule"]
    if "least" not in rule:
        return None
    number = whole(value)
    fits = number is not None and (number >= rule["least"] or rule.get("off") and number == 0) \
        and number <= rule.get("most", number)
    return None if fits else rule["rule"]


GROUP_OK = re.compile(r"^[^\s@,][^,]{0,59}$")
LOGIN_OK = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,62}(\[bot\])?$")


def review_rules(raw):
    """(groups, rules, problem) from a raw config: the groups {name: [logins]} and the rules on (repo, author) as
    Save writes them (empty parts left out), and the first problem as (field, text) or None. A rule names at most
    one of a login and a group, a group that exists, and sets at least one of prwatch.RULE_KEYS."""
    groups, rules = {}, []
    empty = lambda value: value is None or isinstance(value, str) and not value.strip()   # its default: none
    given_groups = raw.get("groups") if isinstance(raw.get("groups"), dict) else {}
    if not empty(raw.get("groups")) and not isinstance(raw.get("groups"), dict):
        return {}, [], ("groups", "groups: a name and its logins each")
    if not empty(raw.get("rules")) and not isinstance(raw.get("rules"), list):
        return {}, [], ("rules", "rules: a list")
    for name, logins in given_groups.items():
        name = str(name).strip()
        logins = [str(login).strip() for login in (logins if isinstance(logins, list) else [])
                  if str(login).strip()]
        if not GROUP_OK.match(name):
            return groups, rules, ("groups", f"group name {name!r}: 1 to 60 characters, no comma, not starting with @")
        bad = [login for login in logins if not LOGIN_OK.match(login)]
        if bad or not logins:
            return groups, rules, ("groups", f"group {name}: " + (f"not a GitHub login: {bad[0]}" if bad
                                                                   else "add at least one login"))
        groups[name] = list(dict.fromkeys(logins))
    given_rules = raw.get("rules") if isinstance(raw.get("rules"), list) else []
    for index, rule in enumerate(given_rules):
        rule = rule if isinstance(rule, dict) else {}
        cleaned = {key: str(rule[key]).strip() for key in ("repo", "author", "group") if str(rule.get(key) or "").strip()}
        where = f"rule {index + 1}"
        if "author" in cleaned and "group" in cleaned:
            return groups, rules, ("rules", f"{where}: a login or a group, not both")
        if "group" in cleaned and cleaned["group"] not in groups:
            return groups, rules, ("rules", f"{where}: no group named {cleaned['group']}")
        if "author" in cleaned and not LOGIN_OK.match(cleaned["author"]):
            return groups, rules, ("rules", f"{where}: not a GitHub login: {cleaned['author']}")
        if rule.get("review_level") not in (None, ""):
            if rule["review_level"] not in prwatch.LEVEL_NAMES:
                return groups, rules, ("rules", f"{where}: Full review, Comments only or Not reviewed")
            cleaned["review_level"] = rule["review_level"]
        if isinstance(rule.get("auto_approve"), bool):
            cleaned["auto_approve"] = rule["auto_approve"]
        if not any(key in cleaned for key in prwatch.RULE_KEYS):
            return groups, rules, ("rules", f"{where}: set what it changes (review level or approval)")
        if not any(key in cleaned for key in ("repo", "author", "group")):
            return groups, rules, ("rules", f"{where}: pick a repo, a login or a group (for everyone, use the "
                                            "settings above)")
        rules.append(cleaned)
    return groups, rules, None


def creatable(path):
    """True when the folder exists or its nearest existing parent is writable."""
    path = os.path.expanduser(path)
    while path and not os.path.exists(path):
        path = os.path.dirname(path)
    return bool(path) and os.path.isdir(path) and os.access(path, os.W_OK)


def validate(raw, remote=True):
    """Returns (errors {field: message}, cleaned config). Field names match the Settings form. A field left out,
    null or empty takes its default (prwatch.DEFAULTS), which the cleaned config then holds: only a wrong value is
    an error. remote=False asks GitHub nothing (the health check, and Settings when it opens): the shape only."""
    errors, clean = {}, {key: value for key, value in dict(raw).items() if not key.startswith("_")}

    def given(key, source=raw, defaults=prwatch.DEFAULTS):   # left out, null, "" or only spaces: its default
        value = source.get(key)
        return defaults[key] if value is None or isinstance(value, str) and not value.strip() else value

    def text(key):
        value = str(raw.get(key) or "").strip() or prwatch.DEFAULTS[key]
        clean[key] = value
        return value

    def check(field, value):                              # the field's rule (RULES), as the page checks it as you type
        problem = broken(field, value)
        if problem:
            errors[field] = problem
        return not problem

    def number(field, source=raw, defaults=prwatch.DEFAULTS):   # a whole number; empty: its default
        value = given(field.split(".")[-1], source, defaults)
        return whole(value) if check(field, value) else value
    text("title")
    host = text("github_host")
    check("github_host", host)
    check("me", text("me"))
    check("label", text("label"))
    clean["check_interval"] = number("check_interval")
    clean["notifications"] = bool(given("notifications"))
    clean["auto_update"] = bool(given("auto_update"))
    clean["update_show_whats_new"] = bool(given("update_show_whats_new"))
    clean["session_list"] = bool(given("session_list"))
    clean["phone_access"] = bool(given("phone_access"))
    for key in ("state_dir", "tickets_dir"):
        if not creatable(text(key)):
            errors[key] = "cannot be created here"
    site = text("jira_site").rstrip("/")
    clean["jira_site"] = site
    check("jira_site", site)
    text("jira_team")
    refs = raw.get("reference_repos") or []
    if isinstance(refs, str):
        refs = [line.strip() for line in refs.splitlines() if line.strip()]
    missing = [path for path in refs if not os.path.isdir(os.path.expanduser(path))]
    real = [os.path.realpath(os.path.expanduser(path)) for path in refs]
    twice = [path for index, path in enumerate(refs) if real[index] in real[:index]]
    if missing:
        errors["reference_repos"] = "not found: " + ", ".join(missing)
    elif twice:
        errors["reference_repos"] = "listed twice: " + ", ".join(twice)
    clean["reference_repos"] = refs
    skips = raw.get("approval_skip_checks") or []
    if isinstance(skips, str):
        skips = [line for line in skips.splitlines() if line.strip()]
    if isinstance(skips, list) and all(isinstance(name, str) and name.strip() for name in skips):
        clean["approval_skip_checks"] = [name.strip() for name in skips]
    else:
        errors["approval_skip_checks"] = "check names, one per line"
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    cleaned_review = {key: bool(given(key, review, prwatch.AUTO_DEFAULTS)) for key in ("enabled", "background")}
    for key in ("session_minutes", "stay_open_minutes", "quiet_minutes", "max_wait"):
        cleaned_review[key] = number(f"auto_review.{key}", review, prwatch.AUTO_DEFAULTS)
    at_once = review.get("at_once") if isinstance(review.get("at_once"), dict) else {}
    cleaned_review["at_once"] = {key: number(f"auto_review.at_once.{key}", at_once, prwatch.AUTO_DEFAULTS["at_once"])
                                 for key in prwatch.AT_ONCE_QUEUES}   # empty: 1
    for key in ("model", "effort"):                         # empty: Claude Code's own
        value = str(review.get(key) or "").strip()
        check(f"auto_review.{key}", value)
        cleaned_review[key] = value
    for key in ("max_lines", "max_per_day"):                # empty or 0: no limit
        cleaned_review[key] = number(f"auto_review.{key}", review, prwatch.AUTO_DEFAULTS) or None
    clean["auto_review"] = cleaned_review
    level = str(given("review_level")).strip()
    check("review_level", level)
    clean["review_level"] = level
    clean["auto_approve"] = bool(given("auto_approve"))
    rebasing = raw.get("auto_rebase") if isinstance(raw.get("auto_rebase"), dict) else {}
    clean["auto_rebase"] = {"on": rebasing.get("on") is True}   # off by default
    groups, rules, problem = review_rules(raw)
    clean["groups"], clean["rules"] = groups, rules
    if problem:
        errors[problem[0]] = problem[1]
    hours = prwatch.hours_of(raw)                           # a config from before: auto_review.hours, moved here
    clean["working_hours"] = {"on": prwatch.hours_on(raw)}   # off: always working; the times are kept
    for key in ("from", "to"):
        value = given(key, hours, prwatch.DEFAULTS["working_hours"])
        clean["working_hours"][key] = prwatch.hhmm(value) or value
        check(f"working_hours.{key}", value)
    clean["after_hours_interval"] = number("after_hours_interval")
    told = raw.get("errors") if isinstance(raw.get("errors"), dict) else {}
    minutes = number("errors.still_failing_minutes", told, prwatch.ERRORS_DEFAULTS)
    clean["errors"] = dict(told, still_failing_minutes=minutes)
    clean["update_check_interval"] = number("update_check_interval")
    branch = text("update_branch")
    if check("update_branch", branch) and branch:
        try:
            _, _, ref = update.upstream(dict(clean, update_branch=branch))
            update.git("rev-parse", "--verify", f"{ref}^{{commit}}")
        except Exception:
            errors["update_branch"] = "no such branch here yet (leave empty for the current branch's upstream)"
    repos, names = [], set()
    for index, entry in enumerate(raw.get("repos") or []):
        repo = str(entry.get("repo", "")).strip()
        name = str(entry.get("name", "") or repo.split("/")[-1]).strip()
        repo_host = str(entry.get("host", "") or "").strip()
        field = f"repos.{index}"
        if not REPO_OK.match(repo):
            errors[field] = "owner/name"
        elif not NAME_OK.match(name) or name in names:
            errors[field] = "short name must be unique, letters/digits/dashes"
        elif repo_host and not HOST_OK.match(repo_host):
            errors[field] = "host must be a host name"
        names.add(name)
        cleaned = {"repo": repo, "name": name}                 # "blocker" (the old Stale-main guard) is dropped
        if entry.get("auto_review") is False:                 # on is the default and is not written
            cleaned["auto_review"] = False
        if entry.get("review_level") in prwatch.LEVEL_NAMES:   # this repo's own review settings (its repo layer)
            cleaned["review_level"] = entry["review_level"]
        if isinstance(entry.get("auto_approve"), bool):
            cleaned["auto_approve"] = entry["auto_approve"]
        check_command = str((entry.get("auto_rebase") or {}).get("check") or "").strip() \
            if isinstance(entry.get("auto_rebase"), dict) else ""
        if check_command:                                     # Auto-rebase: run before its push (bin/rebase.py)
            cleaned["auto_rebase"] = {"check": check_command}
        folder = str(entry.get("folder", "") or "").strip()
        if folder:                                            # where its background reviews run; optional
            cleaned["folder"] = folder
            if not os.path.exists(os.path.join(os.path.expanduser(folder), ".git")) and field not in errors:
                errors[field] = f"local folder: {folder} is not a git folder"
        if repo_host and repo_host != host:
            cleaned["host"] = repo_host
        if str(entry.get("me", "") or "").strip() and entry["me"].strip() != clean.get("me"):
            cleaned["me"] = entry["me"].strip()
        repos.append(cleaned)
    if not repos:
        errors["repos"] = "add at least one repo"
    clean["repos"] = repos
    if remote and not errors:                             # only ask GitHub once the shape is right
        errors.update(github_checks(clean))
    return errors, clean


def github_checks(clean):
    """Each repo readable, and gh logged in as the right login on each host (a wrong login would post reviews
    and comments under another name)."""
    errors = {}
    host = clean["github_host"]
    wanted = {}                                           # (host, login) -> the form field that set it
    for index, repo in enumerate(clean["repos"]):
        pair = (repo.get("host") or host, repo.get("me") or clean["me"])
        field = "me" if pair == (host, clean["me"]) else f"repos.{index}"
        wanted.setdefault(pair, field)
    with ThreadPoolExecutor(max_workers=8) as pool:
        reads = {f"repos.{i}": pool.submit(readable, r.get("host") or host, r["repo"])
                 for i, r in enumerate(clean["repos"])}
        logins = {h: pool.submit(login_of, h) for h in {pair[0] for pair in wanted}}
    for (repo_host, login), field in wanted.items():
        found, error = logins[repo_host].result()
        if error:
            errors[field] = f"gh is not logged in to {repo_host}: gh auth login --hostname {repo_host}"
        elif found != login:
            errors[field] = f"gh is logged in as {found}, not {login}"
    for field, future in reads.items():
        problem = future.result()
        if problem and field not in errors:
            errors[field] = "not readable with gh: " + problem
    return errors


# ---------- health: one line per part, for the Errors panel's Health section and `prwatch.py health` ----------

HEALTH_WORDS = {"green": "ok", "amber": "warn", "red": "FAIL"}
LOGIN_TTL = 300                                          # seconds a host's gh login is kept: asking GitHub is slow
LOGINS = {}                                              # host -> (when it was asked, (login, why))


def host_login(host, fresh=False):
    """(the login gh posts as on `host`, None) or (None, why), asked as the watcher asks (gh api user: gh auth status
    says "the token is invalid" also when it cannot reach the host); kept LOGIN_TTL seconds unless `fresh`."""
    kept = LOGINS.get(host)
    if kept and not fresh and time.time() - kept[0] < LOGIN_TTL:
        return kept[1]
    login, why = login_of(host)
    found = (login, None) if login else (None, prwatch.one_line(prwatch.GH_COMMAND.sub("", why), 160))
    LOGINS[host] = (time.time(), found)
    return found


span = prwatch.span                                     # 30 s, 12 min, 3 h, 2 d, 18 w


def health_line(part, name, level, text, fix=None, problem=None):
    """One line of the health check. problem: (severity, message) for errors.log; None when there is nothing to
    report: all fine, a state you chose (paused), or a failure its own part reports already (a repo's check, a
    look for updates)."""
    return {"id": part, "name": name, "level": level, "text": text, "fix": fix,
            "problem": {"severity": problem[0], "message": problem[1]} if problem else None}


def health(config, fresh=False, now=None):
    """The health self-check: the watcher (loaded, its last finished check within 3 intervals or one running now, or
    Manual), each repo's last good check (health.json), gh's login on each host, the background reviews (while they
    are on), the state folder, the installed skills (what you edited in them), config.json (checked as Settings does,
    GitHub not asked) and the last look for updates. One line each: {id, name, level (green, amber, red), text, fix, problem}. It only reads;
    health_report() records what it found. fresh: ask gh again, not its answer of 5 min."""
    now = now or prwatch.clock()
    return ([watcher_line(config, now)] + repo_lines(config, now) + login_lines(config, fresh)
            + background_lines(config) + [state_line(config)] + skills_lines(config)
            + [config_line(), update_line(config, now)])


def watcher_line(config, now):
    """Installed, loaded, and its last finished check (health.json) no older than 3 intervals, or than the end of a
    timed pause (unchecked_for); a check that runs now (it holds .pr-watchd.lock) is no stop, however long a slow
    GitHub makes it. A config.json it cannot read stops each check at its start: the Config line reports that. In
    the desktop app the LaunchAgent runs the app's own scripts; one that runs another copy (the checkout next to the
    app, or the app next to this checkout) checks with that copy's settings: amber, and the dashboard's banner has
    Run it from here, which moves it. Paused, it stays loaded and looks for updates (only a pause of an older
    version took it out of launchd: Resume loads it). In Manual it starts every 5 min for the update step alone,
    which checks nothing (its mark, .pr-watchd.update-step, is only for the update step): only a Check now that
    started no check makes it late (manual_line)."""
    every = prwatch.interval_of(config)
    slow = every and prwatch.after_hours(config, now)      # outside the working hours: the slow check, or none
    every = prwatch.check_every(config, now) if slow else every
    held = prwatch.pause_state(config)
    finished = age_of(prwatch.read_health(config).get("finishedAt"), now)
    since = f"last check {span(finished)} ago" if finished is not None else "no check yet"
    if not os.path.exists(os.path.join(prwatch.agents_dir(), config["label"] + ".plist")):
        return health_line("watcher", "Watcher", "red", "not installed: nothing is checked",
                           "⚙ Settings → Re-run setup → Install.")
    away = prwatch.watcher_elsewhere(config)
    if away:
        return health_line("watcher", "Watcher", "amber", f"runs {away['where']}, with its settings, not this copy",
                           "Press Run it from here, on top of the dashboard.")
    loaded = prwatch.agent_loaded(config["label"])
    off = prwatch.off_state(config)
    if off:                                             # shut down by you: said, never an error
        return health_line("watcher", "Watcher", "amber",
                           f"off since {prwatch.when(off['since'], now)}: no PR checks, no reviews, no updates",
                           "Press Power on.")
    if held:
        until = f"until {prwatch.when(held['until'], now)}" if held["until"] else "until you resume"
        paused = f"paused since {prwatch.when(held['since'], now)}, {until}"
        if not loaded:                                  # a pause of an older version took it out of launchd
            return health_line("watcher", "Watcher", "amber", f"{paused}; not loaded, so no update runs either",
                               "Press Resume.")
        looks = int(config.get("update_check_interval") or 0) > 0
        return health_line("watcher", "Watcher", "amber", paused + (": updates go on" if looks else ""),
                           "Press Resume.")
    if not loaded:
        return health_line("watcher", "Watcher", "red", "not loaded: nothing is checked",
                           "Press Resume. If it stays so: ⚙ Settings → Re-run setup → Install.",
                           ("critical", "Watcher: not loaded"))
    if slow and not every:
        start = prwatch.working_hours(config, now.astimezone())["from"]
        return health_line("watcher", "Watcher", "green", f"after hours: no check until {start} · {since}")
    if not every:
        return manual_line(config, now, since)
    try:
        with open(os.path.join(config["state_dir"], ".pr-watchd.last")) as mark:
            started = age_of(mark.read().strip(), now)
    except OSError:
        started = None
    last = finished if finished is not None else started   # none finished yet: counted from the last one's start
    late = (unchecked_for(last, config, now) or 0) > 3 * every
    if check_running(config["state_dir"]):
        if late:
            return health_line("watcher", "Watcher", "amber", f"checking now, slowly: {since}",
                               "A slow GitHub makes a check long: it ends by itself. If it stays so: press Pause, "
                               "then Resume.")
        return health_line("watcher", "Watcher", "green", f"checking now · {since} (every {span(every)})")
    stops = late and stops_at_start(config)
    if stops:
        return health_line("watcher", "Watcher", "red", f"{since}: each check stops at its start, as {stops}",
                           "Fix config.json: the Config line says how.")
    if late:
        return health_line("watcher", "Watcher", "red", f"{since}, but it checks every {span(every)}",
                           "Press Pause, then Resume. If no check follows: ⚙ Settings → Re-run setup → Install.",
                           ("critical", "Watcher: no check for 3 intervals"))
    if finished is None:
        return health_line("watcher", "Watcher", "amber", "loaded, no check yet", "The first check starts by itself.")
    return health_line("watcher", "Watcher", "green", ("after hours" if slow else "running")
                       + f" · {since} (every {span(every)})")


def manual_line(config, now, since):
    """Manual (check_interval 0): only Check now checks. It leaves .pr-watchd.check-now for the start it asks for;
    any start takes it and then checks: the update tick every 5 min (prwatch.UPDATE_TICK) too, and a start that runs
    when it is pressed, at its end. One still there after a tick is a Check now that started no check: late. The
    ticks themselves check nothing, so their times say nothing about the PR checks."""
    try:
        flag = os.path.getmtime(os.path.join(config["state_dir"], prwatch.CHECK_NOW_FILE))
        asked = (now - datetime.fromtimestamp(flag, timezone.utc)).total_seconds()
    except OSError:
        asked = None
    manual = f"manual: checks only when you press Check now · {since}"
    if check_running(config["state_dir"]):
        return health_line("watcher", "Watcher", "green", f"manual: checking now · {since}")
    if asked is None or asked <= prwatch.UPDATE_TICK + 60:
        return health_line("watcher", "Watcher", "green", manual)
    if raw_config()[1]:
        return health_line("watcher", "Watcher", "red", f"Check now {span(asked)} ago started no check, as "
                           "config.json cannot be read", "Fix config.json: the Config line says how.")
    return health_line("watcher", "Watcher", "red", f"Check now {span(asked)} ago started no check ({since})",
                       "Press Pause, then Resume, then Check now. If no check follows: ⚙ Settings → Re-run setup → "
                       "Install.", ("critical", "Watcher: Check now started no check"))


def background_lines(config):
    """While automatic review with background sessions is on (auto_review.background): can a review session start?
    tmux, Claude Code and the pr-review skill there (background.active), and no start that fails for every PR (not
    logged in, tmux: failing.json). No line while they are off. Nothing reported: bin/background.py reports these
    itself, at each check."""
    settings = config["auto_review"]
    if not (settings.get("enabled", True) and settings.get("background", True)):
        return []
    found = background.listing(config)
    name = "Background reviews"
    if not found["active"]:
        return [health_line("background", name, "amber", f"none can start: {found['why']}",
                            background.MISSING.get(found["why"]))]
    if found["failing"]:
        why = found["failing"].get("why") or ""
        since = f" since {prwatch.when(found['failing']['since'])}" if found["failing"].get("since") else ""
        return [health_line("background", name, "red", f"none started{since}: {why}",
                            background.start_hint(config, None, why, True))]
    running = [key.replace("#", " #") for key, session in sorted(found["sessions"].items())
               if session["phase"] == "reviewing"]
    now = f"reviewing {', '.join(running)}" if running else "none running"
    waiting = f" · {len(found['queue'])} waiting" if found["queue"] else ""
    return [health_line("background", name, "green", f"tmux and Claude Code ready · {now}{waiting}")]


def age_of(stamp, now):
    """Seconds since a stamp; None for none, or one that does not parse."""
    try:
        return (now - prwatch.parse_stamp(stamp)).total_seconds()
    except (TypeError, ValueError):
        return None


def unchecked_for(age, config, now):
    """How long checks have been due: `age` (seconds since the last one), or since a timed pause ran out or the
    working hours began, when that is later. Its file stays until the watcher's next tick, up to an interval
    later, which ends it and checks."""
    held = prwatch.pause_state(config, raw=True)
    began = prwatch.hours_edge(config, now)             # the first check of the morning follows a long night
    ended = age_of(held["until"], now) if held and held["until"] else None
    if age is None:                                     # no check yet: only a pause that ran out makes it late
        return ended
    began = age_of(began.strftime(prwatch.STAMP), now) if began else None
    return min(seconds for seconds in (age, ended, began) if seconds is not None)


def check_running(state_dir):
    """True while a check runs: the watcher holds .pr-watchd.lock for the whole cycle."""
    try:
        with open(os.path.join(state_dir, ".pr-watchd.lock")) as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.flock(lock, fcntl.LOCK_UN)
    except BlockingIOError:
        return True
    except OSError:                                     # no lock file: no check has run here yet
        pass
    return False


def repo_lines(config, now):
    """Each repo's last good check (health.json): amber once it is older than 3 intervals and the end of a timed
    pause (the watcher line says why; not in Manual or while paused), red or amber while the repo fails, by how bad
    (failure_advice)."""
    saved = prwatch.read_health(config)
    every = prwatch.check_every(config, now)
    old = 3 * every if every and not (prwatch.pause_state(config) or prwatch.off_state(config)) else None
    lines = []
    for repo in config["repos"]:
        entry = (saved.get("repos") or {}).get(repo["name"])
        part = f"repo:{repo['name']}"
        if not entry:
            lines.append(health_line(part, repo["name"], "amber", "not checked yet", "It is read at the next check."))
            continue
        age = age_of(entry.get("lastGoodAt") or (saved.get("finishedAt") if entry.get("ok") else None), now)
        good = f"last good check {span(age)} ago" if age is not None else "no good check yet"
        if entry.get("ok"):
            stale = old and (unchecked_for(age, config, now) or 0) > old
            lines.append(health_line(part, repo["name"], "amber" if stale else "green", good,
                                     "No check has finished since: the Watcher line says why." if stale else None))
            continue
        severity, hint, _ = prwatch.failure_advice(entry.get("error") or "", repo["host"])
        since = f" since {prwatch.when(entry['since'], now)}" if entry.get("since") else ""
        lines.append(health_line(part, repo["name"], "amber" if severity == "warning" else "red",
                                 f"{entry.get('step') or 'check'} failing{since} ({good}): {entry.get('error')}", hint))
    return lines


def login_lines(config, fresh=False):
    wanted = {}
    for repo in config["repos"]:
        wanted.setdefault(repo["host"], set()).add(repo["me"])
    lines = []
    for host, logins in sorted(wanted.items()):
        login, why = host_login(host, fresh)
        name, part, mine = f"gh on {host}", f"login:{host}", ", ".join(sorted(logins))
        kind = prwatch.failure_kind(why) if why else None
        if kind == "auth":                              # logged out, or a token GitHub refused (HTTP 401)
            lines.append(health_line(part, name, "red", f"not logged in: {why}", prwatch.failure_advice(why, host)[1],
                                     ("critical", f"{name}: not logged in")))
        elif not login:                                 # GitHub or the network down (a VPN off): the checks report it
            said = f"Can't reach {host} from this Mac" if kind == "offline" else f"GitHub down on {host}" \
                if kind == "down" else "cannot tell who gh is logged in as"
            lines.append(health_line(part, name, "amber", f"{said}: {why}", prwatch.failure_advice(why, host)[1]))
        elif login not in logins:
            text = f"gh is logged in as {login}, not {mine}"
            lines.append(health_line(part, name, "red", f"logged in as {login}, not {mine}: nothing is posted",
                                     prwatch.failure_advice(text, host)[1],
                                     ("critical", f"{name}: logged in as someone else")))
        else:
            lines.append(health_line(part, name, "green", f"logged in as {login}"))
    return lines


def state_line(config):
    folder = config["state_dir"]
    if not os.path.isdir(folder):
        return health_line("state", "State folder", "amber", f"{folder} is not there yet", "The first check makes it.")
    try:
        with tempfile.NamedTemporaryFile(dir=folder, prefix=".health-") as probe:
            probe.write(b"\n" * 4096)                   # an empty file needs no room: a full disk makes one too
            probe.flush()
            os.fsync(probe.fileno())
    except OSError as failure:
        fix = ("Make room on that disk" if failure.errno == errno.ENOSPC else
               "Give it back to your user (Finder → Get Info → Sharing & Permissions)")
        return health_line("state", "State folder", "red", f"cannot write to {folder}: {failure.strerror or failure}",
                           f"{fix}, or choose another State folder in ⚙ Settings.",
                           ("critical", "State folder: cannot write to it"))
    return health_line("state", "State folder", "green", f"{folder} is writable")


def skills_lines(config):
    """The installed skills: none when there are none; the files you (or a Claude session) edited, kept on updates;
    amber while a file is kept in two versions (yours active, the release's as <file>.new)."""
    try:
        edited, both = skillsync.edited(config)
        if not any(how == "copy" for how in skillsync.installed(config).values()):
            return []
    except OSError as failure:
        return [health_line("skills", "Skills", "amber", f"cannot read the installed skills: {failure}")]
    if both:
        listed = ", ".join(f"{name}/{rel}" for name, rel in both)
        return [health_line("skills", "Skills", "amber",
                            f"kept in two versions: {listed} (yours active, the release's next to it as .new)",
                            "Compare them, take what you want from the .new file, then delete it: "
                            + ", ".join(os.path.join(skillsync.copy_dir(config, name), rel + ".new")
                                        for name, rel in both))]
    count = sum(len(rels) for rels in edited.values())
    if not count:
        return [health_line("skills", "Skills", "green", "as the release has them; edits made in them are kept on updates")]
    listed = ", ".join(f"{name}/{rel}" for name, rels in edited.items() for rel in rels)
    return [health_line("skills", "Skills", "green",
                        f"{count} file{'s' if count > 1 else ''} edited by you (kept on updates): {listed}")]


def stops_at_start(config):
    """Why each start of the watcher stops before it checks (prwatch.tick_due), or None: config.json cannot be read,
    or its check_interval is not a number. The Config line says how to fix it."""
    if raw_config()[1]:
        return "config.json cannot be read"
    try:
        int(config["check_interval"])
        return None
    except (TypeError, ValueError):
        return "its check_interval is not a number"


def raw_config():
    """(config.json as saved, None), or (None, why the watcher cannot read it: prwatch.config_broken(), "config.json
    does not parse: line 12: …")."""
    why = prwatch.config_broken()
    if why:
        return None, why
    try:
        return prwatch.read_raw(), None
    except Exception as failure:                        # gone since: as the watcher would meet it
        return None, f"config.json cannot be read: {prwatch.one_line(failure, 160)}"


def config_line():
    """config.json checked as Settings checks it, GitHub not asked. One that cannot be read at all stops each check
    and keeps Settings from opening the form: critical, put back with Undo last save (on the page's red line and in
    Settings) or fixed by hand. The dashboard reports this line too, the moment it meets such a file."""
    raw, why = raw_config()
    try:
        problems = validate(raw, remote=False)[0] if raw is not None else {"_": why}
    except Exception as failure:                        # a shape Settings never writes
        problems = {"_": f"config.json cannot be read: {prwatch.one_line(failure, 160)}"}
    if not problems:
        return health_line("config", "Config", "green", "config.json is valid")
    field, why = sorted(problems.items())[0]
    text = (why if field == "_" else f"{field}: {why}") + (f" (+{len(problems) - 1} more)" if len(problems) > 1 else "")
    if field != "_":
        return health_line("config", "Config", "red", text,
                           "Open ⚙ Settings: it marks each field to fix, then Save.", ("error", f"Config: {text}"))
    path = prwatch.config_path()
    fix = ("Undo last save puts back the version before the last save; or fix " if os.path.exists(path + ".bak")
           else "Fix ") + f"{path} by hand."
    return health_line("config", "Config", "red", text, fix, ("critical", f"Config: {text}"))


def update_line(config, now):
    info = update.read_state(config)
    off = "" if int(config.get("update_check_interval") or 0) else " · no look by itself (Look for updates every: Off)"
    if info.get("error"):
        return health_line("updates", "Updates", "amber", f"the last look failed: {info['error']}",
                           "It is tried again in 30 min at most; Check for updates looks now.")
    if not info.get("checkedAt"):
        return health_line("updates", "Updates", "green", "no look yet" + off)
    found = (f"{info['newVersion']} is available" if info.get("behind") else "up to date" if info.get("newVersion")
             else f"no release{' with its DMG' if info.get('app') else ''} on {info.get('ref')} yet")
    age = span((now - prwatch.parse_stamp(info["checkedAt"])).total_seconds())
    return health_line("updates", "Updates", "green", f"last look {age} ago: {found}{off}")


def health_report(lines, state_dir):
    """What the health check found, in errors.log (the Errors panel; a notification for a critical one); each other
    problem of that part (all of them, when it has none) is marked recovered, and one fixed for 10 min is announced
    as working again. A part's errors are kept apart by its id ("config", "repo:config"), not by its name. A repo's
    check and a look for updates report their own failures."""
    for line in lines:
        problem = line["problem"]
        if problem:
            prwatch.report("health", problem["severity"], problem["message"], detail=line["text"],
                           fix_hint=line["fix"], state_dir=state_dir, repo=line["id"], recovers=True)
        prwatch.recovered("health", "", state_dir=state_dir, repo=line["id"], prefix=True,
                          but=problem and problem["message"])
    prwatch.announce_recovered(state_dir)


# ---------- config ----------

def new_config(host, me, repos, extra=None):
    """A fresh config.json body: the example's settings without its made-up values."""
    try:
        with open(os.path.join(REPO_DIR, "config.example.json")) as source:
            base = json.load(source)
    except (OSError, ValueError):
        base = {}
    base.pop("_help", None)
    base.update({"title": "PR watch", "github_host": host, "me": me, "repos": []})
    for key in ("jira_site", "jira_team"):
        base[key] = ""
    for full in repos:
        full = full.strip().strip("/")
        if full.count("/") != 1:
            continue
        base["repos"].append({"repo": full, "name": re.sub(r"[^A-Za-z0-9_-]", "-", full.split("/")[1])})
    base.update(extra or {})
    return base


def init():
    """Three questions in a terminal, then config.json."""
    print("No config.json yet. Three questions, then it is written (Settings can change everything later).\n")
    hosts = gh_hosts()
    known = [h["host"] for h in hosts]
    default = known[0] if known else "github.com"
    if known:
        print("gh is logged in to: " + ", ".join(known))
    host = input(f"1. GitHub host [{default}]: ").strip() or default
    login, _ = login_of(host)
    if not login:
        print(f"   gh is not logged in to {host}: run  gh auth login --hostname {host}  and start again.")
        return 1
    me = input(f"2. Your login [{login}]: ").strip() or login
    if me != login:
        print(f"   gh is logged in as {login}, not {me}: it would post under another name. Stopped.")
        return 1
    owners, _ = list_repos(host)
    if owners:
        some = [r["repo"] for group in owners.values() for r in group][:8]
        print("   repos you can see, e.g.: " + ", ".join(some))
    answer = input("3. Repos to watch (owner/name, comma-separated): ").strip()
    repos = [part.strip() for part in answer.split(",") if part.strip()]
    if not repos:
        print("   no repos given. Stopped.")
        return 1
    problems = [(repo, readable(host, repo)) for repo in repos]
    for repo, problem in problems:
        print(f"   {'OK ' if not problem else 'NO '} {repo}" + (f": {problem}" if problem else ""))
    if any(problem for _, problem in problems):
        print("   fix the names above and start again.")
        return 1
    config = new_config(host, me, repos)
    prwatch.save_config(config)
    print(f"\nWrote {prwatch.config_path()}.")
    return 0


def examples():
    try:
        left = prwatch.example_values(prwatch.read_raw())
    except (OSError, ValueError):
        return 0
    if left:
        print(f"config.json still has the example values: {', '.join(left)}. Set them in the setup "
              "(Install PR Watch.command) or edit config.json.")
        return 1
    return 0


def logins():
    """Exit 1 when gh cannot post as "me" on a host the config uses."""
    config, bad = prwatch.load(), 0
    wanted = {}
    for repo in config["repos"]:
        wanted.setdefault(repo["host"], set()).add(repo["me"])
    for host, logins_wanted in sorted(wanted.items()):
        login, error = login_of(host)
        if error:
            print(f"gh is not logged in to {host}: gh auth login --hostname {host}")
            bad = 1
        elif login not in logins_wanted:
            print(f"gh is logged in as {login} on {host}, not {', '.join(sorted(logins_wanted))}: fix \"me\" in "
                  "config.json, or log in as that account")
            bad = 1
        else:
            print(f"gh posts as {login} on {host}")
    return bad


def readable_all():
    config, bad = prwatch.load(), 0
    for repo in config["repos"]:
        problem = readable(repo["host"], repo["repo"])
        print(f"{'readable' if not problem else 'NOT readable'}: {repo['host']}/{repo['repo']}"
              + (f" ({problem})" if problem else ""))
        bad = bad or bool(problem)
    return 1 if bad else 0


# ---------- coding agent: hook and rules ----------

def hook_command():
    """The hook's command line; the app's paths have a space in them."""
    return (f"PR_WATCH_CONFIG={shlex.quote(prwatch.config_path())} {shlex.quote(REPO_DIR + '/bin/session-start.sh')}"
            " --watched-only")


def our_hook(hook):
    """True for a hook entry pr-watch wrote (this copy or an older one, in any folder): its command runs pr-watch's
    bin/session-start.sh."""
    command = str(hook.get("command", "")) if isinstance(hook, dict) else ""
    return "/bin/session-start.sh" in command and ("PR_WATCH" in command or "pr-watch" in command.lower()
                                                   or "pr watch" in command.lower())


def settings_path():
    return os.path.join(HOME, ".claude", "settings.json")


def backup_of(path, config=None):
    """Where a copy of `path` goes before pr-watch edits it: <state_dir>/backups/<name>.<time>, never next to the
    file (in a repo it could be committed)."""
    config = config or prwatch.load(allow_missing=True)
    folder = os.path.join(config["state_dir"], "backups")
    stamp = backup = os.path.join(folder, f"{os.path.basename(path)}.{datetime.now().strftime('%Y%m%d%H%M%S')}")
    count = 1
    while os.path.lexists(backup):                        # two edits in one second: never over an older backup
        count += 1
        backup = f"{stamp}-{count}"
    return backup


def write_settings(path, settings, config=None):
    """Writes a Claude Code settings file after a copy of the old one (backup_of); a linked file (dotfiles) stays a
    link, and keeps its mode (it may hold tokens). Returns the backup's path, or None when there was no file."""
    real, backup = os.path.realpath(path), None
    if os.path.exists(path):
        backup = backup_of(path, config)
        os.makedirs(os.path.dirname(backup), exist_ok=True)
        shutil.copy2(path, backup)
    os.makedirs(os.path.dirname(real), exist_ok=True)
    with open(real + ".tmp", "w", encoding="utf-8") as out:   # your own text as you wrote it, not \u escapes
        out.write(json.dumps(settings, indent=2, ensure_ascii=False) + "\n")
    if backup:
        shutil.copymode(real, real + ".tmp")
    os.replace(real + ".tmp", real)
    return backup


def read_settings(path):
    """(settings, None), or (None, why) for a file that is not a JSON object; a missing file is {}."""
    try:
        with open(path, encoding="utf-8") as source:
            settings = json.load(source)
    except FileNotFoundError:
        return {}, None
    except (OSError, ValueError) as failure:
        return None, f"{path} is not valid JSON ({failure})"
    return (settings, None) if isinstance(settings, dict) else (None, f"{path} is not a settings object")


def drop_ours(settings):
    """Takes pr-watch's SessionStart hooks out of `settings` (in place), and what is left empty by it. Returns how
    many it took out."""
    hooks = settings.get("hooks")
    starts = hooks.get("SessionStart") if isinstance(hooks, dict) else None
    if not isinstance(starts, list):
        return 0
    taken = 0
    for group in list(starts):
        inner = group.get("hooks") if isinstance(group, dict) else None
        if not isinstance(inner, list):
            continue
        kept = [hook for hook in inner if not our_hook(hook)]
        taken += len(inner) - len(kept)
        if len(kept) != len(inner):
            if kept:
                group["hooks"] = kept
            else:
                starts.remove(group)
    if taken and not starts:
        del hooks["SessionStart"]
        if not hooks:
            del settings["hooks"]
    return taken


def merge_hook(dry=False, remove=False, config=None):
    """Puts pr-watch's SessionStart hook in ~/.claude/settings.json once ("Show waiting PRs when you start Claude in
    one of these repos"), or with `remove` takes it out; the rest of the file stays as it was. The hook itself finds
    the repo by the session folder's git origin, so nothing is written in a repo. Returns (status, path, backup)
    with status "added", "present", "removed", "absent", "would add", "would remove" or "failed: <why>"; a file
    that is not a JSON object is left alone."""
    path = settings_path()
    settings, why = read_settings(path)
    if why:
        return f"failed: {why}", path, None
    hooks = settings.get("hooks", {})
    starts = hooks.get("SessionStart", []) if isinstance(hooks, dict) else None
    if not isinstance(starts, list):
        return f"failed: {path} has hooks that are not shaped as Claude Code's settings", path, None
    command = hook_command()
    found = [hook for group in starts if isinstance(group, dict) and isinstance(group.get("hooks"), list)
             for hook in group["hooks"] if our_hook(hook)]
    if remove:
        if not found:
            return "absent", path, None
        if dry:
            return "would remove", path, None
        drop_ours(settings)
        status = "removed"
    else:
        if len(found) == 1 and found[0].get("command") == command:
            return "present", path, None
        if dry:
            return "would add", path, None
        drop_ours(settings)                                # an older path, or two of them: one, pointing here
        settings.setdefault("hooks", {}).setdefault("SessionStart", []).append(
            {"hooks": [{"type": "command", "command": command}]})
        status = "added"
    try:
        backup = write_settings(path, settings, config)
    except OSError as failure:                             # e.g. a read-only folder: one line, no traceback
        return f"failed: cannot write {path} ({failure.strerror or failure})", path, None
    return status, path, backup


OLD_BACKUP = re.compile(r"^settings\.local\.json\.bak-(\d{14}(-\d+)?|before-pr-watch-cleanup)$")


def tracked(folder, names):
    """The names (paths in `folder`) git tracks there; a folder that is not a clone tracks none."""
    try:
        listed = subprocess.run(["git", "-C", folder, "ls-files", "--", *names], capture_output=True, text=True,
                                timeout=30)
    except (OSError, subprocess.SubprocessError):
        return set(names)                                  # cannot tell: treat them all as tracked, touch nothing
    return set(listed.stdout.split("\n")) & set(names) if listed.returncode == 0 else set()


def clean_repo(folder, dry=False):
    """Takes what older versions of pr-watch wrote in a repo out of it: its SessionStart hook in
    <folder>/.claude/settings.local.json and its backups next to it (settings.local.json.bak-<time>,
    .bak-before-pr-watch-cleanup). A file left empty by that goes, then .claude/ when nothing else is in it. Never
    anything else in the file, never a file git tracks. Returns (had_hook, [what it did]); dry: what it would do."""
    folder = os.path.abspath(os.path.expanduser(folder))
    claude = os.path.join(folder, ".claude")
    path = os.path.join(claude, "settings.local.json")
    if not os.path.isdir(claude):
        return False, []
    try:
        names = sorted(os.listdir(claude))
    except OSError:
        return False, []
    keep = tracked(folder, [".claude/" + name for name in names])
    done, had = [], False
    settings, why = read_settings(path) if "settings.local.json" in names else ({}, None)
    if settings and not why and drop_ours(settings):
        had = ".claude/settings.local.json" not in keep     # a tracked one stays, and keeps working: not ours to move
        if not had:
            done.append("hook left in settings.local.json: git tracks it")
        elif not settings:
            if not dry:
                os.remove(path)
            done.append("settings.local.json removed (only pr-watch's hook was in it)")
        else:
            if not dry:
                with open(path + ".tmp", "w", encoding="utf-8") as out:
                    out.write(json.dumps(settings, indent=2, ensure_ascii=False) + "\n")
                shutil.copymode(path, path + ".tmp")
                os.replace(path + ".tmp", path)
            done.append("pr-watch's hook taken out of settings.local.json")
    old = [name for name in names if OLD_BACKUP.match(name) and ".claude/" + name not in keep]
    for name in old:
        if not dry:
            os.remove(os.path.join(claude, name))
    if old:
        done.append(f"{len(old)} backup{'s' if len(old) != 1 else ''} removed")
    if done and not dry:
        try:
            os.rmdir(claude)                               # only when nothing else is in it
            done.append(".claude/ removed (empty)")
        except OSError:
            pass
    return had, [("would: " if dry else "") + step for step in done]


def repo_folders(config):
    """Every folder pr-watch may have hooked: each repo's local folder, and the clone the setup would have guessed."""
    folders = [repo["folder"] for repo in config["repos"] if repo.get("folder")]
    folders += [found for found in guess_dirs([repo["name"] for repo in config["repos"]]).values() if found]
    return list(dict.fromkeys(os.path.realpath(folder) for folder in folders))


def old_hooks(config):
    """True when an older version's session hook is still in one of the repos' folders (nothing is changed)."""
    return any(clean_repo(folder, dry=True)[0] for folder in repo_folders(config))


def clean_repos(config=None, dry=False, adopt=True, by=None):
    """clean_repo in every folder of repo_folders, one actions.log line per folder cleaned. With `adopt`, an old hook
    found there means you had the session list on: session_list is switched on in config.json (when it is not set
    yet) and the one hook in ~/.claude/settings.json added instead. Returns [steps] (dry: what it would do)."""
    config = config or prwatch.load()
    steps, hooked = [], False
    for folder in repo_folders(config):
        try:
            had, done = clean_repo(folder, dry)
        except OSError as failure:
            steps.append(f"{folder}: not cleaned ({failure.strerror or failure})")
            continue
        hooked = hooked or had
        if done:
            steps.append(f"{folder}: " + "; ".join(done))
            if not dry:
                prwatch.log_action(config["state_dir"], f"pr-watch cleaned {folder}/.claude: " + "; ".join(done))
    raw = prwatch.read_raw() if hooked and adopt and os.path.exists(prwatch.config_path()) else {}
    if raw and "session_list" not in raw:
        if dry:
            steps.append("would switch on Show waiting PRs when you start Claude (one hook in ~/.claude/settings.json)")
        else:
            raw["session_list"] = True
            prwatch.save_config(raw, by=by or "setup: the old hook adopted")
            status = merge_hook(config=config)[0]
            steps.append("Show waiting PRs when you start Claude: on, as one hook in ~/.claude/settings.json"
                         + ("" if status in ("added", "present") else f" (session hook: {status})"))
    return steps


def rule_path(folder):
    """A path as Claude Code's Edit and Read rules read it: "~/..." under your home folder, "//..." for another
    absolute path. A single leading slash would be from the settings file's folder, so it would never match."""
    folder = os.path.abspath(os.path.expanduser(folder))
    if folder == HOME or folder.startswith(HOME + "/"):
        return "~" + folder[len(HOME):]
    return "/" + folder


def rules(config=None):
    """The permission rules a coding agent in auto mode needs to install and run this, with real paths. Bash rules
    are commands (the path as typed); Edit rules are paths (rule_path)."""
    config = config or prwatch.load(allow_missing=True)
    plist = rule_path(os.path.join(HOME, "Library", "LaunchAgents", config["label"] + ".plist"))
    return ['"Bash(launchctl:*)"', '"Bash(plutil:*)"', f'"Edit({plist})"',
            f'"Bash({REPO_DIR}/install.sh:*)"', f'"Bash({REPO_DIR}/bin/pr-watch-ctl.sh:*)"']


def merge_rules(rules, dry=False):
    """Adds the rules (without their quotes) to permissions.allow in ~/.claude/settings.json, keeping everything
    else in it; a rule already there is not added twice. Returns (status, path, backup, added) with status "added",
    "present", "would add" or "failed: <why>". A file that is not JSON, or not shaped as Claude Code's settings,
    is left as it is."""
    path = os.path.join(HOME, ".claude", "settings.json")
    try:
        with open(path, encoding="utf-8") as source:
            settings = json.load(source)
    except FileNotFoundError:
        settings = {}
    except (OSError, ValueError) as failure:
        return f"failed: {path} is not valid JSON ({failure})", path, None, []
    permissions = settings.get("permissions", {}) if isinstance(settings, dict) else None
    if not isinstance(permissions, dict) or not isinstance(permissions.get("allow", []), list):
        return f"failed: {path} has no settings object with a permissions.allow list", path, None, []
    allow = settings.setdefault("permissions", permissions).setdefault("allow", [])
    added = [rule for rule in rules if rule not in allow]
    if not added:
        return "present", path, None, []
    if dry:
        return "would add", path, None, added
    allow.extend(added)
    try:
        backup = write_settings(path, settings)
    except OSError as failure:
        return f"failed: cannot write {path} ({failure.strerror or failure})", path, None, []
    return "added", path, backup, added


def guess_dirs(names):
    """{repo name: a local checkout folder, or None}: looks in the usual code folders."""
    roots = [os.path.join(HOME, part) for part in ("Workspace", "workspace", "code", "Code", "src", "dev", "Projects",
                                                   "projects", "repos", "git", "GitHub", "")]
    found = {}
    for name in names:
        found[name] = None
        for root in roots:
            path = os.path.join(root, name)
            if os.path.isdir(os.path.join(path, ".git")):
                found[name] = path
                break
    return found


# ---------- Jira ----------

def jira_saved(key=None):
    """(email, token, mode) from ~/.config/jira/credentials; empty strings when missing.
    With `key`: (that value, "", mode)."""
    values = {}
    try:
        with open(JIRA_FILE) as source:
            for line in source:
                name, _, value = line.strip().partition("=")
                values[name] = value.strip().strip('"').strip("'")
        mode = oct(os.stat(JIRA_FILE).st_mode & 0o777)[2:]
    except OSError:
        return "", "", ""
    if key:
        return values.get(key, ""), "", mode
    return values.get("JIRA_EMAIL", ""), values.get("JIRA_TOKEN", ""), mode


def jira_write(email, token):
    """Saves email + token (the site lives in config.json) with mode 600. Returns the path."""
    os.makedirs(os.path.dirname(JIRA_FILE), exist_ok=True)
    old = os.umask(0o077)
    try:
        with open(JIRA_FILE + ".tmp", "w") as out:
            out.write(f"JIRA_EMAIL={email}\nJIRA_TOKEN={token}\n")
        os.chmod(JIRA_FILE + ".tmp", 0o600)
        os.replace(JIRA_FILE + ".tmp", JIRA_FILE)
    finally:
        os.umask(old)
    return JIRA_FILE


def jira_test(site, email, token):
    """(ok, message): asks Jira who the token belongs to."""
    if not site.startswith("https://"):
        return False, "the site starts with https://"
    request = urllib.request.Request(site.rstrip("/") + "/rest/api/3/myself", headers={
        "Accept": "application/json",
        "Authorization": "Basic " + b64encode(f"{email}:{token}".encode()).decode()})
    try:
        with urllib.request.urlopen(request, timeout=20) as answer:
            body = json.loads(answer.read() or b"{}")
            return True, f"OK: {body.get('displayName') or body.get('emailAddress') or 'token works'}"
    except urllib.error.HTTPError as failure:
        if failure.code in (401, 403):
            return False, f"HTTP {failure.code}: use your work email. A personal address fails even with a good token."
        return False, f"HTTP {failure.code}"
    except Exception as failure:
        return False, f"no answer from {site}: {str(failure)[:120]}"


def jira():
    config = prwatch.load()
    site = config.get("jira_site") or ""
    if not site:
        site = input("Jira site (https://<team>.atlassian.net): ").strip().rstrip("/")
        if not site:
            print("no site: nothing saved")
            return 1
        raw = prwatch.read_raw()
        raw["jira_site"] = site
        prwatch.save_config(raw)
        print(f"jira_site saved in {prwatch.config_path()}")
    print("Create a token at https://id.atlassian.com/manage-profile/security/api-tokens")
    email = input("Your work email: ").strip()
    token = getpass.getpass("API token (not shown): ").strip()
    if not email or not token:
        print("email and token are both needed: nothing saved")
        return 1
    ok, message = jira_test(site, email, token)
    print(message)
    path = jira_write(email, token)
    print(f"saved {path} (mode 600)")
    return 0 if ok else 1


# ---------- the first check after install ----------

def first_check(since, timeout=90):
    """Waits for a watcher cycle that started at or after `since`. Returns (ok, one line)."""
    config = prwatch.load()
    end = time.time() + timeout
    while time.time() < end:
        health = prwatch.read_health(config)
        if (health.get("startedAt") or "") >= since and health.get("finishedAt") and not health.get("checking"):
            repos = health.get("repos") or {}
            bad = {name: entry for name, entry in repos.items() if not entry.get("ok")}
            if bad:
                name, entry = next(iter(bad.items()))
                return False, f"first check: {len(bad)} of {len(repos)} repos failed ({name}: {entry.get('error')})"
            total = sum(entry.get("prs") or 0 for entry in repos.values())
            return True, f"first check OK: {len(repos)} repo{'s' if len(repos) != 1 else ''}, " \
                         f"{total} open PR{'s' if total != 1 else ''}"
        time.sleep(1)
    return False, f"no check finished within {timeout} s: see bin/pr-watch-ctl.sh status"


# ---------- gh device login (the wizard shows the code) ----------

class DeviceLogin:
    """Runs `gh auth login --web` (or `gh auth refresh`) in the background and keeps the one-time code and
    the link it prints, so the page can show them. Poll `state()` until done."""

    CODE = re.compile(r"one-time code:\s*([A-Z0-9]{4}-[A-Z0-9]{4})")
    LINK = re.compile(r"(https?://\S+/login/device\S*)")

    def __init__(self, host, refresh=False):
        gh = which("gh") or "gh"
        if refresh:
            command = [gh, "auth", "refresh", "--hostname", host, "--scopes", "repo,read:org"]
        else:
            command = [gh, "auth", "login", "--hostname", host, "--web", "--git-protocol", "https",
                       "--scopes", "repo,read:org"]
        self.host, self.code, self.link, self.lines, self.done, self.ok = host, None, None, [], False, False
        self.proc = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     text=True, env=dict(os.environ, GH_HOST=host), start_new_session=True)
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stdout:
            self.lines.append(line.rstrip()[:200])
            code, link = self.CODE.search(line), self.LINK.search(line)
            if code:
                self.code = code.group(1)
                try:                                   # "Press Enter to open ... in your browser"
                    self.proc.stdin.write("\n")
                    self.proc.stdin.flush()
                except (OSError, ValueError):
                    pass
            if link:
                self.link = link.group(1)
        self.proc.wait()
        self.ok = self.proc.returncode == 0
        self.done = True

    def state(self):
        link = self.link or f"https://{self.host}/login/device"
        return {"host": self.host, "code": self.code, "link": link, "done": self.done, "ok": self.ok,
                "output": self.lines[-4:]}


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    action = sys.argv[1]
    if action == "check":
        items = checks()
        if "--json" in sys.argv:
            print(json.dumps(items, indent=1))
            sys.exit(1 if any(i["state"] == "missing" and i["group"] == "required" for i in items) else 0)
        sys.exit(report(items))
    if action == "init":
        sys.exit(init())
    if action == "examples":
        sys.exit(examples())
    if action == "logins":
        sys.exit(logins())
    if action == "readable":
        sys.exit(readable_all())
    if action in ("hook", "unhook"):
        status, path, backup = merge_hook(dry="--dry-run" in sys.argv, remove=action == "unhook")
        if status != "absent":                             # never had it: nothing to say
            print(f"session hook: {status} ({path})" + (f", backup {backup}" if backup else ""))
        sys.exit(1 if status.startswith("failed") else 0)
    if action == "skills":
        for step in skillsync.install(prwatch.load(), force="--force" in sys.argv, dry="--dry-run" in sys.argv):
            print(step)
        return
    if action == "clean-repos":
        for step in clean_repos(dry="--dry-run" in sys.argv, adopt="--no-hook" not in sys.argv):
            print(step)
        sys.exit(0)
    if action == "rules":
        for rule in rules():
            print("  " + rule)
        sys.exit(0)
    if action == "first-check":
        ok, line = first_check(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 90)
        print(line)
        sys.exit(0 if ok else 1)
    if action == "jira":
        sys.exit(jira())
    sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
