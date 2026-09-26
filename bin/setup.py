#!/usr/bin/env python3
"""Setup helpers shared by install.sh (terminal) and the setup wizard (dashboard/server.py --setup).

Usage:
    setup.py check [--json]          every dependency: OK / MISSING (with the fix) / OPTIONAL / SKIPPED.
                                     Exit 1 when something required is missing.
    setup.py init                    first run in a terminal: asks the GitHub host, your login and your repos,
                                     writes config.json. When the Stale-main guard would hold PRs right away, it
                                     lists them and asks before turning it on (default: off)
    setup.py examples                exit 1 (and say which) when config.json still has the example values
    setup.py logins                  exit 1 when gh is not logged in, or logged in as someone else than "me"
    setup.py readable                exit 1 when a watched repo cannot be read with gh
    setup.py hook <dir> [--dry-run]  add the SessionStart hook to <dir>/.claude/settings.local.json (backup first)
    setup.py rules                   the permission rules a coding agent needs, with this install's paths
    setup.py first-check <since> [<timeout s>]   wait for the watcher's first check after <since> (UTC stamp)
    setup.py jira                    ask for your Jira email and API token, save them (mode 600)

Everything here only reads, except: init (config.json), hook (the settings file, after a backup) and jira
(~/.config/jira/credentials). gh is called as the user; nothing is posted.
"""
import getpass
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from base64 import b64encode
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402
import prwatch  # noqa: E402
import update  # noqa: E402

REPO_DIR = prwatch.REPO_DIR
HOME = os.path.expanduser("~")
JIRA_FILE = os.path.join(HOME, ".config", "jira", "credentials")
BREW_PATHS = ("/opt/homebrew/bin", "/usr/local/bin")
GH_DOWNLOAD = "https://cli.github.com"
CLAUDE_DOWNLOAD = "https://docs.claude.com/en/docs/claude-code/setup"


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
        items.append(item("optional", "ok", f"Jira: {site} with a token (~/.config/jira/credentials, mode 600)",
                          key="jira"))
    elif email and token and mode == "600" and old_site:   # an older file that still carries the site
        items.append(item("optional", "ok", f"Jira: {old_site} with a token (move the site to jira_site in "
                          "Settings; the file then needs only the email and the token)", key="jira"))
    elif email or token:
        missing = [what for what, have in (("jira_site in config", site), ("JIRA_EMAIL", email),
                                           ("JIRA_TOKEN", token), ("mode 600", mode == "600")) if not have]
        items.append(item("optional", "missing", "Jira incomplete: " + ", ".join(missing),
                          extras if prwatch.APP else f"./install.sh --jira (or {extras})",
                          "setup" if prwatch.APP else None, key="jira"))
    else:
        items.append(item("optional", "optional", "Jira token for the jira-ticket skill",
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
            items.append(item("optional", "ok", f"skill {name} linked", key=f"skill:{name}"))
        else:
            need = (" (reviews in the background need it)" if name == "pr-review"
                    and not os.path.isfile(background.skill_file()) else "")
            items.append(item("optional", "optional", f"skill {name} not linked{need}",
                              extras if prwatch.APP else f"./install.sh --skills (or {extras})",
                              "setup" if prwatch.APP else None, key=f"skill:{name}"))
    if which("docker"):
        items.append(item("optional", "ok", "Docker (some reviews run extra checks in it)", key="docker"))
    else:
        items.append(item("optional", "optional", "Docker", "brew install --cask docker", key="docker"))
    return items


def skills_state():
    """{skill name: linked from ~/.claude/skills to this repo}."""
    state = {}
    folder = os.path.join(REPO_DIR, "skills")
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        source = os.path.join(folder, name)
        if not os.path.isdir(source):
            continue
        target = os.path.join(HOME, ".claude", "skills", name)
        state[name] = os.path.islink(target) and os.path.realpath(target) == os.path.realpath(source)
    return state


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
        base["repos"].append({"repo": full, "name": re.sub(r"[^A-Za-z0-9_-]", "-", full.split("/")[1]),
                              "blocker": True})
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
        print(f"   gh is logged in as {login}, not {me}: the guard would never find its own reviews. Stopped.")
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
    guard = ask_guard(prwatch.expand(config)["repos"])
    for repo in config["repos"]:
        repo["blocker"] = guard
    prwatch.save_config(config)
    print(f"\nWrote {prwatch.config_path()}.")
    return 0


def ask_guard(repos):
    """The guard's "Will block now" list, then whether to turn it on. Nothing is posted here."""
    print(f"\n{prwatch.GUARD}: {prwatch.GUARD_HINT}")
    holds, errors = prwatch.guard_preview(repos)
    if errors:
        print("   Could not list the PRs it would hold (" + "; ".join(errors) + ").")
        print("   It stays off. Turn it on in the dashboard: it lists them first.")
        return False
    if not holds:
        print("   No PR needs a hold right now. It is on.")
        return True
    print("   Will block now, under your name:")
    for hold in holds:
        print(f"     {hold['repo']} #{hold['number']}  {hold['why']}  ({hold['title'][:60]})")
    try:
        answer = input("4. Turn it on now? [y/N]: ").strip().lower()
    except EOFError:
        answer = ""
    on = answer in ("y", "yes")
    print("   On." if on else "   Off. Turn it on in the dashboard when you want it.")
    return on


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
    return f"PR_WATCH_CONFIG={shlex.quote(prwatch.config_path())} {shlex.quote(REPO_DIR + '/bin/session-start.sh')}"


def merge_hook(folder, dry=False):
    """Adds the SessionStart hook to <folder>/.claude/settings.local.json. Returns (status, path, backup, text)
    with status "added", "present", "would add" or "failed: <why>"."""
    folder = os.path.abspath(os.path.expanduser(folder))
    path = os.path.join(folder, ".claude", "settings.local.json")
    if not os.path.isdir(folder):
        return f"failed: no folder {folder}", path, None, ""
    try:
        with open(path) as source:
            settings = json.load(source)
    except FileNotFoundError:
        settings = {}
    except (OSError, ValueError) as failure:
        return f"failed: {path} is not valid JSON ({failure})", path, None, ""
    command = hook_command()
    starts = settings.setdefault("hooks", {}).setdefault("SessionStart", [])
    ours = [hook for group in starts if isinstance(group, dict) for hook in group.get("hooks", [])
            if REPO_DIR + "/bin/session-start.sh" in str(hook.get("command", ""))]
    if ours and ours[0].get("command") == command:
        return "present", path, None, json.dumps(settings, indent=2)
    if ours:
        ours[0]["command"] = command                       # an older config path: point it at this one
    else:
        starts.append({"hooks": [{"type": "command", "command": command}]})
    text = json.dumps(settings, indent=2) + "\n"
    if dry:
        return "would add", path, (path + ".bak-<time>") if os.path.exists(path) else None, text
    backup = None
    try:
        if os.path.exists(path):
            backup = f"{path}.bak-{datetime.now().strftime('%Y%m%d%H%M%S')}"
            shutil.copy2(path, backup)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path + ".tmp", "w") as out:
            out.write(text)
        os.replace(path + ".tmp", path)
    except OSError as failure:                             # e.g. a read-only folder: one line, no traceback
        return f"failed: cannot write {path} ({failure.strerror or failure})", path, backup, ""
    return "added", path, backup, text


def rules(config=None, hook_dirs=()):
    """The permission rules a coding agent in auto mode needs to install and run this, with real paths."""
    config = config or prwatch.load(allow_missing=True)
    plist = os.path.join(HOME, "Library", "LaunchAgents", config["label"] + ".plist")
    found = ['"Bash(launchctl:*)"', '"Bash(plutil:*)"', f'"Edit({plist})"',
             f'"Bash({REPO_DIR}/install.sh:*)"', f'"Bash({REPO_DIR}/bin/pr-watch-ctl.sh:*)"']
    for folder in hook_dirs or ["<repo dir>"]:
        found.append(f'"Edit({os.path.abspath(os.path.expanduser(folder)) if folder != "<repo dir>" else folder}'
                     '/.claude/settings.local.json)"')
    return found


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
        if (health.get("startedAt") or "") >= since and health.get("finishedAt"):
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
    if action == "hook":
        if len(sys.argv) < 3:
            sys.exit("usage: setup.py hook <dir> [--dry-run]")
        status, path, backup, text = merge_hook(sys.argv[2], dry="--dry-run" in sys.argv)
        if status.startswith("failed"):
            print(f"hook: {status}")
            sys.exit(1)
        if status == "present":
            print(f"hook: already in {path}")
        elif status == "would add":
            print(f"hook: would write {path}" + (f" (backup {backup})" if backup else "") + ":")
            print("\n".join("    " + line for line in text.splitlines()))
        else:
            print(f"hook: added to {path}" + (f" (backup: {backup})" if backup else ""))
        sys.exit(0)
    if action == "rules":
        for rule in rules(hook_dirs=sys.argv[2:]):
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
