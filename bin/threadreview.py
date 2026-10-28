#!/usr/bin/python3
"""The review answers your session: what your session says about a finding (bin/threadreply.py) reaches the session of
the PR's private review that found it. Told through the door (reviews.tell) while one of its sessions runs there (its
pass's, finished and open for questions, or a reopened one), else its latest session reopened with its
memory and the message as its first (background.reopen()), else a new session with the review's record and the
PR's diff (fresh_session()). While a pass of the PR runs, the message waits: that pass answers once it ends.
The review answers with the same command, which pr-watch brings to your session (bin/threadcarry.py); asks(): what a
review asked in its own window instead, which nobody reads, for the card."""
import os
import shlex
import sys
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402
import devtell  # noqa: E402
import firstprompt  # noqa: E402
from health import api as health  # noqa: E402
import jobfiles  # noqa: E402
import newerreview  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import shortpass  # noqa: E402
from core import launchsettings, sessionfile, tmux, tools  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
RULES = ("You are the review of {repo} #{pr}: answer questions about your findings and what was done about them; "
         "change nothing in the repo. Nobody reads this window: never ask in it (no \"Send it?\", no \"Shall I mark "
         "f1?\"); the reply and the marks below are yours to run, now, in this turn, and only the reply reaches that "
         "session. Answer each finding with one command: {reply} {repo} {pr} <id> \"<what you say>\" (several: f1,f3); "
         "pr-watch brings it to that session. {debate} Mark each finding it fixes: {mark} {repo} {pr} <id> "
         "done|\"fixed locally\"|open --why \"<one line>\" (done: a fix you see at a pushed head, with its sha); a "
         "finding about a criterion (its \"ac\") also takes --ac met|partly|missed: that criterion's verdict again, "
         "from the code you read. A fix "
         "made in its checkout and not pushed (it says \"fixed locally\", or auto-fix staged it): read it with {local} "
         "read {repo} {pr} (each fix its replies name, the folder it said or the diff it sent, against the "
         "head you reviewed; it only reads; none named: ask it in your reply where its fix is), answer per finding, "
         "mark each one it fixes \"fixed locally\" (done comes with the push) and each one still open open --why, "
         "raise a new finding only on a line that work changed ({local} "
         "add {repo} {pr} <file> <line> \"<problem>\" \"<fix>\"), and once nothing is left open say \"ready to push\" "
         "with the reply (a message that says it has no id to answer owes no reply: your read is the answer): a push "
         "of exactly that change needs no new review (one with a finding you did not mark since the read is "
         "reviewed again). A teammate's comment fixed locally (c<n>, not one of your findings): read it "
         "the same way and answer with its c<n> as the <id> (\"ready to push\" once nothing is left open); it takes no "
         "mark. A mark set by hand on the card is final: the commands refuse it. A push it announces: {reads} start "
         "{repo} {pr} (what to read, and the findings file to write as a private review does), then {reads} end {repo} "
         "{pr}: your reading is that head's review, its result goes to that session, and the private review queued for "
         "that head leaves the queue.")
CLOSED_RULES = ("You are the review of {repo} #{pr}: answer questions about your findings and what was done about "
                "them; change nothing in the repo. Nobody reads this window: never ask in it; the reply is yours to run, "
                "now, in this turn: {reply} {repo} {pr} <id> \"<what you say>\" (several: f1,f3); pr-watch brings it to "
                "that session. Those findings are closed: answer with the reply only, no mark, no settle.")
CLOSED = "(already closed by the pass at {head}: answer with the reply only, no mark, no settle)"
BRINGS = ("pr-watch brings {count} from {who}, the Claude session on the branch of {repo} #{pr}:\n\n{messages}\n\n"
          "{rules}")
UNHEARD = "sent to its session with no answer in time: it may still arrive"   # the card's words, as NOBODY's
NOBODY = "nobody answers: {why}"
FRESH = (" Your findings are in {record}; read the PR with gh pr view {pr} and gh pr diff {pr}. This is a new session: "
         "the review's own could not be opened again ({why}).")


def command(script):
    """A pr-watch script as the review's list spells it (selftools.thread_tools())."""
    return " ".join(background.spelled(os.path.join(HERE, script))[:1])


def closed_by(config, repo_name, number, message):
    """The head of the pass that closed every finding a message names (all in its record's "fixed", none in its
    "findings"), else ""."""
    ids, review = message.get("ids") or [], selfreview.read(config, repo_name, number) or {}
    fixed, open_ = ({str(one.get("id") if isinstance(one, dict) else one) for one in review.get(key) or []}
                    for key in ("fixed", "findings"))
    return str(review.get("head") or "")[:7] if ids and all(one in fixed and one not in open_ for one in ids) else ""


def text_of(config, repo_name, number, messages):
    """What the review gets: your session's messages (one on findings a pass already closed says so), then how to
    answer them: with the marks and the settle command unless every message is about closed findings."""
    closed = [closed_by(config, repo_name, number, one) for one in messages]
    if closed and all(closed):
        rules = CLOSED_RULES.format(repo=repo_name, pr=int(number), reply=command("threadreply.py"))
    else:
        rules = RULES.format(repo=repo_name, pr=int(number), reply=command("threadreply.py"),
                             mark=command("selfmark.py"), local=command("localreview.py"), reads=command("threadread.py"),
                             debate=settle.rules(command("settlefinding.py"), repo_name, number))
    return BRINGS.format(count=f"{len(messages)} message{'' if len(messages) == 1 else 's'}",
                         who=devtell.who(config, repo_name, number), repo=repo_name, pr=int(number),
                         messages="\n\n".join(devtell.message_text(one) + (f"\n{CLOSED.format(head=head)}" if head else "")
                                               for one, head in zip(messages, closed)), rules=rules)


def review_pass(config, repo_name, number):
    """The sessions.json record of the PR's private review in its own window, or None (none, or a short pass:
    no review to answer in it)."""
    records = background.load(background.home(config, "sessions.json"), {})
    record = records.get(background.session_name(repo_name, number))
    return record if isinstance(record, dict) and not shortpass.kind(record) else None


def busy(config, repo_name, number):
    """True while a pass of the PR's private review runs: what your session says waits, and that pass answers it."""
    running = review_pass(config, repo_name, number)
    return bool(running) and not running.get("passEndedAt")


def window(config, repo_name, number):
    """(tmux name, its record) of a window where a session of the PR's review runs and takes a message: its pass's,
    finished and open for questions, else a reopened one that no newer review replaced; None when there is none."""
    own, reopened = background.session_name(repo_name, number), reviews.reopened_name(repo_name, number)
    candidates = ((own, review_pass(config, repo_name, number)),
                  (reopened, background.load(background.home(config, "reopened.json"), {}).get(reopened)))
    for name, record in candidates:
        if isinstance(record, dict) and not record.get("pending") and (name != own or record.get("passEndedAt")) \
                and tmux.alive(name) and not (name != own and newerreview.replaced(config, record)):
            return name, record
    return None


def answering(config, repo_name, number, listed):
    """The review's session that would answer now: ("busy" or "idle", as the card says it, its session id), or ("",
    None) when none runs. listed: Claude Code's session list (health.sessions()), read once for all cards."""
    found = window(config, repo_name, number)
    if not found:
        return "", None
    session = found[1].get("session")
    one = next((one for one in listed or [] if one.get("session") == session), None)
    return ("busy" if one and one.get("busy") else "idle"), session


def asks(session):
    """The question the review's session ended its turn with in its window, which nobody reads, or "" (its log:
    bin/core/sessionfile.py)."""
    return sessionfile.question(health.transcript(session)) if session else ""


def give(config, repo_name, number, messages, now, hands=None):
    """Your session's messages to the review: told through the door (reviews.tell) to the session of its window, else
    its session reopened with them, else a new session. hands: the door's (reviews.TellHands), for the tests. Returns
    (what to log, why the review does not have them, in the card's words: "" when it has them)."""
    text, tag = text_of(config, repo_name, number, messages), f"{repo_name} PR {number}"
    settle.asked(config["state_dir"], repo_name, number, [one for message in messages for one in message.get("ids") or []
                                                           if not thread.is_check(one)])   # the findings it asks about
    found = window(config, repo_name, number)
    if found:
        name, record = found
        # Typed since 6af9c2f0a (2026-10-07), before the messenger: the door sends by it when the session takes
        # messages, types when it does not, and says "not reached" for a window with no session of it.
        status, notice = reviews.tell(config, {
            "name": name, "session": record.get("session"), "where": record.get("where"), "tmux": name, "key": tag,
            "what": f"{len(messages)} message(s) of your session to the review"}, text, hands=hands)
        told = f"{tag}: {len(messages)} message(s) of your session told to the review's window (tmux {name}): {status}"
        if status in reviews.TOLD:
            background.touched(config, name, now)         # a reopened window: its close counts from now
            return [told], ""
        if status == reviews.UNKNOWN:
            return [told], UNHEARD
        if status != reviews.UNREACHED:
            return [f"{tag}: the review's window did not take your session's message (tmux {name}): {notice}"], \
                NOBODY.format(why=notice)
    try:
        name = background.reopen(config, repo_name, number, now, first=text)
        return [f"{tag}: the review's session reopened with its memory to answer your session (tmux {name})"], ""
    except background.Nothing as why:
        try:
            name = fresh_session(config, repo_name, number, text + FRESH.format(
                record=shlex.quote(selfreview.record_path(config, repo_name, number)), pr=int(number), why=why), now)
            return [f"{tag}: a new review session answers your session (tmux {name}; its own: {why})"], ""
        except Exception as failure:
            said = f"{why}; a new session did not start either: {prwatch.one_line(failure, 160)}"
    except Exception as failure:
        said = f"its session did not reopen: {prwatch.one_line(failure, 160)}"
    prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: nobody answers your session's message: {said}",
                   fix_hint="Open terminal on its My PRs card, or Copy as prompt for a session of your own.",
                   state_dir=config["state_dir"], repo=repo_name, group=f"thread {repo_name}#{int(number)}")
    return [f"{tag}: nobody answers your session's message: {said}"], NOBODY.format(why=said)


def fresh_session(config, repo_name, number, prompt, now=None):
    """A new session to answer when the review's own cannot be opened again: in the repo's folder (yours, or pr-watch's
    copy), with a private review's list, as reopened_name() (reopened.json, fresh). Returns its tmux name; raises
    RuntimeError saying why not."""
    now, name = now or prwatch.clock(), reviews.reopened_name(repo_name, number)
    repo = next((entry for entry in config["repos"] if entry["name"] == repo_name), None)
    claude = tools.find("claude")
    if repo is None:
        raise RuntimeError("its repo is no longer watched")
    if not (claude and tools.find("tmux")):
        raise RuntimeError("tmux or Claude Code is not installed")
    where = background.checkout(config, repo)
    if tmux.server_of(name):
        background.close_reopened(config, name, "replaced by a newer review session") or tmux.kill(name)
    session, (flags, choice) = str(uuid.uuid4()), reviews.model_chosen(config, reviews.ANSWERING)
    here = jobfiles.link(config, session)
    done = tmux.run(
        "new-session", "-d", "-s", name, "-c", where,
        *background.session_env(name, claude, repo["host"], config["state_dir"]),
        *firstprompt.command(config, session, claude, prompt), "--session-id", session,
        "--name", f"review {repo_name} #{int(number)} · answers", "--permission-mode", "dontAsk",
        *flags, *launchsettings.args(config["state_dir"], reviews.hook_settings(here), reviews.twinned(
            ["--allowedTools", *selftools.listed(config, repo_name, background.spelled, here)],
            background.pane_path(claude)), where))
    if done.returncode != 0:
        raise RuntimeError("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    path = background.home(config, "reopened.json")
    with background.locked(path):
        records = background.load(path, {})
        records[name] = {"session": session, "name": background.session_name(repo_name, number), "repo": repo_name,
                         "pr": int(number), "where": where, "private": True, "fresh": True, "thread": True,
                         "tmux": name, **choice, "openedAt": background.stamp(now), "lastInput": background.stamp(now)}
        prwatch.write_json(path, records)
        reviews.session_started(config, records[name], now, "review answering your session")
    with background.locked(background.home(config, "sessions.json")):
        background.keep_timer()
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: a new review session answers your session "
                                            f"(tmux {name})")
    return name
