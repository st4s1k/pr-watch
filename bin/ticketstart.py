#!/usr/bin/python3
"""Start on My tickets: PR Watch's own Claude session on a ticket, one per story, the steps outside the tickets plugin
(bin/tickets/start.py keeps the start and calls these through ACTS: launch, tell, ended, prompted; window() is Open
terminal's on the ticket's card). ACTS' mine is Start in my session's: your own session, not PR Watch's
(bin/ticketmine.py).

The session runs in a worktree of PR Watch's own clone at origin's main (<state_dir>/checkouts/.dev/<repo>-<STORY>,
or <repo>-<KEY> for a story's subtask that came after another; never your checkout; a Resume takes up the one there),
in a window named by its job, key and repo (bin/sessions/: "plan-<KEY>-<repo>", "build-" from Build it, "-2" for a second
one), by its own ticket's key, a subtask's too: once its PR opens, the PR's card finds it as the ticket's dev session (bin/ticketsession.py), so no second one starts there.
It follows PR Watch's skill pr-implement (reads, plans, asks you, waits for Build it), with the model of Settings ›
Reviews › Model per review's "Planning a ticket" (bin/reviews/models.py); at Build it, when "Building a ticket" names another model or effort, its window
starts again in the same conversation (`--resume`) on that row's, Build it its first message (Acts.switch()); and
PR Watch's guard (bin/guard/): it writes only in its worktree, the ticket's
folder (<state_dir>/tickets/<KEY>/) and the temp folder, pushes only to a branch with the key in its name (a story
built as itself: also a key of its subtasks, read from Jira at the launch, story_keys()), never merges, and writes to
Jira only a comment or a move on its ticket, its story and the story's subtasks (family_keys()). Its guard reads the file of what PR Watch gives it after its launch (devhands.grants_path()), which its end
drops. Your instructions (Settings › Tickets) come on top of the skill: written to the
ticket's folder as instructions.md at each start, the first prompt names that file; one whose file is gone stops the
start, and the row says which (bin/tickets/extraprompt.py). Its start and end are lines in sessions.log (Activity's models of the week), its
end written here (ended(), close()), as no review record holds it. A story's next subtask, once the PR of the one
before is open (bin/tickets/subtasks.py), gets a new session in a worktree of its own, as the guard's limits name one
subtask; its first prompt names that PR and its branch: the base when Jira says it needs it, else the session's
choice (base_said()).
A session your user named another repo for (`pr-watch-ctl.sh repo`, bin/tickets/repomove.py) moves: its start ends
the old session, removes its worktree when it holds no work of its own, and starts in the named repo, its first prompt
a Resume that says why and to read the notes first. A ticket whose plan names another watched repo gets a session
there too, a part (bin/tickets/parts.py: its record "<STORY>@<repo>"): its worktree <repo>-<STORY>, its name
"plan-<STORY>-<repo>", its first prompt its change and the story's session, which plans. register(host) gives the watcher's check that turn
(bin/pr-watchd.py), so it comes without the tab open.

    ticketstart.py run <STORY or STORY@repo> <state folder>
"""
import os
import sys
import traceback
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import paneinput, tmux, usagewait  # noqa: E402
from guard import api as guard  # noqa: E402
import devhands  # noqa: E402
import fixsession  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from sessions import api as sessions  # noqa: E402
from tickets.api import ticketauto  # noqa: E402
import ticketfacts  # noqa: E402
from tickets.api import ticketflow  # noqa: E402
import ticketgoon  # noqa: E402
import ticketmine  # noqa: E402
import ticketsession  # noqa: E402
from devsession.api import tiekey  # noqa: E402
from tickets.api import ticketprompt as _ticketprompt  # noqa: E402
BUILT, WAIT, base_said, part_said = _ticketprompt.BUILT, _ticketprompt.WAIT, _ticketprompt.base_said, _ticketprompt.part_said
import sendreport  # noqa: E402
import storystatus  # noqa: E402
from tickets import api as tickets  # noqa: E402
from tickets import startlog  # noqa: E402

SOURCE = "My tickets"                                  # in the Errors panel
SKILL = "pr-implement"                                 # PR Watch's own skill, the one its session follows
ENDER = "tickets"                                      # sessions.log: this module writes its end
INTRO = ("pr-watch started this session to implement {key}: {title}{story}. {pressed} "
         "The repo pr-watch picked: {repo} ({why}). You work in a worktree of {repo} at origin's main made for you "
         "({where}), never the person's own checkout; they may watch here. The ticket's folder, $WORK in the skill: "
         "{folder}. Follow the {skill} skill, pr-watch's own rules, except where your user's instructions (instructions.md, "
         "when it is named below) win over it. Their other skills and workflow are tied to their folders: use none "
         "they did not add there. pr-watch's folder, $PRW in that skill: {prw}. {now}")
STARTED_BY = {"Start": "Your user pressed Start on My tickets.", "Resume": "Your user pressed Resume on My tickets.",
              "plan": "Your user's Plan switch on My tickets started it by itself.",
              "finish": "Its PR merged; PR Watch started it again to finish the delivery: read $WORK/notes.md, then "
                        "wait for PR Watch's merged message."}   # a start's "auto" names one
FINISHES = " Finish in Jira: {state}."                 # Settings › Automation's switch: off, no Jira write after the merge
PLAN_NOW = "Plan now: read, plan, then stop and wait for pr-watch's word Build it."
GO_ON = ("A session of pr-watch's worked on it before: its plan is $WORK/plan.md, its notes $WORK/notes.md, its "
         "branch may be in your worktree. Go on from where they stop.")
MOVED = "Resume: your user named {repo} as the repo for it, so pr-watch moved its session here from {old}."
NOTES_FIRST = ("A session of pr-watch's began it in {old}: read its notes, $WORK/notes.md, first. Its plan was for {old} "
               "and is gone. ")
MOVED_OFF = "your user named {repo}: pr-watch moved its session there"   # the old session's end in sessions.log
UNLISTED = "{key}: its session's guard holds {key} only: Jira did not list its subtasks ({why})"
UNLISTED_FAMILY = ("{key}: its session writes to Jira on {key} and its story {story} only: Jira did not list the "
                   "story's subtasks ({why})")


class Hands(devhands.Hands):
    """devhands.Hands with the one Jira read a start on a ticket makes (its story's subtasks); run() takes another
    for the tests."""

    def subtasks(self, config, key):
        """The keys of `key`'s subtasks, whoever's, from Jira now (tickets.subtasks_of())."""
        return tickets.subtasks_of(prwatch.HOST, config, key)


def worktree_path(config, repo_name, story, held=None):
    """The story's worktree; one of its own for a subtask that came after another (held["after"]): the PR before
    may still be open, its worktree on its branch."""
    unit = held["key"] if held and held.get("after") else story
    return os.path.join(config["state_dir"], "checkouts", devhands.DEV, f"{repo_name}-{unit}")


def first_prompt(config, story, held, where, extra=""):
    """The session's first prompt: the ticket, the repo and why, its folders, the skill; a Resume says to go on.
    extra: the sentence of your instructions (tickets.extra()), "" with none."""
    key, folder = held["key"], tickets.folder(config["state_dir"], held["key"])
    again = os.path.exists(os.path.join(folder, tickets.PLAN))
    now = part_said(held) if held.get("part") else GO_ON + (BUILT if held.get("build") else WAIT) if again \
        else PLAN_NOW
    now += base_said(held)
    now += f" {extra}" if extra else ""
    now += FINISHES.format(state="on" if tickets.finishes(config) else "off")
    pressed = "" if held.get("part") else STARTED_BY.get(
        "Resume" if again and held.get("auto") != "finish" else held.get("auto") or "Start", STARTED_BY["Start"])
    moved = held.get("from")
    if moved:                                             # the repo your user named (bin/tickets/repomove.py)
        pressed, now = MOVED.format(repo=held["repo"], old=moved["repo"]), NOTES_FIRST.format(old=moved["repo"]) + now
    return INTRO.format(key=key, title=held.get("title") or "", story=f", a subtask of {story}" if story != key else "",
                        pressed=pressed, repo=held["repo"], why=held.get("why") or "",
                        where=where, folder=folder, skill=SKILL, prw=prwatch.REPO_DIR, now=now)


def spawn(config, story):
    """run() in a process of its own that outlives the press (devhands.spawn())."""
    key = tickets.start_record(config["state_dir"], story)["key"]   # the ticket's folder: a part's is its own
    folder = tickets.folder(config["state_dir"], key)
    os.makedirs(folder, exist_ok=True)
    pid = devhands.spawn(os.path.abspath(__file__), config["state_dir"], story,
                         log=os.path.join(folder, startlog.LOG))
    startlog.kept(config["state_dir"], key, pid)


def run(config, unit, now=None, hands=None):
    """The start of `unit`, a story or a part ("<STORY>@<repo>"), claimed by Start ("starting"): (True, what it did)
    or (False, why). A why is kept as the start's failure, which the row says with Start again; what broke unforeseen
    is also a warning in Errors."""
    hands, now = hands or Hands(), now or prwatch.clock()
    story, part = tickets.split_part(unit)
    held = tickets.start_record(config["state_dir"], unit)
    if held.get("state") != "starting":
        return False, "not claimed"
    try:
        waits = prwatch.HOST.held(config, reviews.BUILDING if held.get("build") else reviews.PLANNING, now)
        if waits:                                         # a limit of the Usage tab: the row says which and when
            raise devhands.Refused(usagewait.says(waits, now))
        record = begin(config, story, held, now, hands, part)
    except Exception as failure:
        refused = isinstance(failure, devhands.Refused)
        why = str(failure) if refused else f"it broke: {prwatch.one_line(failure, 160)}"
        if not refused:
            prwatch.report(SOURCE, "warning", f"{held['key']}: the start of PR Watch's session broke: "
                           f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                           state_dir=config["state_dir"])
        tickets.settle_start(config["state_dir"], unit, held, dict(held, state="failed", error=why,
                                                                   at=now.strftime(prwatch.STAMP)))
        prwatch.log_action(config["state_dir"], f"{held['key']}: PR Watch could not start its session: {why}")
        return False, why
    if not tickets.settle_start(config["state_dir"], unit, held, record):   # its start was given up meanwhile
        tmux.kill(record["tmux"])
        return False, "given up"
    reviews.session_started(config, {"tmux": record["tmux"], "session": record["session"], "repo": record["repo"],
                                     "kind": record["kind"], "model": record["model"], "effort": record["effort"]},
                            now, job=f"{record['kind']} {held['key']}", ender=ENDER)
    take_ticket(config, story, record, now)
    prwatch.log_action(config["state_dir"], f"{held['key']}: PR Watch started its session in {record['where']} "
                                            f"(tmux {record['tmux']}, {reviews.model_word(record) or 'its model'})")
    return True, f"started {held['key']}'s session"


def take_ticket(config, story, record, now):
    """The session just started is the story's in its repo, in place of one that ended (a restart's resume), so it
    can open its PRs and Auto-fix starts no other. One that still runs stays; a story that builds by itself has fix
    sessions per PR instead (bin/fixsession.py)."""
    key = tiekey.of(story, record["repo"])
    if ticketsession.live(ticketsession.read(config).get(key) or {}) or fixsession.automatic(config, story):
        return
    ticketsession.claim(config, key, record, "PR Watch started it on My tickets", now, by=ticketsession.STARTED)


def leave(config, held, hands):
    """A start that moves the session to the repo your user named ends the old one first (its "from"), and removes its
    worktree when it holds no work of its own."""
    old = held.get("from")
    if old:
        ACTS.close(config, old, MOVED_OFF.format(repo=held["repo"]))
        hands.leave(old["where"])


def story_subtasks(config, key, story, hands):
    """The keys of the subtasks of `story` (ticket `key`'s story, or the ticket itself), read from Jira at the launch,
    never from the ticket's folder, which the session writes; None when Jira cannot say, with why in actions.log."""
    try:
        return list(hands.subtasks(config, story))
    except Exception as failure:                          # Jira down or its login refused: the start goes on
        said = UNLISTED if key == story else UNLISTED_FAMILY
        prwatch.log_action(config["state_dir"], said.format(key=key, story=story, why=prwatch.one_line(failure, 160)))
        return None


def story_keys(key, story, subtasks):
    """The keys the session's guard takes as its own for a push: the ticket's; for a story built as itself, its
    `subtasks`' too, so it may push a subtask's branch (on 2026-10-15 a story's session built its subtask on the
    subtask's branch, and the guard refused the push). A subtask's session holds its own key: the story's other
    subtasks get sessions of their own."""
    if key != story or subtasks is None:
        return [key]
    return list(dict.fromkeys([key, *subtasks]))


def family_keys(key, story, subtasks):
    """The keys the session comments on and moves in Jira: its ticket's, the story's and the story's `subtasks`'
    (the maintainer, 2026-10-16: "yes change guard")."""
    return list(dict.fromkeys([key, story, *(subtasks or [])]))


UNREAD = object()                                         # limits_of(): its subtasks not read yet


def limits_of(config, story, held, hands, where, session, subtasks=UNREAD):
    """The guard's limits of the session on ticket held["key"] in worktree `where`: that folder and the ticket's, the
    keys of story_keys() and family_keys() (from `subtasks`, when read already), the grants file of `session`."""
    key = held["key"]
    if subtasks is UNREAD:
        subtasks = story_subtasks(config, key, story, hands)
    return guard.limits([where, tickets.folder(config["state_dir"], key)], keys=story_keys(key, story, subtasks),
                        jira_site=config.get("jira_site") or "", more=devhands.grants_path(config, session),
                        jira_keys=family_keys(key, story, subtasks))


def status_of(config, key):
    """The file the session's status line prints: its PRs' state (bin/storystatus.py), in the ticket's folder."""
    return os.path.join(tickets.folder(config["state_dir"], key), storystatus.FILE)


def system_of(config, record):
    """The skills file of the session in `record`, for a window that starts again on the same conversation (see
    tickets.skills()); "" when the folder or the skill is gone."""
    try:
        return tickets.skills(config["state_dir"], record.get("repo"), tickets.folder(config["state_dir"], record["key"]),
                              SKILL)
    except (OSError, tickets.Gone):
        return ""


def begin(config, story, held, now, hands, part=None):
    """The steps of a start, cheapest first: the started record. Raises Refused with why. A move's old session ends
    only after every step that can refuse, just before the launch. part: a part's repo (its name says it)."""
    repo = devhands.watched(config, held.get("repo"))
    startlog.step("checks")
    hands.ready(config, now, SKILL)
    folder = tickets.folder(config["state_dir"], held["key"])
    os.makedirs(folder, exist_ok=True)
    try:
        extra = tickets.extra(config["state_dir"], repo["name"], folder, SKILL)
    except tickets.Gone as gone:                          # read fresh at each start: no start without it
        raise devhands.Refused(str(gone)) from None
    system = tickets.skills(config["state_dir"], repo["name"], folder, SKILL)
    startlog.step("worktree")
    where = hands.at_main(config, repo, worktree_path(config, repo["name"], story, held))
    own = story if part else held["key"]                   # a subtask's session is named and placed by its own key
    session = str(uuid.uuid4())
    startlog.step("guard")
    subtasks = story_subtasks(config, held["key"], story, hands)
    keys = story_keys(held["key"], story, subtasks)
    limits = limits_of(config, story, held, hands, where, session, subtasks)
    flags, model = reviews.model_chosen(config, reviews.BUILDING if held.get("build") else reviews.PLANNING)
    leave(config, held, hands)
    startlog.step("window")
    prompt = first_prompt(config, story, held, where, extra) + reviews.standing_paragraph(model)   # on Opus: last
    with sessions.reserved(config["state_dir"], "build" if held.get("build") else "plan", repo["name"], ticket=own) as name:
        hands.launch(config, repo, name, where, session, name, prompt, limits, flags, system=system, status=status_of(config, held["key"]))
    known = keys[1:] or (held.get("subtasks") if held["key"] == story else None)   # Jira silent: the ones it had
    subtasks = {"subtasks": known} if known else {}        # their steps and questions are the session's too
    return dict({field: value for field, value in held.items() if field not in ("from", "subtasks")}, state="started",
                session=session, name=name, tmux=name, where=where, at=now.strftime(prwatch.STAMP), **subtasks,
                **theirs_at_start(config, held, known), **model)


def theirs_at_start(config, held, known):
    """{"theirs": the subtasks in `known` not yours when the story's session first began on them}: kept across its
    Resumes, so one yours then and reassigned since still stops before the push (bin/tickets/left.py); {} with none
    known or no kept read."""
    if "theirs" in held:
        return {"theirs": held["theirs"]}
    theirs = tickets.not_yours(config["state_dir"], known or [])
    return {"theirs": theirs} if known and theirs is not None else {}


def window(config, key):
    """Open terminal's session for ticket `key` (My tickets' card, dashboard/termsession.py): {"name", "session",
    "attach"} of PR Watch's session on it while its window runs, else None."""
    record = tickets.session_of(config["state_dir"], key)
    if not record or record.get("state") != "started" or not tmux.alive(record["tmux"]):
        return None
    return {"name": record["tmux"], "session": record["session"], "attach": tmux.attach_command(record["tmux"])}


def drop_grants(config, record):
    """What its session was given after its launch goes, with it (devhands.drop_grants())."""
    if record.get("session"):
        devhands.drop_grants(config, record["session"])


class Acts:
    """What the dashboard does for the tickets plugin's starts (bin/tickets/start.py: Acts)."""

    def launch(self, config, story):
        spawn(config, story)

    def tell(self, config, record, text, once=""):
        """Build it and your answer (`once`: its mark), through the one door (bin/reviews/tell.py): the session's own
        socket, or its window, once; a send that failed or got no answer in time is in Errors."""
        return sendreport.checked(config, record, reviews.tell(config, record, text, once))

    def switch(self, config, record, text, story, hands=None, now=None):
        """Build it where Settings' "Building a ticket" names another model or effort than the session runs on: its
        window starts again, in the same conversation (`--resume` its id), on that row's flags and the same guard,
        `text` its first message. Returns the record's new {kind, model, effort}, or None when it runs on that row's
        already: nothing restarts and the caller tells it the word. Raises when the window cannot start again (the
        session is then gone, its next check says how it ended)."""
        row = reviews.model_of(config, reviews.BUILDING)
        if (record.get("model"), record.get("effort")) == (row["model"], row["effort"]):
            return None
        hands, now = hands or Hands(), now or prwatch.clock()
        flags, model = reviews.model_chosen(config, reviews.BUILDING)
        repo = devhands.watched(config, record.get("repo"))
        key, session = record["key"], record["session"]
        limits = limits_of(config, story, record, hands, record["where"], session)
        hands.launch(config, repo, record["tmux"], record["where"], session, record.get("name"), text, limits, flags,
                     system=system_of(config, record), resume=True,
                     status=status_of(config, key))
        reviews.session_started(config, {"tmux": record["tmux"], "session": session, "repo": record["repo"], **model},
                                now, job=f"building {key}", ender=ENDER)
        prwatch.log_action(config["state_dir"], f"{key}: PR Watch's session went on as building "
                                                f"({reviews.model_word(model) or 'its model'})")
        return model

    automatic = staticmethod(ticketauto.switch)       # the card's Fully automatic switch: the open PRs' Auto-fix and Auto-push

    def ended(self, config, record):
        """How its session ended, "" while it runs. Once said, its window closes and sessions.log has its end; its
        worktree stays, for Resume."""
        how = tmux.ended(record["tmux"])
        if how:
            tmux.kill(record["tmux"])
            reviews.session_ended(config, {"tmux": record["tmux"]}, how)
            drop_grants(config, record)
        return how

    def process(self, config, record):
        """True while its session has a live process, False when none, None when Claude Code's list cannot be read."""
        from health import api as health                  # here, as promptwait: only a session that runs needs it
        found = health.sessions()
        if found is None or not record.get("session"):
            return None
        return any(one["session"] == record["session"] for one in found)

    def close(self, config, record, why):
        """Its session ends, `why` its end in sessions.log: its worktree stays, for its PR's branch and a Resume."""
        tmux.kill(record["tmux"])
        reviews.session_ended(config, {"tmux": record["tmux"]}, why)
        drop_grants(config, record)

    def mine(self, config, key, repo, name, prompt):
        """Start in my session: your own session on the ticket, in your folder (bin/ticketmine.py)."""
        return ticketmine.open_session(config, key, repo, name, prompt)

    def runs(self, record):
        """True while that session's window runs."""
        return ticketmine.runs(record)

    def prompted(self, record):
        """True while Claude Code's list shows the record's session waiting on a prompt in its window: its auto mode
        fell back to asking (devhands.ticket_rules())."""
        import promptwait                                 # here: its import is heavy, and only a session needs it
        return bool(promptwait.prompted(record.get("session")))

    def dialog(self, record):
        """Claude Code's question dialog open in the record's session's window, read from its transcript."""
        from health import api as health                  # here, as promptwait: only a session that runs needs it
        return tickets.open_dialog(health.transcript(record["session"])) if record.get("session") else None

    def live(self, state_dir, record, stage=None):
        """What the record's session does and waits for, one line (bin/sessionlive.py), None without a session. stage:
        the step it is at now, "Planning" or "Building" (tickets/own.py)."""
        if not record.get("session"):
            return None
        import sessionlive                                # here: only a ticket whose session runs needs it
        from health import api as health
        return sessionlive.of(state_dir, record["session"], record.get("name"), health.sessions(), prwatch.clock(), stage)

    def press(self, record, keys):
        """Each key pressed in the record's session's window (its tmux), in order: a choice of its dialog."""
        return bool(record.get("tmux")) and paneinput.keys(record["tmux"], keys)


ACTS = Acts()


def register(host):
    """The watcher's turn for My tickets' starts after each check (tickets.follow()): the sessions that ended, a
    story's next subtask once the one before is over, then My tickets' flow (bin/tickets/ticketflow.py: its facts); then an
    Opus session idle with its steps open is told to go on (bin/ticketgoon.py); last, what PR Watch's running sessions
    hold under this release (bin/sessiongrants.py)."""
    import sessiongrants                                 # here: it reads Auto-fix's starts, which lean on this module
    host.on("check", lambda config, state_dir, at: tickets.follow(host, state_dir, ticketfacts.on, ACTS,
                                                                  ticketflow.FACTS))
    ticketgoon.register(host)                            # then its session, idle with its steps open, told to go on
    sessiongrants.register(host)


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "run":
        sys.exit(__doc__)
    config = prwatch.load()
    if devhands.same_state(config, args[2]):
        run(config, args[1])


if __name__ == "__main__":
    main()
