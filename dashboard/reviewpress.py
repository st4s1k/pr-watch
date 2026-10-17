"""The presses on the review queue, from the dashboard and the panel: Review now and Go first (each in its turn, in
press order: Turn), Pause and Resume on a running row (bin/pausepass.py), and, when a press sends a PR to the front of
a queue whose workers are all busy (Go first, Review now, a drag to the top, Resume), the question and its answers
(bin/busyfront.py): pause the review that started by itself last, add a worker, or wait at the front. "Do this every
time" keeps the answer (auto_review.when_busy); with one kept, the press does it without asking. The start step runs
once the answer is sent (start_later()): the page never waits for a clone or a fetch. DRY_RUN=1: says what each press
would do."""
import os
import sys
import threading
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import background  # noqa: E402
import busyfront  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
import workerask  # noqa: E402

DRY_RUN = os.environ.get("DRY_RUN") == "1"
ACTIONS = {"review-pause": "pause its review", "review-resume": "let its review go on first",
           "review-busy": "do that"}                   # {"action": what a dry run says it would do}


class Turn:
    """One Review now press's place: presses read GitHub side by side, then each goes in line once every press that
    came in before it has (or was refused), so the line keeps press order also when an earlier one reads longer."""
    lock, issued, low, finished = threading.Condition(), 0, 0, set()   # low: the first press not finished yet
    GRACE = 1.0                                           # seconds a press waits for the one the page sent before it
    arrived = {}                                          # page id -> its last press number that reached the server

    def __init__(self, page=None, sent=None):
        """page, sent: the page's id and the number of this press in its own order (the page counts them). Requests
        can reach the server in another order than the page sent them (an open connection beats a new one): a
        press waits, up to GRACE, for the page's press before it, so press order holds."""
        with Turn.lock:
            if page and isinstance(sent, int):
                Turn.lock.wait_for(lambda: Turn.arrived.get(page, 0) >= sent - 1, Turn.GRACE)
                Turn.arrived[page] = max(Turn.arrived.get(page, 0), sent)
                Turn.lock.notify_all()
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
    """Review now on a card: the PR in line for a full review (bin/background.py review_now: its size and daily
    limit say why it does not start; the working hours never hold it). Only that:
    several cards may be pressed at once, each put in line in press order. Returns (ok, message, start): start is
    the config to run the start step with once the answer is sent (start_later()), when it may start now: a first
    clone or a fetch takes a while, and the page shows the pass once it runs. turn: its Turn, taken as the request
    came in."""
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


def start(config):
    """background.start_now() after a press; what fails there it reports itself, the rest goes to errors.log here."""
    try:
        background.start_now(config)
    except Exception as failure:
        prwatch.report("background reviews", "error", f"A background review did not start: {failure}",
                       traceback.format_exc(), "The PR stays queued: the next check starts it.",
                       state_dir=config["state_dir"])


def start_later(config):
    """start() in a thread of its own, after the answer is sent; None: nothing to start."""
    if config:
        threading.Thread(target=start, args=(config,), daemon=True).start()


def front(config, key, said, page, set_at_once):
    """After a press that sent `key` ("web#78") to the front: with every worker of its queue busy, the question for the
    page ({"busy": busyfront.question()}), or the answer kept (auto_review.when_busy) done now; "add" kept past
    workerask.ALWAYS_PAST: {"busy": {..., "kept": "add"}}, the page asks only the workers' question, with its cost. said: the press's
    (ok, message, start); page: "dashboard", "panel" or "phone"; set_at_once: the dashboard's (a raise of the workers,
    saved). Returns (ok, message, start, the answer's extra fields)."""
    ok, message, begin = said
    if not ok or begin or DRY_RUN:
        return ok, message, begin, {}
    asked, how = busyfront.question(config, key), busyfront.when_busy(config)
    if asked is None or how == "wait":
        return ok, message, begin, {}
    if how == "ask" or not asked[how]:
        return ok, message, begin, {"busy": asked}
    if how == "add" and prwatch.at_once(config, asked["queue"]) >= workerask.ALWAYS_PAST:
        return ok, message, begin, {"busy": dict(asked, kept="add")}   # past it a raise says its cost every time
    done, then, begin, extra = answer(config, asked, how, page, set_at_once)
    return done, f"{message}; {then}", begin, extra


def answer(config, asked, how, page, set_at_once, ack=False):
    """The busy question's answer `how` ("pause", "add", "wait") for asked["key"]. ack: the workers' own question
    (past its ALWAYS_PAST) said yes. Returns (ok, message, start, extra: {"ask": that question} while it must come
    first)."""
    short = asked["key"].replace("#", " #")
    if how == "pause":
        ok, message, landed = busyfront.pause_for(config, asked["key"], f"the {page}")
        return ok, message, config if landed else None, {}
    if how == "add":
        busyfront.sent_first(config, asked["key"])
        n = prwatch.at_once(config, asked["queue"]) + 1
        result = set_at_once({"queue": asked["queue"], "n": n, "ack": ack or n <= workerask.ALWAYS_PAST},
                             f"{page}: busy question")   # this question was the raise's, with its quiet time
        if result.get("ask"):
            return False, result["message"], None, {"ask": result["ask"]}
        if not result["ok"]:
            return False, result["message"], None, {}
        return True, f"{result['message']}: {short} starts in the new one", config, {}
    return True, f"{short} waits at the front: it starts when a worker is free", None, {}


def keep(how, page):
    """"Do this every time": auto_review.when_busy saved as `how`. Returns what the message adds."""
    if prwatch.config_broken():
        return f"; not kept: {prwatch.config_broken()}"
    raw = prwatch.read_raw()
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    raw["auto_review"] = dict(review, when_busy=how)
    prwatch.save_config(raw, by=f"{page}: busy question, Do this every time")
    return "; done so every time from now (⚙ Settings → Reviews changes it)"


def action(config, request, page, set_at_once):
    """Pause, Resume and the busy question's answer: {"action": one of ACTIONS, "repo", "pr", and for the answer
    "how" (pause, add, wait), "always" (Do this every time), "ack" (the workers' own question said yes)}. Returns
    (HTTP code, the answer's fields, start: the config to run the start step with once it is sent, or None)."""
    kind, repo, number, how = request.get("action"), str(request.get("repo") or ""), request.get("pr"), request.get("how")
    if isinstance(number, bool) or not isinstance(number, int) or not any(r["name"] == repo for r in config["repos"]):
        return 400, {"ok": False, "message": "which PR?"}, None
    if kind == "review-busy" and how not in busyfront.ANSWERS:
        return 400, {"ok": False, "message": "pause, add or wait?"}, None
    if DRY_RUN:
        return 200, {"ok": True, "message": f"{repo} #{number}: would {ACTIONS[kind]} (dry run)"}, None
    key = f"{repo}#{number}"
    if kind == "review-pause":
        ok, message, landed = pausepass.pause(config, repo, number, f"the {page}")
        return 200 if ok else 409, {"ok": ok, "message": message}, config if landed else None
    if kind == "review-resume":
        ok, message, begin, extra = front(config, key, pausepass.resume(config, repo, number, f"the {page}"), page,
                                          set_at_once)
        return 200 if ok else 409, dict({"ok": ok, "message": message}, **extra), config if begin else None
    asked = busyfront.question(config, key)
    if asked is None:                                     # a worker came free meanwhile, or a paused one goes first
        ok, message, begin, extra = True, f"{key.replace('#', ' #')}: nothing to choose now: it is not waiting at " \
                                          "the front of a busy queue", config, {}
    else:
        ok, message, begin, extra = answer(config, asked, how, page, set_at_once, ack=request.get("ack") is True)
    if ok and request.get("always") is True:
        message += keep(how, page)
    return 200 if ok or extra else 409, dict({"ok": ok, "message": message}, **extra), begin
