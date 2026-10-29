"""The one switch table: every switch's name, the flow step it belongs to, its config key and its words, written here
once. The dashboard, the menu-bar panel, Settings › Automation, the tour, settings.log, pr-watch-ctl.sh and the PR
card read it (dashboard/pages.py puts words() into the page, ui/switchhelp/ shows it); no name or help text is written
anywhere else (bin/settings/tests/test_switchhelp.py greps for one). The words: `short`, one sentence (Automation's
first line, the tour's text), then `on` and `off`, what each gives, in the "?" after the name, with its default (DECISIONS:
"Every option says what it gives and when you need it, first"); ui/switchhelp/ writes the tooltip from them. Settings keeps its own help line under each field and
shows no circle.

A row's name is the one the PR card shows (Auto-fix, Auto-push, Auto-rebase, Auto-merge); a switch not on the card keeps
its Settings name. `step` is the short name the flow gives it (Review, Fix, Push, Merge; My tickets' Plan, Build).
`key` is the config key (dotted), None for a repo's, a PR's or a ticket's own switch; a key that is a switch of config.json
ends in `.on` (every switch is kept as `{"on": …}`, read by switches.on()). A row's default is None, read
from `key` in config.json's defaults (defaults.py), so the words follow a changed default, or True/False for a switch
kept outside them: a repo's two switches are on unless turned off there (switches.py), a PR's own Auto-fix and
Auto-push start off, on at first sight for a PR of a Fully automatic ticket (Start's dialog,
bin/tickets/ticketauto.py), Merge off (bin/automerge/: its defaults are its own), and My tickets' three off
(bin/tickets/flow.py).

The maintainer: "tooltip question circles near the toggles explaining what they do", then (2026-10-27) "Each switch
has one name and one help text, from one table".
"""
from __future__ import annotations

import sys
from typing import Any, Dict, NamedTuple, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings.defaults import AUTO_DEFAULTS, DEFAULTS  # noqa: E402


class Switch(NamedTuple):
    id: str                                            # what the page asks for
    key: Optional[str]                                 # the config key (dotted); None: not in config.json
    name: str                                          # the one name, everywhere
    step: str                                          # its short name in a flow ("Fix"), else ""
    default: Optional[bool]                            # None: key's default in config.json's defaults
    short: str                                         # one sentence; "": the switch is not in Settings › Automation
    on: str
    off: str


SWITCHES = (
    Switch("auto_review", "auto_review.on", "Automatic review", "", None,
           "A new PR or push of a teammate's gets a review by itself.",
           "Claude reviews new PRs and new pushes by itself, in the repos whose own Auto review is on: its comments on "
           "others' PRs go to GitHub, your own PRs get a private review on My PRs. It uses your Claude plan.",
           "PRs are reviewed only when you ask: no review starts by itself (no usage), and Review now still runs one. A "
           "rule in Settings that gives Full review or Comments only still starts its PRs. A review already running "
           "finishes."),
    Switch("notifications", "notifications.on", "Notifications", "", None, "",
           "A macOS notification for each new PR event and each error.",
           "None, but a critical error still notifies."),
    Switch("working_hours", "working_hours.on", "Working hours", "", None, "",
           "Inside the hours it checks at your interval and reviews start; outside, checks slow down, notifications "
           "stop and reviews wait for the morning.",
           "It works the same at any hour."),
    Switch("auto_rebase", "auto_rebase.on", "Auto-rebase", "", None,
           "A PR that falls behind main is rebased and pushed.",
           "A PR of yours that falls behind main is rebased on it and pushed by itself, at each check. Each push reruns "
           "CI and may drop approvals.",
           "Nothing is rebased by itself; Rebase now on a card still does it once."),
    Switch("mine_review", "auto_review.mine.on", "Private review", "Review", None,
           "Each new PR and push of yours gets a private review.",
           "Each PR of yours gets its private review by itself: a new PR, a push, an edit of its title or description, "
           "while Automatic review is on.",
           "None starts by itself and the ones in the queue leave it; Review now on a card still runs one."),
    Switch("auto_fix", "auto_fix.on", "Auto-fix", "Fix", None,
           "Findings, comments and failing checks go to the PR's session to fix.",
           "Each of your PRs gets its own Auto-fix switch, off for a new PR unless its ticket was started Fully "
           "automatic.",
           "No Auto-fix switches, and nothing goes to your sessions by itself; on again, each PR's is as you left it."),
    Switch("auto_push", "auto_push.on", "Auto-push", "Push", None,
           "The fixes go up once the review has read them.",
           "Each of your PRs gets its own Auto-push switch, greyed while its Auto-fix is off.",
           "No Auto-push switches, and the settled fixes stay staged for your push; on again, each PR's is as you left "
           "it."),
    Switch("auto_merge", "auto_merge.on", "Auto-merge", "Merge", False,
           "An approved PR with green checks and nothing open is merged.",
           "Each PR of yours into main is merged by itself at a check, once it is approved, every check is green and "
           "nothing is open on its card (findings, comments, your calls). A PR into another branch is never merged.",
           "Nothing is merged by itself; you merge on GitHub."),
    Switch("repo_auto_review", None, "Auto review for this repo", "", True, "",
           "Automatic review reviews this repo's PRs by itself, while Automatic review is on.",
           "This repo's PRs are reviewed only when you ask: Review now still starts one. A rule you write on this repo "
           "wins over its switch."),
    Switch("pr_auto_fix", None, "Auto-fix", "", False, "",
           "The PR's ticket's Claude session is told each open finding and fixes it in your checkout: it runs the "
           "tests and stages the change; with Auto-push on, PR Watch pushes it once all is settled.",
           "Nothing is sent by itself; Send to my session still tells the session, which asks you before it changes "
           "anything. On by itself for a fully automatic ticket's PRs."),
    Switch("pr_auto_push", None, "Auto-push", "", False, "",
           "Once all is settled and the session said its fixes are staged, PR Watch pushes them in the PR's one "
           "commit, then posts the session's replies to the comments fixed.",
           "The settled fixes stay staged for your push. On by itself for a fully automatic ticket's PRs."),
    Switch("ticket_plan", "tickets.auto_plan", "Plan by itself", "Plan", False,
           "Your To Do tickets get a session that writes a plan.",
           "PR Watch plans each To Do ticket of your active sprints that nobody is on and nothing blocks, inside the "
           "working hours. It uses your Claude plan.",
           "Only Start plans a ticket."),
    Switch("ticket_build", "tickets.auto_build", "Build by itself", "Build", False,
           "A ready plan is built, with a test per criterion and a PR.",
           "A plan that is ready is built without your Build it, whatever its points, inside the working hours. A "
           "ticket you claimed waits for you.",
           "The row waits for your Build it."),
    Switch("ticket_full", "tickets.auto_full", "Fully automatic", "", False,
           "PRs of started tickets get Auto-fix and Auto-push at once.",
           "The tickets PR Watch starts get Auto-fix and Auto-push on their PRs, and a fix session, from the first "
           "push.",
           "Their PRs wait for you in My PRs. A ticket's own Flow switch wins over this one."),
    Switch("ticket_card_full", None, "A ticket's Fully automatic", "", False, "",
           "The ticket's PRs get Auto-fix and Auto-push on, and a fix session, from the first push.",
           "Follows the switch at the top of My tickets until you set it here."),
    Switch("ask_reviewers", "tickets.ask_reviewers", "Ask for reviewers", "", True,
           "A ready PR nobody was asked on gets one recent reviewer, in turn.",
           "Once Ready marks a PR ready for review and GitHub asked nobody (no code owners), PR Watch asks one person "
           "who reviewed the repo's PRs merged in the last 30 days. They take turns, so the next PR asks the next one. "
           "Never a bot or you.",
           "Nobody is asked."),
    Switch("finish_in_jira", "tickets.finish_in_jira", "Finish in Jira", "", True,
           "After a merge, the session writes the QA note.",
           "After its PR merges, PR Watch's session fixes the PR's description, writes what QA can test in the "
           "story's one status comment and says done. It moves nothing: the moves are Settings › Tickets › Jira moves.",
           "The session writes nothing to Jira after the merge and no status comment."),
    Switch("post_every_reply", "post_every_reply.on", "Post every reply", "", None,
           "Your session's replies that change nothing go up by themselves too.",
           "Your session's reply to a teammate's comment it left as it is goes up by itself: after its push, or at "
           "once when no push is due. That comment then holds Merge until its author replies, resolves the thread or "
           "approves.",
           "Such a reply waits for your Post."),
    Switch("ask_again", "ask_again.on", "Ask again after fixes", "", None,
           "A push that loses someone's approval asks them to review again.",
           "When a push to a PR of yours loses someone's approval or change request, PR Watch asks them to review "
           "again, once per push, after their comments are answered. A push that only rebased loses nothing, unless "
           "GitHub dismissed the approval.",
           "Nobody is asked again."),
    Switch("solve_conflicts", "solve_conflicts.on", "Solve conflicts by itself", "", None,
           "A conflict with main gets its own session.",
           "A PR of yours in conflict with main gets its own conflict session, as Solve on its card does, once per "
           "main and PR head. It solves and stages; PR Watch pushes with a lease.",
           "A conflict waits for your Solve."),
    Switch("auto_approve", "auto_approve.on", "Approve when clear", "", None,
           "A review with nothing outstanding approves by itself.",
           "The review approves by itself. Rules (in Repos & rules) can set it per repo or author.",
           "You approve yourself; the review prepares it. A review that finds nothing outstanding says so in a "
           "comment, and its card moves to Ready for your approval, with an Approve button."),
    Switch("suggest_conflicts", "suggest_conflicts.on", "Suggest conflict fixes", "", None,
           "A PR in conflict with main gets one comment on how to resolve it.",
           "A PR in conflict with main gets one comment: per file, what each side changed and a suggested resolution; "
           "the author decides. Other people's PRs only. PR Watch finds the conflicts itself when main moves, at no "
           "usage; only a conflict starts a short pass, once per conflict, counted toward the daily limit. The comment "
           "goes when the conflict does. Rules (in Repos & rules) can set it per repo or author.",
           "A conflict gets no comment."),
    Switch("investigate_checks", "investigate_checks.on", "Look into failing checks", "", None,
           "A failing check gets a short pass: what failed, why, and a suggested fix.",
           "A PR whose required check fails gets a short pass that reads the job's log, its attempts and main's last "
           "runs, and says per check what failed, why (the PR, a flaky test, or infra) and a suggested fix; the author "
           "decides. Others' PRs: a Failing checks section in the triage note, or one comment while there is none, "
           "gone when the checks turn green. Your own PRs: under the check on their My PRs card, nothing on GitHub; a "
           "required one is yours to fix, so its verdict names the fix. Once per failing check and head (your PRs: "
           "once per failure), counted toward the daily limit. On your PRs a required check is also run again once, "
           "and a check still red then gets its own session, whose fix PR Watch pushes. Rules (in Repos & rules) can "
           "set it per repo or author.",
           "A failing check gets no pass."),
)
BY_ID: Dict[str, Switch] = {row.id: row for row in SWITCHES}


def row(switch_id: str) -> Switch:
    """The table's row for `switch_id`."""
    return BY_ID[switch_id]


def name(switch_id: str) -> str:
    """The switch's one name."""
    return BY_ID[switch_id].name


def lowered(switch_id: str) -> str:
    """The switch's name in the middle of a sentence ("approve when clear")."""
    return BY_ID[switch_id].name[:1].lower() + BY_ID[switch_id].name[1:]


def default_of(switch: Switch) -> bool:
    """A row's default as True or False: its own, else its key read from config.json's defaults."""
    if switch.default is not None:
        return switch.default
    value: Any = dict(DEFAULTS, auto_review=AUTO_DEFAULTS)
    for part in (switch.key or "").split("."):
        value = value[part]
    return value is True


def words() -> Dict[str, Dict[str, Any]]:
    """{id: {"name", "key", "step", "short", "on", "off", "default"}} for the page, which writes each tooltip from
    them (ui/switchhelp/): On, Off and "On by default"; a page carries each sentence once."""
    return {row.id: {"name": row.name, "key": row.key, "step": row.step, "short": row.short, "on": row.on,
                     "off": row.off, "default": default_of(row)} for row in SWITCHES}
