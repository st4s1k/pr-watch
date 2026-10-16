"""Start and Build it (start.py, starts.py, pick.py, move.py, branches.one()): Start on a To Do ticket nobody is on
keeps the story's start and launches it, after a fresh look at its branches; anyone on it, a ticket not in To Do, a
story PR Watch's session already holds, no repo: no start, and why in the row's words; Resume keeps its repo and
leaves out its own branch and PR. The repo: the parent's PRs and branches, then the title's [tag] or the component,
then the one clone that holds a file the title names, else the only one, else the first. Build it tells the session
and moves nothing; a second press is refused; a message held for approval says where to approve it. The one Jira
move comes once a start's session runs (move.at_start()), only from To Do, once, while its switch is on; a failed
Jira call is tried again at the next check. sweep(): an ended session, a start that never finished. On the test kit, with fake acts and clones of git's own; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, git, jira  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, branches, claims, clonefiles, move, pick, read, start, starts, work  # noqa: E402

SITE = "https://acme.atlassian.net"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com"}, {"name": "web", "repo": "acme/web", "host": "github.com"}]
ISSUE, MOVES = move.issue("ABC-8"), move.issue("ABC-8") + "/transitions"
TO_DO = {"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}}}}
IN_REVIEW = {"fields": {"status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}}}}
TRANSITIONS = {"transitions": [{"id": "11", "to": {"name": "Blocked", "statusCategory": {"key": "indeterminate"}}},
                               {"id": "21", "to": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}},
                               {"id": "31", "to": {"name": "Done", "statusCategory": {"key": "done"}}}]}
NO_CLONE = {}.get                                      # pick()'s files: no watched repo has a clone here
COMMIT = ("-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-qm")


def row(key, status="To Do", category="new", parent="ABC-1", subtask=False):
    return {"key": key, "title": f"{key}'s title", "url": f"{SITE}/browse/{key}", "status": status, "category": category,
            "type": "Sub-task" if subtask else "Story", "subtask": subtask, "priority": "Medium",
            "parent": {"key": parent, "title": "The epic"} if parent else None, "points": 3, "sprint": None,
            "blockedBy": []}


def clone(state_dir, name, *paths):
    """PR Watch's clone of repo `name` with the empty files `paths` at origin's main: a git folder of its own."""
    where = git.clone_folder(state_dir, name)
    os.makedirs(where, exist_ok=True)
    for path in paths:
        files.write_text(os.path.join(where, path), "")
    git.must(where, "init", "-q")
    git.must(where, "add", "-A")
    git.must(where, *COMMIT, "main")
    git.must(where, "update-ref", "refs/remotes/origin/HEAD", "HEAD")
    return where


def refs(*names):
    return {"data": {"repository": {"refs": {"nodes": [{"name": name} for name in names]}}}}


class FakeActs:
    """start.Acts as said: `told` the status the messenger gives; `gone` the records whose session ended; `closed` the
    sessions ended for the story's next subtask, with why; `dialogs` the question dialog open in a session's window,
    `pressed` the keys its window got."""

    def __init__(self, told=("sent", "")):
        self.launched, self.messages, self.told, self.gone, self.closed, self.prompts = [], [], told, {}, [], set()
        self.moves, self.moved, self.marks = [], None, []   # Build it's switch: its texts, its new fields; tell's marks
        self.dialogs, self.pressed, self.takes = {}, [], True   # {session: its open dialog}; the keys pressed; taken

    def launch(self, config, story):
        self.launched.append((config["state_dir"], story))

    def tell(self, config, record, text, once=""):
        self.messages.append((record["session"], text))
        self.marks.append(once)
        return self.told

    def switch(self, config, record, text, story):
        self.moves.append((record["session"], text))
        return self.moved

    def ended(self, config, record):
        return self.gone.get(record.get("session"), "")

    def close(self, config, record, why):
        self.closed.append((record.get("session"), why))

    def runs(self, record):
        return False

    def prompted(self, record):
        return record.get("session") in self.prompts

    def dialog(self, record):
        return self.dialogs.get(record.get("session"))

    def press(self, record, keys):
        self.pressed.append((record.get("tmux"), keys))
        return self.takes


class Setup(unittest.TestCase):

    def kit(self, rows, answers=None, jira_answers=None, repos=REPOS):
        self.jira = fakes.Jira(jira_answers or {})
        kit = Kit(config={"jira_site": SITE, "repos": repos}, answers=answers or {("api", "graphql"): refs()},
                  jira=self.jira)
        self.addCleanup(kit.close)
        files.write_json(read.path(kit.state_dir), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": rows})
        self.acts, self.state = FakeActs(), kit.state_dir
        return kit

    def start(self, kit, key, on=None):
        return start.start(kit, self.state, lambda config: on or {}, self.acts, key)


class Start(Setup):

    def test_a_to_do_ticket_nobody_is_on_starts_after_a_fresh_look_at_its_branches(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.assertEqual(self.start(kit, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state), {"ABC-8": {
            "key": "ABC-8", "title": "ABC-8's title", "repo": "api", "why": pick.ONLY, "state": "starting",
            "at": "2026-10-06T10:00:00Z"}})
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")])
        self.assertTrue(os.path.isdir(work.folder(self.state, "ABC-8")), "its folder, for the plan")
        self.assertEqual([call[1][-1] for call in kit.github.calls], ["key=ABC-8"], "one look, the key's branches")
        self.assertEqual(kit.lines, ["ABC-8: Start on My tickets: PR Watch starts its session in api "
                                     f"({pick.ONLY})"])

    def test_a_branch_the_fresh_look_finds_keeps_it_off_and_the_row_says_whose(self):
        kit = self.kit([row("ABC-8")], answers={("api", "graphql"): refs("abc-8-void", "ABC-80", "main")})
        self.assertEqual(self.start(kit, "ABC-8"), (409, {"ok": False, "message": "Branch abc-8-void on origin"}))
        self.assertEqual((starts.kept(self.state), self.acts.launched), ({}, []))
        self.assertEqual(branches.kept(self.state), {"ABC-8": [{"repo": "api", "branch": "abc-8-void"},
                                                               {"repo": "web", "branch": "abc-8-void"}]}, "kept for the row")

    def test_your_pr_session_or_claim_keeps_it_off(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(self.start(kit, "ABC-8", {"ABC-8": {"session": "abc-8 notes"}})[1]["message"],
                         "Your session is on it")
        claims.claim(self.state, "ABC-8", "a terminal", kit.clock())
        self.assertEqual(self.start(kit, "ABC-8")[1]["message"], "You claimed it")
        self.assertEqual(self.acts.launched, [])

    def test_a_ticket_not_in_to_do_one_not_yours_and_no_login_start_nothing(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        self.assertEqual(self.start(kit, "ABC-8"), (409, {"ok": False, "message": "ABC-8 is not in To Do: it is In Progress"}))
        self.assertEqual(self.start(kit, "ABC-9")[0], 404)
        self.jira.signed = None
        self.assertEqual(self.start(kit, "ABC-8")[0], 404)
        self.assertEqual(self.acts.launched, [])

    def test_one_session_per_story_a_second_subtask_waits_for_it(self):
        kit = self.kit([row("ABC-11", parent="ABC-1", subtask=True), row("ABC-12", parent="ABC-1", subtask=True)])
        self.assertEqual(self.start(kit, "ABC-11")[0], 200)
        self.assertEqual(list(starts.kept(self.state)), ["ABC-1"], "kept under its story")
        self.assertEqual(self.start(kit, "ABC-11"), (409, {"ok": False, "message": "PR Watch's session is on ABC-1 already"}))
        self.assertEqual(self.start(kit, "ABC-12"), (200, {"ok": True}))
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["waiting"]), ("ABC-11", ["ABC-12"]), "it waits in the story's record")
        self.assertEqual(self.start(kit, "ABC-12"), (409, {"ok": False, "message": "ABC-12 waits for ABC-11's PR already"}))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")], "no second session")
        self.assertEqual(kit.lines[-1], "ABC-12: Start on My tickets: it waits for ABC-11's PR; PR Watch's session on "
                                        "ABC-1 takes it next")

    def test_a_waiting_subtask_is_checked_as_a_start_first(self):
        kit = self.kit([row("ABC-11", parent="ABC-1", subtask=True), row("ABC-12", "In Progress", "indeterminate",
                                                                         parent="ABC-1", subtask=True),
                        row("ABC-13", parent="ABC-1", subtask=True)])
        self.start(kit, "ABC-11")
        self.assertEqual(self.start(kit, "ABC-12")[1]["message"], "ABC-12 is not in To Do: it is In Progress")
        claims.claim(self.state, "ABC-13", "a terminal", kit.clock())
        self.assertEqual(self.start(kit, "ABC-13")[1]["message"], "You claimed it")
        self.assertNotIn("waiting", starts.kept(self.state)["ABC-1"])

    def test_a_story_whose_session_ended_before_its_pr_starts_the_other_subtask_and_keeps_the_rest_waiting(self):
        kit = self.kit([row("ABC-11", parent="ABC-1", subtask=True), row("ABC-12", parent="ABC-1", subtask=True)])
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-11", "repo": "api", "state": "ended",
                                                              "error": "exit 1", "waiting": ["ABC-12", "ABC-13"]}})
        work.step(self.state, "ABC-11", "build", kit.clock())
        self.assertEqual(self.start(kit, "ABC-12"), (200, {"ok": True}))
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["state"], kept["waiting"]), ("ABC-12", "starting", ["ABC-13"]))
        self.assertEqual(kept["after"], "ABC-11", "its session is told the worktree may hold ABC-11's work")
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])

    def test_a_start_keeps_the_active_sprint_it_was_in(self):
        sprint = {"id": 42, "name": "Sprint 42", "state": "active", "end": None}
        kit = self.kit([dict(row("ABC-8"), sprint=sprint), dict(row("ABC-9", parent="ABC-2"),
                                                                sprint=dict(sprint, state="future"))])
        self.start(kit, "ABC-8")
        self.start(kit, "ABC-9")
        self.assertEqual(starts.kept(self.state)["ABC-8"]["sprint"], "Sprint 42")
        self.assertNotIn("sprint", starts.kept(self.state)["ABC-9"], "a future sprint is none to leave")

    def test_resume_keeps_its_repo_and_leaves_out_its_own_branch_and_pr(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")], answers={("api", "graphql"): refs("abc-8-void")})
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "web", "why": pick.FIRST,
                                                              "state": "ended", "error": "exit 1", "build": "x"}})
        mine = {"ABC-8": {"pr": {"repo": "web", "number": 201, "draft": True}}}
        self.assertEqual(self.start(kit, "ABC-8", mine), (200, {"ok": True}), "not To Do any more: a Resume still goes")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["repo"], kept["why"], kept["state"]), ("web", pick.FIRST, "starting"))
        self.assertEqual(kept["build"], "x", "Build it said before: its first prompt says so")
        self.assertEqual(kit.lines[-1], f"ABC-8: Resume on My tickets: PR Watch starts its session in web ({pick.FIRST})")
        files.write_json(starts.path(self.state), {"ABC-8": dict(kept, state="ended")})
        self.assertEqual(self.start(kit, "ABC-8", {"ABC-8": {"session": "mine"}})[1]["message"], "Your session is on it",
                         "a session of yours still counts")

    def test_resume_keeps_the_subtask_before_and_its_pr_so_its_worktree_and_base_stay(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        before = {"after": "ABC-7", "afterPr": {"number": 107, "branch": "abc-7-void", "linked": True}}
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "web", "why": pick.FIRST,
                                                              "state": "ended", **before}})
        self.assertEqual(self.start(kit, "ABC-8", {}), (200, {"ok": True}))
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual({name: kept.get(name) for name in before}, before)

    def test_a_done_ticket_starts_nothing_not_even_a_resume(self):
        kit = self.kit([row("ABC-8", "Done", "done")])
        self.assertEqual(self.start(kit, "ABC-8"), (404, {"ok": False, "message": "ABC-8 is done"}))
        self.assertEqual(self.start(kit, "ABC-9"), (404, {"ok": False, "message": "ABC-9 is not among your tickets"}))
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "web", "state": "ended"}})
        self.assertEqual(self.start(kit, "ABC-8")[0], 404, "the read holds Done tickets now: none resumes")
        self.assertEqual(self.acts.launched, [])

    def test_start_again_after_a_failed_start_checks_everything_again(self):
        kit = self.kit([row("ABC-8", "In Review", "indeterminate")], answers={("api", "graphql"): refs("abc-8-fix")})
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "api", "state": "failed",
                                                              "error": "Claude Code or tmux is not installed"}})
        self.assertEqual(self.start(kit, "ABC-8")[1]["message"], "ABC-8 is not in To Do: it is In Review")
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": [row("ABC-8")]})
        self.assertEqual(self.start(kit, "ABC-8")[1]["message"], "Branch abc-8-fix on origin", "a branch since")
        self.assertEqual(self.acts.launched, [])

    def test_no_repo_watched_starts_nothing(self):
        kit = self.kit([row("ABC-8")], repos=[])
        self.assertEqual(self.start(kit, "ABC-8"), (409, {"ok": False, "message": "PR Watch watches no repo"}))

    def test_start_picks_the_repo_whose_clone_holds_the_file_the_title_names(self):
        kit = self.kit([dict(row("ABC-8"), title="FooServiceTest waits for the messages it publishes")])
        clone(self.state, "web", "src/test/FooServiceTest.java")
        self.assertEqual(self.start(kit, "ABC-8"), (200, {"ok": True}))
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["repo"], kept["why"]), ("web", "web holds FooServiceTest.java"), "api has no clone")

    def test_a_clones_file_names_are_those_at_origins_main_and_no_clone_has_none(self):
        self.kit([])
        where = clone(self.state, "web", "src/test/FooServiceTest.java", "README.md")
        files.write_text(os.path.join(where, "Later.java"), "")
        git.must(where, "add", "-A")
        git.must(where, *COMMIT, "after origin's main")
        self.assertEqual(clonefiles.names(self.state, "web"), {"FooServiceTest.java", "README.md"})
        self.assertIsNone(clonefiles.names(self.state, "api"), "no clone: no clue")
        git.must(where, "update-ref", "-d", "refs/remotes/origin/HEAD")
        self.assertIsNone(clonefiles.names(self.state, "web"), "no origin's main yet: no clue")


class Pick(unittest.TestCase):

    def test_the_parents_prs_and_branches_then_the_only_repo_then_the_first(self):
        rows = [row("ABC-8"), row("ABC-7"), row("ABC-6"), row("XYZ-1", parent="XYZ")]
        found = {"ABC-7": {"pr": {"repo": "web", "number": 3}, "branch": [{"repo": "web", "branch": "abc-7"}]},
                 "ABC-6": {"teammate": {"repo": "api", "number": 4, "author": "Alex"}},
                 "ABC-1": {"branch": [{"repo": "gone", "branch": "abc-1"}]}, "XYZ-1": {"pr": {"repo": "api", "number": 5}}}
        self.assertEqual(pick.pick(["api", "web"], rows[0], rows, found, NO_CLONE), ("web", pick.FROM_PARENT), "two in web")
        self.assertEqual(pick.pick(["api", "web"], row("ABC-9", parent=None), rows, found, NO_CLONE), ("api", pick.FIRST))
        self.assertEqual(pick.pick(["web"], row("ABC-9", parent=None), rows, {}, NO_CLONE), ("web", pick.ONLY))
        with self.assertRaises(ValueError):
            pick.pick([], rows[0], rows, found, NO_CLONE)

    def test_the_titles_leading_tag_then_the_component_name_a_repo_case_ignored(self):
        def ticket(title, components=()):
            return dict(row("ABC-9", parent=None), title=title, components=list(components))
        watched = ["api", "orders", "trading"]
        self.assertEqual(pick.pick(watched, ticket("[Trading] It waits for the messages it publishes"), [], {}, NO_CLONE),
                         ("trading", "the title names trading"), "over the first repo")
        self.assertEqual(pick.pick(watched, ticket("[BE] [Orders] Retry the call", ["Trading"]), [], {}, NO_CLONE),
                         ("orders", "the title names orders"), "any leading tag; the title before the component")
        self.assertEqual(pick.pick(watched, ticket("[BE] Retry the call", ["Orders"]), [], {}, NO_CLONE),
                         ("orders", "its Jira component names orders"))
        self.assertEqual(pick.pick(watched, ticket("Retry the [Orders] call", ["Payments"]), [], {}, NO_CLONE),
                         ("api", pick.FIRST), "a tag inside the title, a component not watched: no clue")

    def test_the_one_clone_that_holds_a_file_the_title_names_picks_its_repo(self):
        ticket = dict(row("ABC-9", parent=None), title="[BE] OrderPlacedPublishingIntegrationTest waits for the "
                                                       "messages it publishes")
        clones = {"api": {"README.md", "OrderService.java"}, "trading": {"OrderPlacedPublishingIntegrationTest.java"}}
        self.assertEqual(pick.pick(["api", "trading", "web"], ticket, [], {}, clones.get),
                         ("trading", "trading holds OrderPlacedPublishingIntegrationTest.java"), "web: no clone")
        twice = dict(clones, api={"OrderPlacedPublishingIntegrationTest.kt"})
        self.assertEqual(pick.pick(["api", "trading"], ticket, [], {}, twice.get), ("api", pick.FIRST), "two hold it")
        self.assertEqual(pick.pick(["api", "trading"], dict(ticket, title="OrderServiceTest fails"), [], {}, clones.get),
                         ("api", pick.FIRST), "none holds it")

    def test_the_parents_prs_and_branches_still_win_over_every_other_clue(self):
        rows = [dict(row("ABC-8"), title="[Trading] FooServiceTest fails", components=["Orders"]), row("ABC-7")]
        found = {"ABC-7": {"branch": [{"repo": "web", "branch": "abc-7"}]}}
        self.assertEqual(pick.pick(["api", "orders", "trading", "web"], rows[0], rows, found,
                                   {"trading": {"FooServiceTest.java"}}.get), ("web", pick.FROM_PARENT))


class BuildIt(Setup):

    def started(self, kit, step="planned", **more):
        files.write_json(starts.path(self.state), {"ABC-8": dict({
            "key": "ABC-8", "repo": "api", "why": pick.ONLY, "state": "started", "session": "s1", "name": "ABC-8 · "
            "Implementing", "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}, **more)})
        work.step(self.state, "ABC-8", step, kit.clock())

    def test_build_it_tells_the_session_and_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual([text[:24] for _, text in self.acts.messages], ["PR Watch: Build it. Your"])
        self.assertNotIn("In Progress", self.acts.messages[0][1], "the session is not told PR Watch moves it")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((self.jira.calls, kept["build"], "moved" in kept), ([], "2026-10-06T10:00:00Z", False))
        self.assertEqual(kit.lines, ["ABC-8: Build it on My tickets: its session was told"])
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[0], 409, "once")

    def test_build_it_that_starts_the_window_on_the_building_model_is_not_told_again(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit, kind="planning", model="opus", effort="high")
        self.acts.moved = {"kind": "building", "model": "sonnet", "effort": "high"}
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(([text[:24] for _, text in self.acts.moves], self.acts.messages),
                         (["PR Watch: Build it. Your"], []), "the word is the window's first message")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["kind"], kept["model"], kept["effort"], kept["build"]),
                         ("building", "sonnet", "high", "2026-10-06T10:00:00Z"), "its row says what it runs on now")
        self.assertEqual(kit.lines, ["ABC-8: Build it on My tickets: its session was told"])

    def test_a_window_that_cannot_start_again_gives_build_it_back(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit, kind="planning", model="opus", effort="high")

        def refused(config, record, text, story):
            raise RuntimeError("tmux: no server")
        self.acts.switch = refused
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: tmux: no server")}))
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual(("build" in kept, kept["model"]), (False, "opus"), "Build it again once it can start")

    def test_a_second_press_while_the_first_tells_is_refused(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        told = self.acts.tell

        def meanwhile(config, record, text):                 # the other tab presses while this one tells
            self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {
                "ok": False, "message": "Its plan is not waiting for Build it"}))
            return told(config, record, text)
        self.acts.tell = meanwhile
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[0], 200)
        self.assertEqual(len(self.acts.messages), 1, "told once")

    def test_a_message_held_for_approval_says_where_to_approve_it_and_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.acts.told = ("held", "waiting for approval in the session")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["held"], "waiting for approval in the session")
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "report"], [("My tickets", "info")],
                         "the Errors panel says where to approve it")
        work.step(self.state, "ABC-8", "build", kit.clock())
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(self.jira.calls, [], "the session builds: still no move")

    def test_a_session_the_message_does_not_reach_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.acts.told = ("not reached", "the session is gone: no process of it runs")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: the session is gone: no process of it runs")}))
        self.assertEqual((self.jira.calls, "build" in starts.kept(self.state)["ABC-8"]), ([], False),
                         "Build it again once the session hears it")

    def test_a_messenger_that_breaks_gives_build_it_back(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)

        def broken(config, record, text):
            raise OSError("the session list does not read")
        self.acts.tell = broken
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: the session list does not read")}))
        self.assertNotIn("build", starts.kept(self.state)["ABC-8"], "Build it shows again")

    def test_a_prompt_in_its_sessions_window_says_approve_in_its_session(self):
        """Bug (2026-10-13): PR Watch's session on a ticket runs in auto mode, which still falls back to a prompt after
        3 blocks in a row or 20 in all. The tab asks the record's session (Acts' prompted): the row is amber."""
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit, "build")
        table = api.routes(kit, lambda config: {}, self.acts)
        self.assertEqual(table["GET", api.TICKETS]({}, self.state)[1]["groups"][0]["rows"][0]["now"]["text"],
                         "Building · the change")
        self.acts.prompts.add("s1")
        now = table["GET", api.TICKETS]({}, self.state)[1]["groups"][0]["rows"][0]["now"]
        self.assertEqual((now["kind"], now["tone"], now["text"]), ("asks", "you", "Approve in its session"))

    def test_only_a_plan_waiting_for_it_and_only_a_session_of_pr_watchs(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[1]["message"], "PR Watch's session is not on ABC-8")
        self.started(kit, step="plan")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[1]["message"], "Its plan is not waiting for Build it")
        self.assertEqual(self.acts.messages, [])


class Move(unittest.TestCase):

    def test_only_from_to_do_by_name_else_into_in_progress_and_a_failed_call_raises(self):
        for answers, said in (({ISSUE: IN_REVIEW}, "Left in In Review: not To Do"),
                              ({ISSUE: TO_DO, MOVES: {"transitions": TRANSITIONS["transitions"][2:]}},
                               "Not moved: Jira offers no move to In Progress"),
                              ({ISSUE: TO_DO, MOVES: {"transitions": TRANSITIONS["transitions"][:1]}}, "Moved to Blocked")):
            kit = Kit(jira=fakes.Jira(answers))
            self.addCleanup(kit.close)
            self.assertEqual(move.to_in_progress(kit, SITE, kit.state_dir, "ABC-8"), said)
            self.assertEqual(len(kit.lines), said.startswith("Moved"))
        kit = Kit(jira=fakes.Jira({ISSUE: jira.Failed(500, "HTTP 500")}))
        self.addCleanup(kit.close)
        with self.assertRaises(jira.Failed):
            move.to_in_progress(kit, SITE, kit.state_dir, "ABC-8")


class AtStart(Setup):
    """The one Jira move: once a start's session runs, the next check moves its ticket from To Do (move.at_start())."""

    def record(self, state="started", key="ABC-8", **more):
        files.write_json(starts.path(self.state), {"ABC-1": dict({
            "key": key, "repo": "api", "why": pick.ONLY, "state": state, "session": "s1", "at": "2026-10-06T09:59:00Z"},
            **more)})

    def posted(self):
        return [body for _, path, body in self.jira.calls if body is not None]

    def test_a_started_session_moves_its_to_do_ticket_at_the_next_check_once(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.record()
        move.at_start(kit, self.state)
        self.assertEqual(self.posted(), [{"transition": {"id": "21"}}], "to In Progress by its name, not Blocked")
        self.assertEqual(starts.kept(self.state)["ABC-1"]["moved"], "Moved to In Progress")
        self.assertEqual(kit.lines, ["ABC-8: moved to In Progress in Jira, its session started"])
        asked = len(self.jira.calls)
        move.at_start(kit, self.state)
        self.assertEqual(len(self.jira.calls), asked, "a second check asks Jira nothing")

    def test_a_plan_by_itself_start_and_a_subtask_that_waited_move_too(self):
        for more in ({"auto": start.BY_PLAN}, {"after": "ABC-7"}):
            kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
            self.record(**more)
            move.at_start(kit, self.state)
            self.assertEqual(starts.kept(self.state)["ABC-1"]["moved"], "Moved to In Progress", more)

    def test_a_start_not_running_or_one_that_moved_before_moves_nothing(self):
        for state, more in (("starting", {}), ("failed", {"error": "it broke"}), ("ended", {"error": "exited"}),
                            ("started", {"moved": "Moved to In Progress"})):
            kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
            self.record(state, **more)
            move.at_start(kit, self.state)
            self.assertEqual((self.jira.calls, starts.kept(self.state)["ABC-1"].get("moved")),
                             ([], more.get("moved")), state)

    def test_a_ticket_not_in_to_do_is_never_moved(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: IN_REVIEW, MOVES: TRANSITIONS})
        self.record()
        move.at_start(kit, self.state)
        self.assertEqual((self.posted(), starts.kept(self.state)["ABC-1"]["moved"]), ([], "Left in In Review: not To Do"))

    def test_a_failed_jira_call_shows_in_errors_and_the_next_check_tries_again(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: jira.Failed(502, "HTTP 502"), MOVES: TRANSITIONS})
        self.record()
        move.at_start(kit, self.state)
        self.assertNotIn("moved", starts.kept(self.state)["ABC-1"], "nothing kept: tried again")
        [(kind, args, _)] = kit.reported
        self.assertEqual((kind, args[:3]), ("report", ("My tickets", "warning",
                                                       "ABC-8: its move to In Progress in Jira failed: HTTP 502")))
        self.jira.answers[ISSUE] = TO_DO
        move.at_start(kit, self.state)
        self.assertEqual((starts.kept(self.state)["ABC-1"]["moved"], kit.reported[-1][0]),
                         ("Moved to In Progress", "recovered"))

    def test_with_its_switch_off_nothing_moves(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"in_progress_at_start": False}
        self.record()
        move.at_start(kit, self.state)
        self.assertEqual((self.jira.calls, "moved" in starts.kept(self.state)["ABC-1"]), ([], False))


class Sweep(Setup):

    def test_an_ended_session_and_a_start_that_never_finished(self):
        kit = self.kit([row("ABC-8"), row("ABC-9", parent=None)])
        files.write_json(starts.path(self.state), {
            "ABC-8": {"key": "ABC-8", "state": "started", "session": "s1", "at": "2026-10-06T09:00:00Z"},
            "ABC-9": {"key": "ABC-9", "state": "starting", "at": "2026-10-06T09:41:00Z"}})
        start.sweep(kit, self.state, self.acts)
        self.assertEqual([one["state"] for one in starts.kept(self.state).values()], ["started", "starting"])
        self.acts.gone["s1"] = "exited with status 1"
        kit.clock.move(minutes=1)
        start.sweep(kit, self.state, self.acts)
        kept = starts.kept(self.state)
        self.assertEqual((kept["ABC-8"]["state"], kept["ABC-8"]["error"]), ("ended", "exited with status 1"))
        self.assertEqual((kept["ABC-9"]["state"], kept["ABC-9"]["error"]), ("failed", "its start did not finish"))
        self.assertEqual(kit.lines, ["ABC-8: PR Watch's session on it ended: exited with status 1",
                                     "ABC-9: PR Watch's session on it failed: its start did not finish"])


class Routes(Setup):

    def test_start_and_build_it_answer_with_the_tab_drawn_again(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        table = api.routes(kit, lambda config: {}, self.acts)
        status, got = table["POST", api.START]({"key": "ABC-8"}, self.state)
        self.assertEqual((status, got["ok"], got["answer"]["groups"][0]["rows"][0]["now"]["text"]),
                         (200, True, "Starting its session"))
        status, got = table["POST", api.BUILD]({"key": "ABC-8"}, self.state)
        self.assertEqual((status, got["ok"], got["message"]), (409, False, "PR Watch's session is not on ABC-8"))
        self.assertIn("groups", got["answer"])


if __name__ == "__main__":
    unittest.main()
