"""My tickets: your Jira tickets, done or not, read at a check and kept in the state folder, the tab's words, and Start and Build it: PR Watch's own
session on a ticket, and its card's Send, choice and Stop (README.md beside it: what it takes, what it gives, the files it owns). Its Jira writes, the
moves Settings › Tickets › Jira moves maps (jiramoves.py), are move.py's. register(host) reads Jira after each check, in its own process (read.py);
routes(host, on, acts) are the tab's addresses, wired by the dashboard with what is on each ticket from its side (`on`) and what it does for a start
(`acts`: start.Acts); follow(host, state_dir, on, acts, facts) is their turn after each check (bin/ticketstart.py hooks it): a story's next subtask
(subtasks.py), the Jira moves of each point reached (move.follow()), then My tickets' flow, Plan and Build by themselves, and Ask for reviewers
(flow.py: the switches; `facts`: flow.Facts); step(), ask(), unask() and work() are what PR Watch's own session on a ticket reports in its folder
(work.py), and question() and decided() its questions for others (questions.py), through pr-watch-ctl.sh (bin/ticketctl.py), and before_push() stops
it for a ticket that left you (left.py); move_repo() moves it to the repo your user named (repomove.py); open_dialog() reads Claude Code's question
dialog open in its window from its transcript (dialog.py); claim() and unclaim() are yours (claims.py, bin/tickets/ticketclaim.py); taken() says who
is on a ticket (who.py). Your instructions, Settings › Tickets' list of your own rules and skills (instructions.py), have their own addresses
(instructionroutes.py); extra() writes them for a start and gives the sentence its first prompt adds (extraprompt.py). Start in my session, a row's
menu item, opens your own session on the ticket with the skill picked there (mysession.py). folder(), start_record(), started(), settle_start(),
session_of(), subtasks_of() and not_yours() are what a start of PR Watch's session takes from it (bin/ticketstart.py: the ticket's folder, the story's
kept start, starts.py, its subtasks from Jira, and which of them are not yours). shadow.py logs the state moves (states.py); door.py has the table
decide the session's step words, asks and clicks (Start, Resume, Stop, Build it), and checks the version a click carries."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Callable, Union

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import (answer as answers, answerround, architectask, autobuild, automode, autoplan, autoswitch, branches,  # noqa: E402
                     buildwait, claims,
                     decisions, dialog, dialogpick, door, drafts, extraprompt, failures, family, fields, finish, flow,
                     flowtables, groups, instructionroutes, jiracomments, jiramoves, keys, left, mergedend, move,
                     mysession, own, parts, pick, plan, prkeep, prs, prstates, questions, read, reminders, repomove, reviewers,
                     rules, search, shadow, skillload, start, starts, statemap, states, stop, storystart, subtasks, testing, triage, view, who, work as ticketwork)

FOLDER = fields.FOLDER                                 # its folder in the state folder
TABLES = (states.SESSION, states.STEP, prstates.PR, flowtables.QUESTION, flowtables.JIRA)   # its state tables
STEPS = ticketwork.STEPS                               # the steps its own session on a ticket reports, in order
round_of = ticketwork.round_of                           # a round of questions as one line, and each kept
PUSH = ticketwork.PUSH                                 # the step before the push: before_push() first
PLAN = plan.FILE                                       # its session's plan in the ticket's folder: a start then goes on
kept_read, read_path = read.kept, read.path          # the kept read of Jira, and its file in the state folder
SOURCE = read.SOURCE                                   # its failures' source in the Errors panel
TICKETS, READ = "/api/tickets", "/api/tickets/read"
START, BUILD = "/api/tickets/start", "/api/tickets/build"
AUTO = "/api/tickets/auto"                             # the card's Fully automatic switch (autoswitch.py)
ANSWER, STOP = "/api/tickets/answer", "/api/tickets/stop"   # the card's Send and Stop
MARK = "/api/tickets/mark"                             # the card's Accept, Write your own and Accept all (answerround.py)
QUESTION = "/api/tickets/question"                     # Send under a question for others (questions.py)
DECISION = "/api/tickets/decision"                     # Add a decision: an agreement with its link (decisions.py)
CHOOSE = "/api/tickets/choose"                         # the card's choice of Claude Code's question dialog
MINE = "/api/tickets/mine"                             # a row's Start in my session
GROUPS = "/api/tickets/groups"                         # My PRs' ticket groups (groups.py)
COMMENTS = "/api/tickets/comments"                     # the Jira comments of a story's card (jiracomments.py)
DRAFT = "/api/tickets/draft"                           # the text of a draft a question names (drafts.py)
INSTRUCTIONS, CHANGES = instructionroutes.INSTRUCTIONS, instructionroutes.CHANGES   # Settings › Tickets' list, changes
LOCAL = (INSTRUCTIONS + "/", MINE)                     # never from the phone: a path on the Mac, a text PR Watch's own
                                                       # session follows, a session opened on the Mac (LOCAL_ONLY)
Acts = start.Acts                                      # what the dashboard does for a start: launch, tell, ended, close
Facts = flow.Facts                                     # what My tickets' flow asks the top: working
RULES = flow.RULES                                     # Settings › Tickets' number and its rule
watched = pick.watched                                 # (config, name) -> the watched repo of that name, or None
finishes = flow.finishes                               # (config) -> Finish in Jira is on
Claimed = claims.Claimed                               # step() and ask() on a ticket you claimed: its session stops
FOLLOW = "My tickets' look after the check broke"      # its failure in the Errors panel
BROKE = "My tickets' {step} by itself broke"           # a step of My tickets' flow that broke, there too
MOVE = "My tickets' Jira moves broke"
FINISH = "My tickets' word to a session whose PR merged broke"
MERGED = "My tickets' end of a session whose PR merged broke"   # the session of a ticket whose PR merged, there too
Left = left.Left                                       # before_push() on a ticket that left you: its session stops
keep_pr_states = prkeep.keep                           # (state_dir, cards, {repo: check time}): My PRs' cards' turn
Gone = extraprompt.Gone                                # extra() with an instruction's file, skill or text gone


def answer(host: Host, state_dir: str, on: Callable[[dict], dict], acts: Acts, fresh: bool = False) -> dict:
    """The tab's answer (view.view()): the kept read, or with `fresh` Jira read first when it is older than one check
    (the tab opened: read.opened()).
    on(config) -> {key: {kind: what}}, who is on each ticket from the dashboard's side (who.py), asked only with a
    Jira login; acts: start.Acts, for the sessions of PR Watch's that ended (start.sweep()). While Plan is on, the
    tickets it starts next say "Queued · 1st" (autoplan.queued()). "flow": the stepper's three switches
    (flow.switches()). Each row's "menu": Start in my session or Open terminal (mysession.menus()), a story's or a
    ticket's of its own, never a subtask's; a story's Start or Resume (storystart.buttons()). "versions": {key: the
    version of its states} (door.versions()), sent back by the next Start, Build it, Send or Stop on that key.
    "questions": the sessions' questions for others (questions.listed()), newest first. Each row's and subtask's
    "side" has "decisions", its story's, newest first (decisions.mark()); a tab with no login has none."""
    config = dict(host.config(), state_dir=state_dir)
    login = read.signed(host, config)
    kept = read.opened(host, config, state_dir) if fresh else read.kept(state_dir)
    if kept.get("site") != read.site_of(config):
        kept = {}                                         # another site's read: none of yours
    mode = flow.on(config, flow.FULL)                     # Start's dialog opens on the switch
    asked = questions.listed(state_dir, host.clock(), read.site_of(config))   # Questions for others, at its top
    if not login:
        return dict(view.view(kept, login, {}, host.clock()), flow=flow.switches(config), startFull=mode,
                    versions=door.versions(state_dir), questions=asked)
    start.sweep(host, state_dir, acts)
    versions = door.versions(state_dir)                   # after the sweep: it moves the sessions that ended
    found = who.facts(state_dir, on(config))
    shown = own.lines(state_dir, found, acts.prompted, acts.dialog,
                      buildwait.taken(config, state_dir, kept), host.clock(), acts.live, full=mode)
    mine = {**autoplan.queued(config, state_dir, kept, found), **shown}
    menus = mysession.menus(state_dir, [head for head, _ in family.listed(kept)], found, acts.runs)
    heads = storystart.buttons(state_dir, kept, found)
    said = move.said(state_dir, host.clock())
    sorting = triage.words(state_dir, kept, found)
    marked = statemap.mark(view.view(kept, login, found, host.clock(), mine, menus, heads, said, sorting), state_dir)
    return dict(decisions.mark(marked, state_dir),
                flow=flow.switches(config), startFull=mode, versions=versions, questions=asked)


def _act(host: Host, on: Callable[[dict], dict], acts: Acts, which: str) -> Callable[[dict, str], tuple]:
    """The handler of a press, Start, Build it, Send, a choice, Stop or Start in my session (PRESSES): the request's
    {"key"} ("text" for Send; "id", "question", "choice" for a choice); its answer {"ok", "message" when not, "answer":
    the tab's answer after it}. A press of CLICKS (the answer) with a "version" other than the ticket's now is refused
    with door.STALE (409), the answer drawn again; Start, Build it and Stop check it in their own move."""
    def handle(request: dict, state_dir: str) -> tuple:
        asked = request or {}
        if which in CLICKS and door.stale(state_dir, str(asked.get("key") or ""), asked.get("version"), which):
            return 409, dict(start.no(door.STALE), answer=answer(host, state_dir, on, acts))
        status, said = PRESSES[which](host, state_dir, on, acts, str(asked.get("key") or ""), asked)
        return status, dict(said, answer=answer(host, state_dir, on, acts))
    return handle


CLICKS = (ANSWER, MARK)                                # the press that is a message: checked for the page's version only
PRESSES = {   # each press: (host, state_dir, on, acts, key, the request) -> (status, {"ok", "message" when not})
    START: lambda host, state_dir, on, acts, key, asked: storystart.start(   # "full": the dialog's choice (automode.py)
        host, state_dir, on, acts, key, full=asked["full"] if isinstance(asked.get("full"), bool) else None,
        version=asked.get("version")),
    AUTO: lambda host, state_dir, on, acts, key, asked: autoswitch.flip(host, state_dir, acts, key,
                                                                       asked.get("on") is True),
    BUILD: lambda host, state_dir, on, acts, key, asked: start.build(host, state_dir, acts, key,
                                                                     version=asked.get("version"), clicked=True),
    ANSWER: lambda host, state_dir, on, acts, key, asked: answers.answer(host, state_dir, acts, key,
                                                                        str(asked.get("text") or "")),
    MARK: lambda host, state_dir, on, acts, key, asked: answerround.mark(host, state_dir, acts, key,
                                                                         asked.get("marks") or []),
    STOP: lambda host, state_dir, on, acts, key, asked: stop.stop(host, state_dir, acts, key, asked.get("version")),
    QUESTION: lambda host, state_dir, on, acts, key, asked: questions.answer(
        host, state_dir, acts, key, str(asked.get("id") or ""), str(asked.get("text") or ""), str(asked.get("link") or "")),
    DECISION: lambda host, state_dir, on, acts, key, asked: decisions.press(
        host, state_dir, key, str(asked.get("text") or ""), str(asked.get("link") or "")),
    CHOOSE: lambda host, state_dir, on, acts, key, asked: dialogpick.choose(host, state_dir, acts, key, asked),
    MINE: lambda host, state_dir, on, acts, key, asked: mysession.start(host, state_dir, on, acts, key),
    jiramoves.MOVE: lambda host, state_dir, on, acts, key, asked: move.answer(
        host, state_dir, key, str(asked.get("point") or ""), asked.get("yes") is True),
}


def routes(host: Host, on: Callable[[dict], dict], acts: Acts) -> dict:
    """{(method, path): handler(request, state_dir) -> (status, answer)}:
        GET  /api/tickets         the tab's answer from the kept read
        POST /api/tickets/read    the same, Jira read first when its read is older than one check: the tab opened
        POST /api/tickets/start   Start (or Resume) on {"key"}: PR Watch's own session plans it, a story's subtasks
                                  one at a time (storystart.start())
                                  "full": the dialog's Fully automatic (true) or Build it, then I decide (false)
        POST /api/tickets/auto    Fully automatic on {"key", "on"}: the story's choice and its open PRs' switches
        POST /api/tickets/build   Build it on {"key"}: its session told
        POST /api/tickets/answer  Send on {"key", "text"}: your answer to its session's question (answer.py)
        POST /api/tickets/mark    Accept, Write your own or Accept all on {"key", "marks": [{"n", "accept" | "text" |
                                  "clear"}]}: answers kept; the whole round goes as one message with the last one
                                  (answerround.py)
        POST /api/tickets/stop    Stop on {"key"}: its session ends, its branch, worktree and plan stay (stop.py)
        POST /api/tickets/question  Send under a question for others on {"key", "id", "text", "link"}: their answer,
                                  with the link to where it was decided, to the session that asked (questions.py)
        POST /api/tickets/decision  Add a decision on {"key", "text", "link"}: kept as the story's (decisions.py)
        POST /api/tickets/choose  a choice on {"key", "id", "question", "choice"}: Claude Code's question dialog
                                  answered in its session's window (dialogpick.py)
        POST /api/tickets/mine    Start in my session on {"key"}: your own session on it (mysession.py)
        GET  /api/tickets/groups  ?keys=A-1,B-2: {"ok", "login", "tickets"}, one group per key asked and per story whose
                                  session runs, from the kept read (groups.py): My PRs groups its PRs by them
        GET  /api/tickets/draft   {"key", "name"}: the text of a draft a question names, only in that ticket's folder
                                  (drafts.py)
        GET  /api/tickets/comments {"key"}: the comments your Jira account posted on the story and its subtasks,
                                  newest first, read from Jira (jiracomments.py)
        GET  /api/map             ?repo=&number= or ?ticket=: a PR's or a ticket's kept states, done, now, to go (statemap.py)
        GET  /api/map/diagram     ?part=pr: one part of the picture without its style, which the map lights (statemap.py)
        GET  /api/tickets/jiramoves  Settings › Tickets' Jira moves: the rows, the project's statuses (jiramoves.py)
        POST /api/tickets/jiramoves/read   the same, the statuses read from Jira again
        POST /api/tickets/jiramove  Move or Not now on {"key", "point", "yes"}: a row's question (move.answer())
        GET  /api/tickets/instructions          your instructions, the watched repos, the installed skills and
                                                Start in my session's skill
        POST /api/tickets/instructions/add      {"kind", "where", "value"}: one more, at the list's end
        POST /api/tickets/instructions/edit     {"id", "where", "value"}: one changed, its kind kept
        POST /api/tickets/instructions/remove   {"id"}: one gone, a text's file with it
        POST /api/tickets/instructions/mine     {"skill"}: Start in my session's skill, "" for none
    Each change answers {"ok", "message" when not} and the list as GET gives it; it answers only on the Mac (LOCAL).
    Start, Build it, Send and Stop also take "version": the key's "versions" entry of the answer the page showed; an
    old one is refused with "This ticket changed: reload" (409, the answer drawn again)."""
    return {("GET", TICKETS): lambda query, state_dir: (200, answer(host, state_dir, on, acts)),
            ("POST", READ): lambda request, state_dir: (200, answer(host, state_dir, on, acts, fresh=True)),
            ("GET", GROUPS): lambda query, state_dir: (200, _grouped(host, on, acts, state_dir, _asked(query, "keys"))),
            ("GET", COMMENTS): lambda query, state_dir: jiracomments.listed(host, state_dir, _asked(query, "key")),
            ("GET", DRAFT): lambda query, state_dir: drafts.read(state_dir, _asked(query, "key"),
                                                                 _asked(query, "name")),
            ("GET", statemap.MAP): lambda query, state_dir: statemap.get(host, state_dir, query),
            ("GET", statemap.DIAGRAM): lambda query, state_dir: statemap.picture(query),
            **jiramoves.routes(host),
            **{("POST", path): _act(host, on, acts, path) for path in PRESSES},
            **instructionroutes.routes(host)}


def _asked(query: dict, name: str) -> str:
    """One value of a GET's query (urllib's parse_qs(): a list per name), "" when not there."""
    given = query.get(name) or [""]
    return str(given[0] if isinstance(given, list) else given)


def _grouped(host: Host, on: Callable[[dict], dict], acts: Acts, state_dir: str, asked: str) -> dict:
    """GET groups: {"ok", "login", "tickets"}: groups.groups() of the tab's kept answer, the started stories and the
    keys asked (a comma-separated list; only those that are Jira keys)."""
    config = dict(host.config(), state_dir=state_dir)
    wanted = [key for key in asked.split(",") if keys.KEY.fullmatch(key)]
    return {"ok": True, "login": read.signed(host, config),
            "tickets": groups.groups(answer(host, state_dir, on, acts), started(state_dir), wanted, read.site_of(config))}


def working_in(state_dir: str, repo: str) -> list:
    """The stories whose session (Start) starts or runs in that repo now, in worktrees of PR Watch's clone of it: no
    tidy-up of the clone meanwhile (bin/clonetidy.py)."""
    return starts.working_in(state_dir, repo)


def folder(state_dir: str, key: str) -> str:
    """The ticket's folder, $WORK of PR Watch's session on it; ValueError for a key that is no Jira key."""
    return ticketwork.folder(state_dir, key)


def start_record(state_dir: str, story: str) -> dict:
    """The story's start as kept: its "state" ("starting" once Start claimed it, "started", "failed", "ended") and the
    ticket it works on ("key"); {} with none (starts.py). `story` may be a part's "<STORY>@<repo>" (parts.py)."""
    return starts.every(state_dir).get(story) or {}


def builds_by_itself(config: dict, story: str | None) -> bool:
    """True while the story builds by itself (My tickets' automatic flow): Build by itself is on and PR Watch's own
    session holds the story (its start kept with its session, running or ended since). Each of its PRs then has a fix
    session of its own (bin/fixsession.py), never the story's."""
    return bool(story) and flow.on(config, flow.BUILD) and bool(start_record(config["state_dir"], story).get("session"))


# True while PR Watch's own session holds the story and it is Fully automatic, its own choice or the switch (automode.py): its PRs get
# a fix session at once (bin/fixsession.py), with Auto-fix and Auto-push on at first sight
fully_automatic = automode.fully_automatic
adopt_prs = automode.adopt_prs                         # (config, repo, {PR number: its ticket keys}) -> the
                                                       # "<repo>#<PR>" of those whose story is fully automatic


def started(state_dir: str) -> dict:
    """{story: its start as kept} of each whose session runs ("started"; starts.py)."""
    return {story: record for story, record in starts.kept(state_dir).items()
            if isinstance(record, dict) and record.get("state") == "started"}


def started_windows(state_dir: str) -> list:
    """The starts as kept, a story's and each part's ("<STORY>@<repo>"), whose session runs: who holds a window."""
    return [record for record in starts.every(state_dir).values()
            if isinstance(record, dict) and record.get("state") == "started"]


INLINE = answers.INLINE                                # characters an answer may have to go in the message itself
send_answer = answers.answer                           # (host, state_dir, acts, key, text) -> (status, answer): Send on a card (answer.py)
story_of = read.story_of                               # (state_dir, key) -> the story of a subtask in the kept read, else None
split_part = starts.split                              # ("ABC-1@web") -> ("ABC-1", "web"); ("ABC-1") -> ("ABC-1", None)
settle_start = starts.settle                           # (state_dir, story, was, value) -> True once the story's start
                                                       # is `value` (None: none) while still `was`; False: changed


def session_of(state_dir: str, key: str) -> dict | None:
    """The start of PR Watch's session on ticket `key`, its story's for a subtask, or None when none works on it."""
    return starts.of(state_dir, key, read.story_of(state_dir, key))[1]


def subtasks_of(host: Host, config: dict, story: str) -> list:
    """The keys of `story`'s subtasks, whoever's, read from Jira now (search.subtasks()): the guard of PR Watch's
    session on the story lets it push their branches too. [] with no Jira login. ValueError for a key that is no Jira
    key; raises core/jira.py's Failed."""
    return search.subtasks(host, read.site_of(config), story) if read.signed(host, config) else []


def subtasks_kept(state_dir: str, story: str) -> list:
    """The keys of `story`'s subtasks, whoever's, as the kept read has them (no Jira read): the Jira keys of PR Watch's
    session on the story, written again at each check (bin/sessiongrants.py)."""
    return [key for key, its in read.stories(state_dir).items() if its == story]


def extra(state_dir: str, repo: str, folder: str, skill: str) -> str:
    """At a start of PR Watch's session on a ticket in `repo`: your instructions for it written to <folder>/
    instructions.md; the sentence its first prompt adds, "" with none. Raises Gone: no start."""
    return extraprompt.write(state_dir, repo, folder, skill)


def skills(state_dir: str, repo: str, folder: str, skill: str) -> str:
    """At a start in `repo`: the skills the session has from its first message, written to <folder>/skills.md
    (skillload.py): `skill`, each your instructions name and the code and test skills those point to. The file's path,
    "" when `skill` is not installed."""
    return skillload.write(state_dir, repo, folder, skill)


def rules_lines(state_dir: str, key: str | None, repo: str) -> list:
    """A private review's start line naming your rules for the ticket of a PR that PR Watch's session on it made in
    `repo` (its instructions-shared.md, rules.py); [] with none."""
    return rules.start_lines(state_dir, key, repo)


def follow(host: Host, state_dir: str, on: Callable[[dict], dict], acts: Acts, facts: Facts) -> None:
    """After each check of the watcher, with a Jira login: each ticket whose PR merged has its session told to finish
    the delivery in Jira (finish.py, first, so the next subtask waits for it), then the sessions of PR Watch's that
    ended (start.sweep()), then each story whose ticket is over (its PR merged or closed, or it left you) starts the
    next subtask that waits for it, or, inside the working hours, one of an active sprint assigned to you since
    (subtasks.py), then each session whose ticket's PR merged ends after the stay-open time (mergedend.py), then
    each ticket's sessions in the other watched repos its plan names start, end and keep their PRs' order (parts.py),
    then each point of a ticket's work reached moves it in Jira, or asks (move.follow(), also outside the working hours). Then My tickets' flow, each step while its
    switch is on and inside the working hours: Build (autobuild.py), Ask for reviewers (reviewers.py), then Plan (autoplan.py). on,
    acts: as answer()'s; facts: Facts. Never raises: each step that breaks goes to the Errors panel on its own, and
    the others still run."""
    config = dict(host.config(), state_dir=state_dir)
    try:
        if not read.signed(host, config):
            return
        working = facts.working(config)
    except Exception as failure:                          # a broken file, the clock: the next check tries again
        failures.failed(host, state_dir, FOLLOW, failure)
        return
    reads = prs.Reads(host)                               # each ticket's PR asked once this check
    for what, step in ((FINISH, lambda: finish.follow(host, state_dir, on, acts, reads)),
                       (FOLLOW, lambda: subtasks.follow(host, state_dir, on, acts, working, reads)),
                       (MERGED, lambda: mergedend.end(host, state_dir, acts, reads)),
                       (parts.BROKE, lambda: parts.follow(host, state_dir, acts, reads)),
                       (MOVE, lambda: move.follow(host, state_dir)),
                       (BROKE.format(step="Build"), lambda: autobuild.build(host, state_dir, acts, working)),
                       (BROKE.format(step="Ask for reviewers"), lambda: reviewers.ask_all(host, state_dir, on, working)),
                       (BROKE.format(step="Plan"), lambda: autoplan.plan(host, state_dir, on, acts, working)),
                       ("My tickets' state check broke", lambda: shadow.follow(host, state_dir))):
        try:
            step()
        except Exception as failure:                      # a full disk, a broken file: the next check tries again
            failures.failed(host, state_dir, what, failure)
            continue
        failures.worked(host, state_dir, what)


def not_yours(state_dir: str, subtasks: list) -> list | None:
    """The keys in `subtasks` not yours now, by the kept read: a story's start keeps them as its "theirs", which
    before_push() does not count as reassigned (left.py); None when that read failed or is none."""
    return left.not_yours(state_dir, subtasks)


def before_push(host: Host, state_dir: str, key: str) -> None:
    """Before PR Watch's session on ticket `key` pushes (its step PUSH): raises Left when the ticket left you since
    its start, reassigned, Done or out of its sprint, its why kept for the row; nothing while it is yours. ValueError
    for a key that is none."""
    shadow.after(states.CHECK, state_dir, key, left.check, host, state_dir, key)


def step(state_dir: str, key: str, name: str, at: datetime) -> dict:
    """PR Watch's session on ticket `key` starts step `name` (STEPS); ValueError for a key or step that is none,
    Claimed for a ticket you claimed, states.Refused when the table has no row for the step from where the ticket is
    (door.py): nothing kept then."""
    ticketwork.checked(name)
    ticketwork.hold(state_dir, key)
    door.said(state_dir, key, name)
    return shadow.after(states.BY_SESSION, state_dir, key, ticketwork.step, state_dir, key, name, at)


def ask(state_dir: str, key: str, question: Union[str, list], at: datetime) -> dict:
    """That session asks you `question` (or a round: a list of {"question", "recommended", "why"}) and waits;
    ValueError for a key that is none or a question that is no line,
    Claimed for a ticket you claimed, states.Refused when the ticket is in no state it may ask in (door.py)."""
    ticketwork.round_of(question) if isinstance(question, list) else ticketwork.asked(question)
    ticketwork.hold(state_dir, key)
    door.said(state_dir, key, "ask")
    return ticketwork.ask(state_dir, key, question, at)


question, decided = questions.asked, questions.read   # a session's question for others, and what it read of the answer
blocking_questions, questions_listed = questions.blocking, questions.listed   # the ones that stop a ticket; every one
decision_lines, decisions_print = decisions.lines, decisions.print_of   # a story's decisions, for its PRs' reviews
decisions_against = architectask.against               # a review's "against" verdicts asked of the architect


def unask(state_dir: str, key: str, why: str, at: datetime) -> dict:
    """That session takes back its open question, answered elsewhere, with `why` (actions.log); ValueError for a key
    that is none, no open question or no why, Claimed for a ticket you claimed."""
    kept = ticketwork.unask(state_dir, key, why, at)
    door.said(state_dir, key, "unask")
    return kept


def move_repo(host: Host, state_dir: str, acts: Acts, key: str, repo: str) -> str:
    """PR Watch's session on ticket `key` moves to the watched repo `repo` your user named: it ends, and a new one
    starts there with the ticket's notes (repomove.py). Its words; ValueError with why when refused, Claimed for a
    ticket you claimed."""
    return shadow.after(states.BY_SESSION, state_dir, key, repomove.move, host, state_dir, acts, key, repo)


def claim(state_dir: str, key: str, by: str, at: datetime) -> tuple:
    """You are on ticket `key` (`by`: who ran it): (True, {"by", "at"}), or (False, the claim kept before). PR Watch
    starts nothing on it, and its own session on it stops before its next step. ValueError for a key that is none."""
    return shadow.after(states.BY_YOU, state_dir, key, claims.claim, state_dir, key, by, at)


def unclaim(state_dir: str, key: str) -> dict | None:
    """You let ticket `key` go: the claim that went, or None when it had none. ValueError for a key that is none."""
    return shadow.after(states.BY_YOU, state_dir, key, claims.unclaim, state_dir, key)


def taken(host: Host, state_dir: str, on: Callable[[dict], dict], key: str) -> dict | None:
    """Who is on ticket `key`, as its row says it ({kind, text, href or title}), or None: PR Watch may start on it.
    on: as answer()'s. A subtask's story counts too (who.FROM_STORY). The branches are those of the last look (after
    each Jira read); Start looks again first (start.start()), and Resume leaves out its own session's branch and PR."""
    found = who.facts(state_dir, on(dict(host.config(), state_dir=state_dir)))
    return view.now_line(who.first(found, key, read.story_of(state_dir, key)), host.clock())


def opened(state_dir: str, key: str) -> dict | None:
    """The session Start in my session opened last on ticket `key` ({"session", "name", "tmux", "where", "repo",
    "skill", "at"}), or None (mysession.py)."""
    return mysession.kept(state_dir).get(key)


def checked(key: str) -> str:
    """The key; ValueError for one that is no Jira key (it would name another folder or record)."""
    return keys.checked(key)


def work(state_dir: str, key: str) -> dict:
    """What that session said: {"step", "stepAt", "question", "askedAt"} as kept, and "plan" (its plan.md's facts)."""
    return ticketwork.record(state_dir, key)


def read_claimed(host: Host, config: dict, state_dir: str, at: str) -> dict:
    """Jira read for the try a check claimed at `at`, in a process of its own (bin/ticketread.py), unless another
    reader took it over; the kept read after (read.py)."""
    return read.run(host, config, state_dir, at)


def open_dialog(transcript: str | None) -> dict | None:
    """Claude Code's question dialog open in the session whose transcript is at that path, or None (dialog.py)."""
    return dialog.read_transcript(transcript)


def register(host: Host) -> None:
    """Its block of config.json, "tickets" (My tickets' flow: flow.DEFAULTS). Reads Jira after each check of the
    watcher, logged in, in a process of its own (read.at_check()); then, at the first check after a read that worked,
    looks for the branches on origin that name its tickets."""
    automode.register(host)
    host.on("settings", lambda: {flow.BLOCK: dict(flow.DEFAULTS, jira_moves=jiramoves.DEFAULT)})
    host.on("check", lambda config, state_dir, at: read.at_check(host, config, state_dir))
    host.on("check", lambda config, state_dir, at: branches.fresh(host, config, state_dir))
    host.on("check", lambda config, state_dir, at: prkeep.merged(state_dir))
    host.on("check", lambda config, state_dir, at: reminders.due(host, config, state_dir))

# ---------- the modules moved in whole (core/moved.py): `from tickets.api import ticketauto` ----------
from core import moved  # noqa: E402
MODULES = ("newkeys", "startlog", "ticketauto", "ticketclaim", "ticketflow", "ticketlabels", "ticketprompt", "ticketroot")
__getattr__ = moved.reach(__name__, MODULES)
