"""The thread presses on a My PRs card, on the server (action()): Send to my session (one finding, or Send all),
Solve on a conflict (bin/solveconflict.py), the PR's Auto-fix switch (bin/myprs/autofix.py) and its Auto-push
(bin/pushfixes.py), and the telling line's Stop telling, Tell again and another session, in the session's name's
menu (bin/tellcard.py, bin/ticketsession.py). Which PR of yours, its private review, and what the press may do; what it
owes the PR's ticket's session goes at once (bin/threadcarry.py, in a background thread)."""
import os
import sys
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
from myprs import api as myprs  # noqa: E402
import background  # noqa: E402
import checktell  # noqa: E402
from devsession.api import claimwait  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import selfreview  # noqa: E402
import solveconflict  # noqa: E402
import tellcard  # noqa: E402
import threadcarry  # noqa: E402
import ticketsession  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

ACTIONS = ("thread-send", "thread-autofix", "thread-autopush", "thread-tell", "conflict-solve")
STOPPED = {                                            # a press while you stopped telling the ticket's session
    "send": "{pr}: you stopped telling {who}, so nothing goes to it. Which session gets it? Pick one in {who}'s "
            "menu on the card, or choose Tell again there.",
    "auto-fix": "{pr}: Auto-fix on, but you stopped telling {who}: nothing goes to it until you choose Tell again or "
                "another session in {who}'s menu on the card.",
}


class Refused(Exception):
    """What the press cannot do, in the toast's words."""


def yours(config, repos, request):
    """(repo, number, pr) of the press (repos: the cards the last check read, each with "mine"); Refused when it is not
    an open PR of yours."""
    name, number = str(request.get("repo") or ""), request.get("pr")
    repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
    if repo is None or not isinstance(number, int):
        raise Refused("which PR?")
    pr = next((pr for entry in repos if entry.get("name") == name for pr in entry.get("mine") or []
               if pr.get("number") == number), None)
    if pr is None:
        raise Refused(f"{name} #{number} is not one of your open PRs")
    return repo, number, pr


def open_ids(config, repos, request):
    """(repo, number, the ids of its open findings) of the press; Refused when it is not an open PR of yours with open
    findings, or its review runs now."""
    repo, number, _ = yours(config, repos, request)
    name = repo["name"]
    review = settle.work(selfreview.read(config, name, number), settle.of(config["state_dir"], name, number))
    ids = [str(item["id"]) for item in findingwords.open_findings(review) if item.get("id")]   # none gone to you
    if not ids:
        raise Refused(f"{name} #{number}: no open findings to send")
    live = background.listing(config)["sessions"].get(f"{name}#{number}")
    if live and live.get("phase") == "reviewing":
        raise Refused(f"{name} #{number}: its review runs now; send once it is done")
    return repo, number, ids


def stopped_on(config, name, number):
    """The name of the PR's ticket's session while you stopped telling it about the PR (Stop telling), else None."""
    own = ticketsession.current(config, name, number)
    if own and devtell.stopped_for(devtell.of(config, name, number), own["session"]):
        return own.get("name") or devtell.UNNAMED
    return None


def send(config, repos, request):
    """Send to my session (an "id": that finding; none: every open one): (ok, message). The findings go to the session
    of the PR's ticket (also with the PR's Auto-fix off: a press is yours), but one told by itself that waits for its
    answer (Auto-fix on) is not sent again. One you stopped telling gets nothing: the press asks which session."""
    try:
        repo, number, ids = open_ids(config, repos, request)
    except Refused as why:
        return False, str(why)
    name = repo["name"]
    who = stopped_on(config, name, number)
    if who:
        return False, STOPPED["send"].format(pr=f"{name} #{number}", who=who)
    asked = ids if request.get("id") is None else [str(request["id"])]
    if not set(asked) <= set(ids):
        return False, f"{name} #{number}: no open finding {', '.join(asked)}"
    waiting = thread.unanswered(thread.of(config["state_dir"], name, number)) \
        if myprs.auto_fix_on(config, name, number) else {}
    fresh = [one for one in asked if one not in waiting]
    if not fresh:
        return True, f"Already with your session since {prwatch.when(min(waiting[one] for one in asked))}"
    tellcard.owe(config, name, number, fresh)
    kept = [one for one in asked if one in waiting]
    return True, f"{name} #{number}: {', '.join(fresh)} to your session" \
        + (f" ({', '.join(kept)} there already)" if kept else "") + hears(config, name, number)


def auto_fix(config, repos, request):
    """A PR's own Auto-fix switch (bin/myprs/; "on": true or false): (ok, message). On, its open findings go to
    its ticket's Claude session now, then each new wave by itself; off, nothing more by itself. While its review
    runs, or with nothing open, only the switch moves: what comes next goes by itself."""
    try:
        repo, number, _ = yours(config, repos, request)
    except Refused as why:
        return False, str(why)
    name, on = repo["name"], request.get("on") is True
    if not myprs.auto_fix_enabled(config):
        return False, f"{name} #{number}: Fix is off, in My PRs' flow under its title"
    myprs.put_auto_fix(config, name, number, on, "dashboard: its My PRs card")
    if not on:
        return True, f"{name} #{number}: Auto-fix off: nothing goes to its Claude session by itself"
    who = stopped_on(config, name, number)
    if who:
        return True, STOPPED["auto-fix"].format(pr=f"{name} #{number}", who=who)
    try:
        _, _, ids = open_ids(config, repos, request)
    except Refused:
        return True, f"{name} #{number}: Auto-fix on: each new finding goes to its ticket's Claude session"
    tellcard.owe(config, name, number, ids)
    return True, f"{name} #{number}: Auto-fix on: {', '.join(ids)} {'goes' if len(ids) == 1 else 'go'} to its Claude " \
        "session now, then each new finding" + hears(config, name, number)


def auto_push(config, repos, request):
    """A PR's Auto-push, beside its Auto-fix ("on": true or false): (ok, message). On, your session pushes the
    settled fixes with pr-watch's one command, told now when all is settled already; off, they stay staged for you."""
    try:
        repo, number, _ = yours(config, repos, request)
    except Refused as why:
        return False, str(why)
    name, on = repo["name"], request.get("on") is True
    if not fixpush.enabled(config):
        return False, f"{name} #{number}: {fixpush.ENABLE_OFF}"
    if not myprs.auto_fix_on(config, name, number):
        return False, f"{name} #{number}: its Auto-fix is off: nothing is pushed by itself"
    fixpush.put(config["state_dir"], name, number, on, "dashboard: its My PRs card",
                lambda line: prwatch.log_action(config["state_dir"], line, prwatch.SETTINGS_LOG))
    if not on:
        return True, f"{name} #{number}: Auto-push off: the settled fixes stay staged for your push"
    told = pushfixes.offer(config, name, number, prwatch.clock())
    return True, f"{name} #{number}: Auto-push on: " + ("all is settled, your session is told to push now" if told
                                                            else "your session pushes once every finding is settled")


def solve(config, repos, request):
    """Solve on a conflict's row: the conflict to the PR's session, or PR Watch's own (bin/solveconflict.py)."""
    try:
        repo, _, pr = yours(config, repos, request)
    except Refused as why:
        return False, str(why)
    return solveconflict.solve(config, repo["name"], pr)


def hears(config, name, number):
    """Who is told: the PR's ticket's own session (the telling line's), in the toast's words."""
    review = selfreview.read(config, name, number) or {}
    chosen = ticketsession.chosen(config, name, number, review, health.sessions())
    there = ticketsession.told(chosen)
    if chosen["ended"]:
        return f"; {chosen['ended']['name']} ended: pick the session told next on the card"
    if not there:
        return f"; no Claude session on {chosen['ticket'] or review.get('branch') or 'its branch'} to tell"
    who = health.label(there[0], "its Claude session")
    return f"; telling {who}" if there[0]["messaging"] else f"; {who} takes no session messages: Copy as prompt"


def carry(config, name, number):
    """What a press changed goes to the sessions now, in a background thread (a send takes up to a minute or two)."""
    threading.Thread(target=threadcarry.pressed, args=(config, name, number), daemon=True).start()


PRESSES = {"thread-send": send, "thread-autofix": auto_fix, "thread-autopush": auto_push,   # on a PR of yours
           "conflict-solve": solve}


def give(config, name, number, request):
    """A session picked in the telling row's name menu, and "Give #N to it", "Send these 2 there" under an item: the
    session picked runs the PR's ticket from now on, for every PR of it in the repo (a claim you made:
    bin/ticketsession.py), and the items named (ids) go to it now: findings by a Send, checks with their reading
    (bin/checktell.py). Picking one you stopped telling is its Tell again."""
    ok, message = ticketsession.switch(config, name, number, request.get("session"), request.get("name"))
    if ok and devtell.stopped_for(devtell.of(config, name, number), request.get("session")):
        tellcard.press(config, name, number, "again", request["session"], request.get("name"))
    ids = [str(one) for one in request.get("ids") or []]
    findings = [one for one in ids if not thread.is_check(one)]
    if ok and findings:
        tellcard.owe(config, name, number, findings)
    if ok and len(findings) < len(ids):
        checktell.resend(config, name, number, ids)
    return ok, message


def start_now(config, name, number, request):
    """"Start a new one" and "Start a new fix session": Auto-fix starts the ticket's session at its next turn, without
    the 10 min wait for a claim (bin/devsession/claimwait.py); only while nobody is on the ticket. One that ended is let go: its
    records go, and the new session takes up the PR's worktree, staged work and all."""
    review = selfreview.read(config, name, number)
    ticket = ticketsession.of_pr(config, name, number, review)
    if not myprs.auto_fix_on(config, name, number):
        return False, f"{name} #{number}: its Auto-fix is off: open a session on it and claim it"
    if not ticket["key"]:
        return False, f"{ticket['ticket']}'s story is being read from Jira: try again in a minute"
    chosen = ticketsession.chosen(config, name, number, review, health.sessions())
    if chosen["sessions"]:
        return False, f"{name} #{number}: a session is on it already: pick another in its name's menu on the card"
    if chosen["ended"]:
        ticketsession.change(config, ticket["key"], None)
        devstart.change(config, ticket["key"], None)
    claimwait.skip(config, ticket["key"], prwatch.clock())
    return True, f"{name} #{number}: PR Watch starts a session for {ticket['ticket'] or 'it'} now"


def told_press(config, name, number, request):
    """Stop telling or Tell again, the PR's own (tellcard.press)."""
    return tellcard.press(config, name, number, request.get("do"), request.get("session"), request.get("name"))


TELLS = {"switch": give, "give": give, "start": start_now, "stop": told_press, "again": told_press}   # by "do"


def mac_only(body, remote):
    """An answer as the page gets it: the phone's status (alone, or with an action's answer) never shows what you
    typed in your sessions (each one's latest request, its hover on the Mac)."""
    if not remote or not isinstance(body, dict):
        return body
    if isinstance(body.get("status"), dict):
        return dict(body, status=mac_only(body["status"], remote))
    if not any((pr.get("thread") or {}).get("tell") for pr in body.get("myPrs") or []):
        return body
    unasked = lambda one: {key: value for key, value in one.items() if key != "asked"}   # noqa: E731
    strip = lambda tell: dict(unasked(tell), **{key: [unasked(one) for one in tell[key]]   # noqa: E731
                                                for key in ("also", "menu") if tell.get(key)})
    return dict(body, myPrs=[dict(pr, thread=dict(pr["thread"], tell=strip(pr["thread"]["tell"])))
                             if (pr.get("thread") or {}).get("tell") else pr for pr in body["myPrs"]])


def action(config, repos, request, remote):
    """One thread press (ACTIONS) on a PR of the last read (repos): (HTTP code, its answer). It tells your sessions: on
    the Mac only. A Send goes to the PR's ticket's session at once (a press is yours: also with the PR's Auto-fix
    off), and so do the open findings when its Auto-fix goes on."""
    if remote:
        return 400, {"ok": False, "message": "Your sessions are told only from the Mac itself."}
    act, name = request.get("action"), str(request.get("repo") or "")
    if act in PRESSES:
        ok, message = PRESSES[act](config, repos, request)
        if ok:
            carry(config, name, request["pr"])
        return 200 if ok else 400, {"ok": ok, "message": message}
    try:
        number = int(request.get("pr"))
    except (TypeError, ValueError):
        return 400, {"ok": False, "message": "which PR?"}
    ok, message = TELLS.get(request.get("do"), told_press)(config, name, number, request)
    if ok:
        carry(config, name, number)
    return 200 if ok else 400, {"ok": ok, "message": message}
