"""Auto-fix starts the ticket's dev session itself when none exists (bin/devstart.py, bin/devhands.py): with a PR's
Auto-fix on, open findings and nobody on its ticket, PR Watch starts a Claude session in a worktree of its own of the
PR's branch, told the findings, and the card says so with Open terminal; one already on the ticket is told instead; a
start that cannot be made is an amber "needs your call" with its reason. The maintainer (2026-10-07), on a card with
Auto-fix on and nothing happening: "autofix is on, no terminal session, no communication seems to be going on". No
sandbox: temporary folders, a fake session list, fake hands for git and tmux (one test makes a real worktree of a
local clone), the clock given; Jira is never asked."""
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
sys.path.insert(0, TESTS)
from core import boot, checkround, clock, files, ownmodes, tmux, tools, usagewait  # noqa: E402
from tickets import starts  # noqa: E402
from sessions import api as sessions  # noqa: E402
from guard import api as guard  # noqa: E402
from myprs import api as myprs  # noqa: E402
import background  # noqa: E402
from devsession import claimwait  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import permrules  # noqa: E402
import devtell  # noqa: E402
from handed import api as handed, store  # noqa: E402
import jobfiles  # noqa: E402
import launches  # noqa: E402
import minethread  # noqa: E402
import needsyou  # noqa: E402
import selfreview  # noqa: E402
import threadcard  # noqa: E402
import threadcarry  # noqa: E402
from tickets import ticketroot  # noqa: E402
import ticketsession  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 7, 9, 0, tzinfo=timezone.utc)
RETRY = "feature/ABC-121-retry"                        # a subtask of the story ABC-120
TIE = "ABC-120 in api"                                 # the story's session in api (bin/devsession/tiekey.py)


def session(name, cwd, sid=None, **more):
    return dict({"pid": 1000 + sum(map(ord, name)), "session": sid or f"id-{name}", "name": name, "cwd": cwd,
                 "busy": False, "tmux": "", "pr_watch": False, "headless": False, "messaging": True,
                 "since": "2026-10-07T08:00:00Z"}, **more)


class FakeHands:
    """devhands.Hands' steps, as said: `fail` names the step that is refused; a window launched runs (`alive`)."""

    def __init__(self, fail=None, why="no clone of api here: gh: repository not found", alive=None, meanwhile=None):
        self.fail, self.why, self.launched, self.alive = fail, why, [], alive if alive is not None else set()
        self.meanwhile = meanwhile or (lambda: None)       # what happens while the worktree is made

    def refuse(self, step):
        if self.fail == step:
            raise devhands.Refused(self.why)

    def ready(self, config, now):
        self.refuse("ready")

    def worktree(self, config, repo, number, branch):
        self.refuse("worktree")
        self.meanwhile()
        return devhands.worktree_path(config, repo["name"], number)

    def launch(self, config, repo, window, where, session_id, name, text, limits, flags=(), rules=None):
        self.refuse("launch")
        self.alive.add(window)
        self.launched.append({"window": window, "where": where, "session": session_id, "name": name, "text": text,
                              "branch": limits["branches"][0] if limits["branches"] else None, "limits": limits,
                              "flags": list(flags), "rules": None if rules is None else list(rules)})


class Setup(unittest.TestCase):
    """PR #199 of the story ABC-120 with two open findings and Auto-fix on, a fake session list and fake windows: the
    setup of these tests and of tests/test_takeover.py."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.alive = set()                                  # the windows that run: a fake tmux, never this Mac's
        for target, name, value in ((ticketroot, "spawn", mock.Mock(side_effect=AssertionError("Jira asked"))),
                                    (needsyou, "announce", mock.Mock()),
                                    (devstart.prwatch, "report", mock.Mock(side_effect=AssertionError("reported"))),
                                    (tmux, "server_of", lambda name: tmux.SERVER if name in self.alive
                                     else None),
                                    (tmux, "dead", lambda name, server=None: None),
                                    (tmux, "alive", lambda name: name in self.alive),
                                    (tmux, "kill", lambda name: self.alive.discard(name)),
                                    (claimwait, "WAIT", timedelta(0))):   # the 10 min wait: its own tests
            patcher = mock.patch.object(target, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "reference_repos": [], "auto_review": {}, "auto_fix": {"on": True},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        story = os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-120")
        os.makedirs(story)
        for key in ("ABC-120", "ABC-121"):
            open(os.path.join(story, f"{key}.xml"), "w").close()
        self.save(199)
        self.where = devhands.worktree_path(self.config, "api", 199)
        self.found, self.started = [], []

    def save(self, number, branch=RETRY, on=True):
        review = {"head": "1" * 40, "branch": branch, "title": "Retry the upload", "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": ""},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""}]}
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", number)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", number), "w") as out:
            json.dump(review, out)
        myprs.put_auto_fix(self.config, "api", number, on, "test")

    def look(self, folder):
        return {"/work/api": ("api", RETRY), "/work/api-main": ("api", "main"),
                self.where: ("api", RETRY)}.get(folder, (None, ""))

    def due(self, at=T0):
        return devstart.due(self.config, at, lambda: self.found, self.look,
                            start=lambda *pr: self.started.append(pr))

    def next_check(self, at):
        """The watcher's next check starts at `at`, and its turn runs."""
        checkround.begin(self.config["state_dir"], at.strftime(clock.STAMP))
        return self.due(at)

    def tell(self, number=199):
        """The card's telling line, as the page gets it."""
        review = selfreview.read(self.config, "api", number)
        with mock.patch.object(threadcard.ticketsession.devsession, "place", side_effect=lambda c, f: self.look(f)):
            shown = threadcard.of(self.config, "api", number, review, lambda: self.found, T0)
        return (shown or {}).get("tell")

    def actions(self):
        try:
            with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
                return source.read()
        except OSError:
            return ""


class DevStart(Setup):

    # ---------- it starts one ----------

    def test_with_nobody_on_the_ticket_it_starts_one_in_its_own_worktree_and_the_card_says_so(self):
        self.found = [session("main", "/work/api-main")]             # in the repo, on another branch: not the ticket's
        self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"])
        self.assertEqual(self.started, [("api", 199)])
        self.assertEqual(self.tell()["state"], "starting", "at once: the card says what is coming")
        hands = FakeHands()
        self.assertEqual(devstart.run(self.config, "api", 199, T0, hands), (True, "started ABC-120's session"))
        launched = hands.launched[0]
        self.assertEqual((launched["window"], launched["where"], launched["name"], launched["branch"]),
                         ("fix-ABC-120-api-199", self.where, "fix-ABC-120-api-199", RETRY), "the guard's own branch; its job, ticket, repo and PR")
        self.assertTrue(sessions.ours(launched["window"]), "the name table says it is pr-watch's")
        self.assertIn("never the person's own checkout", launched["text"])
        self.assertEqual(launched["rules"][:2], ["--permission-mode", "dontAsk"], "its list fixed at its start")
        self.assertIn("don't-ask mode", launched["text"], "and its first prompt says so")
        self.assertIn("2 open findings of the private review at 1111111.", launched["text"])
        told = devtell.of(self.config, "api", 199)["told"]
        self.assertEqual((told["session"], told["status"], told["ids"]), (launched["session"], "prompt", ["f1", "f2"]))
        tell = self.tell()
        self.assertEqual((tell["state"], tell["ticket"], tell["ids"]), ("started", "ABC-120", ["f1", "f2"]))
        self.assertIn("Auto-fix started ABC-120's session", self.actions())

    def test_a_session_started_after_a_hand_holds_the_open_hands_lent_commands_from_its_start(self):
        """Item "A fix session started after a hand gets that hand's lent commands at its start" (seen 2026-10-20 on
        #110): the hand lent its rebase only to the sessions of that moment, so the new session was refused it."""
        for what in ("Run `git rebase --onto 831ba50 3b4d1af`", "Run `git rebase --onto aaaaaaa bbbbbbb`"):
            change = handed.add(self.config["state_dir"], "api", 199, what, "", "a terminal", "2026-10-07T08:00:00Z")
        store.close(self.config["state_dir"], "api", 199, [change], "replaced by h3")   # a closed hand lends nothing
        self.found = [session("main", "/work/api-main")]
        self.due()
        hands = FakeHands()
        self.assertTrue(devstart.run(self.config, "api", 199, T0, hands)[0])
        given = files.read_tables(devhands.grants_path(self.config, hands.launched[0]["session"]))
        lent = given[guard.ALLOW]["api#199"]
        self.assertEqual(lent["folder"], self.where)
        self.assertIn(["git", "rebase", "--onto", "831ba50", "3b4d1af"], lent["commands"])
        self.assertIn(["git", "rebase", "--continue"], lent["commands"])
        self.assertIn(["git", "rebase", "--abort"], lent["commands"])
        self.assertNotIn(["git", "rebase", "--onto", "aaaaaaa", "bbbbbbb"], lent["commands"], "a closed hand")

    def test_a_fix_session_that_lives_stays_on_the_card_whatever_the_ticket_session_line_says(self):
        """2026-10-20, #108: the fix session ran (waiting on PR Watch) and the card dropped its line and Open terminal,
        the story's session having ended."""
        self.due()
        devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))
        kept = devstart.read(self.config)[TIE]
        review = selfreview.read(self.config, "api", 199)
        for shown in ("ended", "none", "telling", "no messaging"):
            tell = devstart.card(self.config, "api", 199, review, {"state": shown, "name": "OTHER", "session": "s-other"},
                                 ["f1"])
            self.assertEqual((tell["state"], tell["session"], tell["name"]), ("started", kept["session"], kept["name"]),
                             shown)
        stopped = devstart.card(self.config, "api", 199, review, {"state": "stopped", "session": "s-other"}, ["f1"])
        self.assertEqual(stopped["state"], "stopped", "Stop telling stays as you said it")
        self.alive.clear()
        gone = devstart.card(self.config, "api", 199, review, {"state": "ended"}, ["f1"])
        self.assertEqual(gone["state"], "ended", "its window is gone: nothing to keep")

    def test_a_fix_session_that_ended_says_so_even_while_its_window_is_up_at_a_prompt(self):
        """2026-10-23, #121: the window stood at "Do you trust this folder?", the session had ended, the card kept
        "is fixing"."""
        self.due()
        devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))
        kept = devstart.read(self.config)[TIE]
        review = selfreview.read(self.config, "api", 199)
        own = devstart.card(self.config, "api", 199, review, {"state": "ended", "ended": {"name": kept["name"], "at": "x"}},
                            ["f1"])
        self.assertEqual(own["state"], "ended")

    def test_its_first_prompt_has_it_follow_pr_watchs_own_fix_skill_never_your_own(self):
        self.due()
        hands = FakeHands()
        devstart.run(self.config, "api", 199, T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn("Fix, answer and push with the pr-fix skill, pr-watch's own rules: never the person's own skills "
                      "or workflow", text)
        self.assertIn(f"pr-watch's folder, $PRW in that skill: {devstart.prwatch.REPO_DIR}", text,
                      "the skill's commands start from there")

    def test_a_start_needs_the_pr_fix_skill_installed_and_says_where_to_install_it(self):
        home = os.path.join(self.tmp, "home")
        with mock.patch.dict(os.environ, {"HOME": home}), \
                mock.patch.object(tools, "find", return_value=sys.executable), \
                mock.patch.object(devhands.health, "ready", return_value=(True, None)):
            with self.assertRaises(devhands.Refused) as refused:
                devhands.Hands().ready(self.config, T0)
            self.assertEqual(str(refused.exception), "the pr-fix skill is not installed (⚙ Settings → Re-run setup → "
                                                     "Extras, Install the review skills)")
            skill = os.path.join(home, ".claude", "skills", "pr-fix")
            os.makedirs(skill)
            open(os.path.join(skill, "SKILL.md"), "w").close()
            devhands.Hands().ready(self.config, T0)              # installed: nothing refused

    def test_the_skill_it_follows_ships_with_pr_watch_neutral_and_names_each_part_it_may_write(self):
        with open(os.path.join(REPO, "skills", devhands.SKILL, "SKILL.md")) as source:
            text = source.read()
        self.assertTrue(text.startswith("---\nname: pr-fix\n"), "its frontmatter on line 1, its name its folder's")
        for part in ("$CTL reply $REPO $PR", "$CTL comment $REPO $PR", "$CTL post-replies $REPO $PR",
                     "$CTL ack $REPO $PR", "$CTL report", '"$PRW/bin/refs.py" sync', "prw\" libfile",
                     "$CTL fixes-staged $REPO $PR --note <file>", "gh pr edit $PR --body-file", "gh pr comment $PR",
                     "the jira-ticket skill", "the writing-std skill"):
            self.assertIn(part, text)
        for personal in ("/Users/", "~/Workspace"):
            self.assertNotIn(personal, text, "neutral: paths and names come from the config")
        self.assertIn("**Your user's answer is steering.**", text, "a comment it asks for is posted, as pr-implement")
        self.assertIn("`jira-comment.py` too", text, "the guard refuses a Jira comment: the text waits in a file")

    def test_the_session_it_started_becomes_the_tickets_and_is_not_told_the_findings_twice(self):
        hands = FakeHands(alive=self.alive)
        self.due()
        devstart.run(self.config, "api", 199, T0, hands)
        sid = hands.launched[0]["session"]
        self.found = [session("ABC-120 · Auto-fix", self.where, sid=sid)]
        sent = []
        threadcarry.run(self.config, "api", 199, T0 + timedelta(minutes=1), send=lambda c, t, x: sent.append(x)
                        or ("sent", ""), found=self.found, look=self.look)
        self.assertEqual(sent, [], "its first prompt carried them")
        self.assertEqual(self.tell()["state"], "started", "the one told is that session")
        self.assertEqual(self.tell()["session"], sid)
        self.assertTrue(devtell.told_it(self.config, "api", 199, sid), "the hook at its first prompt adds nothing")
        self.assertEqual(self.due(T0 + timedelta(minutes=2)), [])
        self.assertEqual(self.started, [("api", 199)], "never a second one")

    def test_one_already_on_the_ticket_is_told_instead(self):
        self.found = [session("API-12", "/work/api")]
        self.assertEqual(self.due(), [])
        self.assertEqual(self.started, [])
        sent = []
        threadcarry.run(self.config, "api", 199, T0, send=lambda c, t, x: sent.append(t["name"]) or ("sent", ""),
                        found=self.found, look=self.look)
        self.assertEqual(sent, ["API-12"])
        self.assertEqual(self.tell()["state"], "telling")

    def test_one_named_for_another_story_is_not_on_it_and_the_one_started_is_named_by_its_job_and_ticket(self):
        """Seen 2026-10-07: a PR's findings went to the session named for another story's label, on its branch."""
        tickets = os.path.join(self.config["tickets_dir"], "api", "ABC-100")
        os.makedirs(os.path.join(tickets, "ABC-300"))
        for key, title in (("ABC-120", "UPL-018: Retry the upload"), ("ABC-300", "UPL-013: Cache the prices")):
            with open(os.path.join(tickets, key, "WORK.md"), "w") as out:
                out.write(f"# {key} — {title}\n")
        self.found = [session("UPL-013", "/work/api")]               # on the PR's branch, named for another story
        self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"])
        hands = FakeHands()
        self.assertEqual(devstart.run(self.config, "api", 199, T0, hands), (True, "started ABC-120's session"))
        self.assertEqual(hands.launched[0]["name"], "fix-ABC-120-api-199", "the key as Jira has it")
        self.assertIn("for ABC-120", hands.launched[0]["text"])

    def test_with_auto_fix_off_or_nothing_open_nothing_starts(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.assertEqual((self.due(), self.started), ([], []))
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        with mock.patch.dict(self.config, auto_fix={"on": False}):
            self.assertEqual((self.due(), self.started), ([], []), "Enable Auto-fix off")
        review = selfreview.read(self.config, "api", 199)
        for item in review["findings"]:
            item["mark"] = "not relevant"
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(review, out)
        self.assertEqual((self.due(), self.started), ([], []), "nothing left open")

    def test_a_limit_of_the_usage_tab_holds_the_start_and_it_goes_on_at_the_next_check_once_lifted(self):
        self.found = [session("main", "/work/api-main")]
        held = {"limit": "week budget", "until": "2026-10-07T20:00:00Z"}
        with mock.patch.object(devstart.prwatch.HOST, "held", return_value=held) as asked:
            self.assertEqual((self.due(), self.started), ([], []))
        asked.assert_called_once_with(self.config, usagewait.AUTOFIX, T0)
        self.assertEqual(files.read_json(devstart.path(self.config)), {}, "nothing claimed: the next check asks again")
        self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"])

    def test_a_start_is_claimed_once_per_ticket(self):
        self.save(200, "feature/ABC-120-docs")                       # the story's own branch: the same ticket
        self.due()
        self.assertEqual(self.started, [("api", 199)], "one start for the ticket, not one per PR")
        self.due(T0 + timedelta(minutes=5))
        self.assertEqual(self.started, [("api", 199)], "still starting")
        self.due(T0 + devstart.STARTING + timedelta(minutes=1))
        self.assertEqual(len(self.started), 2, "a start that never finished is over: tried again")

    def test_a_ticket_whose_my_tickets_start_is_under_way_gets_no_start_from_auto_fix(self):
        files.write_json(starts.path(self.config["state_dir"]),
                         {"ABC-120": {"key": "ABC-121", "state": "starting", "at": "2026-10-20T07:55:00Z"}})
        self.due()
        self.assertEqual(self.started, [])

    # ---------- it cannot ----------

    def test_a_start_that_fails_needs_your_call_with_its_reason_and_is_tried_again_at_the_next_check(self):
        self.due()
        self.assertEqual(devstart.run(self.config, "api", 199, T0, FakeHands("worktree")),
                         (False, "no clone of api here: gh: repository not found"))
        calls = needsyou.of(self.config, "api", 199)
        self.assertEqual([call["text"] for call in calls],
                         ["Auto-fix could not start ABC-120's session: no clone of api here: gh: repository not found"])
        needsyou.announce.assert_called_once_with(self.config, "api", 199)
        tell = self.tell()
        self.assertEqual((tell["state"], tell["why"]),
                         ("start failed", "no clone of api here: gh: repository not found"))
        self.assertEqual(devtell.of(self.config, "api", 199), {}, "nothing told")
        self.due(T0 + timedelta(minutes=5))
        self.assertEqual(len(self.started), 1, "not twice in one check")
        self.next_check(T0 + timedelta(minutes=6))
        self.assertEqual(len(self.started), 2, "tried again at the next check")

    def test_a_window_that_did_not_start_untells_the_findings(self):
        self.due()
        ok, why = devstart.run(self.config, "api", 199, T0, FakeHands("launch", "tmux: no server"))
        self.assertEqual((ok, why), (False, "tmux: no server"))
        self.assertEqual(devtell.of(self.config, "api", 199).get("told"), None)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199).get("told") or {}, {}, "Send is back for them")

    def test_a_start_that_fails_gives_its_round_back(self):
        self.due()
        self.assertEqual(devstart.run(self.config, "api", 199, T0, FakeHands("launch", "tmux: no server")),
                         (False, "tmux: no server"))
        self.next_check(T0 + timedelta(minutes=6))
        again = FakeHands()
        self.assertTrue(devstart.run(self.config, "api", 199, T0 + timedelta(minutes=6), again)[0])
        self.assertEqual(again.launched[0]["window"], "fix-ABC-120-api-199", "no -2: the first start never ran")

    def test_three_running_or_starting_are_the_limit_and_a_reason(self):
        for n, (ticket, state) in enumerate((("ABC-1", "started"), ("ABC-2", "started"), ("ABC-3", "starting"))):
            self.alive.add(f"pr-watch+dev-api-{n}")
            devstart.change(self.config, f"{ticket} in api", {"pr": f"api#{n}", "ticket": ticket, "state": state,
                                                              "at": "2026-10-07T08:55:00Z",
                                                              "tmux": f"pr-watch+dev-api-{n}", "session": f"s{n}"})
        self.found = [session(f"ABC-{n}", f"/work/abc-{n}", sid=f"s{n - 1}", busy=True) for n in (1, 2, 3)]   # at work:
        self.due()                                                    # none closes as done (bin/devend.py)
        self.assertEqual(self.started, [], "decided at the claim, not in each start's process")
        kept = devstart.read(self.config)[TIE]
        self.assertEqual((kept["state"], kept["why"]), ("failed", "3 sessions Auto-fix started run already: end one, "
                                                                  "or open one yourself on ABC-120"))
        needsyou.announce.assert_called_once_with(self.config, "api", 199)
        devstart.change(self.config, "ABC-3 in api", None)
        self.next_check(T0 + timedelta(minutes=1))
        self.assertEqual(self.started, [("api", 199)], "a slot freed: tried again at the next check")

    def idle_sessions(self, busy=False):
        """Three started fix sessions of other PRs, nothing open on their PRs, in the session list."""
        for n in range(3):
            self.alive.add(f"pr-watch+dev-api-{n}")
            devstart.change(self.config, f"ABC-{n} in api", {"pr": f"api#{n}", "ticket": f"ABC-{n}", "fix": True,
                                                             "state": "started", "at": "2026-10-07T08:55:00Z",
                                                             "tmux": f"pr-watch+dev-api-{n}", "session": f"s{n}"})
        self.found = [session(f"ABC-{n}", f"/work/abc-{n}", sid=f"s{n}", busy=busy) for n in range(3)]

    def test_a_fix_session_with_nothing_open_gives_its_place_to_a_fourth_pr(self):
        self.idle_sessions()
        self.due()
        self.assertEqual(self.started, [("api", 199)], "the fourth PR gets its session")
        ended = [ticket for ticket in ("ABC-0 in api", "ABC-1 in api", "ABC-2 in api")
                 if ticket not in devstart.read(self.config)]
        self.assertEqual(len(ended), 1, "one idle session ended for it")
        self.assertEqual(self.alive, {f"pr-watch+dev-api-{n}" for n in range(3)} - {
            f"pr-watch+dev-api-{ended[0][4]}"}, "its window closed")

    def test_a_busy_idle_session_keeps_its_place(self):
        self.idle_sessions(busy=True)
        self.due()
        self.assertEqual(self.started, [])
        self.assertEqual(devstart.read(self.config)[TIE]["state"], "failed")
        self.assertEqual(len(self.alive), 3)

    def test_a_start_that_finds_a_session_of_yours_on_the_ticket_by_then_stops_quietly(self):
        self.due()
        meanwhile = lambda: ticketsession.change(self.config, TIE, {"session": "id-API-12", "name": "API-12"})
        hands = FakeHands(meanwhile=meanwhile)
        self.assertEqual(devstart.run(self.config, "api", 199, T0, hands), (False, "no longer wanted"))
        self.assertEqual(hands.launched, [])
        self.assertEqual(devstart.read(self.config), {}, "no call: nothing failed")
        self.assertEqual(devtell.of(self.config, "api", 199), {}, "nothing told")
        needsyou.announce.assert_not_called()

    def test_a_session_that_comes_meanwhile_clears_the_call(self):
        self.due()
        devstart.run(self.config, "api", 199, T0, FakeHands("ready", "Claude Code is not logged in"))
        self.assertEqual(len(needsyou.of(self.config, "api", 199)), 1)
        self.found = [session("API-12", "/work/api")]
        self.due(T0 + timedelta(minutes=1))
        self.assertEqual(needsyou.of(self.config, "api", 199), [])

    # ---------- its end ----------

    def test_a_session_that_ends_at_once_is_a_failed_start_its_findings_untold_and_its_call_notified(self):
        self.due()
        hands = FakeHands(alive=self.alive)
        devstart.run(self.config, "api", 199, T0, hands)
        sid = hands.launched[0]["session"]
        ticketsession.change(self.config, TIE, {"session": sid, "name": "ABC-120 · Auto-fix"})   # seen once
        with mock.patch.object(tmux, "dead", return_value="exited with status 1"):
            said = devstart.due(self.config, T0 + timedelta(minutes=1), lambda: None)
        self.assertEqual(self.alive, set(), "its window, kept for its last screen, closes")
        self.assertEqual(said, ["api#199: the session Auto-fix started for ABC-120 ended (exited with status 1)"])
        kept = devstart.read(self.config)[TIE]
        self.assertEqual((kept["state"], kept["why"]), ("failed", "its session ended at once (exited with status 1)"))
        self.assertEqual(ticketsession.read(self.config), {}, "else the card would ask which session is next")
        self.assertEqual(devtell.of(self.config, "api", 199).get("told"), None, "the findings it carried are untold")
        needsyou.announce.assert_called_once_with(self.config, "api", 199)
        self.assertEqual(needsyou.of(self.config, "api", 199)[0]["text"],
                         "Auto-fix could not start ABC-120's session: its session ended at once (exited with status 1)")

    def test_one_that_ends_before_the_ticket_kept_it_failed_and_a_later_end_is_said(self):
        self.due()
        devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))
        self.alive.clear()
        devstart.due(self.config, T0 + timedelta(hours=1), lambda: None)   # never seen running: however late
        self.assertEqual(devstart.read(self.config)[TIE]["state"], "failed")
        kept = dict(devstart.read(self.config)[TIE], state="started", session="s9", tmux="pr-watch+dev-api-199",
                    at="2026-10-07T09:00:00Z")
        devstart.change(self.config, TIE, kept)
        ticketsession.change(self.config, TIE, {"session": "s9", "name": "ABC-120 · Auto-fix"})
        devstart.due(self.config, T0 + timedelta(hours=1), lambda: None)   # its window is gone, the ticket's for long
        self.assertEqual(devstart.read(self.config)[TIE]["state"], "ended")
        self.assertEqual(self.due(T0 + timedelta(hours=2)), [], "an ended one is not started again by itself")
        self.assertEqual(self.started, [("api", 199)])

    def test_one_that_ended_after_a_restart_of_the_mac_says_so(self):
        self.ended_start(datetime(2026, 10, 7, 9, 30, tzinfo=timezone.utc))
        self.assertTrue(devstart.read(self.config)[TIE]["bootEnded"])

    def test_one_that_ended_keeps_when_it_began(self):
        self.ended_start()
        self.assertEqual(devstart.read(self.config)[TIE]["began"], "2026-10-07T09:00:00Z")

    def test_a_start_again_marks_its_record_so_a_quick_second_end_asks(self):
        need = {"why": "started again · a staged fix", "said": "x", "takes": False, "again": True}
        self.ended_start()
        self.assertEqual(devstart.claim(self.config, TIE, "api#199", "ABC-120", T0, need), "claimed")
        self.assertTrue(devstart.read(self.config)[TIE]["again"])

    def test_one_that_ended_with_no_restart_between_does_not(self):
        self.ended_start(datetime(2026, 10, 7, 8, 0, tzinfo=timezone.utc))
        self.assertFalse(devstart.read(self.config)[TIE]["bootEnded"])

    def ended_start(self, booted=None):
        """The ticket's started session ended, seen long after its start; the Mac booted at `booted`."""
        self.due()
        hands = FakeHands(alive=self.alive)
        devstart.run(self.config, "api", 199, T0, hands)
        self.started.clear()
        self.first = hands
        devstart.change(self.config, TIE, dict(devstart.read(self.config)[TIE], state="started", session="s9",
                                               tmux="pr-watch+dev-api-199", at="2026-10-07T09:00:00Z"))
        ticketsession.change(self.config, TIE, {"session": "s9", "name": "ABC-120 · Auto-fix"})
        self.alive.clear()
        with mock.patch.object(boot, "since", return_value=booted):
            devstart.due(self.config, T0 + timedelta(hours=1), lambda: None)
        self.assertEqual(devstart.read(self.config)[TIE]["state"], "ended")

    def test_start_a_new_fix_session_on_an_ended_ones_card_starts_one_at_the_next_turn(self):
        self.ended_start()
        self.found = [session("OTHER-7", "/work/other")]
        self.assertEqual(self.tell()["state"], "ended")
        with mock.patch.object(minethread.health, "sessions", return_value=self.found), \
                mock.patch.object(threadcard.ticketsession.devsession, "place",
                                  side_effect=lambda config, folder: self.look(folder)):
            self.assertEqual(minethread.start_now(self.config, "api", 199, {}),
                             (True, "api #199: PR Watch starts a session for ABC-120 now"))
        self.assertEqual(self.due(T0 + timedelta(hours=2)),
                         ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"])
        self.assertEqual(self.started, [("api", 199)])

    def test_a_fix_session_started_again_is_round_2(self):
        self.ended_start()
        self.found = [session("OTHER-7", "/work/other")]
        with mock.patch.object(minethread.health, "sessions", return_value=self.found), \
                mock.patch.object(threadcard.ticketsession.devsession, "place",
                                  side_effect=lambda config, folder: self.look(folder)):
            self.assertTrue(minethread.start_now(self.config, "api", 199, {})[0])
        self.assertEqual(self.due(T0 + timedelta(hours=2)),
                         ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"])
        again = FakeHands(alive=self.alive)
        self.assertTrue(devstart.run(self.config, "api", 199, T0 + timedelta(hours=2), again)[0])
        self.assertEqual(self.first.launched[0]["window"], "fix-ABC-120-api-199")
        self.assertEqual((again.launched[0]["window"], again.launched[0]["name"]),
                         ("fix-ABC-120-api-199-2", "fix-ABC-120-api-199-2"), "the window and Claude's name agree")

    def test_an_ended_ones_menu_lists_no_session_of_another_story(self):
        self.ended_start()
        self.found = [session("OTHER-7", "/work/other"), session("pr-watch-dev", "/work/pr-watch")]
        tell = self.tell()
        self.assertEqual((tell["state"], tell.get("menu"), tell.get("others")), ("ended", None, None))

    def test_open_terminal_opens_its_window_while_it_runs(self):
        self.assertIsNone(devstart.window(self.config, "api", 199))
        self.due()
        devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))
        self.assertEqual(devstart.window(self.config, "api", 199)["name"], "fix-ABC-120-api-199")
        self.alive.clear()
        self.assertIsNone(devstart.window(self.config, "api", 199))

    def test_a_merged_pr_drops_its_start_but_never_a_running_session(self):
        devstart.change(self.config, TIE, {"pr": "api#199", "state": "failed", "at": "2026-10-07T08:00:00Z",
                                                 "why": "x"})
        devstart.drop(self.config, ["api#199"])
        self.assertEqual(devstart.read(self.config), {})
        devstart.change(self.config, TIE, {"pr": "api#199", "state": "started", "at": "2026-10-07T08:00:00Z",
                                                 "tmux": "pr-watch+dev-api-199", "session": "s1"})
        devstart.drop(self.config, ["api#199"])
        self.assertTrue(devstart.read(self.config)[TIE]["gone"], "the ticket's: its other PRs")

    def test_the_threads_turn_starts_it_and_a_merged_pr_forgets_it(self):
        started = []
        said = threadcarry.due(self.config, T0, start=lambda *pr: None, found=self.found, look=self.look,
                               start_dev=lambda *pr: started.append(pr))
        self.assertEqual(started, [("api", 199)])
        self.assertIn("api #199: Auto-fix starts ABC-120's session (nobody was on it)", said)
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertEqual(devstart.read(self.config), {}, "merged or closed: its start goes")


class Guard(unittest.TestCase):
    """The session starts with PR Watch's guard (bin/guard/) on top of your settings: its worktree, the temp folder and
    the PR's branch are its own; a merge, another branch, a write elsewhere and a Jira write are refused."""

    CONFIG, WHERE = {"state_dir": "/state", "jira_site": "https://acme.atlassian.net/"}, "/state/checkouts/.dev/api-199"

    def launched(self, flags=(), text="Fix the findings.", rules=None, system="", resume=False, state=None):
        """The arguments tmux starts the session with, nothing started; its prompt in a file in a state folder of its
        own (bin/firstprompt.py), or in `state`. `rules`: its permission flags, as a session you open without."""
        started = subprocess.CompletedProcess([], 0, "", "")
        if state is None:
            state = tempfile.mkdtemp()
            self.addCleanup(shutil.rmtree, state, True)
        self.claude_home = tempfile.mkdtemp()           # where the launch marks its folder trusted (.claude.json)
        self.addCleanup(shutil.rmtree, self.claude_home, True)
        with mock.patch.object(tmux, "server_of", return_value=None), \
                mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.claude_home}), \
                mock.patch.object(tools, "find", return_value="/bin/claude"), \
                mock.patch.object(background, "pane_path", return_value="/bin"), \
                mock.patch.object(devhands, "auth", return_value={}), \
                mock.patch.object(tmux, "run", return_value=started) as run:
            devhands.Hands().launch(dict(self.CONFIG, state_dir=state), {"name": "api"}, "pr-watch+dev-api-199",
                                    self.WHERE, "s1", "ABC-120 · Auto-fix", text,
                                    devhands.pr_limits(self.CONFIG, self.WHERE, RETRY), flags, rules, system, resume)
        return list(run.call_args.args)

    def test_a_launch_marks_its_folder_trusted_so_a_resume_never_stops_at_the_trust_question(self):
        self.launched(resume=True)
        with open(os.path.join(self.claude_home, ".claude.json")) as found:
            data = json.load(found)
        self.assertTrue(data["projects"][os.path.realpath(self.WHERE)]["hasTrustDialogAccepted"])

    def test_a_launch_that_resumes_goes_on_in_the_same_conversation_on_the_new_flags(self):
        """Build it on a ticket whose building row names another model (the maintainer, 2026-10-15): the window starts
        again with --resume <its id> and the new flags, not a second --session-id, and the word its first message."""
        args = self.launched(("--model", "sonnet", "--effort", "high"), text="PR Watch: Build it.", resume=True)
        self.assertEqual((args[args.index("--resume") + 1], "--session-id" in args, "--name" in args),
                         ("s1", False, False))
        self.assertEqual(args[args.index("--model") + 1:args.index("--model") + 4], ["sonnet", "--effort", "high"])
        self.assertIn("--session-id", self.launched(("--model", "opus")), "a new session names its id")

    def test_its_launch_keeps_its_mode_for_the_messenger_and_its_end_drops_it(self):
        """Item "PR Watch's messages to its own sessions are never held for approval in their window": the messenger
        runs in the mode the session was started in (core/ownmodes.py), so Claude Code does not hold PR Watch's
        message for a click: auto for a ticket's session, don't-ask for Auto-fix's."""
        state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, state, True)
        self.launched(("--model", "opus"), state=state)
        self.assertEqual(ownmodes.of(state, "s1"), "auto", "the session on a ticket")
        limits = devhands.pr_limits(self.CONFIG, self.WHERE, RETRY)
        self.launched(rules=devhands.pr_rules(self.CONFIG, self.WHERE, limits), state=state)
        self.assertEqual(ownmodes.of(state, "s1"), "dontAsk", "Auto-fix's, its fixed list")
        devhands.drop_grants({"state_dir": state}, "s1")
        self.assertIsNone(ownmodes.of(state, "s1"), "an ended session's mode goes with it")

    def test_a_system_prompt_file_goes_to_claude_code_and_none_adds_no_flag(self):
        args = self.launched(system="/state/tickets/ABC-1/skills.md")
        self.assertEqual(args[args.index("--append-system-prompt-file") + 1], "/state/tickets/ABC-1/skills.md")
        self.assertNotIn("--append-system-prompt-file", self.launched())

    def test_its_launch_carries_the_guard_with_its_worktree_and_the_prs_branch(self):
        limits = devhands.pr_limits(self.CONFIG, self.WHERE, RETRY)
        where, args = self.WHERE, self.launched(rules=devhands.pr_rules(self.CONFIG, self.WHERE, limits))
        self.assertEqual(args[args.index("--permission-mode") + 1], "dontAsk", "its fixed list, not your settings")
        self.assertEqual(args.count("--permission-mode"), 1)
        self.assertNotIn("Skill(pr-implement)", args, "never the ticket session's auto mode and skills")
        with open(args[args.index("--settings") + 1]) as file:
            hooks = json.load(file)["hooks"]["PreToolUse"]
        self.assertEqual([hook["matcher"] for hook in hooks], [guard.MATCHER])
        program, limits = shlex.split(hooks[0]["hooks"][0]["command"])
        self.assertEqual(program, guard.HOOK)
        limits = json.loads(limits)
        self.assertEqual((limits["folders"][0], limits["branches"], limits["keys"], limits["jira"]),
                         (where, [RETRY], [], "acme.atlassian.net"))
        self.assertTrue(guard.check({"tool_name": "Bash", "tool_input": {"command": "gh pr merge 199"}, "cwd": where},
                                    limits), "a merge is refused")
        self.assertEqual(guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": f"git push --force-with-lease={RETRY}:{'1' * 40} origin HEAD:{RETRY}"}}, limits), "",
            "pr-fix's push with a lease goes")

    def test_the_session_on_a_ticket_runs_in_auto_mode_with_its_skills_and_pr_watch_ctl(self):
        """Bug (2026-10-13): as a session you open (acceptEdits), the sessions of one ticket stopped on a prompt at
        nearly every step: Skill(pr-implement), PR Watch's command, the ticket's fetch, a loop. The maintainer: "yes,
        auto mode". The session on a ticket (bin/ticketstart.py) launches with no rules of its own: these."""
        args = self.launched(("--model", "opus"))
        self.assertEqual(args[args.index("--permission-mode") + 1], "auto")
        self.assertEqual(args.count("--permission-mode"), 1)
        rules = permrules.launched(args)
        self.assertEqual(rules["deny"], [], "no fixed list: auto mode's own check")
        rules = rules["allow"]
        self.assertEqual(rules[:4], ["Skill(pr-implement)", "Skill(pr-fix)", "Skill(check-reference)",
                                     "Skill(writing-std)"])
        self.assertEqual(rules[4:], jobfiles.ctl_tools(devhands.HERE, background.spelled), "PR Watch's command")

    def test_its_launch_allows_pr_watch_ctl_as_each_message_spells_it(self):
        """Bug (2026-10-09): an Auto-fix session sat 49 min on a permission prompt for `pr-watch-ctl.sh ack`, though
        the user's settings allowed it. Every session PR Watch starts on code may run it, whatever they say: Auto-fix's
        fixed list has it too (tests/test_fixtools.py)."""
        args = self.launched(("--model", "opus"))
        rules, command = permrules.launched(args)["allow"], devtell.ctl("ack", "api", 199)
        self.assertNotIn("--allowedTools", args, "the list is in the settings file, off tmux's command")
        self.assertTrue(any(command.startswith(rule[len("Bash("):-len(" *)")] + " ") for rule in rules), rules)
        self.assertEqual(guard.check({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": self.WHERE},
                                     devhands.pr_limits(self.CONFIG, self.WHERE, RETRY)), "", "the guard lets it go")

    def test_a_list_too_long_for_tmux_leaves_its_command_short(self):
        """Bug (2026-10-16): "Auto-fix could not start API-4664's session: tmux: command too long". Auto-fix's list
        came to 15 KB (9 repos' build commands, each twice more behind rtk's prefixes), past tmux's 16 KB."""
        many = ["--permission-mode", "dontAsk", "--allowedTools", *[f"Bash(build-{n} *)" for n in range(2000)],
                "--disallowedTools", "Bash(git push --force *)", "--add-dir", "/tmp/a"]
        args = self.launched(rules=many)
        self.assertLess(sum(len(arg) + 1 for arg in args), 4000)
        rules = permrules.launched(args)
        self.assertEqual((len(rules["allow"]), rules["deny"]), (2000, ["Bash(git push --force *)"]))
        self.assertEqual(args[args.index("--add-dir") + 1], "/tmp/a", "its other flags stay")

    def test_the_apps_folder_with_a_space_is_allowed_in_both_quotes(self):
        folder = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
        ctl = f"{folder}/pr-watch-ctl.sh"
        self.assertEqual(jobfiles.ctl_tools(folder, background.spelled), [f"Bash('{ctl}' *)", f'Bash("{ctl}" *)'])
        self.assertEqual(jobfiles.ctl_tools(folder, background.spelled, "report"),
                         [f"Bash('{ctl}' report *)", f'Bash("{ctl}" report *)'], "a review: only its report")

    def test_a_long_first_prompt_reaches_it_whole_and_tmux_gets_only_its_file(self):
        """Its first prompt carries the findings, of any length; tmux refuses a command over about 16 KB."""
        text = "Fix the findings. " + "x" * 40 * 1024
        args = self.launched(text=text)
        self.assertLess(launches.tmux_bytes(args), launches.TMUX_MAX)
        run = launches.run_as(args)
        self.assertEqual(run[run.index("/bin/claude") + 1:run.index("/bin/claude") + 3], [text, "--session-id"])


class Worktree(unittest.TestCase):
    """The real git steps on a local clone: never your checkout, on the PR's branch tracking origin's, taken up again
    with what it has staged."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude"),
                                               "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.com",
                                               "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.com"})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}
        os.makedirs(os.path.join(self.tmp, "claude"))           # trust() marks the worktree in its .claude.json
        origin, work = os.path.join(self.tmp, "origin.git"), os.path.join(self.tmp, "work")
        self.git(self.tmp, "init", "--quiet", "--bare", origin)
        self.git(self.tmp, "clone", "--quiet", origin, work)
        with open(os.path.join(work, "a.txt"), "w") as out:
            out.write("one\n")
        self.git(work, "add", "a.txt")
        self.git(work, "commit", "--quiet", "-m", "one")
        self.git(work, "push", "--quiet", "origin", f"HEAD:{RETRY}")
        self.clone = os.path.join(self.config["state_dir"], "checkouts", "api")
        self.git(self.tmp, "clone", "--quiet", origin, self.clone)
        checkout = mock.patch.object(background, "checkout", return_value=self.clone)
        checkout.start()
        self.addCleanup(checkout.stop)

    def git(self, folder, *args):
        subprocess.run(["git", "-C", folder, *args], check=True, capture_output=True)

    def test_it_is_made_on_the_branch_tracking_origin_and_taken_up_again_with_what_it_staged(self):
        hands = devhands.Hands()
        repo = {"name": "api", "repo": "acme/api", "host": "github.com", "folder": os.path.join(self.tmp, "work")}
        where = hands.worktree(self.config, repo, 199, RETRY)
        self.assertIsNone(background.checkout.call_args.args[1]["folder"], "PR Watch's own clone, never your folder")
        self.assertEqual(where, os.path.join(self.config["state_dir"], "checkouts", ".dev", "api-199"))
        upstream = subprocess.run(["git", "-C", where, "rev-parse", "--abbrev-ref", "@{upstream}"],
                                  capture_output=True, text=True).stdout.strip()
        self.assertEqual(upstream, f"origin/{RETRY}")
        with open(os.path.join(where, "a.txt"), "a") as out:
            out.write("fixed\n")
        self.git(where, "add", "a.txt")
        self.assertEqual(hands.worktree(self.config, repo, 199, RETRY), where)
        staged = subprocess.run(["git", "-C", where, "diff", "--cached", "--name-only"], capture_output=True,
                                text=True).stdout.split()
        self.assertEqual(staged, ["a.txt"], "a next start keeps what it staged")
        with self.assertRaises(devhands.Refused) as gone:
            hands.worktree(self.config, repo, 200, "feature/ABC-999-gone")
        self.assertEqual(str(gone.exception), "the branch feature/ABC-999-gone is gone from GitHub")
        devhands.drop_worktree(self.config, "api", 199)
        self.assertFalse(os.path.exists(where), "merged or closed: it goes")


if __name__ == "__main__":
    unittest.main()
