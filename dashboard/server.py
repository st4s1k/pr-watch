#!/usr/bin/env python3
"""Local dashboard and setup wizard for the PR watch (every repo in config.json).

Usage:
    server.py                  start on 127.0.0.1 and print the URL
    server.py --open           same, and open the browser; if a dashboard is already running, just open it
    server.py --setup [--open] same, at the setup wizard (works before config.json exists)

Every request needs the random token that is in the URL (?t=...), so no other site can read the status or
press a button. The port and the token are kept in <state_dir>/.dashboard.json (mode 600) and reused by the
next start (it waits up to 3 s for that port to free up), so an open tab reconnects by itself once the app is opened
again. That file names the copy of pr-watch
the server runs: a copy that shares the state folder (the desktop app next to the checkout it imported) starts its
own server. The server stops after 15 minutes without a request (a sleeping Mac does not count: a gap of more
than 60 s between two turns of the idle loop resets the timer); an open page refreshes every 10 s, so it stays up
while someone looks at it.

    GET  /                 index.html (the setup wizard while there is no config.json)
    GET  /setup            setup.html, the wizard
    GET  /panel            index.html as the desktop app's menu-bar panel: the chip, the controls, Your turn and Reviewing
                           now (5 rows each), a new release, the links (the page's own code and
                           API calls; its theme is the dashboard's, kept in the same browser storage)
    GET  /api/summary      what the desktop app's menu bar shows, with no GitHub call: {configured, yourTurn (the
                           PRs waiting for your review pass at the watcher's last good check of each repo, less
                           those under review, "Reviewing now": claimed here, or with a live lock on the
                           dashboard's last cards), off (the icon's red power badge), since
                           (shut down since "21:50", for its tooltip, or null), manual (check_interval 0:
                           the icon greys), checking, critical (an open critical error: a red dot on the icon),
                           update (a newer release, or null)}
    GET  /api/status       watcher and its health, repos with their PRs (each with its turn, reason and age,
                           and the session that claimed its review pass), the session that watches the events,
                           timeline (GitHub data cached for 20 s; a repo that fails keeps its last good PRs)
    GET  /api/whatsnew     ?since=v1.2.0: the CHANGELOG.md sections the running version brought since that one, newest
                           first ({ok, entries}; update.whats_new): What's new as it opens by itself after an update
    GET  /api/live         the reviewing cards of the passes this Mac runs, from local files only (no GitHub call):
                           {running, cards: {"web#77": {lock, reason}}}; the page asks every 3 s (live())
    POST /api/action       {"action": "shutdown" [, "review": "finish"|"stop"] | "power-on"}:
                           Shut down stops everything (PR checks, reviews, updates; the job disabled and booted
                           out, off after a restart too, <state_dir>/.pr-watchd.off); "stop" ends the running
                           background passes as Stop does. Power on loads it again (also one not loaded) and checks at once
                           (Manual: none), or
                           {"action": "run" | notify-on|notify-off|auto-review-on|auto-review-off}, or
                           {"action": "pause-note-seen"}: the one note that a pause from before is Manual now is
                           closed, or
                           {"action": "reveal-log", "name": "events"|"actions"}: shows that log in Finder (open -R;
                           a log not written yet: the state folder), the Logs window's second way, or
                           {"action": "reveal-logs"}: the state folder, where the logs are, in Finder (the Errors
                           panel's Logs folder; not from the phone), or
                           {"action": "support-bundle"}: a zip of the logs, errors, state files and config.json,
                           tokens blanked out (prwatch.support_bundle), in <state_dir>/support/, shown in Finder, or
                           {"action": "repo-auto-review-on|repo-auto-review-off", "repo": "<short name>"}
                           -> pr-watch-ctl.sh, or
                           {"action": "review-stop|review-close", "repo": "<short name>", "pr": <number>}: a
                           background review session (bin/background.py): Stop ends a running pass (its claim
                           released, its lock dismissed), Close closes a finished pass's window now (DRY_RUN=1:
                           says it would), or
                           {"action": "review-now", "repo": "<short name>", "pr": <number>}: Review now, that PR in
                           line for a background pass, decided as its event would be, at any hour (the working hours
                           never hold it; with nothing new since its last pass, over the size or the daily limit
                           it does not start: the message says so), and started at once when its queue has a free slot
                           and the watcher is not shut down; a PR in line already is sent to the front (Go first), or
                           {"action": "review-mine", "repo": "<short name>", "pr": <number>}: the My PRs page's Review
                           now: a private review of your own PR (bin/selfreview.py, nothing goes to GitHub), put in
                           line as Review now puts another's, or
                           {"action": "queue-order", "order": ["web#78", "api#12", ...]}: your own order of the
                           review queue (the Review queue's drag, Move up / down: bin/background.py reorder()), or
                           {"action": "queue-order", "reset": true}: back to the automatic order, or
                           {"action": "at-once", "queue": "prs"|"mine", "n": 1-4, "ack": true}: how many passes of
                           that queue (PR reviews, My PRs) run side by side (auto_review.at_once); a higher number
                           answers {"ask": {title, sub, most, quietUntil}} and saves nothing until it comes again
                           with "ack" (the page's warning, OK), unless an OK before keeps it quiet (1 d, 1 w, then
                           4 w); a Settings save that raises one asks the same way, or
                           {"action": "channel-open", "repo": "<short name>", "pr": <number>}: Open channel on a My
                           PRs card with open findings: the channel written (bin/channel.py: its file, its registry
                           row, the findings as its first message), {name, line} in the answer (the join line the page
                           copies), then the review joins (background.join_channel()), or
                           {"action": "channel-close", "repo": "<short name>", "pr": <number>}: its Close: the close
                           message, then the file, its row and the review's session (both only on the Mac), or
                           {"action": "mark-finding", "repo": "<short name>", "pr": <number>, "id": "f2",
                            "mark": "done"|"not relevant"|""}: one finding of a private review marked on that page
                           ("": open again), or
                           {"action": "interval", "seconds": 0|60|300|900|1800|3600}: a header preset; sets
                           check_interval in config.json, which the watcher reads at its next start ("checking
                           every 5 min"; one that runs another copy is left there). 0 is Manual, and a new plist
                           reloaded like a Settings save: the LaunchAgent gets no check at load, and its starts
                           every 5 min only look for updates, so only Check now starts a check; with "after": true
                           it sets after_hours_interval instead (the pill's after-hours part; 0: Manual after
                           hours), or
                           {"action": "whats-new", "on": true|false}: What's new opens by itself after an update
                           (update_show_whats_new; false: a short note instead), or
                           {"action": "take-watcher"}: the LaunchAgent ran another copy of pr-watch (watcher
                           "elsewhere" in the status); its plist is rewritten for this copy and reloaded
                           (only this and Install move the watcher between copies).
                           "run" waits for the check to finish and says what it did ("api #209: reply from james",
                           "nothing new"); pressed while a check runs, it waits for the one right after that; it is
                           refused while shut down.
    GET  /api/config       config.json as saved (paths not expanded), the defaults of the keys it leaves out, the
                           rules Settings checks as you type (the ones Save applies), and what is wrong in it now
                           ("errors", as Save would say it, GitHub not asked)
    POST /api/config       {"config": {...}, "check": true|false}: validates every field (each repo readable
                           with gh on its host, and gh logged in as "me" there; a field left out, null or empty
                           takes its default and is saved with it); check=true stops there.
                           Otherwise the old file goes to config.json.bak, the new one is written atomically,
                           and a change that changes the LaunchAgent plist (the label, the state folder, Manual
                           or not) rewrites it and reloads it, as does a new interval with a plist an older
                           version wrote; a new check_interval alone needs no reload. A repo's "blocker" (the old
                           Stale-main guard) is dropped.
    POST /api/config/rollback   puts config.json.bak back (and reloads the LaunchAgent if needed)
    POST /api/approve      {"repo", "pr", "head"}: Approve on a Ready for your approval card: your approval at that
                           head, only while it is the head the last pass found nothing outstanding in (the mark's
                           "ready"), the PR is open and a Full review. DRY_RUN=1: says what it would post.
    GET  /api/refs         the reference repos (config reference_repos), as the last fetch left them: per repo the
                           default branch, the commit read, when it was fetched, the last failure (bin/refs.py
                           status: <state_dir>/refs.json, no git, no network)
    POST /api/refs/fetch   Fetch now: bin/refs.py sync (git fetch each one; never their files or branches), then
                           {"ok", "message", "repos"}
    GET  /api/errors       <state_dir>/errors.log for the Errors panel, newest first, each record with its text for
                           Copy details (prwatch.error_text), and the summary the Errors button's badge shows
    POST /api/errors/acknowledge   {"ids": [...]} or {"all": true}: acknowledges those records; answers as GET does
    GET  /api/presets      the team presets: yours (<state_dir>/presets.json) first, then the built-in ones
                           (presets/default-presets.json; PR_WATCH_PRESETS: another file) you did not hide, each
                           with "builtIn"; the titles you hid, and what is wrong with either file (presets_answer).
                           None at all: the setup page has no "Your team" box
    POST /api/presets/save     {"title": the one of yours it replaces, or "", "base": that one as the page loaded
                           it, "preset"}: checked like a Settings save (by its shape), then written to your file.
                           Changed or deleted meanwhile (another tab): nothing is written, and "conflict" says which.
                           A built-in preset is never changed
    POST /api/presets/delete   {"title"}: deletes one of yours; a built-in one is only hidden in your file
    POST /api/presets/restore  shows every built-in preset you hid again. Each change answers {ok, message, errors}
                           and the presets as GET does; your file is written whole under a lock
    POST /api/presets/preview   {"title", "config"}: that preset merged into the page's config (the setup page's
                           answers, or the Settings form) and what it changes (apply_preset). Nothing is written:
                           the page shows the changes first, then saves the merged config its normal way (Install,
                           or Settings' Save through /api/config)
    GET  /api/health       the health self-check (setup.health: watcher, repos, gh logins, background reviews,
                           state folder, config, updates), one line each, for the Errors panel's Health section;
                           ?fresh=1 asks gh again. A problem it finds goes to errors.log. The server runs it every
                           5 min too (PR_WATCH_HEALTH_EVERY seconds in the tests). First it starts the review timer
                           again when it died while review sessions are open (background.revive_timer)
    GET  /logs             logs.html, the Logs window: events.log and actions.log, grouped by day, new lines live
    GET  /api/logs         ?name=events|actions[&after=<end>|&before=<n>][&limit=1000]: that log's entries, oldest
                           first, each {n (its byte offset), at, repo, number, url, kind (error or plain),
                           text}. No after/before: the last `limit`; after: the ones written since the answer that
                           said that end; before: the last `limit` before entry n (Show older). With {file, path,
                           end (where the next after starts), older (entries before the first sent), total (the
                           file's entries; only without after and before), reset (the file was started again)}. A line with no time (an older log's multi-line error)
                           is skipped, as everywhere. ui: as POST /api/ui keeps it (the window follows the theme)
    GET  /api/activity     what pr-watch did under your name, newest first, a page at a time (?kind=&repo=&page=):
                           actions.log (background review sessions, updates, the old Stale-main guard's lines),
                           settings.log (settings changes, team presets, an import, the watcher moved here) and the
                           review passes (<state_dir>/review marks, running claims); per kind and repo counts for
                           the filters
    POST /api/update/check fetches the upstream branch and its release tags now (bin/update.py check) and returns
                           the update info; a new release found this way needs no notification (the person saw
                           it). With auto_update on and a newer release: "install": true (the page then
                           installs it through POST /api/update), or "notNow": why not now (a review or an update
                           runs, local changes, diverged), and the Update button stays. The server also looks once when it starts, unless update_check_interval is 0 (in
                           Manual too); the watcher announces what that finds, at its next start (also in
                           Manual).
    POST /api/update       fast-forwards this repo to the newest release (bin/update.py apply; the desktop app:
                           swaps in the release's app), then restarts on the same port and token
    GET  /api/setup/state  what the wizard needs: checks, gh hosts, current config, paths,
                           "app": true in the desktop app (it has no Desktop app to build), "watcherElsewhere": the
                           job of this config's LaunchAgent when it runs another copy (Install moves it here), and in
                           the app before its first setup "importFrom": the job of another copy to import from
    POST /api/setup/...    fix, login, repos, readable, jira, rules, install, uninstall, import (see
                           setup.html). rules adds the permission rules to ~/.claude/settings.json (a backup first,
                           into <state_dir>/backups/; Settings' "Add them for me"). import copies that copy's
                           config.json here, keeping its state folder. install with session_list on refuses a
                           ~/.claude/settings.json it cannot add the hook to ("session_list" error) before it saves
                           anything. uninstall {"keep": true|false, "inApp": true|false} runs
                           uninstall.sh: keep false (Keep my settings unticked)
                           also removes config.json, the state folder and the app's logs; inApp: the page runs in
                           the app, which quits by itself. Its answer's "left" lists what still runs (empty:
                           nothing); after it, this server stops.
    POST /api/terminal/open {"repo", "pr", "cols", "rows"}: Open terminal on a card: that PR's background review
                           session (tmux attach, bin/terminal.py) on a pseudo-terminal here, its output streamed as
                           the answer (X-Terminal-Id names it) until the page closes it or the session ends. A PR
                           whose window has closed: its latest session started again with its memory
                           (background.reopen(), X-Terminal-Reopened 1); 404 saying why when there is nothing to
                           open. X-Terminal-Note: "Review of 1a2b3c4 · the PR is now at 5d6e7f8 (2 pushes since)"
                           (URL-encoded); X-Terminal-Claude: the Claude Code session id.
                           POST /api/terminal/input {"id", "data"}: keys typed;
                           /api/terminal/resize {"id", "cols", "rows"}; /api/terminal/close {"id"}: detaches (the
                           session goes on). /api/terminal/export {"repo", "pr", "session"}: that session's log as
                           Markdown in <state_dir>/exports/ (bin/sessionlog.py), shown in Finder. Only on the Mac
                           itself, and every one only from the page's own Origin.
    GET  /vendor/<file>    xterm.js, its fit addon and its style (dashboard/vendor/, MIT), which the page loads
                           when a terminal opens
    GET  /api/phone        Settings' "Open on your phone" (bin/phone.py): {on, status (off, listening, no-network,
                           other-network, port-taken), url, network, lines [{text, level}], qr (an SVG of the url,
                           or "")}
    POST /api/ui           {"theme": "cosmic"}: kept in <state_dir>/ui.json (mode 600) and put into every page served
                           after it, before it paints; /api/status carries it as "ui", so open pages follow
    POST /api/phone        {"on": true|false}: starts or stops the listener on this Mac's local network address,
                           remembers that network (on) and sets phone_access in config.json; answers {ok, message,
                           phone} (phone: as GET). DRY_RUN=1: says what it would do.

Who may ask: on 127.0.0.1, a request whose Host is this Mac (127.0.0.1, localhost). While phone_access is on, a second
listener on this Mac's local network address (bin/phone.py, never every interface) answers a device of that
network only (a private address in its range), with the Host that address or <name>.local. From there the setup
(/setup, /api/setup/...), the update (POST /api/update), Undo last save, the terminal and a Settings save that
changes a key of RISKY never answer: those are for the Mac itself. A POST must come from the page itself (its
Origin). The token is required either way: on the phone the page takes it out of the address (and so out of the
browser's history), and the server keeps it in a cookie of that address (HttpOnly, SameSite=Strict) that only opens
the page: GET / without the token answers with a redirect to the address with it. On another network than the one
it was turned on in, the listener stops; back there it starts again.

/api/status also carries "background" ({"active", "why", "failing", "wanted", "running", "runs", "atOnce",
"raiseQuiet"}: whether the watcher starts the review sessions itself, {why, since} while no PR can start (not logged
in), the passes that run ["web#77"] (and per queue: {"prs": [...], "mine": [...]}), how many of each queue run at
once, and until when a higher number saves without the usage warning;
each PR has its "background" session {name, phase reviewing|open, startedAt, endsAt, closesAt, asking, attach}
(asking: since when a pass with no claim may wait for an answer; progress: what its status file says, which the
card's lock shows ahead of GitHub's copy: the lock then has "actions" and "local") and its "queued" entry {why auto|hours, at, asked,
place (in its own queue: PR reviews or My PRs), waitingSince (it waited auto_review.max_wait or
longer, since then: it goes first)}: Review now's answer carries it, so its card says at
once where it stands),
"version" and "update" (see bin/update.py), "errors"
({open, worst}: the Errors button's badge), "notices" (the errors announced in the last 15 minutes: the page toasts
the new ones), and "support": the maintainer's details from the tracked support.json for "Buy me a coffee" ({label,
method, phone, note}; null when the file is missing or empty, and the button is hidden). /api/setup/state carries
"support" too. Nothing is sent anywhere.

What fails here goes to errors.log too (prwatch.report): a repo GitHub does not answer, a Settings save, launchctl
(Shut down, Power on, Check now, a reloaded watcher), the setup's install, uninstall and permission rules, updates, and a
setup request that breaks.
"""
import fcntl
import json
import os
import re
import secrets
import select
import shutil
import signal
import socketserver
import subprocess
import sys
import threading
import time
import traceback
import urllib.parse
import urllib.request
from collections import deque
from http.cookies import CookieError, SimpleCookie
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HOME = os.path.expanduser("~")
HERE = os.path.dirname(os.path.abspath(__file__))
REPO_DIR = os.path.dirname(HERE)
BIN = os.path.join(REPO_DIR, "bin")
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, BIN)
import background  # noqa: E402
import channel  # noqa: E402
import phone  # noqa: E402
import phone_legacy  # noqa: E402
import prwatch  # noqa: E402
import qr  # noqa: E402
import conflicts  # noqa: E402
import rebase  # noqa: E402
import refs  # noqa: E402
import selfreview  # noqa: E402
import setup  # noqa: E402
import skillsync  # noqa: E402
import sessionlog  # noqa: E402
import terminal  # noqa: E402
import update  # noqa: E402

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
WATCH = os.path.join(BIN, "watch-prs.py")
DRY_RUN = os.environ.get("DRY_RUN") == "1"
IDLE_SECONDS = 15 * 60
CACHE_SECONDS = 20
STALE_SECONDS = 120                                  # the page greys out data older than this
LOCK_SLOW, LOCK_STUCK = 300, 600                     # a "reviewing" lock with no update for this long
AGE_OLD = 3 * 3600                                   # a card's age turns amber after this
ACTIONS = {"run": "run", "shutdown": "shutdown", "power-on": "power-on",
           "notify-on": "notify-on", "notify-off": "notify-off",
           "auto-review-on": "auto-review-on", "auto-review-off": "auto-review-off",
           "auto-rebase-on": "auto-rebase-on", "auto-rebase-off": "auto-rebase-off"}
REPO_ACTIONS = {"repo-auto-review-on": "auto-review-on", "repo-auto-review-off": "auto-review-off"}
INTERVAL_PRESETS = (0, 60, 300, 900, 1800, 3600)    # the header's Manual (0) 1m 5m 15m 30m 1h
PLIST_KEYS = ("label", "state_dir", "check_interval")   # the settings the watcher's plist is made of (render_plist)
SUPPORT_FILE = os.environ.get("PR_WATCH_SUPPORT") or os.path.join(REPO_DIR, "support.json")
PRESETS_FILE = os.environ.get("PR_WATCH_PRESETS") or os.path.join(REPO_DIR, "presets", "default-presets.json")
LOCK_STEP = re.compile(r"reviewing: step (\d+) of (\d+), (\w+)")
LOCK_UPDATED = re.compile(r"Updated (\d{1,2}):(\d{2}) UTC")
LOCK_WAITING = re.compile(r"\*\*Waiting for:\*\*\s*(.+)")
BAR = re.compile("^[\U0001F7E9\U0001F7E8⬜️\\s]+")
LOG_PR = re.compile(r"^(\S+) (\S+) PR (\d+)\b")
LOG_LINE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z ")   # a log entry; older logs may hold the
                                                                    # extra lines of a multi-line error: skipped

# The caller's PATH first (their gh wins); Homebrew's usual places only as a fallback for a bare launchd env.
os.environ["PATH"] = os.environ.get("PATH", "/usr/bin:/bin:/usr/sbin:/sbin") + ":/opt/homebrew/bin:/usr/local/bin"
os.environ["PR_WATCH_CONFIG"] = prwatch.config_path()     # the helper scripts read the same config

SETTINGS = LABEL = WATCH_DIR = PLIST = RUNFILE = ICON_POKE = None
ICON_ACTIONS = ("shutdown", "power-on", "run", "hours", "interval")   # what the menu-bar icon shows


def use_settings(config):
    """Everything that depends on the config's label and state folder."""
    global SETTINGS, LABEL, WATCH_DIR, PLIST, RUNFILE, ICON_POKE
    SETTINGS = config
    LABEL, WATCH_DIR = config["label"], config["state_dir"]
    PLIST = os.path.join(HOME, "Library", "LaunchAgents", LABEL + ".plist")
    RUNFILE = os.path.join(WATCH_DIR, ".dashboard.json")
    ICON_POKE = os.path.join(WATCH_DIR, ".icon-poke")   # touched at each press: the app reads /api/summary again


def poke_icon():
    """A press changed what the menu-bar icon shows: the app watches this file every 2 s and reads /api/summary again
    at once (its own window and panel tell it directly; a browser tab on this Mac only through here)."""
    try:
        with open(ICON_POKE, "w") as poke:
            poke.write(f"{time.time():.3f}\n")
    except OSError:
        pass                                              # the 30 s read still comes


use_settings(prwatch.settings_or_defaults())   # config.json does not parse: the last good one (settings_now)


def saved_address():
    """(port, token) of the last server of this copy, so a reopened app answers the tab that is still open."""
    try:
        with open(RUNFILE) as run:
            info = json.load(run)
        if info.get("repo", REPO_DIR) != REPO_DIR:        # another copy's server, in a shared state folder
            return 0, None
        return int(info.get("port") or 0), info.get("token") or None
    except (OSError, ValueError, TypeError, AttributeError):
        return 0, None


# A server restarted after an update takes over its predecessor's port and token, so the open page reconnects.
HANDOVER_PORT = int(os.environ.pop("PR_WATCH_DASH_PORT", "0") or 0)
# "first-last": a new port is the first free one of these, not any free one (each test sandbox has its own)
NEW_PORTS = os.environ.get("PR_WATCH_DASH_PORTS", "")
SAVED_PORT, SAVED_TOKEN = saved_address()
SAVED_PORT_WAIT = float(os.environ.get("PR_WATCH_PORT_WAIT") or 3)   # s a start waits for its saved port to free up
TOKEN = os.environ.pop("PR_WATCH_DASH_TOKEN", "") or SAVED_TOKEN or secrets.token_urlsafe(18)
SERVER = None
PURGED = {"done": False}                                 # an uninstall without Keep my settings ran: see main()
RESTART = {"requested": threading.Event(), "handed_over": threading.Event()}
last_request = time.time()
cache = {"at": 0.0, "began": 0.0, "data": None, "reading": None}   # at: the last read's end, began: its start;
                                                     # reading: when the read that runs now began (None: none runs)
cache_lock = threading.Lock()
refreshing = threading.Lock()
START_HEAD = None                                    # the commit (the app: the version) this server's code came from
LOCAL_HOSTS = ("127.0.0.1", "localhost")
LOCAL_ONLY = ("/setup", "/api/setup/", "/api/update",   # never from the phone: the setup, uninstall and update,
              "/api/terminal/", "/api/config/rollback")   # a review session's terminal, and Undo last save
RISKY = ("github_host", "me", "label", "state_dir", "tickets_dir", "reference_repos", "jira_site", "update_branch",
         "auto_update", "session_list")                # a Settings save from the phone may not change these
PHONE_EVERY = float(os.environ.get("PR_WATCH_PHONE_EVERY") or 15)   # the network looked at this often while on
VENDOR = {"xterm.js": "text/javascript; charset=utf-8", "addon-fit.js": "text/javascript; charset=utf-8",
          "xterm.css": "text/css; charset=utf-8"}      # dashboard/vendor/: the terminal's xterm.js (MIT), read by the page
COOKIE = "pr-watch-token"                              # the token on the phone, where the page drops it from the URL
LAST_GOOD = {}                                       # repo name -> its last good data (kept when GitHub fails)
FAILED_AT = {}                                       # repo name -> when its reads began to fail (this server)
CARDS_FILE = "dashboard-cards.json"                  # LAST_GOOD on disk: a restarted server still has it
BEHIND = {}                                          # (repo, head, main sha) -> {behind: commits of main the head lacks, base}
BEHIND_LOCK = threading.Lock()
BEHIND_FAILED, BEHIND_RETRY = {}, 600                # (repo, head, main sha) -> when its compare failed; asked again after
LOCK_SEEN = {}                                       # (repo, pr, review id) -> (body, when the body last changed)
check_running = threading.Lock()


def gh(host, *args):
    return prwatch.gh(host, *args, timeout=60)


def report(source, severity, message, detail=None, fix_hint=None, link=None, repo=None):
    """prwatch.report into this dashboard's state folder: the Errors panel."""
    return prwatch.report(source, severity, message, detail, fix_hint, link, state_dir=WATCH_DIR, repo=repo)


def stopping(failure):
    """True when a GitHub read failed only because this server is stopping (a restart after an update, the idle
    stop): Python refuses new threads then ("cannot schedule new futures after interpreter shutdown"). Not an error:
    the next server reads again at once. Seen once as three false errors, one per repo, at an automatic update."""
    return RESTART["requested"].is_set() or "interpreter shutdown" in str(failure)


class AgentNotLoaded(RuntimeError):
    """launchctl could not load the watcher (reload_agent has already reported it)."""


def stamp(moment=None):
    return (moment or datetime.now(timezone.utc)).strftime(prwatch.STAMP)


def utc(text):
    return prwatch.parse_stamp(text)


def config_exists():
    return os.path.exists(prwatch.config_path())


def config_problems(raw):
    """What Settings marks red when it opens: config.json checked as Save checks it, GitHub not asked. {} for a
    shape Settings never writes (the Errors panel's Config line names it)."""
    try:
        return setup.validate(raw, remote=False)[0] if isinstance(raw, dict) else {}
    except Exception:
        return {}


def repos_config():
    """Re-read on every call: switches change config.json while the server runs."""
    return settings_now()["repos"]


# ---------- watcher state and health ----------

def watcher(config=None):
    """The watcher's state for the chip. lastCheck: when the last check started; lastFinished: when the last one
    finished its work (health.json), the age ("OK · 12 s ago"); lastEnd: when the last one ended, also one that broke
    (prwatch.last_end), the countdown ("next in 48 s": that end + interval, the watcher's own rule); secondsAgo: since
    the later of lastCheck and lastEnd, so a watcher idle between two checks an hour apart is not late, and one that
    stopped starting them is; interval: check_interval (prwatch.interval_of); asked: Check now's flag waits (the
    start that runs checks again at its end). Outside the working hours afterHours is {"every":
    after_hours_interval (0: Off), "next": when the next check starts, "from": when the hours start}, and
    secondsAgo counts from the later of the last check and the start of the hours (a long night is not late)."""
    config = config or settings_now()
    running = prwatch.agent_loaded(LABEL)
    last, end = prwatch.mark_of(WATCH_DIR, ".pr-watchd.last"), prwatch.last_end(config)
    latest = max(filter(None, (last, end)), default=None)   # stamps sort as times
    latest = latest and prwatch.checks_due_since(config, latest)
    slow = None
    if prwatch.interval_of(config) and prwatch.after_hours(config):
        slow = {"every": prwatch.after_hours_every(config), "next": prwatch.next_check(config),
                "from": prwatch.working_hours(config)["from"]}
    ago = int((datetime.now(timezone.utc) - utc(latest)).total_seconds()) if latest else None
    checking = False                                      # a cycle holds this lock while it runs
    try:
        with open(os.path.join(WATCH_DIR, ".pr-watchd.lock"), "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.flock(lock, fcntl.LOCK_UN)
    except BlockingIOError:
        checking = True
    except OSError:
        pass
    return {"running": running, "installed": os.path.exists(PLIST), "elsewhere": prwatch.watcher_elsewhere(config),
            "lastCheck": last, "lastFinished": prwatch.read_health(config).get("finishedAt"), "lastEnd": end,
            "secondsAgo": ago, "interval": prwatch.interval_of(config), "checking": checking, "afterHours": slow,
            "off": prwatch.off_state(config), "pauseNote": prwatch.pause_note(config),
            "asked": os.path.exists(os.path.join(WATCH_DIR, prwatch.CHECK_NOW_FILE)),
            "notify": not os.path.exists(os.path.join(WATCH_DIR, ".pr-watchd.no-notify"))}


CANT_REACH = "Can't reach GitHub · VPN?"      # the chip, when this Mac cannot reach the host: short, the header keeps
                                             # to one line; its tooltip and the banner say "check the VPN or the network"


def failing_text(names, kinds, every=False):
    """"GitHub down for api, web", "Can't reach GitHub for api, web", "api, web: repo not found or no access" or
    "GitHub error in api, web". every: every repo fails the same way, and one line says it without their names."""
    listed = "every repo" if every else ", ".join(names)
    if kinds == {"auth"}:
        return "gh not logged in for " + listed
    if kinds == {"repo"}:                                 # a renamed or missing repo is not a GitHub outage
        return ", ".join(names) + ": " + prwatch.REPO_MISSING     # each one to fix in Settings: named
    if kinds == {"offline"}:
        return CANT_REACH if every else "Can't reach GitHub for " + listed
    if kinds == {"rate"}:                                 # the login's hourly limit: it goes on once it resets
        return "GitHub's rate limit used up for " + listed
    return ("GitHub down for " if kinds <= {"down", "offline"} else "GitHub error in ") + listed


def health_of(w, health, now=None, fetch=None, looks=False, hosts=None):
    """One chip for the header: {"level": green|amber|red|grey, "kind": ok|down|off|plain, "text",
    "since", "detail"}. The page adds the times: "GitHub down since 14:02", and "OK · 30 s ago" from the
    watcher's last finished check (lastFinished), or "checking now" alone while a check runs. Late: no check
    started an interval after the last one ended (secondsAgo, watcher()).
    `fetch` is the dashboard's own GitHub error ({"repos", "kind", "detail"}, the banner): the chip is
    never green while a repo failed, in the watcher's last check or in the dashboard's own read.
    `looks`: the watcher looks for updates by itself (update_check_interval > 0), also in Manual.
    `hosts`: each repo's host, named in the tooltip of a chip that cannot reach it. A check that runs long is never
    "Stopped": "Checking… slow", with the hosts it gave up on (health.json "unreachable")."""
    now = now or datetime.now(timezone.utc)
    if w.get("off"):                                      # shut down by you: a choice, never an error
        return {"level": "grey", "kind": "off", "text": "Off", "since": w["off"]["since"],
                "detail": "Shut down: no PR checks, no reviews, no updates until you press Power on."}
    if not w.get("installed"):
        return {"level": "red", "kind": "plain", "text": "Not installed", "detail": "Run the setup to install the watcher."}
    if not w.get("running"):
        return {"level": "red", "kind": "plain", "text": "Stopped", "detail": "The watcher is not loaded. Press Power on."}
    repos = health.get("repos") or {}
    failing = {name: entry for name, entry in repos.items() if not entry.get("ok")}
    for entry in failing.values():
        if "gh is logged in as" in (entry.get("error") or ""):
            return {"level": "red", "kind": "plain", "text": entry["error"].split(":")[0],
                    "detail": "Nothing is posted until the login matches \"me\" (Settings)."}
    auth = sorted(name for name, entry in failing.items() if entry.get("kind") == "auth")
    if auth:
        return {"level": "red", "kind": "plain", "text": "gh not logged in",
                "detail": f"{', '.join(auth)}: {failing[auth[0]].get('error')}"}
    late, every = None, w.get("interval", 60)
    if w.get("afterHours"):                               # outside the working hours: the slow check, or none (Off)
        every = w["afterHours"]["every"]
    if w.get("secondsAgo") is not None and every:          # manual (0), after hours Off: no check is ever late
        late = w["secondsAgo"] - every
    if late is not None and late > 300 and not w.get("checking"):   # a check that runs long is slow, not stopped
        return {"level": "red", "kind": "plain", "text": "Stopped",
                "detail": f"No check for {w['secondsAgo'] // 60} min. See <state_dir>/pr-watchd.out."}
    kinds = {entry.get("kind") for entry in failing.values()}
    if repos and len(failing) == len(repos) and kinds == {"offline"}:   # the Mac, not GitHub: a VPN off, no network
        where = sorted({(hosts or {}).get(name) for name in failing} - {None}) or ["GitHub"]
        return {"level": "amber", "kind": "offline", "text": CANT_REACH, "since": health.get("badSince"),
                "detail": prwatch.unreachable_text(", ".join(where)) + "\n" + (next(iter(failing.values())).get("error") or "")}
    if w.get("checking") and late is not None and late > 120:   # a check that runs long: what it met so far
        where = sorted(health.get("unreachable") or {})
        return {"level": "amber", "kind": "slow", "text": "Checking… slow" + (f": can't reach {', '.join(where)}"
                                                                               if where else ""),
                "detail": f"This check started {w['secondsAgo'] // 60} min ago and still runs."
                          + ("\n" + prwatch.unreachable_text(", ".join(where)) if where else "")}
    if repos and len(failing) == len(repos) and kinds == {"rate"}:
        return {"level": "amber", "kind": "plain", "text": "GitHub rate limit",
                "detail": "GitHub limits the calls of one login per hour; the checks go on by themselves once it "
                          "resets.\n" + (next(iter(failing.values())).get("error") or "")}
    if repos and len(failing) == len(repos) and kinds <= {"down", "offline"}:
        return {"level": "amber", "kind": "down", "text": "GitHub down", "since": health.get("badSince"),
                "detail": next(iter(failing.values())).get("error")}
    if failing:                                           # one failed check is enough: never "OK" then
        names = sorted(failing)
        if len(names) == 1 and failing[names[0]].get("kind") == "repo":
            text = f"{names[0]}: {prwatch.REPO_MISSING}"
        elif len(names) == 1:
            entry = failing[names[0]]
            count = entry.get("failures") or 1
            text = f"{names[0]}: {entry.get('step') or 'check'} failed" + (f" {count} times" if count >= 2 else "")
        else:
            text = failing_text(names, kinds, every=len(names) == len(repos))
        return {"level": "amber", "kind": "plain", "text": text,
                "detail": "; ".join(f"{name}: {failing[name].get('error')}" for name in names)[:400]}
    if fetch and fetch.get("repos"):                      # the watcher was fine, the dashboard's own read failed
        return {"level": "amber", "kind": "plain",
                "text": failing_text(fetch["repos"], {fetch.get("kind")}, every=fetch.get("every")),
                "detail": fetch.get("detail")}
    if late is not None and late > 120:
        return {"level": "amber", "kind": "plain", "text": "Slow", "detail": f"The last check was {w['secondsAgo']} s ago."}
    return {"level": "green", "kind": "ok", "text": "OK", "detail": "Every repo was read on the last check."}


# ---------- GitHub data ----------

CHECKS = """query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) { commits(last: 1) { nodes { commit {
    statusCheckRollup { contexts(first: 100) { nodes { __typename
      ... on CheckRun { name status conclusion detailsUrl startedAt completedAt isRequired(pullRequestNumber: $number)
                        checkSuite { workflowRun { workflow { name } } } }
      ... on StatusContext { context state description targetUrl createdAt isRequired(pullRequestNumber: $number) }
    } } } } } } } } }"""


def checks_of(config, number):
    """The checks on a PR's head, as GitHub lists them under the PR (check runs and commit statuses), each with
    whether GitHub requires it for this PR's merge: one GraphQL query. The first 100 only: no PR has more."""
    owner, name = config["repo"].split("/")
    found = gh(config["host"], "api", "graphql", "-f", f"query={CHECKS}", "-f", f"owner={owner}", "-f", f"name={name}",
               "-F", f"number={number}") or {}
    nodes = (((found.get("data") or {}).get("repository") or {}).get("pullRequest") or {}).get("commits", {}).get("nodes")
    rollup = (nodes or [{}])[0].get("commit", {}).get("statusCheckRollup") or {}
    return (rollup.get("contexts") or {}).get("nodes") or []


def check_state(item):
    """red, running or green, for a check run (status, conclusion) or a commit status (state)."""
    if "context" in item:                                 # a commit status: SUCCESS, PENDING, EXPECTED, FAILURE, ERROR
        return {"SUCCESS": "green", "PENDING": "running", "EXPECTED": "running"}.get(item.get("state"), "red")
    if item.get("status") != "COMPLETED":
        return "running"
    return "green" if item.get("conclusion") in ("SUCCESS", "NEUTRAL", "SKIPPED") else "red"


def ci_of(contexts):
    """The checks of a PR head (checks_of): "failing", one entry per failing check {name, required, url (its Details
    on GitHub), at}, required first; "state": red (a check GitHub requires fails: the author must fix it), running,
    amber (only checks it does not require fail), green or none; "running": how many still run. The repo's Stale main
    check is left out: it shows on its own (stale_main_of)."""
    newest = {}                                           # a run again (a new event, a re-run) leaves the old one
    for item in contexts or []:                           # listed: the newest per workflow and name counts
        name = str(item.get("context") or item.get("name") or "").strip()
        if not name or name.lower() == prwatch.STALE_MAIN:
            continue
        workflow = (((item.get("checkSuite") or {}).get("workflowRun") or {}).get("workflow") or {}).get("name")
        started = item.get("startedAt") or item.get("createdAt") or ""
        if (workflow, name) in newest and newest[(workflow, name)][0] > started:
            continue
        newest[(workflow, name)] = (started, {
            "name": name, "state": check_state(item), "required": bool(item.get("isRequired")),
            "url": item.get("detailsUrl") or item.get("targetUrl"),
            "at": item.get("completedAt") or item.get("startedAt") or item.get("createdAt")})
    checks = [check for _, check in newest.values()]
    failing = sorted((dict(name=c["name"], required=c["required"], url=c["url"], at=c["at"])
                      for c in checks if c["state"] == "red"), key=lambda c: not c["required"])
    running = sum(c["state"] == "running" for c in checks)
    required = [c for c in failing if c["required"]]
    state = "none" if not checks else "red" if required else "running" if running else "amber" if failing else "green"
    return {"state": state, "failing": failing, "running": running, "redAt": required[0]["at"] if required else None}


def red_names(ci):
    """The failing checks GitHub requires, for a sentence: "test", "test, lint", "test, lint, build and 2 more"."""
    names = [c["name"] for c in (ci or {}).get("failing") or [] if c.get("required")]
    return ", ".join(names[:3]) + (f" and {len(names) - 3} more" if len(names) > 3 else "") if names else "CI"


is_lock = prwatch.is_lock                             # the lock's exact format, never the bare word "reviewing"


def parse_lock(body):
    """What a "reviewing" lock body says: {step, of, name, detail, waiting, updated (HH:MM UTC or None)}. Old bodies
    ("done, 9 steps", a bar and "Finished …" under the table) and new ones ("actions", one line, the rest folded) alike."""
    body = body or ""
    found = LOCK_STEP.search(body)
    lines = [line.strip() for line in body.splitlines() if line.strip()]
    detail = ""
    if found:
        after = [line for line in lines[1:] if not line.startswith("|") and not line.startswith("#")]
        if after and BAR.match(after[0]):
            detail = BAR.sub("", after[0]).strip()
    elif lines:
        detail = re.sub(r"^[#\s\U0001F7E1\U0001F7E2]*review(?:ing|ed):?\s*", "", lines[0]).strip().rstrip(".")
        detail = detail.split(" · Finished ")[0]          # the finished lock's one line: "all 6 steps done · Finished …"
    waiting = LOCK_WAITING.search(body)
    updated = LOCK_UPDATED.search(body)
    return {"step": int(found.group(1)) if found else None, "of": int(found.group(2)) if found else 6,
            "name": found.group(3) if found else None, "detail": detail[:120],
            "waiting": waiting.group(1).strip()[:120] if waiting else None,
            "updated": f"{int(updated.group(1)):02d}:{updated.group(2)}" if updated else None}


def lock_time(key, review, parsed, now=None):
    """When the lock text last changed: its "Updated HH:MM UTC", or when this server saw the text change,
    or when the lock was posted, whichever is latest."""
    now = now or datetime.now(timezone.utc)
    moments = []
    if review.get("submitted_at"):
        moments.append(utc(review["submitted_at"]))
    if parsed.get("updated"):
        hours, minutes = map(int, parsed["updated"].split(":"))
        moment = now.replace(hour=hours, minute=minutes, second=0, microsecond=0)
        if moment > now + timedelta(minutes=2):
            moment -= timedelta(days=1)
        moments.append(moment)
    body = review.get("body") or ""
    seen = LOCK_SEEN.get(key)
    if seen is None:
        LOCK_SEEN[key] = (body, None)
    elif seen[0] != body:
        LOCK_SEEN[key] = (body, now)
        moments.append(now)
    elif seen[1]:
        moments.append(seen[1])
    return max(moments) if moments else now


def lock_state(age):
    return "stuck" if age >= LOCK_STUCK else "slow" if age >= LOCK_SLOW else "ok"


stale_main_of = prwatch.stale_main_of                  # also end-pass's: an approval waits while it is red


def review_facts(config, number, reviews, url=""):
    """What the reviews of one PR mean for the card: lock, real change requests (yours too, also under a hold the old
    Stale-main guard left, standing or dismissed)."""
    mine = [r for r in prwatch.by_time(reviews) if r["user"]["login"] == config["me"] and r["state"] == "CHANGES_REQUESTED"]
    locks = [r for r in mine if is_lock(r)]
    lock = None
    if locks:
        review = locks[-1]
        parsed = parse_lock(review.get("body"))
        changed = lock_time((config["name"], number, review["id"]), review, parsed)
        age = int((datetime.now(timezone.utc) - changed).total_seconds())
        lock = dict(parsed, id=review["id"], changedAt=stamp(changed), age=age, state=lock_state(age),
                    url=f"{url}#pullrequestreview-{review['id']}" if url else None)
    # each reviewer's open change request: the latest verdict with the old guard's holds left out, so a hold it
    # left on top of your own finding never hides it
    changes = prwatch.by_time(found for found in (prwatch.open_finding(reviews, login)
                                                  for login in {r["user"]["login"] for r in reviews}) if found)
    return {"liveLock": bool(locks), "lock": lock, "changesRequested": bool(changes),
            "changesBy": sorted(r["user"]["login"] for r in changes),
            "changesUrl": f"{url}#pullrequestreview-{changes[-1]['id']}" if changes and url else None,
            "changesAt": changes[-1].get("submitted_at") if changes else None,
            "myRequests": len(mine)}


def waiting(name):
    out = subprocess.run([sys.executable, WATCH, "check", name], capture_output=True, text=True, timeout=120).stdout
    reasons = {}
    for line in out.splitlines():
        if line.startswith("PR ") and "): " in line:
            number = line.split()[1]
            reasons[number] = line.split("): ", 1)[1]
    return reasons


def my_open_threads(name):
    """{PR number: how many of your review threads were open} at each PR's last pass (watch-prs.py mark keeps it in
    <state_dir>/review/<name>.json). Seen: a PR another reviewer approved showed as done while your comment on it was
    still open."""
    try:
        with open(os.path.join(WATCH_DIR, "review", f"{name}.json")) as marks:
            saved = json.load(marks)
    except (OSError, ValueError):
        return {}
    return {int(number): (mark.get("threads") or {}).get("open") or 0
            for number, mark in saved.items() if isinstance(mark, dict) and str(number).isdigit()}


AUTHORS_FILE = "authors.json"                        # {"names": {"<host>/<login>": {"name", "at"}}, "prs": [["<repo>#<n>", login]]}
NAME_DAYS = 7                                        # a display name is read again after a week
NAME_RETRY = 3600                                    # a failed read: the login until then, then read again
PRS_KEPT = 1000                                      # Recent names the authors of this many PRs, closed ones too
authors = {"path": None, "data": None, "failed": {}, "reading": {}}
authors_lock = threading.Lock()


def authors_data():
    """The name cache of this state folder, read once (authors_lock held)."""
    path = os.path.join(WATCH_DIR, AUTHORS_FILE)
    if authors["path"] != path:
        try:
            with open(path) as saved:
                data = json.load(saved)
        except (OSError, ValueError):
            data = {}
        data = data if isinstance(data, dict) else {}
        names, prs = data.get("names"), data.get("prs")
        authors.update(path=path, failed={}, data={
            "names": {key: value for key, value in names.items() if isinstance(value, dict)} if isinstance(names, dict) else {},
            "prs": {pair[0]: pair[1] for pair in prs if isinstance(pair, list) and len(pair) == 2}
            if isinstance(prs, list) else {}})
    return authors["data"]


def save_authors():
    try:
        data = authors["data"]                        # the PRs as a list: oldest first also after a restart
        prwatch.write_json(authors["path"], {"names": data["names"], "prs": [list(pair) for pair in data["prs"].items()]})
    except OSError:
        pass


def author_name(host, author):
    """The display name of a PR's author (gh pr list's author), or the login when they set none. gh pr list gives
    the name; when it does not (another gh), users/<login> is read once a week per login; two repos with the same
    author read it once. Either way it is kept in <state_dir>/authors.json, for Recent. A bot has no user to read.
    A failed read shows the login (or the name read before) and tries again in an hour: only a name is missing, the
    card is complete without it, so it is not an error."""
    login = author["login"]
    key = f"{host}/{login}"
    if "name" in author or author.get("is_bot") or "/" in login:
        name = (author.get("name") or "").strip() or None
        with authors_lock:
            known = authors_data()["names"].get(key)
            if not known or known.get("name") != name:
                authors_data()["names"][key] = {"name": name, "at": prwatch.clock().timestamp()}
                save_authors()
        return name or login
    with authors_lock:
        one = authors["reading"].setdefault(key, threading.Lock())
    with one:
        moment = prwatch.clock().timestamp()
        with authors_lock:
            known = authors_data()["names"].get(key)
            known = known if isinstance(known, dict) else {}
            if known and moment - (known.get("at") or 0) < NAME_DAYS * 86400 \
                    or moment - authors["failed"].get(key, -NAME_RETRY) < NAME_RETRY:
                return known.get("name") or login
        try:
            name = (prwatch.gh(host, "api", f"users/{login}", "--jq", "{name: .name}", timeout=20) or {}).get("name")
        except Exception:
            with authors_lock:
                authors["failed"][key] = moment
            return known.get("name") or login
        name = name.strip() if isinstance(name, str) and name.strip() else None
        with authors_lock:
            authors_data()["names"][key] = {"name": name, "at": moment}
            save_authors()
        return name or login


def remember_authors(name, prs):
    """Keeps who opened each PR, so Recent names the author also after the PR is closed."""
    with authors_lock:
        kept = authors_data()["prs"]
        new = {f"{name}#{pr['number']}": pr["author"]["login"] for pr in prs}
        if all(kept.get(key) == login for key, login in new.items()):
            return
        for key in new:
            kept.pop(key, None)
        kept.update(new)
        while len(kept) > PRS_KEPT:                  # the oldest go first (a dict keeps its order)
            kept.pop(next(iter(kept)))
        save_authors()


def pr_author(repo_name, number, host):
    """{"login", "name"} of a PR's author from the cache, without reading GitHub; None when unknown."""
    with authors_lock:
        data = authors_data()
        login = data["prs"].get(f"{repo_name}#{number}")
        if not login:
            return None
        known = data["names"].get(f"{host}/{login}")
        return {"login": login, "name": (known.get("name") if isinstance(known, dict) else None) or login}


def repo_data(config, pool):
    """One repo's PRs; its GitHub calls go to the shared pool, so all repos load at once, and side by side, so a read
    takes about its longest chain of calls: the PR list while the default branch is read, then each PR's reviews and
    runs while main's head is (a pool task never waits for another). readFrom: when the read began (a pass of this
    Mac that ended since wins over these cards: after_pass)."""
    repo, host, read_from = config["repo"], config["host"], stamp()
    listing = pool.submit(prwatch.open_prs, host, repo,
                          "number,title,author,url,additions,deletions,headRefOid,isDraft,mergeable,reviewDecision,"
                          "baseRefName,statusCheckRollup,isCrossRepository", config["name"], None, gh)
    branch = gh(host, "api", f"repos/{repo}", "--jq", "{b: .default_branch}")["b"]
    head = pool.submit(gh, host, "api", f"repos/{repo}/branches/{branch}", "--jq", "{sha: .commit.sha}")
    listed = listing.result()[0]
    others = [pr for pr in sorted(listed, key=lambda p: p["number"]) if pr["author"]["login"] != config["me"]]
    mine = [{"number": pr["number"], "title": pr["title"], "url": pr["url"], "head": pr["headRefOid"],
             "lines": pr["additions"] + pr["deletions"], "draft": pr["isDraft"], "base": pr["baseRefName"],
             "mergeable": pr.get("mergeable"), "staleMain": stale_main_of(pr.get("statusCheckRollup")),
             "fork": bool(pr.get("isCrossRepository"))}
            for pr in sorted(listed, key=lambda p: p["number"]) if pr["author"]["login"] == config["me"]]
    pending = pool.submit(waiting, config["name"])
    reads = {pr["number"]: (pool.submit(gh, host, "api", f"repos/{repo}/pulls/{pr['number']}/reviews?per_page=100"),
                            pool.submit(checks_of, config, pr["number"])) for pr in others}
    authors_of = {pr["author"]["login"]: pr["author"] for pr in others}
    names = {login: pool.submit(author_name, host, author) for login, author in authors_of.items()}
    main = head.result()["sha"]
    behind = {pr["number"]: pool.submit(behind_by, config, pr["head"], main) for pr in mine   # red Stale main: for the base
              if pr["base"] == branch and (not pr["staleMain"] or pr["staleMain"].get("state") == "red")}
    remember_authors(config["name"], others)
    reasons = pending.result()
    open_threads = my_open_threads(config["name"])
    prs = []
    for pr in others:
        facts = review_facts(config, pr["number"], reads[pr["number"]][0].result() or [], pr["url"])
        ci = ci_of(reads[pr["number"]][1].result())
        prs.append(dict(facts, **{
            "number": pr["number"], "title": pr["title"], "author": pr["author"]["login"], "url": pr["url"],
            "authorName": names[pr["author"]["login"]].result(),
            "lines": pr["additions"] + pr["deletions"], "head": pr["headRefOid"][:7], "base": pr["baseRefName"],
            "draft": pr["isDraft"], "mergeable": pr["mergeable"], "reviewDecision": pr["reviewDecision"] or None,
            "ci": ci, "staleMain": stale_main_of(pr.get("statusCheckRollup")), "waitingForReview": reasons.get(str(pr["number"])), "defaultBranch": branch,
            "myOpenThreads": open_threads.get(pr["number"], 0),
        }))
    for pr in mine:
        lacks = behind[pr["number"]].result() if pr["number"] in behind else {}
        pr["behindMain"] = behind_main(pr, branch, main, lacks.get("behind", 0), lacks.get("base"))
    return {"name": config["name"], "repo": repo, "host": host, "url": f"https://{host}/{repo}/pulls",
            "branch": branch, "main": main[:7], "prs": prs, "mine": mine, "error": None, "stale": False,
            "readFrom": read_from, "fetchedAt": stamp()}


def behind_by(config, head, main):
    """How many commits of main a branch lacks and where it left main (compare main...head: {"behind", "base": the
    merge base's sha}), for an own PR on the default branch without the Stale main workflow or with it red; kept per
    head and main sha, so a read
    asks GitHub only after a push or a move of main. Only a hint: one try of 10 s at most (never the retries nor the
    host's out-of-reach mark of the reads the cards need), and a failure is behind 0 (no line) for BEHIND_RETRY
    seconds, then asked again."""
    key = (config["repo"], head, main)
    with BEHIND_LOCK:
        if key in BEHIND:
            return BEHIND[key]
        if time.time() - BEHIND_FAILED.get(key, -BEHIND_RETRY) < BEHIND_RETRY:
            return {"behind": 0, "base": None}
    try:
        read = gh_once(config["host"], "api", f"repos/{config['repo']}/compare/{main}...{head}?per_page=1",
                       "--jq", "{behind: .behind_by, base: .merge_base_commit.sha}")
        behind = {"behind": int(read["behind"] or 0), "base": read.get("base") or None}
    except Exception:
        with BEHIND_LOCK:
            BEHIND_FAILED[key] = time.time()
        return {"behind": 0, "base": None}
    with BEHIND_LOCK:
        BEHIND[key] = behind
        BEHIND_FAILED.pop(key, None)
        for kept in (BEHIND, BEHIND_FAILED):
            while len(kept) > 500:                     # the oldest go first
                kept.pop(next(iter(kept)))
    return behind


def gh_once(host, *args, timeout=10):
    """One gh call, parsed JSON, no retry: for a hint the page can do without. Raises on any failure."""
    done = subprocess.run(["gh", *args], capture_output=True, text=True, env=prwatch.gh_env(host), timeout=timeout)
    if done.returncode:
        raise RuntimeError(prwatch.one_line(done.stderr))
    return json.loads(done.stdout)


def behind_main(pr, branch, main, behind, forked=None):
    """An own PR whose branch lacks its base's head, for its My PRs line and prompt: {"branch": the base, "main": the
    default branch's short sha (None for another base), "forked": the short sha the branch left it at (when compare
    was asked), "conflicts", "url": the Stale main run}, or None.
    Behind: the repo's Stale main check is red, or (without that workflow) the default branch's head is not in the
    branch; conflicts: GitHub says the PR conflicts with its base."""
    stale = pr.get("staleMain") or {}
    base = pr.get("base") or branch
    conflicts = pr.get("mergeable") == "CONFLICTING"
    if not (conflicts or stale.get("state") == "red" or behind > 0):
        return None
    return {"branch": base, "main": main[:7] if base == branch else None,
            "forked": forked[:7] if forked and base == branch else None, "conflicts": conflicts,
            "url": stale.get("url") if stale.get("state") == "red" else None}


def cards_path():
    return os.path.join(WATCH_DIR, CARDS_FILE)


def load_last_good():
    """The last good cards of each repo, as saved by the previous server (so a restart while GitHub is down
    still shows them, greyed, "as of 14:01")."""
    try:
        with open(cards_path()) as saved:
            data = json.load(saved)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def save_last_good(names):
    old = os.umask(0o077)                                 # PR titles of private repos: this user only
    try:
        prwatch.write_json(cards_path(), {name: data for name, data in LAST_GOOD.items() if name in names})
    except OSError:
        pass
    finally:
        os.umask(old)


def github():
    configs = repos_config()
    if not LAST_GOOD:
        LAST_GOOD.update(load_last_good())
    fresh, reached, missed = False, set(), set()
    with ThreadPoolExecutor(max_workers=12) as pool, ThreadPoolExecutor(max_workers=len(configs) or 1) as outer:
        futures = [(config, outer.submit(repo_data, config, pool)) for config in configs]
        repos = []
        for config, future in futures:
            try:
                data = future.result()
                LAST_GOOD[config["name"]] = data
                FAILED_AT.pop(config["name"], None)
                fresh = True
                repos.append(data)
                prwatch.recovered("dashboard", f"{config['name']}: GitHub read failed", state_dir=WATCH_DIR,
                                  repo=config["name"], prefix=True)
                reached.add(config["host"])
            except Exception as failure:                 # one repo failing must not hide the others
                text = str(failure)[:200]
                severity, hint, link = prwatch.failure_advice(text, config["host"],
                                                              f"https://{config['host']}/{config['repo']}")
                if prwatch.failure_kind(text) in ("offline", "down", "rate"):
                    missed.add(config["host"])
                if not stopping(failure) and not prwatch.network_failure(failure, config["host"], config["name"],
                                                                         state_dir=WATCH_DIR):
                    report("dashboard", severity, f"{config['name']}: GitHub read failed: {text}", str(failure), hint,
                           link, config["name"])
                kept = LAST_GOOD.get(config["name"])
                failed_at = FAILED_AT.setdefault(config["name"], stamp())
                if kept:                                  # keep its last good PRs, greyed, "as of 14:01"
                    repos.append(dict(kept, error=text, errorKind=prwatch.failure_kind(text), stale=True,
                                      asOf=kept["fetchedAt"], host=config["host"], failedAt=failed_at))
                else:
                    repos.append({"name": config["name"], "repo": config["repo"], "host": config["host"],
                                  "branch": None, "main": None, "url": f"https://{config['host']}/{config['repo']}/pulls",
                                  "prs": [], "error": text, "errorKind": prwatch.failure_kind(text), "stale": True,
                                  "asOf": None, "failedAt": failed_at})
    for host in sorted(reached - missed):               # a host another repo failed to reach stays out of reach
        prwatch.network_recovered(host, state_dir=WATCH_DIR)
    if fresh:
        save_last_good({config["name"] for config in configs})
    return {"repos": repos, "fetchedAt": stamp()}


def failing_since(broken):
    """When the first of these repos began to fail to read (this server's reads), or None."""
    return min((repo.get("failedAt") or "" for repo in broken), default="") or None


# ---------- what each card says ----------

def with_progress(pr):
    """A pass this Mac runs: the card reads its step, detail, waiting and action count from the files its lock is made
    of (background.progress), so it moves as soon as the pass does and says what the lock says; the lock's link and
    its time on GitHub stay. A pass run by hand elsewhere (no session of the watcher) keeps the lock GitHub shows."""
    session = pr.get("background") or {}
    progress = session.get("progress") if session.get("phase") == "reviewing" else None
    if not progress:
        return pr
    lock = dict(pr.get("lock") or {"of": len(prwatch.REVIEW_STEPS)})
    changed = max(moment for moment in (lock.get("changedAt"), progress["changedAt"]) if moment)
    age = max(0, int((datetime.now(timezone.utc) - utc(changed)).total_seconds()))
    lock.update({key: progress[key] for key in ("step", "of", "name", "detail", "waiting", "actions")},
                changedAt=changed, age=age, state=lock_state(age), local=True)
    return dict(pr, lock=lock)


def after_pass(pr, read_from):
    """A pass of this Mac that ended at or after its PR's GitHub data was read (read_from) wins over that data: the
    data still shows the pass's lock at the step it was read at, and the reason the pass was started for, while GitHub
    already has the finished lock. The card drops them (no Reviewing now, no step) and keeps the rest until the next
    read; the session line stays. None when no such pass (the card as it is)."""
    session = pr.get("background") or {}
    ended = session.get("endedAt")
    if session.get("phase") == "reviewing" or not ended or not read_from or utc(ended) < utc(read_from):
        return None
    return dict(pr, liveLock=False, lock=None, waitingForReview=None)


def stale(pr):
    """True when the repo's own Stale main check is red on this PR's head: the author must update the branch."""
    return (pr.get("staleMain") or {}).get("state") == "red"


def turn_of(pr):
    """Whose turn it is: "reviewing" (a review runs: its lock, or a background pass that has not posted it yet),
    "skipped" (Not reviewed, a rule), "me", "ready" (a pass found nothing outstanding at this head and left the
    approval to you), "author", or "done" (approved or draft)."""
    ci = pr.get("ci") or {}
    if pr.get("liveLock") or (pr.get("background") or {}).get("phase") == "reviewing":
        return "reviewing"
    if pr.get("level") == "none":
        return "skipped"
    if pr.get("waitingForReview"):
        return "me"
    if pr.get("draft"):
        return "done"
    author_must = stale(pr) or pr.get("changesRequested") or pr.get("mergeable") == "CONFLICTING" \
        or ci.get("state") == "red" or pr.get("myOpenThreads")
    if pr.get("reviewDecision") == "APPROVED" and not author_must:
        return "done"
    if pr.get("readyAt") and pr.get("level", "full") == "full" and not author_must:
        return "ready"
    return "author"


def reason_of(pr, turn):
    """One plain sentence for the card."""
    branch = pr.get("defaultBranch") or "main"
    ci = pr.get("ci") or {}
    if turn == "reviewing":
        lock = pr.get("lock") or {}
        if lock.get("step"):
            return f"Reviewing · step {lock['step']} of {lock['of']} · {lock['name']}"
        if pr.get("liveLock"):
            return "Reviewing now"
        # a background pass with no claim after 3 min: Claude Code may be asking something (trust a new folder?)
        return "May be waiting for your answer" if (pr.get("background") or {}).get("asking") else "Starting in the background"
    if turn == "me":
        why = pr.get("waitingForReview") or ""
        author = pr.get("authorName") or pr.get("author")     # the name the card's title line shows
        if why.startswith("new PR by "):
            return f"New PR by {author}"
        if why.startswith("pushed "):
            return f"{author} pushed new commits"
        if why.startswith("new replies or reviews from "):
            who = [author if login == pr.get("author") else login
                   for login in why[len('new replies or reviews from '):].split(", ")]
            return f"{', '.join(who)} replied"
        return why or "Needs your review"
    if turn == "skipped":
        return f"Not reviewed ({pr.get('levelWhy') or 'global'})"
    if turn == "ready":
        return f"Reviewed at {pr.get('head')}: nothing outstanding, ready for your approval"
    if turn == "author":
        if pr.get("mergeable") == "CONFLICTING":
            return "Author must fix conflicts"
        if pr.get("changesRequested"):
            return f"Author must fix: changes requested by {', '.join(pr.get('changesBy') or []) or 'a reviewer'}"
        if stale(pr):                                     # the repo's own Stale main check, not CI: an update
            return f"Author must update the branch: {branch} moved"   # runs the checks again anyway
        if ci.get("state") == "red":
            return f"Author must fix: {red_names(ci)} red"
        if pr.get("myOpenThreads"):
            count = pr["myOpenThreads"]
            open_text = "your comment is open" if count == 1 else f"your {count} comments are open"
            return (f"Approved by others · {open_text}" if pr.get("reviewDecision") == "APPROVED"
                    else f"Author's turn: {open_text}")
        return "Nothing new since your last look"
    return "Draft" if pr.get("draft") else "Approved"


def event_lines(count=4000):
    """{(repo name, PR number): [(time, reason)]} from events.log, oldest first. The reason is what
    watch-prs.py said ("new replies or reviews from james"), without the size and the review decision.
    actions.log is left out on purpose: a hold or a failure is not what a "your turn" card is about."""
    found_lines = {}
    try:
        with open(os.path.join(WATCH_DIR, "events.log")) as log:
            for line in deque(log, maxlen=count):
                found = LOG_PR.match(line)
                if found:
                    text = line.rstrip("\n").split("): ", 1)[1] if "): " in line else ""
                    found_lines.setdefault((found.group(2), int(found.group(3))), []).append(
                        (found.group(1), text.split(" · review: ")[0]))
    except OSError:
        pass
    return found_lines


def marks_of(name, whole=False):
    """{PR number (str): when the last review pass on it was marked}, from <state_dir>/review/<name>.json. whole:
    {PR number: the mark} ({"head", "at", "ready", ...})."""
    try:
        with open(os.path.join(WATCH_DIR, "review", f"{name}.json")) as saved:
            return {number: entry if whole else entry.get("at") for number, entry in json.load(saved).items()
                    if isinstance(entry, dict)}
    except (OSError, ValueError, AttributeError):
        return {}


def with_level(config, entry, pr, mark):
    """The card with its review settings (prwatch.pr_settings: the rules on its repo and author): "level", "levelWhy"
    ("api · Other team"), "autoApprove"; and "readyAt" while its last pass left the approval to you at this head."""
    if not entry:
        return pr
    settings = prwatch.pr_settings(config, entry, pr.get("author"))
    ready = (mark or {}).get("ready") and str((mark or {}).get("head") or "")[:7] == pr.get("head")
    return dict(pr, level=settings["review_level"], levelWhy=settings["why"]["review_level"],
                autoApprove=settings["auto_approve"], readyAt=(mark or {}).get("at") if ready else None)


def since_of(pr, turn, events, marked=None):
    """When the thing the card's reason names happened: the events.log line behind a "your turn" reason, the
    change request, the failing run, the Stale main check, your last look. None when that time is not known;
    never the time of a later, unrelated line (a hold posted after a reply does not make the reply new)."""
    events = events or []
    newest_event = events[-1][0] if events else None
    if turn == "reviewing":
        return (pr.get("lock") or {}).get("changedAt") or (pr.get("background") or {}).get("startedAt")
    if turn == "ready":
        return pr.get("readyAt")
    if turn == "me":
        why = pr.get("waitingForReview") or ""
        # the watcher logs each new reason once, after your last review pass: a line with the same words
        # from before that pass is an older episode (james replied then too), never this one's age
        same = [at for at, text in events if text == why and (not marked or at > marked)]
        return max(same) if same else None               # not logged yet: no age rather than a wrong one
    if turn == "author":
        if pr.get("mergeable") == "CONFLICTING":
            return newest_event
        if pr.get("changesRequested"):
            return pr.get("changesAt") or newest_event
        if stale(pr):
            return pr["staleMain"].get("at") or newest_event
        if (pr.get("ci") or {}).get("state") == "red":
            return (pr.get("ci") or {}).get("redAt") or newest_event
        return marked or newest_event                     # "Nothing new since your last look"
    return newest_event


def tail(name, source, urls, count=80, hosts=None):
    try:
        with open(os.path.join(WATCH_DIR, name)) as log:
            lines = [line.rstrip("\n") for line in deque(log, maxlen=count) if LOG_LINE.match(line)]
    except OSError:
        return []
    items = []
    for line in lines:
        at, _, text = line.partition(" ")
        said = prwatch.describe(text, source)
        url = urls.get(said["name"])
        author = pr_author(said["name"], said["number"], (hosts or {}).get(said["name"])) if said["number"] else None
        short = said["short"]
        if author and said["kind"] in ("new", "reply"):  # "new PR by lena", "reply from james, lena": the card's name
            named = re.sub(rf"((?: by | from |, ){re.escape(author['login'])})(?![\w-])",
                           lambda m: m.group(1)[:-len(author["login"])] + author["name"], short)
            author = dict(author, said=named != short)   # the row names them already: no "· Lena Kim" after it
            short = named
        items.append({"at": at, "text": text, "source": source, "short": short, "kind": said["kind"],
                      "repo": said["name"], "number": said["number"], "author": author,
                      "url": f"{url}/pull/{said['number']}" if url and said["number"] else None})
    return items


LOG_NAMES = {"events": ("events.log", "event"), "actions": ("actions.log", "action")}
LOG_LIMIT = 1000                                      # the Logs window's first load, and each Show older
LOG_KINDS = {"failed": "error"}                      # red; the rest plain


def log_entries(name, after=None, before=None, limit=LOG_LIMIT):
    """/api/logs: one log's entries, oldest first. Each entry's n is its byte offset in the file, so a follow
    reads only what came after its last answer (end), and Show older asks for what lies before its first entry.
    Only whole lines: one being written counts at the next ask. A file shorter than `after` was started again:
    everything, with "reset"."""
    file, source = LOG_NAMES[name]
    path = os.path.join(WATCH_DIR, file)
    answer = {"name": name, "file": file, "path": path, "lines": [], "end": 0, "older": False}
    try:
        with open(path, "rb") as log:
            size = log.seek(0, os.SEEK_END)
            if after is not None and after > size:
                after, answer["reset"] = None, True
            start = after or 0
            log.seek(start)
            data = log.read(max(0, (size if before is None else min(before, size)) - start))
    except OSError:
        return dict(answer, total=0)
    config = settings_now()
    urls = {repo["name"]: f"https://{repo['host']}/{repo['repo']}" for repo in config["repos"]}
    whole = data[:data.rfind(b"\n") + 1]
    entries, offset = [], start
    for raw in whole.splitlines(keepends=True):
        line = raw.decode("utf-8", "replace").rstrip("\n")
        if LOG_LINE.match(line):
            entries.append((offset, line))
        offset += len(raw)
    answer["end"] = start + len(whole)
    if after is None:
        if before is None:
            answer["total"] = len(entries)
        if len(entries) > limit:
            entries, answer["older"] = entries[-limit:], True
    elif len(entries) > limit:                        # a burst: the rest at the next ask
        answer["end"] = entries[limit][0]
        entries = entries[:limit]
    for n, line in entries:
        at, _, text = line.partition(" ")
        said = prwatch.describe(text, source)
        found = prwatch.PR_LINE.match(text)
        repo = found.group("name") if found else said["name"] if said["name"] in urls and \
            text.startswith(said["name"] + " ") else None
        number = int(found.group("number")) if found else None
        rest = text[found.end():].lstrip(":").strip() if found else text[len(repo):].strip() if repo else text
        url = urls.get(repo)
        answer["lines"].append({"n": n, "at": at, "repo": repo, "number": number, "text": rest,
                                "kind": LOG_KINDS.get(said["kind"], "plain"),
                                "url": f"{url}/pull/{number}" if url and number else None})
    return answer


def refresh():
    """Fetches GitHub data once; only one fetch runs at a time."""
    if not refreshing.acquire(blocking=False):
        return
    began = time.time()
    with cache_lock:
        cache["reading"] = began
    try:
        try:
            data, error = github(), None
        except Exception as failure:                     # keep the last good data, show the error
            data, error = None, str(failure)
            if not stopping(failure):
                report("dashboard", "error", f"GitHub read failed: {failure}", traceback.format_exc(),
                       "It is read again in 20 s.")
        with cache_lock:
            if data is not None:
                cache["data"] = data
            cache["error"] = error
            cache["at"], cache["began"] = time.time(), began
    finally:
        with cache_lock:
            cache["reading"] = None
        refreshing.release()


def past_of(config, reopened, repo_name, number, sessions):
    """A PR's latest review session once its window has closed (Open terminal reopens it): {at (its pass's end, or
    its start), head, open (reopened now), why (nothing to reopen: why, else None)}; None while its pass's window is
    open, or when it never had a session."""
    if sessions["sessions"].get(f"{repo_name}#{number}"):
        return None
    record = background.latest(config, repo_name, number)
    if not record:
        return None
    return {"at": record.get("passEndedAt") or record.get("startedAt"), "head": (record.get("head") or "")[:7] or None,
            "session": record.get("session"), "open": background.reopened_name(repo_name, number) in reopened,
            "why": background.reopenable(config, record) or None}


def head_now(repo_name, number):
    """The PR's head as the last read of GitHub saw it (others' PRs: its first 7), or None."""
    with cache_lock:
        data = cache["data"] or {"repos": []}
    for repo in data["repos"]:
        if repo.get("name") == repo_name:
            for pr in (repo.get("prs") or []) + (repo.get("mine") or []):
                if pr.get("number") == number:
                    return pr.get("head")
    return None


def pushes_since(repo_name, number, since):
    """How many pushes events.log has for the PR after `since` (a stamp)."""
    return sum(1 for at, text in event_lines().get((repo_name, number), [])
               if text.startswith("pushed") and since and at > since)


def live():
    """The reviewing cards of the passes this Mac runs, from local files only (sessions.json and each pass's status
    file), never GitHub: the page asks every 3 s. {"running": ["web#77"], "cards": {"web#77": {lock, reason}}}; a
    "running" list other than the page's means a pass started or ended: the page loads /api/status."""
    config = settings_now()
    with cache_lock:
        data = cache["data"] or {"repos": []}
    github = {f"{repo['name']}#{pr['number']}": pr for repo in data["repos"] for pr in repo.get("prs", [])}
    cards = {}
    for key, session in background.listing(config)["sessions"].items():
        if session["phase"] == "reviewing":
            pr = with_progress(dict(github.get(key) or {}, background=session))
            cards[key] = {"lock": pr.get("lock"), "reason": reason_of(pr, "reviewing")}
    return {"running": sorted(cards), "cards": cards}


def status(fresh=False):
    """Answers at once from the cache; a stale cache is refreshed in the background. `fresh` waits."""
    if fresh:
        refresh()
    elif time.time() - cache["at"] > CACHE_SECONDS:
        threading.Thread(target=refresh, daemon=True).start()
    with cache_lock:
        data = dict(cache["data"] or {"repos": [], "fetchedAt": None})
        data["error"] = cache.get("error")
        data["loading"] = cache["data"] is None and bool(repos_config())
        data["firstRead"] = data["loading"] and not os.path.exists(cards_path())   # no cards read before, ever
        # a read of GitHub runs now, since then: the page says so over cards past their limit, not only greys them
        data["reading"] = {"since": stamp(datetime.fromtimestamp(cache["reading"], timezone.utc))} \
            if cache["reading"] else None
        data["readAt"] = stamp(datetime.fromtimestamp(cache["at"], timezone.utc)) if cache["at"] else None
        data["readEvery"] = CACHE_SECONDS                # the next read: readEvery s after readAt, at a page's ask
    config = settings_now()             # switches change config.json while the server runs
    by_name = {repo["name"]: repo for repo in config["repos"]}
    done_today = prwatch.auto_today(config)
    events = event_lines()
    claims = prwatch.live_claims(config)                 # who holds each running review pass
    sessions = background.listing(config)                # the review sessions the watcher started (tmux)
    reopened = background.load(background.home(config, "reopened.json"), {})
    repos, last_end = [], 0
    for repo in data["repos"]:
        entry = by_name.get(repo["name"], {})
        marks = marks_of(repo["name"], whole=True)
        prs = []
        for pr in repo.get("prs", []):
            key = f"{repo['name']}#{pr['number']}"
            pr = with_level(config, entry, pr, marks.get(str(pr["number"])))
            pr = with_progress(dict(pr, background=sessions["sessions"].get(key), queued=sessions["queue"].get(key), conflictQueued=sessions.get("conflicts", {}).get(key),
                                    past=past_of(config, reopened, repo["name"], pr["number"], sessions)))
            ended = after_pass(pr, repo.get("readFrom") or repo.get("fetchedAt"))
            if ended:
                pr, last_end = ended, max(last_end, utc(pr["background"]["endedAt"]).timestamp())
            turn = turn_of(pr)
            since = since_of(pr, turn, events.get((repo["name"], pr["number"])),
                             (marks.get(str(pr["number"])) or {}).get("at"))
            prs.append(dict(pr, review=decision(config, entry, pr, done_today), turn=turn,
                            reason=reason_of(pr, turn), since=since, repo=repo["name"],
                            claim=claims.get((repo["name"], pr["number"]))))
        repos.append(dict(repo, prs=prs, autoReview=bool(entry.get("auto_review", True))))
    if last_end and cache["began"] < last_end:           # a pass ended after the last read began: its PR's GitHub
        threading.Thread(target=refresh, daemon=True).start()   # facts follow within seconds, not at the next read
    data["repos"] = repos
    try:                                                 # a channel quiet too long, or its PR merged: closed
        background.settle_channels(config, prwatch.clock(), gone_channels(config, repos))
    except Exception as failure:
        report("background reviews", "warning", f"The channels' turn failed: {failure}", traceback.format_exc())
    data["myPrs"] = my_prs(config, repos, sessions, reopened)
    settings = config["auto_review"]
    data["autoRebase"] = {"on": rebase.on(config)}
    data["autoReview"] = {"enabled": bool(settings.get("enabled", True)), "maxLines": settings.get("max_lines"),
                          "maxPerDay": settings.get("max_per_day"), "today": done_today,
                          "hours": dict(prwatch.working_hours(config), afterEvery=prwatch.after_hours_every(config))}
    quiet = prwatch.raise_quiet(config)                  # a higher number saves without the warning until then
    data["background"] = {"active": sessions["active"], "why": sessions["why"], "failing": sessions["failing"],
                          "running": sessions["running"], "runs": sessions["runs"], "atOnce": sessions["atOnce"],
                          "raiseQuiet": stamp(quiet) if quiet else None,
                          "wanted": bool(settings.get("enabled", True) and settings.get("background", True))}
    urls = {repo["name"]: f"https://{repo['host']}/{repo['repo']}" for repo in config["repos"]}
    hosts = {repo["name"]: repo["host"] for repo in config["repos"]}
    timeline = tail("events.log", "event", urls, hosts=hosts) + tail("actions.log", "action", urls, hosts=hosts)
    timeline.sort(key=lambda item: item["at"], reverse=True)
    w = watcher(config)
    broken = [repo for repo in repos if repo.get("error")]
    kinds = {repo.get("errorKind") for repo in broken}
    kind = kinds.pop() if len(kinds) == 1 else "down" if kinds <= {"down", "offline"} else "error"
    fetch = {"repos": [repo["name"] for repo in broken], "kind": kind,
             "detail": "; ".join(f"{repo['name']}: {repo['error']}" for repo in broken)[:400],
             "every": len(broken) == len(repos) > 1,     # one line then, not every repo's name
             "hosts": sorted({repo.get("host") for repo in broken} - {None}), "since": failing_since(broken)}
    data.update({"title": config["title"], "watcher": w,
                 "health": health_of(w, prwatch.read_health(config), fetch=fetch,
                                     looks=int(config.get("update_check_interval") or 0) > 0,
                                     hosts={repo["name"]: repo["host"] for repo in config["repos"]}),
                 "timeline": timeline[:80], "now": stamp(), "update": new_code_check(update_info()),
                 "configured": config_exists(),
                 "github": dict(fetch, asOf=min((repo.get("asOf") or "" for repo in broken), default=None) or None)
                 if broken else None,
                 "limits": {"stale": STALE_SECONDS, "lockSlow": LOCK_SLOW, "lockStuck": LOCK_STUCK, "ageOld": AGE_OLD},
                 "watchOwner": prwatch.watch_owner(config), "support": support_info(),
                 "errors": errors_badge(), "notices": recent_notices(), "configProblem": config_problem(),
                 "ui": ui_read()})
    return data


def my_prs(config, repos, sessions, reopened=None):
    """The My PRs page: your open PRs in the watched repos (read with the others, no GitHub call of its own), each
    with its private review (bin/selfreview.py: findings, fixed, marks), whether that review is of its head and of
    the title and description it read ("current"; "edited": of its head, but the watcher saw them changed since:
    this read never reads the descriptions), and its pass running or in line. Nothing of it is on GitHub."""
    found = []
    for repo in repos:
        records = selfreview.records(config, repo["name"])
        rebased = rebase.results(config, repo["name"])
        for pr in repo.get("mine") or []:
            key, record = f"{repo['name']}#{pr['number']}", records.get(pr["number"])
            conflict = conflicts.card(config, repo["name"], pr["number"], pr["head"])   # the conflict check's
            if conflict and not pr.get("behindMain"):    # trial merge: in conflict before GitHub says so
                pr = dict(pr, behindMain={"branch": conflict["branch"], "main": conflict["main"], "forked": None,
                                          "conflicts": True, "url": None})
            found.append(dict(pr, repo=repo["name"], conflict=conflict, review=record, background=sessions["sessions"].get(key),
                              past=past_of(config, reopened or {}, repo["name"], pr["number"], sessions),
                              queued=sessions["queue"].get(key), conflictQueued=sessions.get("conflicts", {}).get(key), stale=bool(repo.get("stale")),
                              current=selfreview.current(record, pr["head"])
                              and not selfreview.edited(record, pr["head"]),
                              edited=selfreview.edited(record, pr["head"]),
                              rebase=rebase_of(rebased.get(pr["number"]), pr["head"]),
                              channel=channel_of(config, repo["name"], pr["number"])))
    return found


def channel_of(config, repo_name, number):
    """The card's channel (bin/channel.py), with whether the review's session that joined still runs (a new pass in
    its tmux name is another session)."""
    found = channel.state_of(config, repo_name, number)
    if found:
        tmux, session = found.pop("tmux"), found.pop("session")
        if found.get("joined"):
            found["answering"] = bool(tmux and session) and background.session_at(config, tmux) == session \
                and background.alive(tmux)
    return found


def gone_channels(config, repos):
    """The open channels whose PR is no longer among your open PRs of a repo read well (merged or closed)."""
    read = {repo["name"]: {pr["number"] for pr in repo.get("mine") or []} for repo in repos
            if not repo.get("error") and not repo.get("stale") and "mine" in repo}
    return {key for key, record in channel.records(config).items()
            if record.get("repo") in read and record.get("pr") not in read[record["repo"]]}


def open_channel(request):
    """Open channel on a My PRs card: (ok, message, record). The channel is written here; the review joins after
    the answer (join_channel)."""
    name, number = str(request.get("repo") or ""), request.get("pr")
    config = settings_now()
    repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
    if repo is None or not isinstance(number, int):
        return False, "which PR?", None
    with cache_lock:
        data = cache["data"] or {"repos": []}
    pr = next((pr for entry in data["repos"] if entry.get("name") == name for pr in entry.get("mine") or []
               if pr.get("number") == number), None)
    if pr is None:
        return False, f"{name} #{number} is not one of your open PRs", None
    review = selfreview.read(config, name, number) or {}
    if not any(isinstance(f, dict) and not f.get("mark") for f in review.get("findings") or []):
        return False, f"{name} #{number}: no open findings to talk about", None
    live = background.listing(config)["sessions"].get(f"{name}#{number}")
    if live and live.get("phase") == "reviewing":
        return False, f"{name} #{number}: its review runs now; open the channel once it is done", None
    last = background.latest(config, name, number) or {}
    record = channel.open_channel(config, repo, number, pr.get("title"), review,
                                  last.get("copy") or last.get("where") or (live or {}).get("where"))
    if record.get("already"):
        return True, f"Channel {record['name']} is open already: copied its join line", record
    return True, f"Channel {record['name']} opened: copied {record['line']}, paste it in a session open in {name}", record


def join_channel(config, name, number):
    """The review joins its channel, after the answer: what fails is in errors.log."""
    try:
        background.join_channel(config, name, number)
    except Exception as failure:
        channel.joined(config, name, number, None, None, f"the join failed: {prwatch.one_line(failure, 160)}")
        report("background reviews", "error", f"Open channel: the review of {name} #{number} did not join: {failure}",
               traceback.format_exc(), "Close the channel on its card and open it again.")


def rebase_of(result, head):
    """What Auto-rebase did to this PR at its head, for its card: a push that made this head, or a skip of this head
    (bin/rebase.py); None for anything older or a PR already on main."""
    if not isinstance(result, dict) or not head:
        return None
    if result.get("state") == "rebased" and result.get("newHead") == head:
        return {key: result.get(key) for key in ("state", "text", "at", "main", "base", "head", "newHead", "detail")}
    if result.get("state") == "skipped" and result.get("head") == head:
        return {key: result.get(key) for key in ("state", "why", "text", "at", "main", "base", "detail", "files")}
    return None


def mark_finding(request):
    """mark-finding: (ok, message)."""
    name, number, finding = str(request.get("repo") or ""), request.get("pr"), str(request.get("id") or "")
    config = prwatch.load()
    if not any(repo["name"] == name for repo in config["repos"]) or not isinstance(number, int):
        return False, "which PR?"
    return selfreview.mark(config, name, number, finding, request.get("mark"))


def errors_badge():
    """The Errors button's badge. The chip and the rest of /api/status never depend on errors.log."""
    try:
        return prwatch.errors_summary(WATCH_DIR)
    except Exception:
        return {"open": 0, "worst": None}


def recent_notices():
    """The errors announced in the last 15 minutes (a notification, or one the Notifications switch kept quiet): the
    page toasts the ones newer than what it saw."""
    try:
        return prwatch.notices(WATCH_DIR, stamp(datetime.now(timezone.utc) - timedelta(minutes=15)))
    except Exception:
        return []


def decision(config, entry, pr, done_today):
    """What automatic review would do for this PR's next event: {"auto": bool, "text": "auto" | "notify only (…)"}."""
    if not entry:
        return {"auto": False, "text": "notify only (repo not configured)"}
    auto, text = prwatch.review_decision(config, entry, pr.get("lines"), done_today)
    return {"auto": auto, "text": text}


def last_cards():
    """The cards the dashboard last had, with no GitHub call: this server's, else the ones the last one saved."""
    with cache_lock:
        return (cache["data"] or {"repos": list(load_last_good().values())})["repos"]


def menu_summary():
    """/api/summary: the desktop app asks every 30 s, also with no page open, so it reads only local files. Your
    turn as the dashboard counts it: the PRs waiting at the watcher's last check, less those a review pass claimed
    here, those a background pass of the watcher runs (before its claim too), and those with a live "reviewing" lock
    on the last cards (cards older than LOCK_STUCK: their locks are not trusted)."""
    config = settings_now()
    health = prwatch.read_health(config).get("repos") or {}
    reviewing = set(prwatch.live_claims(config))
    running = background.listing(config)["running"]     # the passes of this Mac: the app's Quit names them first
    reviewing |= {(repo, int(number)) for repo, number in
                  (key.rsplit("#", 1) for key in running) if number.isdigit()}
    now = datetime.now(timezone.utc)
    for repo in last_cards():
        if repo.get("fetchedAt") and (now - utc(repo["fetchedAt"])).total_seconds() < LOCK_STUCK:
            reviewing |= {(repo["name"], pr["number"]) for pr in repo["prs"] if pr.get("liveLock")}
    w = watcher(config)
    info = new_code_check(update_info())
    waiting = [(repo["name"], number) for repo in config["repos"]
               for number in (health.get(repo["name"]) or {}).get("waiting") or []]
    since = (w["off"] or {}).get("since")                # the icon's tooltip: "shut down since 21:50"
    return {"configured": config_exists(), "off": bool(w["off"]), "paused": False,   # an app from before needs it
            "since": prwatch.when(since) if since else None, "manual": not w["interval"], "checking": w["checking"],
            "critical": prwatch.errors_summary(WATCH_DIR)["worst"] == "critical",
            "yourTurn": sum(1 for key in waiting if key not in reviewing),
            "running": [key.replace("#", " #") for key in running],
            "update": info.get("newVersion") if info.get("behind") else None,
            "poke": ICON_POKE}


def new_code_check(info):
    """After an automatic update (or a git pull) the code on disk is newer than this server: restart on the same
    port and token, so the page reconnects and then reloads with the new version. Not while the update still runs
    (its re-apply, maybe in this server: Update now restarts it once done)."""
    if SERVER is not None and START_HEAD and info.get("local") and info["local"] != START_HEAD \
            and not RESTART["requested"].is_set() and not update.installing_now(settings_now()):
        restart_after_update()
    return info


def update_info():
    """This repo's version and what an update would bring (local git only; the watcher does the fetching)."""
    try:
        return update.status(settings_now())
    except Exception as failure:                          # e.g. not a git checkout: no badge, no button
        return {"error": str(failure)[:200]}


def whats_new(since):
    """GET /api/whatsnew: the release sections since the version a page last showed (update.whats_new)."""
    try:
        return {"ok": True, "entries": update.whats_new(since)}
    except Exception as failure:                          # e.g. not a git checkout: the page shows the running one
        return {"ok": False, "entries": [], "message": str(failure)[:200]}


def set_whats_new(on):
    """What's new's "Don't show this after updates" (on false) and Settings' switch: update_show_whats_new in
    config.json; missing means on. Returns (ok, message)."""
    if not isinstance(on, bool):
        return False, "on: true or false"
    if not config_exists():
        return False, "no config.json yet: run the setup first"
    said = "What's new opens after an update" if on else "after an update: a short note, not What's new"
    if DRY_RUN:
        return True, f"would say: {said} (dry run)"
    raw = prwatch.read_raw()
    raw["update_show_whats_new"] = on
    prwatch.save_config(raw, by="dashboard: What's new")
    use_settings(prwatch.load())
    return True, said


def look_for_update():
    """One look for a new release when the server starts, as apps do at launch (the watcher looks every
    update_check_interval, also in Manual; 0 turns both off). The watcher announces what it finds,
    at its next start. A look that breaks goes to the Errors panel (a failed fetch is recorded there by the check
    itself)."""
    try:
        config = prwatch.load()
    except Exception:                                     # e.g. a config.json that does not parse: no look
        return
    try:
        if int(config.get("update_check_interval") or 0) > 0 and not prwatch.off_state(config):   # off: no updates
            update.check(config, write=not DRY_RUN)
    except Exception as failure:
        report("updates", "error", f"Update check failed: {failure}", traceback.format_exc(),
               "Check for updates on the dashboard tries now.")


# ---------- actions on GitHub ----------

def log_action(line):
    prwatch.log_action(WATCH_DIR, line)


def log_setting(line):
    """One line in settings.log: a change of this install (a team preset, an import, the watcher moved here) for
    the Activity panel. Not actions.log: a review session's Monitor wakes on each of its lines."""
    prwatch.log_action(WATCH_DIR, line, prwatch.SETTINGS_LOG)


def approve(name, number, head):
    """Approve on a Ready for your approval card: your approval at the head its last pass reviewed and found nothing
    outstanding in, posted as you. Only while the PR is open, its head is still that one, and a Full review (never
    Comments only or Not reviewed); the mark's "ready" goes once it is posted. Returns (ok, message)."""
    config = settings_now()
    entry = next((c for c in config["repos"] if c["name"] == name), None)
    if entry is None or not isinstance(number, int) or not isinstance(head, str) or len(head) < 7:
        return False, "unknown repo or PR"
    what = f"{name} #{number}"
    mark = marks_of(name, whole=True).get(str(number)) or {}
    if not mark.get("ready") or not str(mark.get("head") or "").startswith(head):
        return False, f"{what}: its last pass did not leave it ready for approval at {head[:7]}: nothing posted"
    problem = prwatch.login_problem(entry["host"], entry["me"], "posted")
    if problem:                                           # another account would approve under its own name
        return False, f"{what}: {problem}"
    pr = gh(entry["host"], "pr", "view", str(number), "-R", entry["repo"], "--json", "state,headRefOid,author")
    if pr["state"] != "OPEN":
        return False, f"{what} is {pr['state'].lower()}: nothing posted"
    if pr["headRefOid"] != mark["head"]:
        return False, (f"{what}: a new push ({pr['headRefOid'][:7]}) since the review at {mark['head'][:7]}: "
                       "not approved; it gets its own review")
    level = prwatch.pr_settings(config, entry, (pr.get("author") or {}).get("login"))["review_level"]
    if level != "full":
        return False, f"{what} is {prwatch.LEVEL_NAMES[level]}: no approval from pr-watch"
    if (name, number) in prwatch.live_claims(config):
        return False, f"{what}: a review is running on it: not approved"
    reviews = gh(entry["host"], "api", f"repos/{entry['repo']}/pulls/{number}/reviews?per_page=100") or []
    # (a hold the old Stale-main guard left says nothing about the code: an approval may lift it)
    mine = [review for review in reviews if (review.get("user") or {}).get("login") == entry["me"]
            and review.get("state") in ("APPROVED", "CHANGES_REQUESTED") and not prwatch.is_guard_ask(review)]
    if mine and mine[-1]["state"] == "CHANGES_REQUESTED":   # GitHub counts your latest: an approval would lift it
        kind = "a reviewing lock" if prwatch.is_lock(mine[-1]) else "your change request"
        return False, f"{what}: {kind} stands on it; an approval would lift it: not approved"
    if DRY_RUN:
        return True, f"{what}: would approve at {mark['head'][:7]} (dry run)"
    gh(entry["host"], "api", f"repos/{entry['repo']}/pulls/{number}/reviews", "-f", "event=APPROVE",
       "-f", f"commit_id={mark['head']}", "-f", f"body=Approved: reviewed at {mark['head'][:7]}.")
    path = os.path.join(WATCH_DIR, "review", f"{name}.json")
    with open(path + ".lock", "w") as held:              # watch-prs.py marks under the same lock
        fcntl.flock(held, fcntl.LOCK_EX)
        try:
            with open(path) as saved:
                marks = json.load(saved)
            if (marks.get(str(number)) or {}).get("head") == mark["head"]:
                marks[str(number)].pop("ready", None)
                prwatch.write_json(path, marks)
        except (OSError, ValueError, AttributeError):
            pass
    log_action(f"{name} PR {number}: approved from the dashboard at {mark['head'][:7]}")
    cache["at"] = 0.0
    return True, f"{what} approved at {mark['head'][:7]}"


class Turn:
    """One Review now press's place: presses read GitHub side by side, then each goes in line once every press that
    came in before it has (or was refused), so the line keeps press order also when an earlier one reads longer."""
    lock, issued, low, finished = threading.Condition(), 0, 0, set()   # low: the first press not finished yet

    def __init__(self):
        with Turn.lock:
            self.number, Turn.issued = Turn.issued, Turn.issued + 1

    def __enter__(self):
        with Turn.lock:
            Turn.lock.wait_for(lambda: Turn.low == self.number)

    def __exit__(self, *failure):
        self.finish()

    def finish(self):                                     # once: after its turn, or when refused before it
        with Turn.lock:
            if self.number < Turn.low:
                return
            Turn.finished.add(self.number)
            while Turn.low in Turn.finished:
                Turn.finished.discard(Turn.low)
                Turn.low += 1
            Turn.lock.notify_all()


def review_now(name, number, turn=None, mine=False):
    """Review now on a card: the PR in line for a background pass (bin/background.py review_now: nothing new since
    its last pass, its size and daily limit say why it does not start; the working hours never hold it). Only that:
    several cards may be pressed at once, each put in line in press order. Returns (ok, message, start): start is
    the start step to run once the answer is sent (start_review), when it may start now: a first clone or a fetch
    takes a while, and the page shows the pass once it runs. turn: its Turn, taken as the request came in.
    DRY_RUN=1: says what it would do."""
    config = prwatch.load()
    repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
    if repo is None or not isinstance(number, int):
        return False, "which PR?", None
    if DRY_RUN:
        return True, f"{name} #{number}: would put it in the queue for a review (dry run)", None
    turn = turn or Turn()
    try:
        ok, message, start = (background.review_mine if mine else background.review_now)(config, repo, number,
                                                                                         turn=turn)
    except Exception as failure:                          # gh could not read the PR, or the check failed
        return False, f"{name} #{number}: no review: {prwatch.one_line(failure, 200)}", None
    finally:
        turn.finish()                                     # also a press refused before its turn: the next go on
    return ok, message, config if start else None


def start_review(config):
    """background.start_now() for Review now; what fails there it reports itself, the rest goes to errors.log here."""
    try:
        background.start_now(config)
    except Exception as failure:
        report("background reviews", "error", f"Review now: the start failed: {failure}", traceback.format_exc(),
               "The PR stays queued: the next check starts it.")


def after_shutdown(request):
    """What the Shut down dialog chose, done once the watcher is off: "review": "stop" ends each running background
    pass as its Stop does (session closed, claim released, lock dismissed). Returns [what it did]."""
    done = []
    if request.get("review") == "stop":
        config = prwatch.load()
        for key in background.listing(config)["running"]:
            name, number = key.rsplit("#", 1)
            if DRY_RUN:
                done.append(f"{name} #{number}: would stop its review (dry run)")
                continue
            try:
                done.append(background.end(config, name, int(number), by="Shut down")[1])
            except Exception as failure:
                done.append(f"{name} #{number}: not stopped: {prwatch.one_line(failure, 160)}")
                report("background reviews", "error", f"Shut down: {name} #{number}'s review not stopped: {failure}",
                       traceback.format_exc(), "Press Stop on its card.")
    cache["at"] = 0.0
    return done


def said(results, limit=4):
    return ", ".join(results[:limit]) + (f" +{len(results) - limit} more" if len(results) > limit else "")


# ---------- Check now ----------

def log_sizes():
    sizes = {}
    for name in ("events.log", "actions.log"):
        try:
            sizes[name] = os.path.getsize(os.path.join(WATCH_DIR, name))
        except OSError:
            sizes[name] = 0
    return sizes


def new_lines(sizes):
    lines = []
    for name, source in (("events.log", "event"), ("actions.log", "action")):
        try:
            with open(os.path.join(WATCH_DIR, name)) as log:
                log.seek(sizes.get(name, 0))
                for line in log.read().splitlines():
                    if LOG_LINE.match(line):
                        lines.append((line.partition(" ")[2], source))
        except OSError:
            pass
    return lines


def summary(lines):
    """What a check did, in a few words: "api #215: new PR by lena · api #209: reply from james", or "nothing new"."""
    said = []
    for text, source in lines:
        short = prwatch.describe(text, source)["short"]
        if short not in said:
            said.append(short)
    if not said:
        return "nothing new"
    return " · ".join(said[:3]) + (f" · +{len(said) - 3} more" if len(said) > 3 else "")


def run_check(timeout=150):
    """Starts a check now and waits until it ends. Returns (ok, what it did)."""
    config = prwatch.load()
    if prwatch.off_state(config):
        return False, "The watcher is off: Power on first"
    if not prwatch.agent_loaded(LABEL):
        return False, "The watcher is not running: Power on first"
    if not check_running.acquire(blocking=False):
        return False, "A check is already running"
    try:
        sizes, started = log_sizes(), stamp()
        result = subprocess.run([CTL, "run"], capture_output=True, text=True, timeout=60)
        if result.returncode != 0:
            why = (result.stdout.strip() or result.stderr.strip() or "could not start a check").splitlines()[-1]
            report("background job", "error", f"Check now failed: {why}", result.stderr,
                   "Press Shut down, then Power on, then Check now again. If it fails again: ⚙ Settings → Re-run "
                   "setup → Install.")
            return False, why
        end = time.time() + timeout
        while time.time() < end:
            if prwatch.off_state(config):                 # Shut down meanwhile: the check ends early, or never ends
                return True, "The watcher was shut down during the check"
            health = prwatch.read_health(config)
            if ((health.get("startedAt") or "") >= started and (health.get("finishedAt") or "") >= health["startedAt"]
                    and not health.get("checking")):     # written as a check goes: it ends when it says so
                break
            time.sleep(1)
        else:
            return True, "Check still running: results show up in Recent"
        return True, summary(new_lines(sizes))
    finally:
        check_running.release()


# ---------- update, restart ----------

def restart_after_update():
    """Stops this server and starts the updated one on the same port and token (the page keeps its URL)."""
    port = SERVER.server_address[1]
    RESTART["requested"].set()

    def hand_over():
        time.sleep(0.5)                                   # let the answer reach the page first
        SERVER.shutdown()
        SERVER.server_close()
        phone_stop()                                      # its port too: the new server listens there
        env = dict(os.environ, PR_WATCH_DASH_PORT=str(port), PR_WATCH_DASH_TOKEN=TOKEN)
        with open(os.path.join(WATCH_DIR, "dashboard.out"), "a") as out:
            subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], env=env, stdout=out, stderr=out,
                             stdin=subprocess.DEVNULL, start_new_session=True, cwd=REPO_DIR)
        RESTART["handed_over"].set()

    threading.Thread(target=hand_over, daemon=True).start()


# ---------- reference repos: Settings shows their last fetch, Fetch now fetches them ----------

def fetch_refs():
    """Fetch now: git fetch every reference repo (refs.sync). Returns {ok, message (for the toast), repos}."""
    records = refs.sync(settings_now())
    failed = [record for record in records if record["error"]]
    if failed:
        message = "; ".join(f"{record['name']}: {record['error']}" for record in failed)[:300]
    else:
        message = f"fetched {len(records)} reference repo{'' if len(records) == 1 else 's'}"
    return {"ok": not failed, "message": message, "repos": records}


# ---------- Buy me a coffee ----------

def support_info():
    """{label, method, phone, note} from support.json (tracked; the maintainer's donation details), or None when
    the file is missing, unreadable or says nothing: then the page hides the button."""
    try:
        with open(SUPPORT_FILE, encoding="utf-8") as source:
            raw = json.load(source)
    except (OSError, ValueError):
        return None
    if not isinstance(raw, dict):
        return None
    info = {key: str(raw.get(key) or "").strip()[:200] for key in ("label", "method", "phone", "note")}
    if not (info["method"] or info["phone"]):
        return None
    info["label"] = info["label"] or "Buy me a coffee"
    return info


# ---------- the check interval presets in the header ----------

def every_text(seconds):
    """60 -> "1 min", 3600 -> "1 h", 0 -> "manual"."""
    seconds = int(seconds)
    if not seconds:
        return "manual"
    if seconds % 3600 == 0:
        return f"{seconds // 3600} h"
    return f"{seconds // 60} min" if seconds % 60 == 0 else f"{seconds} s"


def set_after_interval(seconds):
    """The chip's pill, its after-hours part: after_hours_interval in config.json (0: Manual, only Check now checks
    outside the working hours). The watcher reads it at each start: nothing to reload. Returns (ok, message)."""
    if isinstance(seconds, bool) or not isinstance(seconds, int) or seconds not in INTERVAL_PRESETS:
        return False, "not a preset: " + ", ".join(every_text(s) for s in INTERVAL_PRESETS)
    if not config_exists():
        return False, "no config.json yet: run the setup first"
    every = "after hours: " + (f"checking every {every_text(seconds)}" if seconds else "manual, only Check now checks")
    if prwatch.after_hours_every(prwatch.load()) == seconds and "after_hours_interval" in prwatch.read_raw():
        return True, every
    if DRY_RUN:
        return True, f"would be {every} (dry run)"
    raw = prwatch.read_raw()
    raw["after_hours_interval"] = seconds
    prwatch.save_config(raw, by="dashboard: after-hours interval")
    use_settings(prwatch.load())
    return True, every


def set_interval(seconds):
    """A header preset: check_interval in config.json, which the watcher reads at its next start; Manual or back
    rewrites and reloads the LaunchAgent the way a Settings save does it (follow_config; not installed: only the
    config; running another copy: left there). 0 is Manual; an interval picked in Manual also checks at once (Check
    now's flag), unless shut down. Returns (ok, message)."""
    if isinstance(seconds, bool) or not isinstance(seconds, int) or seconds not in INTERVAL_PRESETS:
        return False, "not a preset: " + ", ".join(every_text(s) for s in INTERVAL_PRESETS)
    if not config_exists():
        return False, "no config.json yet: run the setup first"
    old = prwatch.load()
    every = f"checking every {every_text(seconds)}" if seconds else "manual checking"
    installed = os.path.exists(os.path.join(HOME, "Library", "LaunchAgents", old["label"] + ".plist"))
    if old["check_interval"] == seconds:                  # not int(): one written by hand may not be a number
        return True, every
    if DRY_RUN:
        return True, f"would be {every} (dry run)"
    raw = prwatch.read_raw()
    raw["check_interval"] = seconds
    prwatch.save_config(raw, by="dashboard: interval")
    use_settings(prwatch.load())
    if not installed:
        return True, every + " once the watcher is installed"
    off, away = prwatch.off_state(SETTINGS), prwatch.watcher_elsewhere(SETTINGS)
    back = seconds and not prwatch.interval_of(old) and not off and not away   # out of Manual: a check at once
    if back:
        with open(os.path.join(WATCH_DIR, prwatch.CHECK_NOW_FILE), "a"):
            pass
    done = follow_config(old, SETTINGS)
    if any("left there" in line for line in done):
        return True, f"{every} saved here; {done[0]}"
    if off:
        return True, every + " once you power the watcher on"
    return True, every + (", checking now" if back else "")


def set_hours(start, end, on=None):
    """The Working hours switch and fields next to the Automatic review switch: working_hours in config.json, checked
    by the same rule as Settings (on: True / False, or None to keep it). The watcher reads it on its next cycle:
    nothing to reload. Returns (ok, message)."""
    if not config_exists():
        return False, "no config.json yet: run the setup first"
    if DRY_RUN:
        return True, "nothing saved (dry run)"
    return prwatch.set_auto_review_hours(start, end, by="dashboard: working hours", on=on)


# ---------- Settings: setup.validate checks every field (the setup page's too, and the health check) ----------

def readable(host, repo):
    return setup.readable(host, repo)


def follow_config(old, config):
    """The LaunchAgent after a save that changed a setting its plist is made of (PLIST_KEYS), from config `old` to
    `config`. The watcher reads check_interval at each start, so a new interval alone needs no reload. A plist on
    disk that is not the one `config` renders (the label, the state folder, Manual or not changed; or an older
    version wrote it, as update.reapply finds it), or a watcher that is not loaded, is rewritten and reloaded (reload_agent; one that runs another copy is left there). Returns
    what it did."""
    off = prwatch.off_state(old)
    if off and not prwatch.off_state(config):             # a new state folder: the watcher stays off there too
        prwatch.set_off(config, off["since"], off["by"])
    try:
        with open(os.path.join(HOME, "Library", "LaunchAgents", old["label"] + ".plist")) as current:
            same = current.read() == prwatch.render_plist(config)
    except OSError:
        same = False
    if same and (prwatch.agent_loaded(old["label"]) or prwatch.off_state(config)):
        return [f"checking every {every_text(config['check_interval'])}, no reload needed"]
    return reload_agent(old["label"], config)


def reload_agent(old_label, config, move=False):
    """Rewrites the plist for `config` and reloads the LaunchAgent. Returns what it did. A LaunchAgent that runs
    another copy stays there, unless `move` (Run it from here): a setting changed here must not take it."""
    away = None if move else prwatch.watcher_elsewhere(dict(config, label=old_label))
    if away:
        return [prwatch.left_there(away)]
    domain = f"gui/{os.getuid()}"
    agents = os.path.join(HOME, "Library", "LaunchAgents")
    plist = os.path.join(agents, config["label"] + ".plist")
    if DRY_RUN:
        return [f"would rewrite {plist} and reload {config['label']}"]
    prwatch.launchctl("bootout", f"{domain}/{old_label}")
    if old_label != config["label"]:
        try:
            os.remove(os.path.join(agents, old_label + ".plist"))
        except OSError:
            pass
    os.makedirs(agents, exist_ok=True)
    with open(plist + ".tmp", "w") as out:
        out.write(prwatch.render_plist(config))
    os.replace(plist + ".tmp", plist)
    if prwatch.off_state(config):                                       # shut down: it stays off until Power on
        prwatch.launchctl("disable", f"{domain}/{config['label']}")     # also under a new label
        if old_label != config["label"]:
            prwatch.launchctl("enable", f"{domain}/{old_label}")         # no disabled record left for the old one
        return [f"plist rewritten ({config['label']}); the watcher stays off until you power it on"]
    prwatch.launchctl("enable", f"{domain}/{config['label']}")          # a pause of an older version disabled it
    loaded = prwatch.launchctl("bootstrap", domain, plist)
    if loaded.returncode != 0:
        problem = "launchctl bootstrap failed: " + loaded.stderr.strip()[:160]
        report("background job", "critical", f"The watcher is not loaded: {problem}", loaded.stderr,
               "Press Power on. If it fails again: ⚙ Settings → Re-run setup → Install.")
        raise AgentNotLoaded(problem)
    every = int(config["check_interval"])
    return [f"watcher reloaded ({config['label']}, {f'every {every} s' if every else 'manual'})"]


def raise_ask(config, raised):
    """The usage warning more workers (reviews at once) ask first (raised: prwatch.at_once_raised()), or None
    while an OK given before keeps it quiet (1 day, then 1 week, then 4 weeks: prwatch.raise_ok())."""
    if not raised or prwatch.raise_quiet(config):
        return None
    most = sum(dict({queue: prwatch.at_once(config, queue) for queue in prwatch.AT_ONCE_QUEUES},
                    **{queue: new for queue, (_, new) in raised.items()}).values())
    again = prwatch.clock() + prwatch.raise_next_quiet(config)
    return {"title": "More workers?",
            "sub": f"More workers use more of your Claude usage: up to {most} sessions run at the same time.",
            "most": most, "quietUntil": stamp(again)}


def set_at_once(request, by):
    """The Review queue's workers (▲ ▼ on each queue's head): auto_review.at_once[queue] in config.json, 1 to 4. A higher number asks first
    (raise_ask(): the answer has "ask" and nothing is saved) unless the request says OK ("ack"); a lower one never
    asks. It applies at the next start: a pass that runs is never stopped. Returns the answer."""
    queue, number = request.get("queue"), request.get("n")
    if queue not in prwatch.AT_ONCE_QUEUES or isinstance(number, bool) or not isinstance(number, int) \
            or not 1 <= number <= prwatch.AT_ONCE_MOST:
        return {"ok": False, "message": f"which queue and number (1 to {prwatch.AT_ONCE_MOST})?"}
    if not config_exists():
        return {"ok": False, "message": "no config.json yet: run the setup first"}
    if prwatch.config_broken():
        return {"ok": False, "message": f"{prwatch.config_broken()}: Undo last save, or fix it by hand first"}
    config, name = settings_now(), prwatch.AT_ONCE_QUEUES[queue]
    said = f"{name}: {number} worker{'' if number == 1 else 's'}"
    if prwatch.at_once(config, queue) == number:
        return {"ok": True, "message": said}
    raw = prwatch.read_raw()
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    at_once = dict(review.get("at_once") if isinstance(review.get("at_once"), dict) else {}, **{queue: number})
    raised = prwatch.at_once_raised(config, {"at_once": at_once})
    ask = raise_ask(config, raised)
    if ask and request.get("ack") is not True:
        return {"ok": False, "ask": ask, "message": "asks first: more workers use more usage"}
    if DRY_RUN:
        return {"ok": True, "message": f"would be {said} (dry run)"}
    raw["auto_review"] = dict(review, at_once=at_once)
    prwatch.save_config(raw, by=by)
    use_settings(prwatch.load())
    if ask:                                               # OK on the warning: quiet for a while that grows
        prwatch.raise_ok(config)
    cache["at"] = 0.0
    return {"ok": True, "message": said + ("; a review that runs goes on" if not raised else "")}


def apply_config(raw, check_only, request=None, remote=False, by=None):
    broken = prwatch.config_broken()
    if broken and by != "dashboard: Undo last save":     # Settings showed no form of it: a Save would write defaults
        return {"ok": False, "errors": {"_": f"{broken}: Undo last save, or fix it by hand first"}, "config": raw}
    before = None if check_only or by == "dashboard: Undo last save" or not config_exists() else settings_now()
    ask = before and raise_ask(before, prwatch.at_once_raised(before, raw))   # more reviews at once: asks first
    if ask and not (request or {}).get("ack"):
        return {"ok": False, "ask": ask, "errors": {}, "config": raw}
    errors, clean = setup.validate(raw)
    if remote and not errors and config_exists():      # from the phone: what points at other places stays
        now = setup.validate(prwatch.read_raw())[1]
        errors = {key: "change this on the Mac itself" for key in RISKY if clean.get(key) != now.get(key)}
        checks = lambda c: {r["name"]: (r.get("auto_rebase") or {}).get("check") for r in c.get("repos") or []}
        if any(command and command != checks(now).get(name) for name, command in checks(clean).items()):
            errors["repos"] = "an Auto-rebase check runs on the Mac: change it on the Mac itself"
    if errors or check_only:
        return {"ok": not errors, "errors": errors, "config": clean}
    old = SETTINGS
    try:                                                 # only its own switch changes it (phone_switch): a Save from a
        clean["phone_access"] = bool(prwatch.read_raw().get("phone_access"))   # form loaded earlier, or Undo, never
    except (OSError, ValueError, AttributeError):        # lets the phone in again
        clean["phone_access"] = False
    if DRY_RUN:
        return {"ok": True, "errors": {}, "config": clean, "applied": ["dry run: nothing written"]}
    existed = config_exists()
    prwatch.save_config(clean, backup=True, by=by or ("phone: Settings" if remote else "dashboard: Settings"))
    if ask:                                               # OK on the warning: quiet for a while that grows
        prwatch.raise_ok(before)
    use_settings(prwatch.load())
    applied = ["config.json saved" + (" (previous version: config.json.bak)" if existed else "")]
    if existed and os.path.exists(os.path.join(HOME, "Library", "LaunchAgents", old["label"] + ".plist")) \
            and any(SETTINGS[key] != old[key] for key in PLIST_KEYS):
        applied += follow_config(old, SETTINGS)
    if bool(SETTINGS.get("session_list")) != bool(old.get("session_list")):
        applied.append(session_hook(SETTINGS))
    os.makedirs(WATCH_DIR, exist_ok=True)
    save_address()
    cache["at"] = 0.0
    return {"ok": True, "errors": {}, "config": prwatch.read_raw(), "applied": applied}


def session_hook(config):
    """Adds or takes out the one SessionStart hook in ~/.claude/settings.json to follow session_list. Returns what
    it did; a settings file it cannot use is left alone and said in the Errors panel."""
    on = bool(config.get("session_list"))
    status_text, path, backup = setup.merge_hook(remove=not on, config=config)
    if status_text.startswith("failed: "):
        why = status_text[len("failed: "):]
        report("settings", "error", f"Session hook not {'added' if on else 'removed'}: {why}", None,
               "Make ~/.claude/settings.json valid JSON you can write, then switch it again in ⚙ Settings.")
        return f"session hook not changed: {why}"
    return {"added": "session hook added to ~/.claude/settings.json", "removed": "session hook removed from "
            "~/.claude/settings.json"}.get(status_text, "session hook " + status_text) + \
        (f" (backup: {backup})" if backup else "")


def rollback_config(request=None):
    backup = prwatch.config_path() + ".bak"
    if not os.path.exists(backup):
        return {"ok": False, "message": "no previous version to restore"}
    with open(backup) as source:
        previous = json.load(source)
    result = apply_config(previous, check_only=False, request=request, by="dashboard: Undo last save")
    result["message"] = "previous config restored" if result["ok"] else "the previous config no longer validates"
    return result


# ---------- team presets: a team's repos with their switches, in one go ----------

PRESET_REPO_KEYS = ("repo", "name", "auto_review", "evidence")   # "blocker" (the old Stale-main guard): ignored
LOCAL_PRESETS = "presets.json"                      # your own presets and the built-in ones you hid (state folder)
LOCAL_HELP = ("Your own team presets, and the built-in ones you hid: written by the dashboard (Settings, Team "
              "presets). The format of presets/default-presets.json, with each preset's host in it and the evidence "
              "optional; 'hidden' lists the titles of the built-in presets not offered here.")


def preset_checks(preset, local=False):
    """What is wrong with one preset, as (field, text) pairs; none: it can be used. The fields are the manager's:
    "title", "host", "jira_team", "repos", "repos.<i>" (its i-th repo), "hours", "check_interval". A preset of yours
    (local) needs no evidence; a built-in one does. Its host is checked when it has its own."""
    checks = []
    if not str(preset.get("title") or "").strip():
        checks.append(("title", "no title"))
    if "host" in preset and not setup.HOST_OK.match(str(preset["host"] or "")):
        checks.append(("host", "a host name, e.g. github.com"))
    if not isinstance(preset.get("jira_team") or "", str):
        checks.append(("jira_team", "jira_team is not text"))
    repos = preset.get("repos")
    if not isinstance(repos, list) or not repos:
        checks.append(("repos", "no repos"))
        repos = []
    needed = PRESET_REPO_KEYS[:-1] if local else PRESET_REPO_KEYS
    seen, names = set(), set()
    for index, entry in enumerate(repos):
        field = f"repos.{index}"
        if not isinstance(entry, dict) or set(needed) - set(entry):
            checks.append(("repos", "each repo needs " + ", ".join(needed)))
            continue
        repo, name, host = str(entry["repo"]), str(entry["name"]), str(entry.get("host") or "")
        where = ((host or str(preset.get("host") or "")).lower(), repo.lower())
        if not setup.REPO_OK.match(repo):
            checks.append((field, "not owner/name"))
        elif where in seen:
            checks.append((field, "listed twice"))
        if not setup.NAME_OK.match(name) or name in names:
            checks.append((field, "short name must be unique, letters/digits/dashes"))
        if host and not setup.HOST_OK.match(host):
            checks.append((field, "host must be a host name"))
        if not isinstance(entry["auto_review"], bool):
            checks.append((field, "auto_review is true or false"))
        if not local and not str(entry["evidence"]).strip():
            checks.append((field, "no evidence"))
        seen.add(where)
        names.add(name)
    hours = preset.get("hours")
    if hours is not None and not (isinstance(hours, dict) and all(prwatch.hhmm(hours.get(end)) for end in ("from", "to"))):
        checks.append(("hours", f"from and to, {prwatch.HOURS_RULE}"))
    every = preset.get("check_interval")
    if every is not None and (not isinstance(every, int) or setup.broken("check_interval", every)):
        checks.append(("check_interval", setup.RULES["check_interval"]["rule"]))
    if preset.get("groups") is not None or preset.get("rules") is not None:
        _, _, problem = setup.review_rules({"groups": preset.get("groups") or {}, "rules": preset.get("rules") or []})
        if problem or not isinstance(preset.get("rules") or [], list):
            checks.append(("rules", problem[1] if problem else "rules: a list"))
    return checks


def preset_problems(raw, local=False):
    """What is wrong with a presets file, one plain sentence each; none: it can be used. The format (the built-in
    presets/default-presets.json): {"host", "org", "presets": [{"title", "host" (optional: its own), "jira_team"
    (optional), "repos": [{"repo" (owner/name), "name" (short name), "host" (optional: its own), "auto_review",
    "evidence" (why it is the team's); "blocker", of the old Stale-main guard, is ignored}], "hours": {"from",
    "to"} and
    "check_interval" (both optional), "groups": {name: [logins]} and "rules": [{repo, group or author,
    review_level, auto_approve}] (both optional)}], "excluded": {team: why} (optional)}. Keys that start with "_" are notes.
    Your own file (local: <state_dir>/presets.json) has each preset's host instead of the file's, needs no
    evidence, and lists the built-in presets you hid: "hidden": [titles]."""
    if not isinstance(raw, dict):
        return ["not a JSON object"]
    problems = []
    if not local and not setup.HOST_OK.match(str(raw.get("host") or "")):
        problems.append("host: a host name, e.g. github.com")
    hidden = raw.get("hidden", [])
    if local and not (isinstance(hidden, list) and all(isinstance(title, str) for title in hidden)):
        problems.append("hidden: a list of titles")
    presets = raw.get("presets")
    if not isinstance(presets, list):
        return problems + ["presets: a list"]
    titles = set()
    for index, preset in enumerate(presets):
        if not isinstance(preset, dict):
            problems.append(f"preset {index + 1}: not an object")
            continue
        title = str(preset.get("title") or "").strip()
        where = title or f"preset {index + 1}"
        if title and title.lower() in titles:
            problems.append(f"{where}: listed twice")
        titles.add(title.lower())
        for field, text in preset_checks(dict(preset, host=preset.get("host") or "") if local else preset, local):
            if field.startswith("repos."):
                problems.append(f"{where}: {preset['repos'][int(field[6:])]['repo']}: {text}")
            elif field in ("host", "hours", "check_interval", "rules"):
                problems.append(f"{where}: {field}: {text}")
            else:
                problems.append(f"{where}: {text}")
    return problems


def kept_preset(preset, host):
    """A preset of a file that passed preset_problems, as the pages get it: with its host (its own, or the file's)
    and only the keys of the format (evidence "" where a preset of yours has none)."""
    kept = {"title": str(preset["title"]).strip(), "host": preset.get("host") or host,
            "jira_team": preset.get("jira_team") or "", "repos": []}
    for entry in preset["repos"]:
        item = {key: entry.get(key, "") for key in PRESET_REPO_KEYS}
        if entry.get("host"):
            item["host"] = entry["host"]
        kept["repos"].append(item)
    for key in ("hours", "check_interval"):
        if preset.get(key) is not None:
            kept[key] = preset[key]
    for key in ("groups", "rules"):
        if preset.get(key):
            kept[key] = preset[key]
    return kept


def broken_presets(empty, error, detail):
    """A presets file that cannot be used: no presets and what is wrong, for the pages, and a warning in the Errors
    panel (only the team presets are missing; the rest works)."""
    report("team presets", "warning", f"Team presets not shown: {error}", f"{PRESETS_FILE}\n{detail}",
           f"Fix {PRESETS_FILE}: the details list what is wrong. Until then no team presets are offered.")
    return dict(empty, error=error)


def team_presets():
    """The built-in presets: {"host", "org", "presets", "error"}, each preset with its host. No file: no presets and
    no error; a file that is wrong: no presets, and what is wrong (also reported: broken_presets). Nothing ever
    writes that file: the manager keeps its changes in your own (read_local)."""
    empty = {"host": None, "org": None, "presets": [], "error": None}
    try:
        with open(PRESETS_FILE, encoding="utf-8") as source:
            raw = json.load(source)
    except FileNotFoundError:
        return empty
    except (OSError, ValueError) as failure:
        return broken_presets(empty, f"{os.path.basename(PRESETS_FILE)}: not readable ({str(failure)[:120]})",
                              str(failure))
    problems = preset_problems(raw)
    if problems:
        return broken_presets(empty, f"{os.path.basename(PRESETS_FILE)}: " + "; ".join(problems[:3]),
                              "\n".join(problems))
    return {"host": raw["host"], "org": raw.get("org") or "",
            "presets": [kept_preset(preset, raw["host"]) for preset in raw["presets"]], "error": None}


def local_path():
    """Your own presets, in the state folder (the app's: ~/Library/Application Support/PR Watch/state): an update
    never touches it (it is outside this checkout, so git never counts it as a local change either; the app's update
    swaps only the app), and an uninstall keeps it unless --purge. The app's Import keeps the checkout's state
    folder, so the checkout's presets are the app's (setup_import); both copies' servers write it under one lock."""
    return os.path.join(WATCH_DIR, LOCAL_PRESETS)


def read_local():
    """Your presets file: {"presets", "hidden", "error"}. No file: none, and no error; a file that is wrong: none,
    what is wrong, and the whole list of it ("detail"), which presets_answer reports."""
    empty = {"presets": [], "hidden": [], "error": None}
    try:
        with open(local_path(), encoding="utf-8") as source:
            raw = json.load(source)
    except FileNotFoundError:
        return empty
    except (OSError, ValueError) as failure:
        return dict(empty, error=f"{LOCAL_PRESETS}: not readable ({str(failure)[:120]})", detail=str(failure))
    problems = preset_problems(raw, local=True)
    if problems:
        return dict(empty, error=f"{LOCAL_PRESETS}: " + "; ".join(problems[:3]), detail="\n".join(problems))
    return {"presets": [kept_preset(preset, None) for preset in raw["presets"]],
            "hidden": list(raw.get("hidden") or []), "error": None}


def presets_answer():
    """GET /api/presets, and what each change answers with: {"host" and "org" (the built-in file's), "presets"
    (yours first, then the built-in ones you did not hide, each with "builtIn"), "hidden" (the titles of the
    built-in ones you hid), "error" (what is wrong with the built-in file), "local": {"path", "error"} (your
    file)}. A built-in preset with the title of one of yours is left out: yours wins. A file that is wrong is
    reported, and the other one still works."""
    built, local = team_presets(), read_local()
    if local["error"]:
        report("team presets", "warning", f"Your team presets not shown: {local['error']}",
               f"{local_path()}\n{local['detail']}",
               f"Fix {local_path()}, or change a preset in ⚙ Settings → Team presets…: the file is then kept as "
               f"{LOCAL_PRESETS}.broken and a new one started.")
    hidden = {title.lower() for title in local["hidden"]}
    mine = [dict(preset, builtIn=False) for preset in local["presets"]]
    left_out = hidden | {preset["title"].lower() for preset in mine}
    return {"host": built["host"], "org": built["org"],
            "presets": mine + [dict(preset, builtIn=True) for preset in built["presets"]
                               if preset["title"].lower() not in left_out],
            "hidden": [preset["title"] for preset in built["presets"] if preset["title"].lower() in hidden],
            "error": built["error"], "local": {"path": local_path(), "error": local["error"]}}


def window_text(hours):
    if hours.get("on") is False:
        return "off (always)"
    return "all day" if hours["from"] == hours["to"] else f"{hours['from']}–{hours['to']}"


def apply_preset(config, preset):
    """`config` (as config.json holds it: the Settings form, or the setup page's answers) with a team preset merged
    in, and what that changes: (merged, changes). Its repos are added, or take the preset's switches where they are
    watched already; a repo the preset does not list stays, and is only named: nothing is removed. A new repo keeps
    its short name unless another repo has it ("-2" then). The preset's host becomes the default host only while no
    repo is watched yet; its hours and check interval replace yours; its Jira team fills an empty one.
    changes: {"added": [{repo, name, host (its own, or None), auto_review, evidence}], "changed": [{repo,
    name, what, evidence}], "same": [names], "kept": [names], "settings": [{what, from, to}]}; nothing is written."""
    merged = json.loads(json.dumps(config))
    repos = merged["repos"] = [entry for entry in merged.get("repos") or [] if isinstance(entry, dict)]
    host, settings = str(merged.get("github_host") or prwatch.DEFAULTS["github_host"]), []
    if not repos and host.lower() != preset["host"].lower():
        settings.append({"what": "GitHub host", "from": host, "to": preset["host"]})
        merged["github_host"] = host = preset["host"]

    def where(entry):
        return (str(entry.get("host") or host).lower(), str(entry.get("repo") or "").lower())
    watched = {where(entry): entry for entry in repos}
    taken = {str(entry.get("name") or str(entry.get("repo") or "").split("/")[-1]) for entry in repos}
    listed, added, changed, same = set(), [], [], []
    for item in preset["repos"]:
        home = item.get("host") or preset["host"]           # a repo on another host than the preset's names its own
        key = (home.lower(), item["repo"].lower())
        listed.add(key)
        entry = watched.get(key)
        if entry is None:
            name, count = item["name"], 2
            while name in taken:
                name, count = f"{item['name']}-{count}", count + 1
            taken.add(name)
            entry = {"repo": item["repo"], "name": name}
            if not item["auto_review"]:
                entry["auto_review"] = False
            if home.lower() != host.lower():
                entry["host"] = home
            repos.append(entry)
            added.append(dict(item, name=name, host=entry.get("host")))
            continue
        name, what = entry.get("name") or item["repo"].split("/")[-1], []
        if (entry.get("auto_review") is not False) != item["auto_review"]:
            what.append(f"automatic review {'off → on' if item['auto_review'] else 'on → off'}")
            if item["auto_review"]:
                entry.pop("auto_review", None)
            else:
                entry["auto_review"] = False
        if what:
            changed.append({"repo": item["repo"], "name": name, "what": what, "evidence": item["evidence"]})
        else:
            same.append(name)
    kept = [entry.get("name") or str(entry.get("repo") or "").split("/")[-1] for entry in repos
            if where(entry) not in listed]
    if preset.get("hours"):                              # a team's hours: on, with its times
        before = prwatch.working_hours(merged)
        before = {end: before[end] for end in ("on", "from", "to")}
        after = dict({end: prwatch.hhmm(preset["hours"][end]) for end in ("from", "to")}, on=True)
        if before != after:
            settings.append({"what": "Working hours", "from": window_text(before), "to": window_text(after)})
            merged["working_hours"] = after
            if isinstance(merged.get("auto_review"), dict):   # the key before them goes
                merged["auto_review"] = {key: value for key, value in merged["auto_review"].items() if key != "hours"}
    if preset.get("check_interval") is not None:
        before = merged.get("check_interval")
        before = prwatch.DEFAULTS["check_interval"] if before in (None, "") else before
        if before != preset["check_interval"]:
            try:
                said = every_text(before)
            except (TypeError, ValueError):
                said = str(before)
            settings.append({"what": "Check PRs every", "from": said, "to": every_text(preset["check_interval"])})
            merged["check_interval"] = preset["check_interval"]
    if preset.get("jira_team") and not str(merged.get("jira_team") or "").strip():
        settings.append({"what": "Jira team", "from": "none", "to": preset["jira_team"]})
        merged["jira_team"] = preset["jira_team"]
    settings += preset_rules(merged, preset)
    return merged, {"added": added, "changed": changed, "same": same, "kept": kept, "settings": settings}


def rule_text(rule):
    """What a rule sets, for the preview: "Full review, manual approve"."""
    parts = [prwatch.LEVEL_NAMES[rule["review_level"]]] if rule.get("review_level") in prwatch.LEVEL_NAMES else []
    if isinstance(rule.get("auto_approve"), bool):
        parts.append("auto approve" if rule["auto_approve"] else "manual approve")
    if isinstance(rule.get("suggest_conflicts"), bool):
        parts.append("suggest conflict fixes" if rule["suggest_conflicts"] else "no conflict fixes")
    return ", ".join(parts) or "nothing"


def preset_rules(merged, preset):
    """A preset's groups and rules into `merged` (in place), adding only: a group gets the preset's logins it lacks;
    a rule on the same repo and author takes the preset's settings, another is added. [{what, from, to}]."""
    said = []
    groups = merged["groups"] = dict(merged.get("groups") if isinstance(merged.get("groups"), dict) else {})
    for name, logins in (preset.get("groups") or {}).items():
        have = list(groups.get(name) or [])
        new = [login for login in logins if login.lower() not in {known.lower() for known in have}]
        if new:
            said.append({"what": f"Group {name}", "from": ", ".join(have) or "none", "to": ", ".join(have + new)})
            groups[name] = have + new
    rules = merged["rules"] = [rule for rule in merged.get("rules") or [] if isinstance(rule, dict)]

    def match(rule):
        return tuple(str(rule.get(key) or "").strip().lower() for key in ("repo", "author", "group"))
    for item in preset.get("rules") or []:
        where = " · ".join(part for part in (item.get("repo", "").split("/")[-1], item.get("group") or item.get("author"))
                           if part)
        found = next((rule for rule in rules if match(rule) == match(item)), None)
        if found is None:
            rules.append(dict(item))
            said.append({"what": f"Rule {where}", "from": "none", "to": rule_text(item)})
        elif any(found.get(key) != item.get(key) for key in prwatch.RULE_KEYS if key in item):
            before = rule_text(found)
            found.update({key: item[key] for key in prwatch.RULE_KEYS if key in item})
            said.append({"what": f"Rule {where}", "from": before, "to": rule_text(found)})
    if not groups:
        merged.pop("groups")
    if not rules:
        merged.pop("rules")
    return said


def missing_preset(title, what):
    """A preset the page names that is not there (any more): the page may be older than the files. Reported."""
    message = f"no team preset called {title or '(none)'}"
    report("team presets", "warning", f"{what}: {message}", None,
           "Reload the page: the presets may have changed since it opened.")
    return {"ok": False, "message": message}


def preview_preset(request):
    """POST /api/presets/preview: {"title", "config"} -> {ok, title, config (merged), changes}. The page shows the
    changes and saves the merged config its normal way (Install, or Settings' Save): nothing is written here."""
    title = str(request.get("title") or "").strip()
    found = presets_answer()
    preset = next((p for p in found["presets"] if p["title"].lower() == title.lower()), None)
    if preset is None and found["error"]:                 # a wrong built-in file: team_presets has reported it
        return {"ok": False, "message": found["error"]}
    if preset is None:
        return missing_preset(title, "Preset preview failed")
    config = request.get("config")
    if not isinstance(config, dict):
        config = prwatch.read_raw() if config_exists() else {}
    merged, changes = apply_preset(config, preset)
    return {"ok": True, "title": preset["title"], "config": merged, "changes": changes}


# ---------- team presets of your own: the manager in Settings (Team presets…) ----------

def change_local(change):
    """change(local) on your presets file ({"presets", "hidden"}), under its lock: changes from two tabs at once are
    both kept (a save over a preset another tab changed is refused: save_preset). What change returns is the answer;
    only an answer with "ok" writes the file back, whole (a temp file put in place), and its "activity" (what it
    did, in words) goes to settings.log: the Activity panel. A file that could not be read is then kept as
    presets.json.broken and a new one started, and the answer says so."""
    os.makedirs(WATCH_DIR, exist_ok=True)
    path = local_path()
    with open(path + ".lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        found = read_local()
        mine = {"presets": [] if found["error"] else found["presets"],
                "hidden": [] if found["error"] else found["hidden"]}
        answer = change(mine)
        if not answer["ok"]:
            return answer
        line = answer.pop("activity", None)
        if DRY_RUN:
            return dict(answer, message=answer["message"] + " (dry run: nothing written)")
        if found["error"]:
            os.replace(path, path + ".broken")
            answer["message"] += f". {LOCAL_PRESETS} could not be read: kept as {LOCAL_PRESETS}.broken"
        with open(path + ".tmp", "w", encoding="utf-8") as out:
            json.dump({"_help": LOCAL_HELP, **mine}, out, indent=2, ensure_ascii=False)
            out.write("\n")
        os.replace(path + ".tmp", path)
        if line:
            log_setting(line)
        return answer


def preset_from_form(raw, host):
    """The manager's form as a preset, tidied the way Settings tidies a config: text trimmed, an empty short name is
    the repo's own, an empty host is `host` (your default host), a repo's own host kept only where it differs;
    hours or a check interval left empty are left out (applying it then keeps yours)."""
    raw = raw if isinstance(raw, dict) else {}

    def text(value):
        return str(value if value is not None else "").strip()
    preset = {"title": text(raw.get("title")), "host": text(raw.get("host")) or host,
              "jira_team": text(raw.get("jira_team")), "repos": []}
    for entry in raw.get("repos") if isinstance(raw.get("repos"), list) else []:
        entry = entry if isinstance(entry, dict) else {}
        repo, own = text(entry.get("repo")), text(entry.get("host"))
        item = {"repo": repo, "name": text(entry.get("name")) or repo.split("/")[-1],
                "auto_review": entry.get("auto_review") is not False,
                "evidence": text(entry.get("evidence"))}
        if own and own.lower() != preset["host"].lower():
            item["host"] = own
        preset["repos"].append(item)
    hours = raw.get("hours") if isinstance(raw.get("hours"), dict) else {}
    ends = {end: text(hours.get(end)) for end in ("from", "to")}
    if any(ends.values()):
        preset["hours"] = {end: prwatch.hhmm(value) or value for end, value in ends.items()}
    every = text(raw.get("check_interval"))
    if every:
        preset["check_interval"] = int(every) if every.isdigit() else every
    for key in ("groups", "rules"):                       # carried as they came: the manager does not edit them
        if raw.get(key):
            preset[key] = raw[key]
    return preset


def save_preset(request):
    """POST /api/presets/save {"title": the preset of yours it replaces ("" for a new one), "base": that preset as
    the page loaded it, "preset": the manager's form}: checked like Settings checks a config, by its shape (applying
    it goes through Settings' Save, which asks GitHub). Its title is its own: no other preset of yours has it, and
    no built-in one unless it is the one it replaces (yours wins over a built-in one a release brought later). A
    built-in preset never changes: Duplicate makes one of yours from it. The one it replaces changed since the page
    loaded it ("conflict": "changed"; without "base" it is saved over), or is gone ("conflict": "gone"): another tab
    did that, and nothing is written. Answers {ok, errors {field: text}, message} and the presets."""
    preset = preset_from_form(request.get("preset"), settings_now()["github_host"])
    was, base = str(request.get("title") or "").strip(), request.get("base")
    base = {key: value for key, value in base.items() if key != "builtIn"} if isinstance(base, dict) else None
    errors = {}
    for field, text in preset_checks(preset, local=True):
        errors.setdefault(field, text)
    built = {found["title"].lower() for found in team_presets()["presets"]}

    def change(local):
        titles = [mine["title"].lower() for mine in local["presets"]]
        if was and was.lower() not in titles:
            return dict(missing_preset(was, "Preset not saved"), conflict="gone")
        if was and base is not None and local["presets"][titles.index(was.lower())] != base:
            return {"ok": False, "conflict": "changed", "message": f"{was} changed in another tab since you opened it"}
        title = preset["title"].lower()
        if title in built and title != was.lower():
            errors.setdefault("title", "a built-in preset has this title")
        elif title != was.lower() and title in titles:
            errors.setdefault("title", "another preset of yours has this title")
        if errors:
            return {"ok": False, "errors": errors, "message": "Some fields need a fix."}
        if was:
            local["presets"][titles.index(was.lower())] = preset
        else:
            local["presets"].append(preset)
        return {"ok": True, "errors": {}, "message": f"Saved {preset['title']}",
                "activity": f"team preset saved: {preset['title']}"}
    answer = change_local(change)
    return dict(presets_answer(), **answer)


def delete_preset(request):
    """POST /api/presets/delete {"title"}: a preset of yours is deleted; a built-in one is only hidden here
    (presets/default-presets.json is never written): Restore built-ins brings it back."""
    title = str(request.get("title") or "").strip()
    built = [found["title"] for found in team_presets()["presets"]]

    def change(local):
        titles = [mine["title"].lower() for mine in local["presets"]]
        if title.lower() in titles:
            gone = local["presets"].pop(titles.index(title.lower()))
            return {"ok": True, "message": f"Deleted {gone['title']}",
                    "activity": f"team preset deleted: {gone['title']}"}
        name = next((found for found in built if found.lower() == title.lower()), None)
        if name is None:
            return missing_preset(title, "Preset not deleted")
        answer = {"ok": True, "message": f"Hid {name}: Restore built-ins brings it back"}
        if name.lower() not in {hidden.lower() for hidden in local["hidden"]}:
            local["hidden"].append(name)
            answer["activity"] = f"team preset hidden: {name}"
        return answer
    answer = change_local(change)
    return dict(presets_answer(), **answer)


def restore_presets(request):
    """POST /api/presets/restore: the built-in presets you hid are offered again."""
    built = [found["title"] for found in team_presets()["presets"]]

    def change(local):
        hidden = {title.lower() for title in local["hidden"]}
        back = [title for title in built if title.lower() in hidden]
        local["hidden"] = []
        if not back:
            return {"ok": True, "message": "No built-in preset was hidden"}
        return {"ok": True, "message": "Back: " + ", ".join(back),
                "activity": "team presets shown again: " + ", ".join(back)}
    answer = change_local(change)
    return dict(presets_answer(), **answer)


PRESET_CHANGES = {"/api/presets/save": save_preset, "/api/presets/delete": delete_preset,
                  "/api/presets/restore": restore_presets}


# ---------- setup wizard ----------

SETUP = {"logins": {}, "job": None}
BREW = {"brew-gh": ["gh"], "brew-notifier": ["terminal-notifier"], "brew-claude": ["--cask", "claude-code"],
        "brew-tmux": ["tmux"]}                          # the setup's Fix buttons


def setup_state():
    raw = None
    if config_exists():
        try:
            raw = prwatch.read_raw()
        except (OSError, ValueError):
            raw = None
    config = settings_now()
    email, token, mode = setup.jira_saved()
    return {"configured": config_exists(), "config": prwatch.hours_moved(raw), "checks": setup.checks(raw),
            "defaults": dict(prwatch.DEFAULTS, auto_review=prwatch.AUTO_DEFAULTS, errors=prwatch.ERRORS_DEFAULTS),
            "rules": setup.RULES, "hosts": setup.gh_hosts(), "repoDir": REPO_DIR, "home": HOME, "configPath": prwatch.config_path(),
            "installed": os.path.exists(PLIST), "label": config["label"], "stateDir": config["state_dir"],
            "jira": {"site": (raw or {}).get("jira_site") or "", "email": email, "hasToken": bool(token),
                     "mode": mode},
            "skills": setup.skills_state(),
            # an older version's hook in a repo's folder: "Show waiting PRs when you start Claude" starts on
            "oldHooks": raw is not None and "session_list" not in raw and setup.old_hooks(config),
            "brew": bool(setup.which("brew")), "dryRun": DRY_RUN, "support": support_info(), "app": bool(prwatch.APP),
            "watcherElsewhere": prwatch.watcher_elsewhere(config),
            "importFrom": prwatch.other_install() if prwatch.APP and not config_exists() else None}


def setup_import():
    """The desktop app's first setup, next to a copy that runs now (a git checkout): its config.json becomes the
    app's, with the same state folder, so the review marks, the logs, the error records and your own team presets
    (presets.json) go on. The Install step then moves the watcher to the app. A failure also goes to the Errors
    panel; nothing is imported then."""
    job = prwatch.other_install() if prwatch.APP and not config_exists() else None
    if not job:
        if prwatch.APP and not config_exists():          # the copy the page offered stopped, or moved, meanwhile
            report("setup", "warning", "Import found no other copy of PR watch that runs", None,
                   "Press Check again on the setup page: Import shows again when that copy runs. Or answer the "
                   "next steps yourself.")
        return {"ok": False, "message": "nothing to import: this copy has its settings, or no other copy runs"}
    try:
        with open(job["config"]) as source:
            raw = json.load(source)
        if not isinstance(raw, dict):
            raise ValueError("not a JSON object")
    except (OSError, ValueError) as failure:
        report("setup", "error", f"Import failed: {job['config']} could not be read: {failure}",
               traceback.format_exc(), f"Nothing was imported. Save ⚙ Settings once in the dashboard of "
                                       f"{job['where']}, then press Import again; or answer the next steps yourself.")
        return {"ok": False, "message": f"not imported: {job['config']} could not be read ({str(failure)[:160]})"}
    if not raw.get("state_dir") and job["stateDir"]:
        raw["state_dir"] = job["stateDir"]
    if DRY_RUN:
        return {"ok": True, "message": f"would import {job['config']}"}
    try:
        prwatch.save_config(raw, by="dashboard: settings imported")
    except OSError as failure:
        report("setup", "error", f"Import failed: {prwatch.config_path()} could not be written: {failure}",
               traceback.format_exc(), f"Nothing was imported. Check that you can write "
                                       f"{os.path.dirname(prwatch.config_path())}, then press Import again.")
        return {"ok": False, "message": f"not imported: {str(failure)[:200]}"}
    use_settings(prwatch.load())
    os.makedirs(WATCH_DIR, exist_ok=True)
    save_address()
    log_setting(f"settings imported from {job['where']}")
    return {"ok": True, "message": f"imported the settings of {job['where']}"}


def setup_fix(action):
    """Runs one safe fix the check list offers. Returns {ok, message, [login state]}."""
    brew = setup.which("brew")
    if action in BREW:
        if not brew:
            return {"ok": False, "message": "Homebrew is not installed: https://brew.sh"}
        command = [brew, "install", *BREW[action]]
        if DRY_RUN:
            return {"ok": True, "message": f"would run: brew install {' '.join(BREW[action])}"}
        done = subprocess.run(command, capture_output=True, text=True, timeout=900)
        return {"ok": done.returncode == 0, "message": (done.stdout + done.stderr).strip().splitlines()[-1:][0]
                if (done.stdout + done.stderr).strip() else " ".join(command[1:])}
    if action == "xcode":
        subprocess.run(["xcode-select", "--install"], capture_output=True)
        return {"ok": True, "message": "Follow the macOS dialog, then press Check again."}
    if action.startswith("login:") or action.startswith("scopes:"):
        kind, _, host = action.partition(":")
        if not setup.HOST_OK.match(host):
            return {"ok": False, "message": "not a host name"}
        current = SETUP["logins"].get(host)
        if current is None or current.done:
            SETUP["logins"][host] = setup.DeviceLogin(host, refresh=kind == "scopes")
        for _ in range(40):                               # the code shows up within a few seconds
            state = SETUP["logins"][host].state()
            if state["code"] or state["done"]:
                break
            time.sleep(0.25)
        return dict({"ok": True, "message": "Enter the code on the page that opens"}, login=SETUP["logins"][host].state())
    return {"ok": False, "message": "no automatic fix for this one: copy the command"}


def setup_login(host):
    flow = SETUP["logins"].get(host)
    state = flow.state() if flow else {"host": host, "done": True, "ok": False}
    login, _ = setup.login_of(host)
    state["login"] = login
    return state


def install_job(options, config_file, first_lines=()):
    """Runs install.sh in the background, keeping its lines for the progress list (after `first_lines`:
    what the setup did itself before, e.g. "released web #77")."""
    command = [os.path.join(REPO_DIR, "install.sh")]
    if DRY_RUN:
        command.append("--dry-run")
    if options.get("skills"):
        command.append("--skills")
    job = {"lines": list(first_lines), "done": False, "ok": False, "command": " ".join(command[1:])}
    SETUP["job"] = job

    def work():
        env = dict(os.environ, PR_WATCH_CONFIG=config_file, PR_WATCH_NONINTERACTIVE="1")
        proc = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env,
                                stdin=subprocess.DEVNULL, cwd=REPO_DIR)
        for line in proc.stdout:
            if line.strip():
                job["lines"].append(line.rstrip()[:300])
        proc.wait()
        job["ok"], job["done"] = proc.returncode == 0, True
        use_settings(settings_now())
        cache["at"] = 0.0
        if not job["ok"]:
            report("setup", "error", "Install failed: " + (job["lines"][-1] if job["lines"] else "no output"),
                   "\n".join(job["lines"][-60:]), "The setup page lists each step: fix the one that failed, "
                   "then press Install again.")

    threading.Thread(target=work, daemon=True).start()
    return job


def setup_install(request):
    """Saves the wizard's config (validated like Settings), Jira, then runs install.sh."""
    job = SETUP.get("job")
    if job and not job["done"]:
        return {"ok": False, "message": "the install is already running"}
    raw = request.get("config") or {}
    errors, clean = setup.validate(raw)
    if clean.get("session_list"):                         # a settings file it cannot use stops here, before anything
        status_text = setup.merge_hook(dry=True)[0]
        if status_text.startswith("failed: "):
            errors["session_list"] = status_text[len("failed: "):]
    if errors:
        return {"ok": False, "errors": errors, "message": "Some answers need a fix."}
    try:                                                  # only its own switch changes it (phone_switch)
        clean["phone_access"] = bool(prwatch.read_raw().get("phone_access")) if config_exists() else False
    except (OSError, ValueError, AttributeError):
        clean["phone_access"] = False
    jira = request.get("jira") or {}
    if DRY_RUN:                                           # a dry run installs from a copy, and changes nothing
        target = os.path.join(WATCH_DIR, "config.dry-run.json")
        os.makedirs(WATCH_DIR, exist_ok=True)
        prwatch.write_json(target, clean)
    else:
        target = prwatch.config_path()
        prwatch.save_config(clean, backup=config_exists(), by="setup page: Install")
        use_settings(prwatch.load())
        os.makedirs(WATCH_DIR, exist_ok=True)
        save_address()
        if jira.get("email") and jira.get("token"):
            setup.jira_write(jira["email"].strip(), jira["token"].strip())
    install_job({"skills": request.get("skills")}, target)
    return {"ok": True, "message": "installing"}


def setup_rules():
    """Settings' "Add them for me": the permission rules it shows (this install's paths) into permissions.allow in
    ~/.claude/settings.json, after a backup into <state_dir>/backups/. Returns
    {ok, status, added, present, path, backup, message}; a file it cannot use is left alone, and said in the
    Errors panel too."""
    rules = list(dict.fromkeys(rule[1:-1] for rule in setup.rules(settings_now())))   # no quotes
    status_text, path, backup, added = setup.merge_rules(rules, dry=DRY_RUN)

    def short(where):                                     # as the page says it: ~/.claude/settings.json
        return "~" + where[len(HOME):] if where and where.startswith(HOME + "/") else where
    if status_text.startswith("failed: "):
        why = status_text[len("failed: "):]
        report("setup", "error", f"Permission rules not added: {why}", None,
               f"Nothing was changed. Make {short(path)} valid JSON you can write (or move it away), then press Add "
               "them for me again.")
        return {"ok": False, "status": status_text, "path": short(path), "message": f"Not added: {why}"}
    return {"ok": True, "status": status_text, "added": added, "present": [rule for rule in rules if rule not in added],
            "path": short(path), "backup": short(backup)}


def setup_uninstall(purge=False, in_app=False):
    """Runs uninstall.sh. It stops every other dashboard of this install (and the app, unless in_app: the page runs in it, and it
    quits once the page showed the result); this one stops a moment after it answered: nothing of pr-watch keeps
    running. "left": what uninstall.sh found still running, with why."""
    command = [os.path.join(REPO_DIR, "uninstall.sh")] + (["--dry-run"] if DRY_RUN else []) \
        + (["--purge"] if purge else []) + (["--leave-app"] if in_app else [])
    done = subprocess.run(command, capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL,
                          env=dict(os.environ, PR_WATCH_CONFIG=prwatch.config_path(),
                                   PR_WATCH_UNINSTALL_BY=str(os.getpid())))
    raw = [line for line in (done.stdout + done.stderr).splitlines() if line.strip()]
    lines = [line.strip() for line in raw]
    if done.returncode != 0:
        report("setup", "error", "Uninstall failed: " + (lines[-1] if lines else "no output"), "\n".join(lines[-60:]))
        return {"ok": False, "lines": lines}
    left, still = [], False
    for line in raw:
        still = still or line == "Still running:"
        if still and line.startswith("  "):
            left.append(line.strip())
    if not DRY_RUN and SERVER is not None:              # the answer goes out first, then this server stops
        PURGED["done"] = purge
        threading.Timer(1.0, SERVER.shutdown).start()
    return {"ok": True, "lines": lines, "left": left, "nothingLeft": not left and not DRY_RUN}


# ---------- the Errors panel ----------

def errors_answer(message=None):
    """errors.log for the panel: newest first, each with its text for Copy details, and the badge's summary."""
    records = [dict(record, text=prwatch.error_text(record)) for record in reversed(prwatch.read_errors(WATCH_DIR))]
    return {"ok": True, "message": message, "errors": records, "summary": prwatch.errors_summary(WATCH_DIR),
            "path": prwatch.errors_path(WATCH_DIR)}


def logs_folder():
    """(ok, message): the state folder, where every log is, opened in Finder on this Mac."""
    result = prwatch.outside(["open", WATCH_DIR], timeout=30)
    if result.returncode == 0:
        return True, f"Logs folder open in Finder: {WATCH_DIR}"
    return False, f"Finder did not open: {prwatch.one_line(result.stderr or result.stdout, 200)}"


def support_bundle(remote=False):
    """(ok, message): a support bundle (prwatch.support_bundle: the logs, errors and state, tokens blanked out) in
    <state_dir>/support/, shown in Finder; from the phone it is made on the Mac and only named."""
    try:
        path = prwatch.support_bundle(settings_now(), about=dict(
            {key: value for key, value in update_info().items() if key in ("version", "kind", "error")},
            dashboard=f"http://127.0.0.1:{SERVER.server_address[1]}" if SERVER else None))
    except Exception as failure:
        report("dashboard", "error", f"Support bundle not made: {failure}", traceback.format_exc())
        return False, f"Support bundle not made: {prwatch.one_line(failure, 200)}"
    name = os.path.basename(path)
    if not remote:
        prwatch.outside(["open", "-R", path], timeout=30)
    return True, (f"Support bundle saved on the Mac: {name}" + ("" if remote else ", shown in Finder")
                  + ". It has the logs and errors, tokens blanked out: attach it to a bug report.")


def acknowledge(request):
    ids = request.get("ids")
    if not request.get("all") and not (isinstance(ids, list) and all(isinstance(i, str) for i in ids)):
        return {"ok": False, "message": "send {\"ids\": [...]} or {\"all\": true}"}
    done = prwatch.acknowledge(WATCH_DIR, None if request.get("all") else set(ids))
    return errors_answer(f"Acknowledged {done} error{'' if done == 1 else 's'}" if done else "Nothing to acknowledge")


# ---------- health: the Errors panel's Health section, and the same check every 5 min ----------

HEALTH_EVERY = float(os.environ.get("PR_WATCH_HEALTH_EVERY") or 300)   # seconds; the tests make it short


CONFIG_SAID = {"broken": "?", "lock": threading.Lock()}   # what was last said of config.json ("?": nothing yet)


def settings_now():
    """config.json as it is now; while it does not read (a typo by hand), the settings this dashboard runs with (its
    label and state folder): the page still loads and says what is wrong (configProblem), the health check still
    sees the watcher, and the Config line is reported at once, critical, closed the moment it reads again."""
    for again in (True, False):
        try:
            config = prwatch.load(allow_missing=True)
            break
        except Exception:
            if again and CONFIG_SAID["broken"] in (None, "?"):
                time.sleep(0.5)                          # an editor that rewrites it in place: read again first
                continue
            config_said(prwatch.config_broken() or "config.json cannot be read")
            return SETTINGS
    config_said(None)
    return config


def config_said(broken):
    """The Config line in errors.log, once per change: a broken config.json is a critical record (and a
    notification) the moment the dashboard meets it, not at the next health check; a fixed one closes it."""
    with CONFIG_SAID["lock"]:
        if broken == CONFIG_SAID["broken"]:
            return
        CONFIG_SAID["broken"] = broken
        try:
            if broken is None:                           # it reads: only the record of a file that did not closes
                prwatch.recovered("health", "Config: config.json", state_dir=WATCH_DIR, repo="config", prefix=True)
                return
            setup.health_report([setup.config_line()], WATCH_DIR)
        except Exception as failure:
            report("dashboard", "error", f"The Config line was not recorded: {failure}", traceback.format_exc())


def config_problem():
    """For the page's red line: what is wrong with config.json, while it does not read; else None."""
    broken = CONFIG_SAID["broken"]
    if broken in (None, "?"):
        return None
    return {"text": broken, "path": prwatch.config_path(), "hasBackup": os.path.exists(prwatch.config_path() + ".bak")}


def health_answer(fresh=False):
    """The health check's lines (setup.health), its problems recorded in errors.log; a review timer missing while
    review sessions are open is started again first."""
    if not config_exists():
        return {"ok": True, "checks": [], "at": stamp()}
    config = settings_now()
    try:
        background.revive_timer(config)                  # a review timer that died: started again, and said
    except Exception as failure:
        report(background.SOURCE, "warning", f"The review timer could not be checked: {failure}", traceback.format_exc())
    lines = setup.health(config, fresh=fresh)
    setup.health_report(lines, WATCH_DIR)
    return {"ok": True, "checks": lines, "at": stamp()}


def health_loop(turn=HEALTH_EVERY):
    """The health check every 5 minutes (PR_WATCH_HEALTH_EVERY) while the dashboard runs, so a watcher that stopped
    reaches the Errors panel (and, critical, a notification) with nobody looking. The turn after the Mac slept is
    skipped: launchd starts the check it missed when the Mac wakes, and a late check then is no problem."""
    previous = time.time()
    while True:
        time.sleep(turn)
        now = time.time()
        slept, previous = now - previous > turn + 60, now
        if slept:
            continue
        try:
            health_answer()
        except Exception as failure:
            report("dashboard", "error", f"Health check failed: {failure}", traceback.format_exc())


# ---------- Activity: what pr-watch did under your name ----------

ACTIVITY_PER_PAGE = 20


def review_passes(config, urls):
    """The review passes as items: the last one marked done on each PR (<state_dir>/review/<name>.json) and the ones
    running now (claims)."""
    items = []
    for name, url in urls.items():
        try:
            with open(os.path.join(WATCH_DIR, "review", f"{name}.json")) as saved:
                marks = json.load(saved)
        except (OSError, ValueError):
            continue
        for number, mark in (marks.items() if isinstance(marks, dict) else []):
            if isinstance(mark, dict) and mark.get("at") and str(number).isdigit():
                items.append({"at": mark["at"], "kind": "review", "repo": name, "number": int(number),
                              "text": f"{name} #{number} review pass done at {str(mark.get('head') or '')[:7]}",
                              "url": f"{url}/pull/{number}"})
    for (name, number), claim in prwatch.live_claims(config).items():
        if name in urls:
            items.append({"at": claim["at"], "kind": "review", "repo": name, "number": number,
                          "text": f"{name} #{number} review pass running (session {str(claim.get('session'))[:8]})",
                          "url": f"{urls[name]}/pull/{number}"})
    return items


def activity(kind="", repo="", page="1"):
    """Everything pr-watch did under your name, newest first: each line of actions.log and settings.log that is
    such an action (prwatch.activity) and the review passes, filtered by kind and repo, one page of
    ACTIVITY_PER_PAGE. Returns {items, page, pages, total, kinds {kind: count}, repos [names], path (the folder)}."""
    config = settings_now()
    urls = {repo_entry["name"]: f"https://{repo_entry['host']}/{repo_entry['repo']}" for repo_entry in config["repos"]}
    items = []
    for name in ("actions.log", prwatch.SETTINGS_LOG):
        try:
            with open(os.path.join(WATCH_DIR, name), errors="replace") as log:
                for line in log:
                    if not LOG_LINE.match(line):
                        continue
                    at, _, text = line.rstrip("\n").partition(" ")
                    done = prwatch.activity(text)
                    if done:
                        url = done["link"] or (f"{urls[done['name']]}/pull/{done['number']}" if done["name"] in urls
                                               else None)
                        items.append({"at": at, "kind": done["kind"], "repo": done["name"], "number": done["number"],
                                      "text": done["short"], "detail": text, "url": url})
        except OSError:
            pass
    items += review_passes(config, urls)
    items.sort(key=lambda item: item["at"], reverse=True)
    kinds = {name: sum(1 for item in items if item["kind"] == name) for name in prwatch.ACTIVITY_KINDS}
    repos = sorted({item["repo"] for item in items if item["repo"]})
    shown = [item for item in items if (not kind or item["kind"] == kind) and (not repo or item["repo"] == repo)]
    pages = max(1, -(-len(shown) // ACTIVITY_PER_PAGE))
    at = min(max(1, int(page) if str(page).isdigit() else 1), pages)
    return {"items": shown[(at - 1) * ACTIVITY_PER_PAGE:at * ACTIVITY_PER_PAGE], "page": at, "pages": pages,
            "total": len(shown), "kinds": kinds, "repos": repos, "path": WATCH_DIR}


# ---------- Open on your phone: a second listener on this Mac's local network (bin/phone.py) ----------

def server_port():
    return SERVER.server_address[1] if SERVER is not None else SAVED_PORT


class PhoneServer(ThreadingHTTPServer):
    """The listener on the local network's address: its requests come from the phone (Handler.authorised)."""
    lan = True

    def __init__(self, ip, port):
        self.address_family, address = phone.bind_address(ip, port)
        super().__init__(address, Handler)

    def server_bind(self):                               # no name lookup of the address (a slow DNS would hold it)
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = str(self.server_address[0]), self.server_address[1]


PHONE = phone.Listener(PhoneServer)
PHONE_STOPPED = threading.Event()                        # this server is stopping: the listener stays off


def phone_follow():
    """The listener follows the switch and the network. Returns its status."""
    on = bool(settings_now().get("phone_access")) and SERVER is not None and not PHONE_STOPPED.is_set()
    return PHONE.reconcile(on, WATCH_DIR, server_port())


def phone_stop():
    PHONE_STOPPED.set()
    PHONE.stop()


def phone_loop(turn=PHONE_EVERY):
    """The one-time cleanup, then a look at the network every turn while phone access is on (so also within a turn
    of a wake)."""
    if config_exists() and not DRY_RUN:
        phone_once()
    while True:
        try:
            if settings_now().get("phone_access") or PHONE.server:
                phone_follow()
        except Exception as failure:
            report("phone access", "error", f"Open on your phone: the network could not be read: {failure}",
                   traceback.format_exc())
        time.sleep(turn)


def phone_answer():
    answer = phone.state(bool(settings_now().get("phone_access")), PHONE, TOKEN)
    try:
        answer["qr"] = qr.svg(answer["url"]) if answer["url"] else ""
    except ValueError:                                   # too long for the code: the address alone
        answer["qr"] = ""
    return answer


def phone_switch(request):
    """Settings' switch: the listener on or off, the network it is turned on in, and phone_access in config.json.
    Returns {ok, message, phone}."""
    on = request.get("on")
    if not isinstance(on, bool):
        return {"ok": False, "message": "send {\"on\": true} or {\"on\": false}"}
    if not config_exists():
        return {"ok": False, "message": "no config.json yet: run the setup first"}
    if DRY_RUN:
        return {"ok": True, "message": f"would {'start' if on else 'stop'} listening on the local network (dry run)",
                "phone": phone_answer()}
    network = phone.local_network() if on else {}
    if on and not network:
        return {"ok": False, "message": "this Mac has no Wi-Fi or network address right now: connect, then switch on",
                "phone": phone_answer()}
    raw = prwatch.read_raw()
    if on:
        phone.remember(WATCH_DIR, network)
    if bool(raw.get("phone_access")) != on:
        raw["phone_access"] = on
        prwatch.save_config(raw, by="dashboard: Phone switch")
        log_setting(f"phone access {'on' if on else 'off'}" + (f": {phone.label(network)}" if on else ""))
    if not on:
        phone.forget(WATCH_DIR)
    status = phone_follow()
    message = {"off": "off", "listening": f"listening on {phone.label(network)}",
               "port-taken": f"on, but port {server_port()} is used by another app"}.get(status, status)
    return {"ok": True, "message": message, "phone": phone_answer()}


def phone_once():
    """At start: the one-time cleanup after an update from the release before Same Wi-Fi (phone_legacy)."""
    try:
        raw = prwatch.read_raw()
        done, turn_off = phone_legacy.clean_up(WATCH_DIR, server_port(), raw)
        if done:
            log_setting(f"phone access: {done}")
        if turn_off:
            raw["phone_access"] = False
            prwatch.save_config(raw, by="update: the old phone setting cleaned up")
            log_setting("phone access off: it now works over the same Wi-Fi; switch it on again in Settings")
    except Exception as failure:
        report("phone access", "warning", f"Open on your phone: the old setting was not cleaned up: {failure}",
               traceback.format_exc())


def skills_repoint():
    """The installed skills' helpers find pr-watch through <state_dir>/skills/.pr-watch: kept pointing at this copy
    (an app moved or renamed since the last update)."""
    try:
        config = settings_now()
        if os.path.isdir(skillsync.copy_dir(config)):
            skillsync.point(config)
    except (OSError, ValueError):
        pass


def host_name(value):
    """The Host header's name, lower case, without its port (an IPv6 address without its brackets)."""
    value = (value or "").strip().lower()
    if value.startswith("[") and "]" in value:
        return value[1:value.index("]")]
    return value.rsplit(":", 1)[0] if value.count(":") == 1 else value


# ---------- the look the pages keep: <state_dir>/ui.json (not config.json: a look, not a setting) ----------
# The page's own storage belongs to its address, http://127.0.0.1:<port>: a server on another port would start with
# none of it. So the theme is kept here and put into every page this server serves, before it paints.
UI_KEYS = {"theme": re.compile(r"[a-z]{1,24}")}          # the page knows the themes; here only their shape


def ui_path():
    return os.path.join(WATCH_DIR, "ui.json")


def ui_read():
    """{"theme": "cosmic"}: the known keys of ui.json whose value has their shape; {} when there is none."""
    try:
        with open(ui_path(), encoding="utf-8") as source:
            saved = json.load(source)
    except (OSError, ValueError):
        return {}
    if not isinstance(saved, dict):
        return {}
    return {key: value for key, value in saved.items()
            if key in UI_KEYS and isinstance(value, str) and UI_KEYS[key].fullmatch(value)}


def ui_save(request):
    """POST /api/ui {"theme": "cosmic"}: the keys given, kept with the others in ui.json (mode 600)."""
    given = {key: request[key] for key in UI_KEYS if key in request}
    wrong = [key for key, value in given.items() if not isinstance(value, str) or not UI_KEYS[key].fullmatch(value)]
    if not given or wrong:
        return {"ok": False, "message": f"not kept: {', '.join(wrong) or 'nothing given'}"}
    ui = dict(ui_read(), **given)
    os.makedirs(WATCH_DIR, exist_ok=True)
    old = os.umask(0o077)
    try:
        prwatch.write_json(ui_path(), ui)
        os.chmod(ui_path(), 0o600)
    finally:
        os.umask(old)
    return {"ok": True, "ui": ui}


# ---------- HTTP ----------

def page(name):
    """An HTML page with the shared style and script inlined (the page's policy allows only inline ones)."""
    with open(os.path.join(HERE, name), encoding="utf-8") as source:
        html = source.read()
    with open(os.path.join(HERE, "common.css"), encoding="utf-8") as css:
        html = html.replace("/*{{COMMON_CSS}}*/", css.read())
    with open(os.path.join(HERE, "common.js"), encoding="utf-8") as script:
        html = html.replace("/*{{COMMON_JS}}*/", script.read())
    html = html.replace("/*{{UI}}*/null", json.dumps(ui_read()))   # the saved theme, before the page paints
    return html.replace("{{TITLE}}", escape(settings_now()["title"]))


class Handler(BaseHTTPRequestHandler):
    remote = False                                       # a request on the phone's listener (authorised)

    def log_message(self, *args):
        pass

    def refuse(self, text):
        if urllib.parse.urlparse(self.path).path.startswith("/api/"):
            self.send(403, {"error": "forbidden", "message": text})
        else:
            self.send(403, ('<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">'
                            f'<title>PR Watch</title><p style="font:16px -apple-system,sans-serif;margin:24px">'
                            f'{escape(text)}</p>').encode(), "text/html; charset=utf-8")

    def authorised(self):
        """The Host (this Mac; on the phone's listener its network address or <name>.local), the client (a device of
        that network), the paths only the Mac itself may use, then the token."""
        self.keep_token = False
        parsed = urllib.parse.urlparse(self.path)
        remote = getattr(self.server, "lan", False)
        self.remote = remote
        name = phone.plain(host_name(self.headers.get("Host"))) if remote else host_name(self.headers.get("Host"))
        if remote:
            if not phone.allowed_client(self.client_address[0], PHONE.cidr()):
                self.refuse("This PR Watch answers only devices on its own network.")
                return False
            if not (settings_now().get("phone_access") and name in PHONE.hosts()):
                self.refuse("This address does not open PR Watch.")
                return False
        elif name not in LOCAL_HOSTS:
            self.refuse("This address does not open PR Watch.")
            return False
        if remote and any(
                parsed.path == path or (path.endswith("/") and parsed.path.startswith(path)) for path in LOCAL_ONLY):
            self.refuse("This opens only on the Mac itself.")
            return False
        if remote and self.command == "POST":             # a page of another address cannot post here
            origin = urllib.parse.urlparse(self.headers.get("Origin") or "")
            if phone.plain(host_name(origin.netloc)) != name:
                self.refuse("This opens only from PR Watch's own page.")
                return False
        query = urllib.parse.parse_qs(parsed.query)
        given = query.get("t", [""])[0]
        self.keep_token = remote and given == TOKEN        # the phone: kept in a cookie (send)
        if remote and not given and self.command == "GET" and parsed.path in ("/", "/index.html", "/logs"):
            cookie = SimpleCookie()                       # the page opened again without the token (a reload, a
            try:                                          # home-screen icon): back to it with the token, which the
                cookie.load(self.headers.get("Cookie") or "")   # page then takes out of the address again
            except CookieError:
                pass
            if COOKIE in cookie and cookie[COOKIE].value == TOKEN:   # the Logs window keeps its tab (the hash)
                self.send(302, b"", "text/plain", {"Location": f"{'/logs' if parsed.path == '/logs' else '/'}?t={TOKEN}"})
                return False
        if given != TOKEN:
            self.send(403, {"error": "forbidden"})
            return False
        global last_request
        last_request = time.time()
        return True

    def send(self, code, body, kind="application/json", headers=None):
        payload = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy",
                         "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; "
                         "connect-src 'self'; img-src data:; frame-ancestors 'none'")
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        if getattr(self, "keep_token", False):
            self.send_header("Set-Cookie", f"{COOKIE}={TOKEN}; Path=/; HttpOnly; SameSite=Strict")
        self.end_headers()
        self.wfile.write(payload)

    def body(self):
        length = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(length) or b"{}")

    def same_origin(self):
        """A terminal request comes from this server's own page: its Origin is this address (the Host)."""
        origin = urllib.parse.urlparse(self.headers.get("Origin") or "")
        site = self.headers.get("Sec-Fetch-Site")
        return (origin.scheme == "http" and host_name(origin.netloc) in LOCAL_HOSTS
                and origin.netloc.lower() == (self.headers.get("Host") or "").strip().lower()
                and site in (None, "same-origin"))

    def terminal(self, what, request):
        """POST /api/terminal/open {repo, pr, cols, rows}: that PR's background session in a terminal, streamed (its
        id in X-Terminal-Id); input {id, data}, resize {id, cols, rows}, close {id}. Localhost only (LOCAL_ONLY),
        the token, and the page's own Origin on every one."""
        if not self.same_origin():
            self.refuse("The terminal opens only from PR Watch's own page on this Mac.")
            return
        if what == "open":
            self.terminal_stream(request)
            return
        if what == "export":
            self.terminal_export(request)
            return
        term = terminal.find(request.get("id"))
        if what == "close":
            self.send(200, {"ok": terminal.close(request.get("id"))})
        elif what not in ("input", "resize"):
            self.send(404, {"error": "not found"})
        elif not term:
            self.send(404, {"ok": False, "message": "This terminal is closed: open it again from the card."})
        elif what == "resize":
            term.resize(request.get("cols"), request.get("rows"))
            self.send(200, {"ok": True})
        else:
            data = request.get("data")
            if not isinstance(data, str) or len(data) > 65536:
                self.send(400, {"ok": False, "message": "data: the keys, as text"})
                return
            try:
                term.write(data.encode("utf-8", "surrogateescape") if not request.get("binary") else data.encode("latin-1"))
            except (OSError, UnicodeEncodeError) as failure:
                self.send(410, {"ok": False, "message": f"The session no longer takes input: {failure}"})
                return
            if term.name.endswith(background.REOPENED) and time.time() - getattr(term, "touched", 0) > 20:
                term.touched = time.time()               # a reopened session closes stay_open_minutes after input
                background.touched(settings_now(), term.name)
            self.send(200, {"ok": True})

    def terminal_export(self, request):
        """Export: a review session's log as Markdown (bin/sessionlog.py), shown in Finder."""
        repo, number = str(request.get("repo") or ""), request.get("pr")
        try:
            number = int(number)
        except (TypeError, ValueError):
            self.send(400, {"ok": False, "message": "which PR?"})
            return
        config = settings_now()
        kept = background.load(background.home(config, "past.json"), {}).get(f"{repo}#{number}") or []
        record = next((one for one in reversed(kept) if isinstance(one, dict)
                       and (not request.get("session") or one.get("session") == request.get("session"))), None)
        log = background.transcript(record["session"]) if record and record.get("session") else None
        if not log:
            self.send(404, {"ok": False, "message": f"{repo} #{number}: nothing to export: "
                            + ("Claude Code no longer has its session" if record else "no review session was recorded")})
            return
        entry = next((one for one in config["repos"] if one["name"] == repo), None)
        try:
            path = sessionlog.export(config, record, log, url=prwatch.pr_url(entry, number) if entry else None,
                                     head_now=head_now(repo, number))
        except Exception as failure:
            report("terminal", "error", f"{repo} #{number}: the export failed: {failure}", traceback.format_exc())
            self.send(500, {"ok": False, "message": f"The export failed: {prwatch.one_line(failure, 200)}"})
            return
        shown = prwatch.outside(["open", "-R", path], timeout=30).returncode == 0
        self.send(200, {"ok": True, "path": path, "message": f"Saved {os.path.basename(path)}"
                        + (", shown in Finder" if shown else f" in {os.path.dirname(path)}")})

    def terminal_stream(self, request):
        global last_request
        repo, number = str(request.get("repo") or ""), request.get("pr")
        try:
            number = int(number)
        except (TypeError, ValueError):
            self.send(400, {"ok": False, "message": "which PR?"})
            return
        config = settings_now()
        session = background.listing(config).get("sessions", {}).get(f"{repo}#{number}")
        reopened = not session or not background.alive(session["name"])
        if reopened:                                     # its window closed: its latest session, with its memory
            try:
                session = {"name": background.reopen(config, repo, number)}
            except background.Nothing as why:
                self.send(404, {"ok": False, "message": f"{repo} #{number}: nothing to reopen: {why}"})
                return
            except Exception as failure:
                report("terminal", "error", f"{repo} #{number}: the session did not reopen: {failure}",
                       traceback.format_exc())
                self.send(500, {"ok": False, "message": f"The session did not reopen: {prwatch.one_line(failure, 200)}"})
                return
            session["attach"] = background.attach_command(session["name"])
        record = background.latest(config, repo, number) or {}
        note = background.note_of(record, head_now(repo, number),
                                  pushes_since(repo, number, record.get("startedAt")))
        try:
            term = terminal.open_terminal(session["name"], request.get("cols"), request.get("rows"))
        except terminal.TooMany as failure:
            self.send(409, {"ok": False, "message": str(failure)})
            return
        except Exception as failure:
            report("terminal", "error", f"{repo} #{number}: the terminal did not open: {failure}",
                   traceback.format_exc(), fix_hint=f"In a terminal: {session['attach']}")
            self.send(500, {"ok": False, "message": f"The terminal did not open: {failure}"})
            return
        try:
            self.send_response(200)
            for key, value in (("Content-Type", "application/octet-stream"), ("Cache-Control", "no-store"),
                               ("X-Content-Type-Options", "nosniff"), ("X-Terminal-Id", term.id),
                               ("X-Terminal-Session", session["name"]), ("X-Terminal-Reopened", "1" if reopened else "0"),
                               ("X-Terminal-Claude", record.get("session") or ""),
                               ("X-Terminal-Note", urllib.parse.quote(note))):
                self.send_header(key, value)
            self.end_headers()
            self.wfile.flush()
            self.connection.settimeout(30)               # a page that stops reading lets go of the terminal
            while terminal.find(term.id) is term:
                last_request = time.time()               # an open terminal keeps the server up
                if select.select([self.connection], [], [], 0)[0]:
                    break                                # the page closed the stream (its request was read whole)
                chunk = term.read(0.5)
                if chunk is None:
                    break
                if chunk:
                    self.wfile.write(chunk)
                    self.wfile.flush()
        except OSError:                                  # the page went away mid-write
            pass
        finally:
            terminal.close(term.id)
            term.close()

    def do_GET(self):
        """A page request that fails answers 500 and goes to the Errors panel, never dies in its thread with its
        error only in the dashboard's own log."""
        try:
            urllib.parse.urlparse(self.path)
        except ValueError:                               # an address no page asks for ("//[x/"): no record of it
            self.send(400, {"error": "bad address"})
            return
        try:
            self.get()
        except ConnectionError:                          # the page went away mid-answer
            pass
        except Exception as failure:
            path = self.path.split("?")[0]
            report("dashboard", "error", f"The page request {path} failed: {failure}", traceback.format_exc(),
                   "Reload the page. If it happens again, make a support bundle (Errors → Support bundle) and send it.")
            try:
                self.send(500, {"error": "failed", "message": f"{path} failed: {str(failure)[:200]}"})
            except OSError:                              # the answer had begun, or the page went away
                pass

    def get(self):
        if not self.authorised():
            return
        parsed = urllib.parse.urlparse(self.path)
        path, query = parsed.path, urllib.parse.parse_qs(parsed.query)
        if path == "/panel":
            self.send(200, page("index.html").encode(), "text/html; charset=utf-8")
        elif path in ("/", "/index.html"):
            if not config_exists():
                self.send(302, b"", "text/plain", {"Location": f"/setup?t={TOKEN}"})
                return
            self.send(200, page("index.html").encode(), "text/html; charset=utf-8")
        elif path == "/setup":
            self.send(200, page("setup.html").encode(), "text/html; charset=utf-8")
        elif path == "/api/status":
            self.send(200, status(fresh=query.get("fresh") == ["1"]))   # fresh: the grey page's Retry, waits for a read
        elif path == "/api/live":
            self.send(200, live())
        elif path == "/api/whatsnew":
            self.send(200, whats_new((query.get("since") or [""])[0]))
        elif path == "/api/summary":
            self.send(200, menu_summary())
        elif path == "/api/config":
            broken = prwatch.config_broken()            # a typo by hand: Settings says it, with Undo last save
            raw = prwatch.read_raw() if config_exists() and not broken else None
            self.send(200, {"config": prwatch.hours_moved(raw), "broken": broken, "path": prwatch.config_path(), "home": HOME,
                            "hasBackup": os.path.exists(prwatch.config_path() + ".bak"),
                            "defaults": dict(prwatch.DEFAULTS, auto_review=prwatch.AUTO_DEFAULTS,
                                             errors=prwatch.ERRORS_DEFAULTS), "rules": setup.RULES,
                            "permissionRules": setup.rules(settings_now()),
                            "errors": config_problems(raw)})
        elif path == "/api/refs":
            self.send(200, {"repos": refs.status(settings_now())})
        elif path == "/api/errors":
            self.send(200, errors_answer())
        elif path == "/api/presets":
            self.send(200, presets_answer())
        elif path == "/api/health":
            self.send(200, health_answer(fresh=query.get("fresh") == ["1"]))
        elif path == "/logs":
            self.send(200, page("logs.html").encode(), "text/html; charset=utf-8")
        elif path.startswith("/vendor/") and path[len("/vendor/"):] in VENDOR:
            name = path[len("/vendor/"):]
            with open(os.path.join(HERE, "vendor", name), "rb") as source:
                self.send(200, source.read(), VENDOR[name])
        elif path == "/api/logs":
            name = query.get("name", [""])[0]
            try:
                where = {key: int(query[key][0]) for key in ("after", "before") if query.get(key, [""])[0]}
                limit = min(max(int(query.get("limit", [LOG_LIMIT])[0]), 1), 5000)
            except ValueError:
                name = None
            if name not in LOG_NAMES or len(where) > 1 or min(where.values(), default=0) < 0:
                self.send(400, {"error": "which log? name=events or actions, and after or before as a number"})
            else:
                self.send(200, dict(log_entries(name, limit=limit, **where), ui=ui_read()))   # ui: the Logs window follows the theme
        elif path == "/api/activity":
            self.send(200, activity(*(query.get(key, [""])[0] for key in ("kind", "repo", "page"))))
        elif path == "/api/phone":
            self.send(200, phone_answer())
        elif path == "/api/setup/state":
            self.send(200, setup_state())
        elif path == "/api/setup/login":
            self.send(200, setup_login(query.get("host", [""])[0]))
        elif path == "/api/setup/repos":
            owners, error = setup.list_repos(query.get("host", ["github.com"])[0])
            self.send(200, {"owners": owners, "error": error})
        elif path == "/api/setup/progress":
            self.send(200, SETUP.get("job") or {"lines": [], "done": False, "ok": False, "idle": True})
        elif path == "/api/setup/dirs":
            names = [name for name in query.get("names", [""])[0].split(",") if name]
            self.send(200, {"dirs": setup.guess_dirs(names)})
        else:
            self.send(404, {"error": "not found"})

    def do_POST(self):
        if not self.authorised():
            try:                                          # a body left unread makes the close reset the connection
                self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 1 << 20))   # before the client
            except (ValueError, OSError):                 # reads the refusal
                pass
            return
        path = urllib.parse.urlparse(self.path).path
        try:
            request = self.body()
        except ValueError:
            request = {}
        if path.startswith("/api/terminal/"):
            self.terminal(path[len("/api/terminal/"):], request)
            return
        if path == "/api/ui":
            try:
                result = ui_save(request)
            except OSError as failure:
                result = {"ok": False, "message": f"not kept: {str(failure)[:200]}"}
                report("dashboard", "warning", f"The theme could not be kept: {failure}", traceback.format_exc(),
                       "It shows until this page closes; check that the state folder can be written.")
            self.send(200 if result["ok"] else 400, result)
            return
        if path == "/api/errors/acknowledge":
            result = acknowledge(request)
            self.send(200 if result["ok"] else 400, result)
            return
        if path == "/api/phone":
            try:
                result = phone_switch(request)
            except Exception as failure:
                result = {"ok": False, "message": f"not switched: {str(failure)[:200]}"}
                report("phone access", "error", f"Open on your phone failed: {failure}", traceback.format_exc())
            self.send(200 if result["ok"] else 400, result)
            return
        if path in ("/api/config", "/api/config/rollback"):
            try:
                if path == "/api/config":
                    result = apply_config(request.get("config") or {}, bool(request.get("check")), request,
                                          remote=self.remote)
                else:
                    result = rollback_config(request)
            except Exception as failure:
                if not isinstance(failure, AgentNotLoaded):
                    report("settings", "error", f"Settings save failed: {failure}", traceback.format_exc(),
                           "Your edits are still in the form: fix what it says, then Save again.")
                result = {"ok": False, "errors": {"_": str(failure)[:200]}}
            self.send(200 if result.get("ok") else 400, result)
            return
        if path == "/api/update/check":
            install, later = False, None
            try:
                config = settings_now()             # a look also with a config.json that does not parse, no install
                info = update.check(config, write=not DRY_RUN, seen=True)
                ok, message = not info.get("error"), info.get("error") or (
                    f"{info['newVersion']} is available" if info.get("behind")
                    else "up to date" if info.get("newVersion") else f"no release on {info.get('ref')} yet")
                if ok and info.get("behind") and config.get("auto_update"):   # the page installs it at once
                    broken = prwatch.config_broken()   # its setup step after the swap reads config.json
                    later = f"{broken}: Undo last save first" if broken else update.not_now(config, info)
                    install = not later
                    message += f"; not installed now: {later}" if later else "; installing it now"
            except Exception as failure:
                ok, message = False, f"check failed: {str(failure)[:200]}"
                report("updates", "error", f"Update check failed: {failure}", traceback.format_exc())
            self.send(200 if ok else 500, {"ok": ok, "message": message, "install": install, "notNow": later,
                                           "update": update_info()})
            return
        if path == "/api/refs/fetch":
            try:
                result = fetch_refs()
            except Exception as failure:
                result = {"ok": False, "message": f"fetch failed: {str(failure)[:200]}"}
                report("reference repos", "error", f"Fetch now failed: {failure}", traceback.format_exc())
            self.send(200 if result["ok"] else 500, result)
            return
        if path == "/api/presets/preview":
            try:
                result = preview_preset(request)
            except Exception as failure:
                result = {"ok": False, "message": f"preset not applied: {str(failure)[:200]}"}
                report("team presets", "error", f"Preset preview failed: {failure}", traceback.format_exc(),
                       "Nothing was saved. Correct the value it names, then choose the team again.")
            self.send(200 if result["ok"] else 400, result)
            return
        if path in PRESET_CHANGES:
            try:
                result = PRESET_CHANGES[path](request)
            except Exception as failure:
                result = {"ok": False, "message": f"not changed: {str(failure)[:200]}"}
                report("team presets", "error", f"Team presets not changed: {failure}", traceback.format_exc(),
                       f"Nothing was changed. Check that {local_path()} can be written, then try again.")
            self.send(200 if result["ok"] else 409 if result.get("conflict") else 400, result)
            return
        if path == "/api/update":
            broken = prwatch.config_broken()
            try:
                result = {"ok": False, "message": f"Not updated: {broken}. Undo last save first."} if broken \
                    else update.apply(prwatch.load())
            except Exception as failure:
                result = {"ok": False, "message": f"update failed: {str(failure)[:200]}"}
                report("updates", "error", f"Update failed: {failure}", traceback.format_exc())
            result["restarting"] = bool(result.get("updated")) and SERVER is not None
            self.send(200 if result.get("ok") else 409, result)
            if result["restarting"]:
                restart_after_update()
            return
        if path == "/api/approve":
            try:
                ok, message = approve(request.get("repo"), request.get("pr"), request.get("head"))
            except Exception as failure:
                ok, message = False, f"not approved: {str(failure)[:200]}"
                report("dashboard", "error", f"Approve failed: {failure}", traceback.format_exc())
            self.send(200 if ok else 409, {"ok": ok, "message": message, "status": status(fresh=ok)})
            return
        if path.startswith("/api/setup/"):
            self.setup_post(path[len("/api/setup/"):], request)
            return
        if path != "/api/action":
            self.send(404, {"error": "not found"})
            return
        self.action(request)
        if request.get("action") in ICON_ACTIONS:
            poke_icon()

    def action(self, request):
        action, repo = request.get("action"), request.get("repo")
        if action == "run":
            ok, message = run_check()
            self.send(200 if ok else 409, {"ok": ok, "message": message, "status": status(fresh=ok)})
            return
        if action == "whats-new":
            ok, message = set_whats_new(request.get("on"))
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action == "hours":
            ok, message = set_hours(request.get("from"), request.get("to"), request.get("on"))
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action == "take-watcher":                     # the watcher runs another copy: this one from now on
            away = prwatch.watcher_elsewhere(SETTINGS)
            try:
                ok, message = True, "the watcher runs this copy now: " + "; ".join(reload_agent(LABEL, SETTINGS,
                                                                                                move=True))
                if away and not DRY_RUN:
                    log_setting(f"watcher moved here from {away['where']}")
            except Exception as failure:
                ok, message = False, f"watcher not moved: {str(failure)[:200]}"
                if not isinstance(failure, AgentNotLoaded):   # that one is in the Errors panel already
                    report("background job", "error", f"Run it from here failed: {failure}", traceback.format_exc(),
                           "Press Run it from here again. If it fails again: ⚙ Settings → Re-run setup → Install.")
            self.send(200 if ok else 500, {"ok": ok, "message": message, "status": status()})
            return
        if action == "mark-finding":
            ok, message = mark_finding(request)
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action in ("review-now", "review-mine"):
            turn, number = Turn(), str(request.get("pr"))  # its place in press order: taken first
            try:
                ok, message, start = review_now(str(repo or ""), int(number) if number.isdigit() else None, turn,
                                                mine=action == "review-mine")
            finally:
                turn.finish()                             # a press refused before it had one: the next go on
            cache["at"] = 0.0
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            if start:                                     # after the answer: the page never waits for a start
                threading.Thread(target=start_review, args=(start,), daemon=True).start()
            return
        if action == "at-once":
            page = "panel" if request.get("panel") else "phone" if self.remote else "dashboard"
            try:
                result = set_at_once(request, f"{page}: Review queue")
            except Exception as failure:
                result = {"ok": False, "message": f"not saved: {str(failure)[:200]}"}
                report("settings", "error", f"Workers not set: {failure}", traceback.format_exc())
            self.send(200 if result["ok"] or result.get("ask") else 400, dict(result, status=status()))
            return
        if action == "queue-order":
            keys, by = request.get("order"), "the panel" if request.get("panel") else "the dashboard"
            if request.get("reset") is True:
                ok, message = background.reorder(settings_now(), None, by=by)
            elif isinstance(keys, list) and keys and all(isinstance(key, str) and re.fullmatch(r"[^#\s]+#\d+", key)
                                                         for key in keys):
                ok, message = background.reorder(settings_now(), keys, by=by)
            else:
                ok, message = False, "which order?"
            cache["at"] = 0.0
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action in ("channel-open", "channel-close"):    # it starts and types into sessions: on the Mac only
            if self.remote:
                self.send(400, {"ok": False, "message": "Channels open and close only on the Mac itself."})
                return
            if action == "channel-open":
                ok, message, record = open_channel(request)
                self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status(),
                                               **({"name": record["name"], "line": record["line"]} if record else {})})
                if ok and not record.get("already"):
                    threading.Thread(target=join_channel, args=(settings_now(), repo, request["pr"]), daemon=True).start()
                return
            try:
                number = int(request.get("pr"))
                ok = channel.close(settings_now(), str(repo or ""), number, "closed on its card")
                message = f"{repo} #{number}: channel closed" if ok else f"{repo} #{number}: no channel open"
            except (TypeError, ValueError):
                ok, message = False, "which PR?"
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action in ("review-stop", "review-close"):
            try:
                number = int(request.get("pr"))
                ok, message = (True, f"{repo} #{number}: would {action[len('review-'):]} its session (dry run)") if DRY_RUN \
                    else background.end(settings_now(), str(repo or ""), number)
            except (TypeError, ValueError):
                ok, message = False, "which PR?"
            cache["at"] = 0.0
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action == "reveal-log":                       # the Logs window's "Show the file in Finder"
            if self.remote:
                self.send(400, {"ok": False, "message": "Finder opens only on the Mac itself."})
                return
            if request.get("name") not in LOG_NAMES:
                self.send(400, {"ok": False, "message": "which log?"})
                return
            path = os.path.join(WATCH_DIR, LOG_NAMES[request["name"]][0])
            there = os.path.exists(path)
            result = prwatch.outside(["open", "-R", path] if there else ["open", WATCH_DIR], timeout=30)
            ok = result.returncode == 0
            message = (f"{os.path.basename(path)} shown in Finder" if there else
                       f"{os.path.basename(path)} is not written yet: its folder is open") if ok else \
                f"Finder did not open: {(result.stderr or result.stdout).strip()[:200]}"
            self.send(200 if ok else 500, {"ok": ok, "message": message})
            return
        if action in ("reveal-logs", "support-bundle"):   # the Errors panel's Logs folder and Support bundle
            if action == "reveal-logs" and self.remote:
                self.send(400, {"ok": False, "message": "Finder opens only on the Mac itself."})
                return
            ok, message = support_bundle(self.remote) if action == "support-bundle" else logs_folder()
            self.send(200 if ok else 500, {"ok": ok, "message": message})
            return
        if action == "interval":
            try:
                pick = set_after_interval if request.get("after") is True else set_interval
                ok, message = pick(request.get("seconds"))
            except Exception as failure:                  # e.g. launchctl bootstrap failed
                ok, message = False, f"watcher not reloaded: {str(failure)[:200]}"
                if not isinstance(failure, AgentNotLoaded):
                    report("settings", "error", f"Check interval not set: {failure}", traceback.format_exc())
            self.send(200 if ok else 400, {"ok": ok, "message": message, "status": status()})
            return
        if action == "pause-note-seen":                   # the one note that a pause from before is Manual now
            prwatch.clear_pause_note(SETTINGS)
            self.send(200, {"ok": True, "message": "ok", "status": status()})
            return
        if action in REPO_ACTIONS and repo in {config["name"] for config in repos_config()}:
            command = [CTL, REPO_ACTIONS[action], repo]
        elif action in ACTIONS:
            command = [CTL, ACTIONS[action]]
        else:
            self.send(400, {"error": "unknown action"})
            return
        switch = {"auto-review": "Automatic review", "notify": "Notifications", "auto-rebase": "Auto-rebase"}.get(
            action.removeprefix("repo-").rsplit("-", 1)[0])
        page = "panel" if request.get("panel") else "phone" if self.remote else "dashboard"   # settings.log: who
        by = f"{page}: {'Repos' if action in REPO_ACTIONS else switch} switch" if switch else f"{page}: {action}"
        result = subprocess.run(command, capture_output=True, text=True, timeout=90 if action == "shutdown" else 60,
                                env=dict(os.environ, PR_WATCH_BY=by))
        message = (result.stdout.strip() or result.stderr.strip() or action).splitlines()[-1]
        ok = result.returncode == 0
        if not ok:                                        # Shut down and Power on are launchctl; the others write files
            what = action.replace("-", " ").capitalize() + (f" ({repo})" if action in REPO_ACTIONS else "")
            report("background job" if action in ("shutdown", "power-on") else "dashboard", "error",
                   f"{what}: {message}",
                   result.stdout + result.stderr)
        if ok and action == "shutdown":
            done = after_shutdown(request)
            if done:
                message += " · " + said(done)
        self.send(200 if ok else 500, {"ok": ok, "message": message, "status": status()})

    def setup_post(self, name, request):
        try:
            if name == "fix":
                result = setup_fix(str(request.get("action") or ""))
            elif name == "check":
                result = {"ok": True, "checks": setup.checks()}
            elif name == "readable":
                host = str(request.get("host") or "")
                repos = [str(r) for r in request.get("repos") or []][:60]
                with ThreadPoolExecutor(max_workers=8) as pool:
                    found = {repo: pool.submit(readable, host, repo) for repo in repos}
                login, error = setup.login_of(host)
                result = {"ok": True, "results": {repo: future.result() for repo, future in found.items()},
                          "login": login, "loginError": error}
            elif name == "validate":
                errors, clean = setup.validate(request.get("config") or {})
                result = {"ok": not errors, "errors": errors, "config": clean}
            elif name == "jira":
                ok, message = setup.jira_test(str(request.get("site") or "").rstrip("/"),
                                              str(request.get("email") or "").strip(),
                                              str(request.get("token") or "").strip())
                result = {"ok": ok, "message": message}
            elif name == "rules":
                result = setup_rules()
            elif name == "install":
                result = setup_install(request)
            elif name == "import":
                result = setup_import()
            elif name == "uninstall" and request.get("preview"):   # a page from before: no holds to list any more
                result = {"ok": True, "holds": [], "errors": []}
            elif name == "uninstall":
                keep = request.get("keep", not request.get("purge"))
                result = setup_uninstall(not keep, bool(request.get("inApp")))
            elif name == "notify-test":
                sender = prwatch.notify(settings_now(), "Notifications work: one for each new "
                                        "PR event.", subtitle="Test", group="pr-watch-test")
                result = {"ok": sender != "off", "message": prwatch.APP_OFF if sender == "off" else f"sent ({sender})"}
            else:
                self.send(404, {"error": "not found"})
                return
        except Exception as failure:
            result = {"ok": False, "message": str(failure)[:300]}
            report("setup", "error", f"Setup ({name}) failed: {failure}", traceback.format_exc())
        self.send(200 if result.get("ok") else 400, result)


def running_dashboard():
    try:
        with open(RUNFILE) as run:
            info = json.load(run)
        if info.get("repo", REPO_DIR) != REPO_DIR:        # another copy's server: that one shows its own files
            return None
        os.kill(info["pid"], 0)
        status_url = info["url"].replace("/?t=", "/api/status?t=")
        with urllib.request.urlopen(status_url, timeout=30) as answer:
            if answer.status == 200:
                return info["url"]
    except Exception:
        return None
    return None


def bind(port, wait=10.0):
    """The handed-over port can take a moment to free up after the old server closes it; so can the saved one, after
    a Quit or a restart (a page's theme and storage belong to its port). Tries `port` for `wait` s. Port 0: a new
    port."""
    if not port and NEW_PORTS:
        first, last = (int(end) for end in NEW_PORTS.split("-"))
        for candidate in range(first, last + 1):
            try:
                return ThreadingHTTPServer(("127.0.0.1", candidate), Handler)
            except OSError:
                pass
        raise OSError(f"no free port in {NEW_PORTS}")
    ends = time.time() + wait
    while True:
        try:
            return ThreadingHTTPServer(("127.0.0.1", port), Handler)
        except OSError:
            if not port or time.time() >= ends:
                raise
            time.sleep(0.25)


def save_address():
    """pid, URL, port, token and this copy's folder in <state_dir>/.dashboard.json (mode 600: the URL carries the
    token)."""
    if SERVER is None:
        return
    port = SERVER.server_address[1]
    os.makedirs(WATCH_DIR, exist_ok=True)
    old = os.umask(0o077)
    try:
        prwatch.write_json(RUNFILE, {"pid": os.getpid(), "url": f"http://127.0.0.1:{port}/?t={TOKEN}",
                                     "port": port, "token": TOKEN, "repo": REPO_DIR})
        os.chmod(RUNFILE, 0o600)
    finally:
        os.umask(old)


def register_pid():
    """<state_dir>/.dashboard-pids/<pid>: every server of this install, so the uninstall stops each one (.dashboard.json
    names only the latest)."""
    path = os.path.join(WATCH_DIR, prwatch.DASHBOARDS, str(os.getpid()))
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(REPO_DIR + "\n")
        return path
    except OSError:
        return None


def unregister_pid(path):
    if path:
        try:
            os.remove(path)
        except OSError:
            pass


def idle_stop(server, turn=15):
    """Stops the server after IDLE_SECONDS without a request. A gap of more than 60 s between two turns
    means the Mac slept: that time does not count. While phone access is on it stays up: the phone's address
    points at it."""
    global last_request
    previous = time.time()
    while True:
        time.sleep(turn)
        now = time.time()
        if now - previous > 60 or settings_now().get("phone_access"):
            last_request = now
        previous = now
        if now - last_request >= IDLE_SECONDS:
            break
    server.shutdown()


def pause_moved():
    """A pause an older version left is Manual from now on (prwatch.pause_to_manual), and the watcher follows: Manual
    has its own plist (follow_config). The page says it once (pauseNote). Never stops the start; a config.json that
    does not read keeps the pause until it reads (its own record says what is wrong)."""
    if not os.path.exists(os.path.join(WATCH_DIR, prwatch.PAUSE_FILE)):
        return
    try:
        old = prwatch.load()
    except (Exception, SystemExit):
        return
    try:
        if prwatch.pause_to_manual(old) is None:
            return
        use_settings(prwatch.load())
        if os.path.exists(PLIST) and not DRY_RUN:
            follow_config(old, SETTINGS)
    except Exception as failure:
        report("settings", "error", f"Pause from before not moved to Manual: {failure}", traceback.format_exc())


def main():
    global SERVER, START_HEAD
    opening = "--open" in sys.argv and not HANDOVER_PORT
    wizard = "--setup" in sys.argv or not config_exists()
    existing = None if HANDOVER_PORT else running_dashboard()
    if existing:
        target = existing.replace("/?t=", "/setup?t=") if wizard else existing
        if opening:
            prwatch.outside(["open", target], timeout=30)
        else:
            print(target)
        return
    os.makedirs(WATCH_DIR, exist_ok=True)
    try:
        server = bind(HANDOVER_PORT or SAVED_PORT, wait=10.0 if HANDOVER_PORT else SAVED_PORT_WAIT)
    except OSError:
        server = bind(0)                                  # the old port is taken: a new one (old tabs cannot follow)
    SERVER = server
    save_address()
    registered = register_pid()
    try:
        START_HEAD = update.running()
    except Exception:                                     # neither a git checkout nor the app: no restart on new code
        START_HEAD = None
    url = f"http://127.0.0.1:{server.server_address[1]}/{'setup' if wizard else ''}?t={TOKEN}"
    threading.Thread(target=idle_stop, args=(server,), daemon=True).start()
    if config_exists():
        pause_moved()
        threading.Thread(target=refresh, daemon=True).start()   # warm the cache while the browser opens
        threading.Thread(target=look_for_update, daemon=True).start()
        skills_repoint()
    threading.Thread(target=phone_loop, daemon=True).start()   # also after a first setup: it reads the switch
    threading.Thread(target=health_loop, daemon=True).start()
    signal.signal(signal.SIGTERM, lambda *_: threading.Thread(target=server.shutdown).start())
    if opening:
        prwatch.outside(["open", url], timeout=30)
    elif not HANDOVER_PORT:
        print(url, flush=True)                           # not logged with --open: the URL carries the token
    server.serve_forever()
    unregister_pid(registered)
    terminal.close_all()                                 # detaches the open terminals: their sessions go on
    phone_stop()                                         # the next server listens again (phone_follow)
    if RESTART["requested"].is_set():
        RESTART["handed_over"].wait(timeout=15)          # do not exit before the new server is started
    if PURGED["done"]:                                   # a read that ended after the uninstall may have written there
        shutil.rmtree(WATCH_DIR, ignore_errors=True)


if __name__ == "__main__":
    main()
