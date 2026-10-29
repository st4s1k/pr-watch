"""One review session's start: Claude Code in tmux (pr-watch's own server, `tmux -L pr-watch`), in the pass's folder,
with its prompt (through a file: firstprompt.py; on Opus, Anthropic's standing paragraph last: keepgoing.py), its
model and effort (models.py), the fixed list of what it may run (--allowedTools, in don't-ask mode: nothing waits for
a person) and the hook that refuses a Bash call without its why (calls.py). A private review of your own PR, a short
pass and someone else's PR each have their own prompt, list and flags: the private review's and the review's are the
top's (bin/selfreview.py, bin/reviewtools.py), a short pass's its kind's (bin/shortpasses/). The paths in the command
and the prompt are quoted for a shell: the desktop app's have spaces."""
from __future__ import annotations

import glob
import os
import shlex
import shutil
import sys
import uuid
from datetime import datetime
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import dockerenv, launchsettings, loginpath, sessionenv, tmux, tools  # noqa: E402
from core.github import pr_url  # noqa: E402
from core.log import one_line  # noqa: E402
from myprs import api as myprs  # noqa: E402
from netpause import api as netpause  # noqa: E402
from reviews import calls, firstprompt, hookrewrites, jobfiles, keepgoing, models, projectfolder, records  # noqa: E402
from reviews.ready import minutes, stamp  # noqa: E402
from reviews.top import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

PROMPT = """Review PR {pr} of {full} ({url}) with the pr-review skill: one pass, then stop. pr-watch started this \
session in the background (tmux session {name}); its session id is {session}. It runs in don't-ask mode: a Bash \
call that is not one plain command is refused. So each call is one command with its values written in: no ;, &&, \
$(...), VAR=value or a backslash before a space (quote that argument); git runs in this folder: no git -C (the \
skill's "In a background session" has each step). Report a PR Watch problem you notice with {ctl} report.
{why}
The web is off but for the OpenAPI spec pages: WebFetch of {spec_sites} only, to quote a rule from there; cite any \
other spec by its name and section.
pr-watch's scripts, written exactly so in each call: {watch}, {review_status}, {review_plan} (the lock's \
questions), {refs} (the reference repos: only it) \
and {libfile} libfile <path> [<entry>] (a file of a library the repo pins, in a package cache: Maven's or Gradle's jars, \
Go's, Cargo's or NuGet's cache, or this checkout's node_modules or .venv; \
{libfile} libfile --find <name> finds the folders, files and jar entries whose name holds it in every known cache (<cache or folder> --find <name> in one), --grep <text> [--include <glob>] \
the files that hold it).
Start the pass in one call: {watch} start-pass {repo} {pr} {session}{flag} (it claims the head, posts the lock, starts \
the status loop and prints what the pass needs; exit 3: another session has it, or the PR is not for a pass: stop, \
nothing was posted). Its "review level" and "verdict" lines say what this pass may post: keep to them. Its \
"ticket" line names the PR's ticket; with none there is no ticket to read: review the PR against its description.
End it in one call: {watch} end-pass {repo} {pr} {session} <the head start-pass printed, or the newer head \
your pass read after a push> [--verdict \
approve|request|comment, as its verdict line says] [--note <triage note file>] (the lock off, the verdict, the note, \
the mark and the release), also when it found nothing new: its mark records that it read what came since.
Only an early stop (a gate, an error) ends otherwise, even one before start-pass: after it, end-pass with --no-mark; \
before it, {watch} release {repo} {pr} {session}. That tells pr-watch the pass is over.
Write files only in {tickets} (the review record) and {own} (the status file, {status}, and any other file of \
this pass). The pass has {limit} minutes; then pr-watch stops this session.
When it is done, say so in one line and wait: the person may attach (tmux -L pr-watch attach -t {name}) and \
ask questions. This window closes {stay} minutes after the release."""


WHY_LINE = ("Every Bash description is \"<what it does> — to <why>\", the why being what you want to know, never what \
you found: \"Read the error handler at the PR head — to see how errors map to HTTP status\". They show on the \
review's card, under \"What it did\"; a description without \" — to <why>\" is refused. pr-watch's scripts need none.")


def spelled(path: str) -> List[str]:
    """A path as a command starts with it: as is, or, with a space in it (the desktop app's), in single quotes as
    the prompt gives it and in double quotes as a session may write it: either form is on the list."""
    quoted = shlex.quote(path)
    return [path] if quoted == path else [quoted, f'"{path}"']


def pane_path(top: Top, claude: str, state_dir: str = "") -> str:
    """PATH inside the session: with the `state_dir`, the Docker stand-in helpers' folder (core/dockerenv.py), then
    claude's, gh's and docker's folders (jib's dockerBuild runs the `docker` CLI, and
    Docker Desktop puts it in /usr/local/bin, last in the watcher's own PATH), then the watcher's, then the login shell's (core/loginpath.py), then the usual
    places."""
    docker = tools.find("docker")
    folders = [dockerenv.stand_in_folder(state_dir) if state_dir else "", os.path.dirname(claude),
               os.path.dirname(top.gh_path()), os.path.dirname(docker) if docker else ""] \
        + os.environ.get("PATH", "").split(":") + loginpath.folders() \
        + ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]
    return ":".join(dict.fromkeys(folder for folder in folders if folder))


def session_env(top: Top, name: str, claude: str, host: Optional[str] = None, state_dir: str = "") -> List[str]:
    """tmux new-session's -e pairs of a review session `name` run by `claude`, on a repo of GitHub host `host`
    (core/sessionenv.py); with the `state_dir`, its own Docker config (core/dockerenv.py)."""
    return [*sessionenv.pairs(name, pane_path(top, claude, state_dir), top.config_passed_on(), host),
            *(dockerenv.pairs(state_dir) if state_dir else [])]


def start(top: Top, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any], where: str, now: datetime,
          session: Optional[str] = None) -> Dict[str, Any]:
    """Starts the tmux session for one queued PR in `where` (folders.checkout()), as Claude Code session `session` (a
    new id when None). Returns its record; raises RuntimeError saying why it could not."""
    number, name = int(entry["pr"]), records.session_name(repo["name"], entry["pr"])
    own = records.home(config, name)
    os.makedirs(own, exist_ok=True)
    shutil.rmtree(os.path.join(own, "logs"), ignore_errors=True)
    for left in glob.glob(os.path.join(own, "status*")):   # a new pass: the last pass's status, step counts and run logs go
        os.remove(left)
    session, claude = session or str(uuid.uuid4()), tools.find("claude") or ""
    logged_in, why = top.login_ready(config, claude, now)
    if not logged_in:                                     # else it would wait at its login screen; never one PR's
        raise top.every_pr(why)
    limit, stay = minutes(config, "session_minutes"), minutes(config, "stay_open_minutes")
    if tmux.server_of(name):                              # an older window of this PR, still open for questions
        tmux.kill(name)
    private = bool(entry.get("private"))                  # your own PR: nothing goes to GitHub
    pass_kind = shortpasses.module(entry)                 # a short pass (bin/shortpass.py): its own prompt and list
    here = jobfiles.link(config, session)                 # its scripts: the version installed now, through an update
    kind = top.private_kind(top.private_review(config, repo["name"], number), entry)   # what a private pass reads
    flags, choice = models.chosen(config, top.pass_kind(config, repo["name"], number, entry, kind))
    prompt = pass_kind.prompt(config, repo, number, session, name, own, private, limit, stay, here) if pass_kind \
        else top.private_prompt(config, repo, number, session, name, limit, stay, here, kind) \
        + top.owed_lines(config, repo["name"], number) if private \
        else prompt_of(top, config, repo, number, session, own, here, top.full_flag(entry))
    prompt += keepgoing.standing(choice)                  # an Opus pass that runs alone: Anthropic's paragraph, last
    allowed = pass_kind.allowed_tools(own, spelled, here) if pass_kind else top.private_tools(
        config, repo["name"], spelled, here, number) if private \
        else top.review_tools(config, own, here, spelled)
    never = shortpasses.launch_flags(pass_kind, spelled) if pass_kind \
        else top.private_flags(config, repo["name"], spelled) if private else top.review_flags(config)
    never = projectfolder.flags(where) + (shortpasses.folder_flags(own) if pass_kind or not private else []) + never
    # (its saved tool output, and the own folder of a short pass or a public review: both grep it, a read)
    done = tmux.run(
        "new-session", "-d", "-s", name, "-c", where,
        *session_env(top, name, claude, repo["host"], config["state_dir"]),
        *firstprompt.command(config, session, claude, prompt), "--session-id", session,
        "--name", f"{pass_kind.NOUN if pass_kind else 'private review' if private else 'review'} {repo['name']} #{number}",
        "--permission-mode", "dontAsk", *flags,
        *launchsettings.args(config["state_dir"], calls.hook_settings(here),
                             hookrewrites.twinned(["--allowedTools", *allowed, *never], pane_path(top, claude)),
                             where),
        ";", "set-option", "-w", "-t", f"={name}:", "remain-on-exit", "on")   # in the same call: before
    # claude can end; a session that ends keeps its last screen and exit status for the turn (turn.last_screen())
    if done.returncode != 0:
        raise RuntimeError("tmux: " + one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    return dict({"name": name, "repo": repo["name"], "pr": number, "session": session, "startedAt": stamp(now),
                 "limit": limit, "stay": stay, "lines": entry.get("lines"), "where": where, "queuedAt": entry.get("at"),
                 **choice},
                **top.kept_place(entry),                                 # its place in line, for a plan's limit
                **({"retried": True} if entry.get("retried") else {}),   # its second try, after its time limit
                **({"asked": True} if entry.get("asked") else {}),       # Review now: its retry too, repo off or not
                **({top.FULL_REVIEW: True} if top.full_review(entry) else {}),   # a full review: its retry too
                **({"private": True} if private else {}),                # My PRs: no claim, no lock
                **({myprs.TEXT_ONLY: True} if private and kind == "description" else {}),   # self-start reads it
                **shortpasses.slot(entry),                               # a short pass: no claim, no lock
                **netpause.counted_from(config["state_dir"]))           # its time limit: awake, unpaused time only


def prompt_of(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int, session: str, own: str,
              here: str, flag: str = "") -> str:
    """The session's prompt, its scripts in `here`; flag: start-pass's (Review now's full review: the top's
    full_flag()). A path with a space (the desktop app's) is quoted as in a shell, the scripts' as the list spells
    them (spelled()): a session that writes them as given is not refused."""
    watch, review_status, refs_py, review_plan, ctl = (shlex.quote(path)
                                                      for path in jobfiles.scripts(here) + [jobfiles.ctl(here)])
    libfile = shlex.quote(jobfiles.libfile(here))
    return PROMPT.format(pr=number, full=repo["repo"], url=pr_url(repo, number), session=session, flag=flag,
                         name=records.session_name(repo["name"], number), repo=repo["name"], watch=watch, libfile=libfile,
                         review_status=review_status, refs=refs_py, review_plan=review_plan, ctl=ctl,
                         tickets=shlex.quote(config["tickets_dir"]),
                         own=shlex.quote(own), status=shlex.quote(own) + "/status", why=WHY_LINE,
                         spec_sites=" or ".join(top.spec_sites()),
                         limit=minutes(config, "session_minutes"), stay=minutes(config, "stay_open_minutes"))
