"""PR Watch's own session on a ticket (bin/ticketstart.py, bin/devhands.py): a start Start kept is launched in a
worktree of PR Watch's clone at origin's main, keyed by the story, named for it, with the pr-implement skill, the
"Planning a ticket" model and the guard (its worktree and the ticket's folder, a branch with the key, no Jira
write); its first prompt says Start or Resume and whether Build it was said; a start that cannot be made is kept with
why; its start and end are lines in sessions.log that its own check ends, never the review records'; a story's next
subtask closes the one before, starts in a worktree of its own and says in its first prompt which came before and,
while that one's PR is open, the base: its branch when Jira links them, else the one the session's change needs; a move to the repo your user named ends the old session
first, leaves its worktree when it holds no work of its own, and says Resume; the watcher's check gets the tickets'
turn. No sandbox: temporary folders, fake hands for git and tmux (the AtMain tests make real worktrees of a local
clone), the clock given."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import clock, files, jira, tmux  # noqa: E402
from guard import api as guard  # noqa: E402
import background  # noqa: E402
import devhands  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from reviews import api as reviews  # noqa: E402
from reviews import tell as tell_door  # noqa: E402
import ticketsession  # noqa: E402
from tickets import ticketprompt  # noqa: E402
import ticketstart  # noqa: E402
from tickets import extraprompt, instructions, plan, skillload, starts, work  # noqa: E402

T0 = datetime(2026, 10, 9, 9, 0, tzinfo=timezone.utc)
HELD = {"key": "ABC-11", "title": "Cancel the gifts", "repo": "api", "why": "from the parent's PRs", "state": "starting",
        "at": "2026-10-09T08:59:00Z"}


class FakeHands:
    """devhands.Hands' steps, as said: `fail` names the step that is refused."""

    def __init__(self, fail=None, why="no clone of api here: gh: repository not found", children=()):
        self.fail, self.why, self.launched, self.skills, self.left = fail, why, [], [], []
        self.children, self.asked = children, []          # the story's subtasks Jira gives (or its failure); asked

    def refuse(self, step):
        if self.fail == step:
            raise devhands.Refused(self.why)

    def ready(self, config, now, skill=devhands.SKILL):
        self.skills.append(skill)
        self.refuse("ready")

    def at_main(self, config, repo, where):
        self.refuse("worktree")
        return where

    def subtasks(self, config, key):
        self.asked.append(key)
        if isinstance(self.children, Exception):
            raise self.children
        return list(self.children)

    def leave(self, where):
        self.left.append(where)
        return True

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), system="", resume=False,
               status=""):
        self.refuse("launch")
        self.launched.append({"window": window, "where": where, "session": session, "name": name, "text": text,
                              "limits": limits, "flags": list(flags), "system": system, "resume": resume,
                              "status": status})


class Run(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "jira_site": "https://acme.atlassian.net",
                       "auto_review": {"models": {"planning": {"model": "opus", "effort": "high"},
                                                  "building": {"model": "sonnet", "effort": "medium"}}},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.hold(HELD)

    def hold(self, record, story="ABC-1"):
        files.write_json(starts.path(self.config["state_dir"]), {story: record})

    def kept(self, story="ABC-1"):
        return starts.kept(self.config["state_dir"])[story]

    def log(self):
        return reviews.session_book(self.config)

    def test_it_starts_in_a_worktree_at_main_keyed_by_the_story_with_its_model_and_the_guard(self):
        hands = FakeHands()
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (True, "started ABC-11's session"))
        launched, where = hands.launched[0], os.path.join(self.config["state_dir"], "checkouts", ".dev", "api-ABC-1")
        folder = work.folder(self.config["state_dir"], "ABC-11")
        self.assertEqual((launched["window"], launched["where"], launched["name"], hands.skills),
                         ("plan-ABC-11-api", where, "plan-ABC-11-api", ["pr-implement"]))
        self.assertEqual((launched["flags"], launched["resume"]), (["--model", "opus", "--effort", "high"], False),
                         "Settings' Planning a ticket")
        limits = launched["limits"]
        self.assertEqual((limits["folders"][:2], limits["branches"], limits["keys"], limits["jira"]),
                         ([where, folder], [], ["ABC-11"], "acme.atlassian.net"))
        self.assertTrue(guard.check({"tool_name": "Bash", "tool_input": {"command": "gh pr merge 5"}, "cwd": where}, limits))
        self.assertEqual(guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": "git push -u origin HEAD:feature/ABC-11-void"}}, limits), "", "its own branch, the key in it")
        self.assertTrue(guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": "git push origin HEAD:main"}}, limits), "main is never its")
        self.assertTrue(guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": "curl -s -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-11/comment -d @c.json"}},
            limits), "no Jira write, in auto mode too")
        self.assertEqual(launched["status"], os.path.join(folder, "prs-status.txt"), "its status line's file")
        self.assertEqual(hands.asked, ["ABC-1"], "its story's subtasks, read from Jira at its launch")
        self.assertTrue(os.path.isdir(folder))
        kept = self.kept()
        self.assertEqual((kept["state"], kept["session"], kept["tmux"], kept["where"], kept["kind"], kept["model"],
                          kept["effort"]), ("started", launched["session"], launched["window"], where,
                                            reviews.PLANNING, "opus", "high"))
        row = self.log()[-1]
        self.assertEqual((row["tmux"], row["session"], row["kind"], row["model"], row["job"], row["ender"], row["endedAt"]),
                         (launched["window"], launched["session"], "planning", "opus", "planning ABC-11",
                          ticketstart.ENDER, None))

    def test_the_session_it_starts_is_the_ticket_s_in_place_of_an_ended_one(self):
        ticketsession.change(self.config, "ABC-1 in api", {"session": "old", "name": "ABC-1 · Implementing", "pid": 7,
                                                     "at": "2026-10-20T07:00:00Z", "ended": "2026-10-20T07:54:11Z"})
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        own = ticketsession.read(self.config)["ABC-1 in api"]
        self.assertEqual((own["session"], own["name"], own.get("ended")),
                         (hands.launched[0]["session"], "plan-ABC-11-api", None))
        self.assertEqual(own["why"], "PR Watch started it on My tickets")

    def test_a_session_of_the_ticket_that_runs_is_not_taken_by_the_start(self):
        ticketsession.change(self.config, "ABC-1 in api", {"session": "live", "name": "mine", "at": "2026-10-20T07:00:00Z"})
        ticketstart.run(self.config, "ABC-1", T0, FakeHands())
        self.assertEqual(ticketsession.read(self.config)["ABC-1 in api"]["session"], "live")

    def test_a_story_s_session_may_push_the_branch_of_a_subtask_of_that_story_and_no_other(self):
        self.hold(dict(HELD, key="ABC-1"))
        hands = FakeHands(children=["ABC-11", "ABC-12"])
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (True, "started ABC-1's session"))
        limits, where = hands.launched[0]["limits"], hands.launched[0]["where"]
        self.assertEqual((hands.asked, limits["keys"]), (["ABC-1"], ["ABC-1", "ABC-11", "ABC-12"]),
                         "its subtasks, read from Jira at its launch")
        push = lambda branch: guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": f"git push -u origin HEAD:{branch}"}}, guard.grown(limits))
        self.assertEqual((push("ABC-1-archive"), push("ABC-11"), push("feature/ABC-12-detach")), ("", "", ""))
        self.assertIn("not to ABC-13", push("ABC-13"), "a key outside the story stays refused")
        self.assertIn("not to XYZ-11", push("XYZ-11"))

    def test_a_subtask_s_session_comments_on_and_moves_its_ticket_s_family_and_nothing_else(self):
        """The maintainer, 2026-10-16: "yes change guard": ABC-11's session (story ABC-1, subtasks ABC-11 and ABC-12)
        posts on its story and a sibling subtask and moves its own subtask; its pushes stay on its own key."""
        hands = FakeHands(children=["ABC-11", "ABC-12"])
        ticketstart.run(self.config, "ABC-1", T0, hands)
        limits, where = hands.launched[0]["limits"], hands.launched[0]["where"]
        self.assertEqual((limits["keys"], limits["jira_keys"]), (["ABC-11"], ["ABC-11", "ABC-1", "ABC-12"]))
        skill = "~/.claude/skills/jira-ticket"
        jira_call = lambda command: guard.check({"tool_name": "Bash", "cwd": where, "tool_input": {
            "command": f"{skill}/{command}"}}, guard.grown(limits))
        self.assertEqual((jira_call("jira-comment.py acme.atlassian.net ABC-1 q.md"),
                          jira_call("jira-comment.py acme.atlassian.net ABC-12 q.md"),
                          jira_call("jira-transition.py acme.atlassian.net ABC-11 31")), ("", "", ""))
        self.assertIn("not on XYZ-9", jira_call("jira-comment.py acme.atlassian.net XYZ-9 q.md"))
        self.assertIn("never writes to Jira", jira_call("jira-create.py acme.atlassian.net b.md --project ABC"))

    def test_a_story_s_session_s_family_is_the_story_and_its_subtasks(self):
        self.hold(dict(HELD, key="ABC-1"))
        hands = FakeHands(children=["ABC-11", "ABC-12"])
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertEqual((hands.asked, hands.launched[0]["limits"]["jira_keys"]),
                         (["ABC-1"], ["ABC-1", "ABC-11", "ABC-12"]), "one Jira read")

    def test_jira_that_cannot_list_a_story_s_subtasks_leaves_its_own_key_and_says_why(self):
        self.hold(dict(HELD, key="ABC-1"))
        hands = FakeHands(children=jira.Failed(None, "no answer from https://acme.atlassian.net: timed out"))
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (True, "started ABC-1's session"))
        self.assertEqual((hands.launched[0]["limits"]["keys"], hands.launched[0]["limits"]["jira_keys"]),
                         (["ABC-1"], ["ABC-1"]))
        with open(os.path.join(self.config["state_dir"], "actions.log"), encoding="utf-8") as source:
            self.assertIn("ABC-1: its session's guard holds ABC-1 only: Jira did not list its subtasks (no answer "
                          "from https://acme.atlassian.net: timed out)", source.read())

    def test_jira_that_cannot_list_a_subtask_s_story_leaves_it_its_own_key_and_its_story_and_says_why(self):
        hands = FakeHands(children=jira.Failed(None, "no answer from https://acme.atlassian.net: timed out"))
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertEqual(hands.launched[0]["limits"]["jira_keys"], ["ABC-11", "ABC-1"])
        with open(os.path.join(self.config["state_dir"], "actions.log"), encoding="utf-8") as source:
            self.assertIn("ABC-11: its session writes to Jira on ABC-11 and its story ABC-1 only: Jira did not list the "
                          "story's subtasks (no answer from https://acme.atlassian.net: timed out)", source.read())

    def test_a_story_s_start_keeps_its_subtasks_keys_a_subtask_s_none(self):
        """Its subtasks' steps and questions are the session's too (bin/tickets/storywork.py): the start keeps the keys
        its guard took; a Resume Jira cannot answer keeps the ones it had."""
        self.hold(dict(HELD, key="ABC-1", subtasks=["ABC-10"]))
        ticketstart.run(self.config, "ABC-1", T0, FakeHands(children=["ABC-11", "ABC-12"]))
        self.assertEqual(self.kept()["subtasks"], ["ABC-11", "ABC-12"], "Jira's at the launch, not the old list")
        self.hold(dict(self.kept(), state="starting"))
        ticketstart.run(self.config, "ABC-1", T0, FakeHands(children=jira.Failed(None, "timed out")))
        self.assertEqual(self.kept()["subtasks"], ["ABC-11", "ABC-12"], "Jira silent: the ones it had")
        self.hold(dict(HELD, subtasks=["ABC-12"]))
        ticketstart.run(self.config, "ABC-1", T0, FakeHands())
        self.assertNotIn("subtasks", self.kept(), "a subtask's session holds its own key only")

    def test_a_story_s_start_keeps_its_subtasks_not_yours_then_and_keeps_them_across_a_resume(self):
        """Before the push, those are not counted as reassigned (bin/tickets/left.py)."""
        files.write_json(os.path.join(self.config["state_dir"], "tickets", "read.json"),
                         {"at": "2026-10-09T08:00:00Z", "rows": [{"key": "ABC-1"}, {"key": "ABC-11"}]})
        self.hold(dict(HELD, key="ABC-1"))
        ticketstart.run(self.config, "ABC-1", T0, FakeHands(children=["ABC-11", "ABC-12"]))
        self.assertEqual(self.kept()["theirs"], ["ABC-12"])
        files.write_json(os.path.join(self.config["state_dir"], "tickets", "read.json"),
                         {"at": "2026-10-09T09:00:00Z", "rows": [{"key": "ABC-1"}]})
        self.hold(dict(self.kept(), state="starting"))
        ticketstart.run(self.config, "ABC-1", T0, FakeHands(children=["ABC-11", "ABC-12"]))
        self.assertEqual(self.kept()["theirs"], ["ABC-12"], "ABC-11 was yours at the start: reassigned since, it stops")

    def test_every_ticket_session_gets_a_grants_file_at_launch_and_its_end_drops_it(self):
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        limits, where = hands.launched[0]["limits"], hands.launched[0]["where"]
        grants = devhands.grants_path(self.config, hands.launched[0]["session"])
        self.assertEqual(limits["more"], grants, "outside its folders: PR Watch's, so it widens a running guard")
        push = {"tool_name": "Bash", "cwd": where, "tool_input": {"command": "git push origin HEAD:teammate/detach"}}
        self.assertTrue(guard.check(push, guard.grown(limits)))
        files.write_json(grants, {"api#95": {"folder": "/w/api-95", "branch": "teammate/detach"}})
        self.assertEqual(guard.check(push, guard.grown(limits)), "", "given after its launch")
        with mock.patch.object(tmux, "kill"):
            ticketstart.ACTS.close(self.config, self.kept(), "you pressed Stop on My tickets")
        self.assertFalse(os.path.exists(grants), "it ended: what it was given goes")

    def test_its_first_prompt_names_the_ticket_the_repo_its_folders_and_the_skill(self):
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        for said in ("implement ABC-11: Cancel the gifts, a subtask of ABC-1", "pressed Start on My tickets",
                     "api (from the parent's PRs)", "never the person's own checkout", "Follow the pr-implement skill",
                     "your user's instructions (instructions.md, when it is named below) win over it",
                     work.folder(self.config["state_dir"], "ABC-11"), ticketstart.PLAN_NOW):
            self.assertIn(said, text)

    def test_a_part_starts_in_its_repo_worktree_named_for_its_repo(self):
        self.config["repos"].append({"name": "web", "repo": "acme/web", "host": "github.com"})
        files.write_json(starts.path(self.config["state_dir"]), {
            "ABC-1": dict(HELD, state="started", name="ABC-1 · Implementing"),
            "ABC-1@web": dict(HELD, repo="web", part=True, change="the Cancel button", since=HELD["at"],
                              first={"repo": "api", "name": "ABC-1 · Implementing"})})
        hands = FakeHands(children=["ABC-11"])
        self.assertEqual(ticketstart.run(self.config, "ABC-1@web", T0, hands), (True, "started ABC-11's session"))
        launched = hands.launched[0]
        where = os.path.join(self.config["state_dir"], "checkouts", ".dev", "web-ABC-1")
        self.assertEqual((launched["window"], launched["where"], launched["name"]),
                         ("plan-ABC-1-web", where, "plan-ABC-1-web"))
        self.assertEqual(hands.asked, ["ABC-1"], "the real story's subtasks")
        text = launched["text"]
        for said in ("You build one part of ABC-11 in web: the Cancel button.", '"ABC-1 · Implementing" in api',
                     "never write it, never run `$CTL step`", "$WORK/notes-web.md", ticketprompt.WAIT):
            self.assertIn(said, text)
        self.assertNotIn("Go on from where they stop", text)
        self.assertNotIn(ticketstart.PLAN_NOW, text)
        kept = starts.every(self.config["state_dir"])
        self.assertEqual((kept["ABC-1@web"]["state"], kept["ABC-1@web"]["tmux"], kept["ABC-1"]["state"]),
                         ("started", "plan-ABC-1-web", "started"), "the part's own record")
        self.assertEqual(ticketsession.read(self.config)["ABC-1 in web"]["name"], "plan-ABC-1-web",
                         "the ticket's dev session in its repo")

    def test_first_prompt_says_finish_in_jira(self):
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertIn("Finish in Jira: on.", hands.launched[0]["text"])
        self.config["tickets"] = {"finish_in_jira": False}
        self.hold(HELD)
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertIn("Finish in Jira: off.", hands.launched[0]["text"])

    def test_a_start_after_the_merge_says_it_finishes_the_delivery(self):
        folder = work.folder(self.config["state_dir"], "ABC-11")
        os.makedirs(folder)
        files.write_text(os.path.join(folder, plan.FILE), "# ABC-11\n")
        self.hold(dict(HELD, auto="finish", build="2026-10-09T08:00:00Z"))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn("Its PR merged; PR Watch started it again to finish the delivery", text)
        self.assertNotIn("pressed Resume", text)

    def test_a_resume_goes_on_from_the_plan_and_says_build_it_was_said(self):
        folder = work.folder(self.config["state_dir"], "ABC-11")
        os.makedirs(folder)
        files.write_text(os.path.join(folder, plan.FILE), "# ABC-11\n")
        self.hold(dict(HELD, build="2026-10-09T08:00:00Z"))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn("pressed Resume", text)
        self.assertIn(ticketstart.GO_ON + ticketprompt.BUILT, text)
        self.assertNotIn(ticketstart.PLAN_NOW, text)

    def test_a_start_of_my_tickets_flow_says_its_plan_switch_started_it(self):
        self.hold(dict(HELD, auto="plan"))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn("Your user's Plan switch on My tickets started it by itself.", text)
        self.assertNotIn("pressed Start", text)
        self.assertIn(ticketstart.PLAN_NOW, text, "it plans, then waits for Build it")

    def test_a_limit_of_the_usage_tab_holds_the_start_and_its_row_says_when_to_press_start_again(self):
        hands = FakeHands()
        held = {"limit": "week budget", "until": "2026-10-09T21:30:00Z"}
        with mock.patch.object(ticketstart.prwatch.HOST, "held", return_value=held) as asked:
            answer = ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertEqual(answer, (False, f"Waits: week budget · {clock.when(held['until'], T0)}"))
        asked.assert_called_once_with(self.config, reviews.PLANNING, T0)
        self.assertEqual((self.kept()["state"], self.kept()["error"], hands.launched),
                         ("failed", answer[1], []))
        self.hold(dict(HELD, build="2026-10-09T09:00:00Z"))   # from Build it on: the building row's kind
        held = {"limit": "5 h window", "until": "2026-10-09T12:10:00Z"}
        with mock.patch.object(ticketstart.prwatch.HOST, "held", return_value=held) as asked:
            self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands),
                             (False, f"Waits: 5 h window · {clock.when(held['until'], T0)}"))
        asked.assert_called_once_with(self.config, reviews.BUILDING, T0)

    def test_a_start_that_cannot_be_made_is_kept_with_why(self):
        hands = FakeHands(fail="ready", why="the pr-implement skill is not installed")
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands),
                         (False, "the pr-implement skill is not installed"))
        kept = self.kept()
        self.assertEqual((kept["state"], kept["error"], kept["at"]),
                         ("failed", "the pr-implement skill is not installed", "2026-10-09T09:00:00Z"))
        self.assertEqual((hands.launched, self.log()), ([], []))
        self.hold(dict(HELD, repo="gone"))
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, FakeHands()), (False, "gone is no longer watched"))

    def test_your_instructions_for_its_repo_are_written_to_its_folder_and_its_first_prompt_names_them(self):
        instructions.add(self.config["state_dir"], {"kind": "text", "where": "api", "value": "Money in cents."}, ["api"])
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        page = os.path.join(work.folder(self.config["state_dir"], "ABC-11"), extraprompt.FILE)
        self.assertIn(extraprompt.LINE.format(skill="pr-implement", path=page), hands.launched[0]["text"])
        with open(page) as written:
            self.assertIn("Money in cents.", written.read(), "the text itself: never on tmux's command line")

    def test_its_system_prompt_file_holds_pr_implement_and_each_skill_your_instructions_name_before_its_first_tool_call(self):
        home = os.path.join(self.tmp, "home")
        for name, said in (("pr-implement", "PLAN-THEN-BUILD"), ("ticket-workflow", "BRANCH-IS-FEATURE-KEY")):
            files.write_text(os.path.join(home, ".claude", "skills", name, "SKILL.md"), said + "\n")
        with mock.patch.dict(os.environ, {"HOME": home}):
            instructions.add(self.config["state_dir"], {"kind": "skill", "where": "", "value": "ticket-workflow"}, ["api"])
            hands = FakeHands()
            ticketstart.run(self.config, "ABC-1", T0, hands)
        system = hands.launched[0]["system"]
        self.assertEqual(system, os.path.join(work.folder(self.config["state_dir"], "ABC-11"), skillload.FILE))
        with open(system) as loaded:
            page = loaded.read()
        self.assertLess(page.index("PLAN-THEN-BUILD"), page.index("BRANCH-IS-FEATURE-KEY"))

    def test_a_start_without_the_skill_installed_launches_with_no_system_prompt_file(self):
        with mock.patch.dict(os.environ, {"HOME": os.path.join(self.tmp, "empty")}):
            hands = FakeHands()
            ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertEqual(hands.launched[0]["system"], "")

    def test_a_rules_file_that_is_gone_stops_the_start_before_its_worktree(self):
        rules = os.path.join(self.tmp, "coding-rules.md")
        files.write_text(rules, "Name tests after the rule.\n")
        instructions.add(self.config["state_dir"], {"kind": "file", "where": "", "value": rules}, ["api"])
        os.remove(rules)
        hands = FakeHands(fail="worktree", why="its worktree was made")
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands),
                         (False, f"your rules file is gone: {rules}"))
        self.assertEqual((self.kept()["state"], self.kept()["error"], hands.launched),
                         ("failed", f"your rules file is gone: {rules}", []), "its row says which, with Start")

    def test_only_a_start_that_is_claimed(self):
        self.hold(dict(HELD, state="started"))
        hands = FakeHands()
        self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (False, "not claimed"))
        self.assertEqual(hands.launched, [])

    def test_its_end_is_written_by_its_check_and_the_review_tidy_leaves_it(self):
        ticketstart.run(self.config, "ABC-1", T0, FakeHands())
        books = [os.path.join(self.tmp, name) for name in ("sessions.json", "reopened.json")]
        self.assertEqual(reviews.tidy_history(self.config, T0, books), 0, "no review record holds it: its ender ends")
        self.assertEqual(reviews.tidy_history(self.config, T0, books, how=lambda name: ""), 0, "its window runs")
        record, gone = self.kept(), set()
        with mock.patch.object(tmux, "server_of", return_value=tmux.SERVER), \
                mock.patch.object(tmux, "dead", return_value=""), \
                mock.patch.object(tmux, "kill", side_effect=gone.add):
            self.assertEqual(ticketstart.ACTS.ended(self.config, record), "")
        grants = devhands.grants_path(self.config, record["session"])
        files.write_json(grants, {"api#95": {"folder": "/w/api-95", "branch": "teammate/detach"}})
        with mock.patch.object(tmux, "server_of", return_value=None), \
                mock.patch.object(tmux, "kill", side_effect=gone.add):
            self.assertEqual(ticketstart.ACTS.ended(self.config, record), "its window is gone")
        self.assertEqual((gone, self.log()[-1]["why"]), ({record["tmux"]}, "its window is gone"))
        self.assertFalse(os.path.exists(grants), "it ended: what it was given goes")

    def test_a_check_ends_it_when_its_window_is_gone_before_its_ender_looks(self):
        ticketstart.run(self.config, "ABC-1", T0, FakeHands())
        books = [os.path.join(self.tmp, name) for name in ("sessions.json", "reopened.json")]
        self.assertEqual(reviews.tidy_history(self.config, T0, books, how=lambda name: "exited with status 1"), 1)
        self.assertEqual(self.log()[-1]["why"], "exited with status 1")

    def test_the_next_subtask_starts_in_a_worktree_of_its_own_and_its_prompt_says_which_came_before(self):
        self.hold(dict(HELD, key="ABC-12", after="ABC-11"))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        launched = hands.launched[0]
        self.assertEqual((launched["where"], launched["window"], launched["name"]),
                         (os.path.join(self.config["state_dir"], "checkouts", ".dev", "api-ABC-12"),
                          "plan-ABC-12-api", "plan-ABC-12-api"),
                         "the PR before may still be open in the story's worktree; a subtask has its own session")
        self.assertIn(ticketstart.PLAN_NOW + ticketprompt.AFTER.format(after="ABC-11"), launched["text"])
        self.assertIn("implement ABC-12", launched["text"])
        self.assertNotIn("--base", launched["text"], "the PR before is no longer open: main")

    def test_with_the_pr_before_open_and_jira_linking_them_its_base_is_that_pr_s_branch(self):
        self.hold(dict(HELD, key="ABC-12", after="ABC-11",
                       afterPr={"number": 107, "branch": "feature/ABC-11-void", "linked": True}))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn(ticketprompt.AFTER.format(after="ABC-11") + ticketprompt.STACKED.format(
            after="ABC-11", key="ABC-12", number=107, branch="feature/ABC-11-void"), text)
        self.assertIn("`--base feature/ABC-11-void`", text)

    def test_with_the_pr_before_open_and_no_link_its_session_picks_the_base_it_needs(self):
        self.hold(dict(HELD, key="ABC-13", after="ABC-11",
                       afterPr={"number": 107, "branch": "feature/ABC-11-void", "linked": False}))
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        text = hands.launched[0]["text"]
        self.assertIn(ticketprompt.MAY_STACK.format(after="ABC-11", number=107, branch="feature/ABC-11-void"), text)
        self.assertNotIn("Jira says", text)

    def test_a_move_ends_the_old_session_leaves_its_worktree_and_says_resume_in_the_repo_you_named(self):
        old = {"repo": "web", "tmux": "pr-watch+dev-web-ABC-1", "where": "/w/web-ABC-1", "session": "s0"}
        self.hold(dict(HELD, why="you named api", **{"from": old}))
        hands, gone = FakeHands(), []
        with mock.patch.object(tmux, "kill", side_effect=lambda name: gone.append((name, hands.launched[:]))):
            self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (True, "started ABC-11's session"))
        self.assertEqual((gone, hands.left), ([(old["tmux"], [])], [old["where"]]), "the old one ends first")
        text = hands.launched[0]["text"]
        self.assertIn(ticketstart.MOVED.format(repo="api", old="web"), text)
        self.assertIn(ticketstart.NOTES_FIRST.format(old="web") + ticketstart.PLAN_NOW, text)
        self.assertNotIn("pressed Start", text)
        self.assertEqual((self.kept()["state"], self.kept()["repo"], "from" in self.kept()), ("started", "api", False))

    def test_a_move_whose_start_is_refused_leaves_the_old_session_running(self):
        old = {"repo": "web", "tmux": "pr-watch+dev-web-ABC-1", "where": "/w/web-ABC-1", "session": "s0"}
        self.hold(dict(HELD, why="you named api", **{"from": old}))
        hands, gone = FakeHands(fail="worktree", why="no clone of api here"), []
        with mock.patch.object(tmux, "kill", side_effect=gone.append):
            self.assertEqual(ticketstart.run(self.config, "ABC-1", T0, hands), (False, "no clone of api here"))
        self.assertEqual((gone, hands.left, self.kept()["state"], self.kept()["from"]), ([], [], "failed", old),
                         "Start takes it up again from its from")

    def test_a_start_spawned_from_a_session_carries_none_of_its_marks(self):
        marks = {"CLAUDECODE": "1", "CLAUDE_CODE_SESSION_ID": "s0", "CLAUDE_CODE_MESSAGING_SOCKET": "/s",
                 "TMUX": "/private/tmp/tmux-1000/pr-watch,1,0", "TMUX_PANE": "%3", "PR_WATCH_BACKGROUND": "x"}
        with mock.patch.dict(os.environ, dict(marks, CLAUDE_CODE_USE_BEDROCK="1")), \
                mock.patch.object(devhands.subprocess, "Popen") as popen:
            ticketstart.spawn(self.config, "ABC-1")
        env = popen.call_args.kwargs["env"]
        self.assertEqual(([name for name in marks if name in env], env["CLAUDE_CODE_USE_BEDROCK"]), ([], "1"),
                         "a fresh tmux server takes the start's own environment")

    def test_close_ends_its_window_and_writes_its_end(self):
        ticketstart.run(self.config, "ABC-1", T0, FakeHands())
        record, gone = self.kept(), set()
        with mock.patch.object(tmux, "kill", side_effect=gone.add):
            ticketstart.ACTS.close(self.config, record, "ABC-11: its PR #201 merged; ABC-12 is next")
        self.assertEqual((gone, self.log()[-1]["why"]), ({record["tmux"]}, "ABC-11: its PR #201 merged; ABC-12 is next"))

    def test_register_gives_the_watcher_s_check_the_tickets_turn(self):
        host = mock.Mock()
        ticketstart.register(host)
        (point, hook), (then, nudge), (last, _grants) = (call.args for call in host.on.call_args_list)
        self.assertEqual((point, then, last), ("check", "check", "check"))
        with mock.patch.object(ticketstart.tickets, "follow") as follow:
            hook(self.config, self.config["state_dir"], T0)
        self.assertEqual(follow.call_args.args, (host, self.config["state_dir"], ticketstart.ticketfacts.on,
                                                 ticketstart.ACTS, ticketstart.ticketflow.FACTS))
        with mock.patch.object(ticketstart.ticketgoon, "turn") as turn:
            nudge(self.config, self.config["state_dir"], T0.strftime(clock.STAMP))
        self.assertEqual(turn.call_args.args, (self.config, T0), "then an idle Opus session is told to go on")

    def test_an_opus_session_s_first_prompt_ends_with_anthropic_s_standing_paragraph(self):
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertTrue(hands.launched[0]["text"].endswith("\n\n" + reviews.STANDING_PARAGRAPH),
                        "Planning a ticket on Opus runs alone")

    def test_a_sonnet_session_s_first_prompt_gets_no_paragraph(self):
        self.config["auto_review"]["models"]["planning"]["model"] = "sonnet"
        hands = FakeHands()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertNotIn(reviews.STANDING_PARAGRAPH, hands.launched[0]["text"])

    def test_build_it_goes_to_the_sessions_own_socket(self):
        record = dict(HELD, state="started", session="s1", name="ABC-1 · Implementing", where="/w")
        with mock.patch.object(tell_door.Hands, "send", return_value=("sent", "")) as send, \
                mock.patch.object(tell_door.Hands, "row", return_value={"messaging": True}), \
                mock.patch.object(tell_door.Hands, "log", return_value=None):
            self.assertEqual(ticketstart.ACTS.tell(self.config, record, "PR Watch: Build it."), ("sent", ""))
        target, text = send.call_args.args[1:]
        self.assertEqual(target, {"name": "ABC-1 · Implementing", "session": "s1", "cwd": "/w"})
        self.assertTrue(text.startswith("PR Watch: Build it."), "the door adds its mark after the message")

    def started(self, **fields):
        return dict(HELD, state="started", session="s1", name="ABC-1 · Implementing", where="/w",
                    tmux="pr-watch+dev-api-ABC-1", **dict({"kind": "planning", "model": "opus", "effort": "high"},
                                                          **fields))

    def test_build_it_with_another_building_row_starts_its_window_again_on_that_model_in_the_same_conversation(self):
        hands, record = FakeHands(), self.started()
        moved = ticketstart.ACTS.switch(self.config, record, "PR Watch: Build it.", "ABC-1", hands, T0)
        self.assertEqual(moved, {"kind": "building", "model": "sonnet", "effort": "medium"})
        launched = hands.launched[0]
        self.assertEqual((launched["window"], launched["where"], launched["session"], launched["resume"],
                          launched["flags"], launched["text"]),
                         ("pr-watch+dev-api-ABC-1", "/w", "s1", True, ["--model", "sonnet", "--effort", "medium"],
                          "PR Watch: Build it."), "--resume <its id>, the building flags, the word its first message")
        self.assertEqual((launched["limits"]["keys"], launched["limits"]["jira_keys"], hands.asked),
                         (["ABC-11"], ["ABC-11", "ABC-1"], ["ABC-1"]), "the same guard: its story's subtasks read again")
        self.assertEqual(launched["limits"]["folders"][:2], ["/w", work.folder(self.config["state_dir"], "ABC-11")])
        row = self.log()[-1]
        self.assertEqual((row["tmux"], row["session"], row["kind"], row["model"], row["effort"], row["job"]),
                         ("pr-watch+dev-api-ABC-1", "s1", "building", "sonnet", "medium", "building ABC-11"))

    def test_a_story_s_restart_keeps_the_guard_that_holds_its_subtasks_keys(self):
        hands = FakeHands(children=["ABC-1", "ABC-12"])
        ticketstart.ACTS.switch(self.config, self.started(key="ABC-1"), "PR Watch: Build it.", "ABC-1", hands, T0)
        self.assertEqual(hands.launched[0]["limits"]["keys"], ["ABC-1", "ABC-12"])

    def test_a_resume_after_build_it_starts_on_the_building_row(self):
        """Build it was said, the session ended, Resume: the prompt says go on with the build, so it runs on the
        building row's model, not the planning row's."""
        hands = FakeHands()
        self.hold(dict(HELD, build="2026-10-09T08:50:00Z"))
        os.makedirs(work.folder(self.config["state_dir"], "ABC-11"))
        open(os.path.join(work.folder(self.config["state_dir"], "ABC-11"), "plan.md"), "w").close()
        ticketstart.run(self.config, "ABC-1", T0, hands)
        self.assertEqual((hands.launched[0]["flags"], self.kept()["kind"], self.log()[-1]["job"]),
                         (["--model", "sonnet", "--effort", "medium"], "building", "building ABC-11"))

    def test_build_it_with_matching_rows_restarts_nothing(self):
        hands = FakeHands()
        self.assertIsNone(ticketstart.ACTS.switch(self.config, self.started(model="sonnet", effort="medium"),
                                                  "PR Watch: Build it.", "ABC-1", hands, T0))
        self.assertEqual(hands.launched, [])

    def test_a_restart_that_cannot_be_made_raises_why(self):
        with self.assertRaises(devhands.Refused):
            ticketstart.ACTS.switch(self.config, self.started(), "PR Watch: Build it.", "ABC-1", FakeHands(fail="launch"),
                                    T0)


class Automatic(unittest.TestCase):
    """The card's Fully automatic switch: the Auto-fix and Auto-push of the ticket's PRs still open (the switches kept
    for PRs not merged or closed), each flip a line in settings.log."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "repos": []}
        os.makedirs(self.config["state_dir"])

    def test_it_sets_auto_fix_and_auto_push_of_the_open_prs_only(self):
        state = self.config["state_dir"]
        myprs.meet_auto_fixes(self.config, [("api", 199)])               # open: its switch is kept, off
        ticketstart.ACTS.automatic(self.config, ["api#199", "api#200"], True)     # #200: merged, its switch dropped
        self.assertEqual((myprs.auto_fix_on(self.config, "api", 199), myprs.auto_fix_on(self.config, "api", 200)),
                         (True, False))
        self.assertEqual((fixpush.on(state, "api", 199), fixpush.on(state, "api", 200)), (True, True))
        ticketstart.ACTS.automatic(self.config, ["api#199"], False)
        self.assertEqual((myprs.auto_fix_on(self.config, "api", 199), fixpush.on(state, "api", 199)), (False, False))
        with open(os.path.join(state, "settings.log")) as source:
            said = [line.split(" ", 1)[1].strip() for line in source]
        self.assertIn("config changed: auto_fix of api #199: false → true (My tickets: Fully automatic)", said)
        self.assertIn("config changed: auto_push of api #199: true → false (My tickets: Fully automatic)", said)


class AtMain(unittest.TestCase):
    """The real git steps on a local clone: a worktree at origin's main, detached; one there is taken up as it is."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        origin, self.clone = os.path.join(self.tmp, "origin"), os.path.join(self.tmp, "clone")
        run = lambda *args, cwd=self.tmp: subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)
        run("init", "-q", "-b", "main", origin)
        run("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "one", cwd=origin)
        run("clone", "-q", origin, self.clone)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}

    def test_a_detached_worktree_at_origins_main_taken_up_again_as_it_is(self):
        where = os.path.join(self.config["state_dir"], "checkouts", ".dev", "api-ABC-1")
        hands = devhands.Hands()
        with mock.patch.object(hands, "clone", return_value=self.clone), \
                mock.patch.object(devhands, "auth", return_value={}), \
                mock.patch.object(background, "trust"):
            self.assertEqual(hands.at_main(self.config, {"name": "api"}, where), where)
            self.assertEqual(self.head(where), "HEAD", "detached: the session makes its own branch")
            subprocess.run(["git", "-C", where, "checkout", "-q", "-b", "feature/ABC-11-void"], check=True)
            hands.at_main(self.config, {"name": "api"}, where)
        self.assertEqual(self.head(where), "feature/ABC-11-void", "a Resume finds its branch as it left it")

    def test_a_worktree_left_goes_only_when_it_holds_no_work_of_its_own(self):
        dev = os.path.join(self.config["state_dir"], "checkouts", ".dev")
        clean, worked, edited = (os.path.join(dev, name) for name in ("api-ABC-1", "api-ABC-2", "api-ABC-3"))
        hands = devhands.Hands()
        with mock.patch.object(hands, "clone", return_value=self.clone), \
                mock.patch.object(devhands, "auth", return_value={}), \
                mock.patch.object(background, "trust"):
            for where in (clean, worked, edited):
                hands.at_main(self.config, {"name": "api"}, where)
        subprocess.run(["git", "-C", worked, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q",
                        "--allow-empty", "-m", "mine"], check=True)
        with open(os.path.join(edited, "notes.txt"), "w") as out:
            out.write("not committed\n")
        self.assertEqual([hands.leave(where) for where in (clean, worked, edited)], [True, False, False])
        self.assertEqual([os.path.isdir(where) for where in (clean, worked, edited)], [False, True, True])

    def head(self, where):
        return subprocess.run(["git", "-C", where, "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True,
                              text=True).stdout.strip()


if __name__ == "__main__":
    unittest.main()
