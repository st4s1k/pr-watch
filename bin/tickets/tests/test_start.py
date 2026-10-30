"""Start (start.py, starts.py, pick.py, branches.one()): Start on a To Do ticket nobody is on
keeps the story's start and launches it, after a fresh look at its branches; anyone on it, a ticket not in To Do, a
story PR Watch's session already holds, no repo: no start, and why in the row's words; Resume keeps its repo and
leaves out its own branch and PR. The repo: the parent's PRs and branches, then the title's [tag] or the component,
then the one clone that holds a file the title names, else the only one, else the first (Build it: test_buildit.py).
Jira moves are test_move.py's. sweep(): an ended session, a start that never finished. On
the test kit, with fake acts and clones of git's own; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, git  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, branches, claims, clonefiles, pick, read, repoclues, search, start, starts, work  # noqa: E402
from tickets.tests.startfixtures import (  # noqa: E402
    SITE, REPOS, NO_CLONE, COMMIT, row, clone, refs, Setup)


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

    def test_start_on_a_ticket_of_a_future_sprint_moves_it_into_the_active_one_and_a_failure_holds_nothing(self):
        later = dict(row("ABC-8"), sprint={"id": 22, "name": "Sprint 22", "state": "future"})
        kit = self.kit([later], repos=REPOS[:1], jira_answers={
            "/rest/agile/1.0/sprint/22": {"originBoardId": 5},
            "/rest/agile/1.0/board/5/sprint": {"values": [{"id": 21, "state": "active"}]},
            "/rest/agile/1.0/sprint/21/issue": {}})
        self.assertEqual(self.start(kit, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(self.jira.calls[-1][1:], ("/rest/agile/1.0/sprint/21/issue", {"issues": ["ABC-8"]}))
        down = self.kit([later], repos=REPOS[:1])
        self.assertEqual(self.start(down, "ABC-8"), (200, {"ok": True}), "the failed call does not hold the start")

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
        self.assertEqual(self.start(kit, "ABC-11"), (409, {"ok": False, "message": "ABC-11's session runs: Stop it first"}))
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

    def test_start_keeps_a_pick_unlike_the_switch_and_plan_follows_it(self):
        kit = self.kit([row("ABC-8"), row("ABC-9", parent="ABC-2")])
        self.assertEqual(start.start(kit, self.state, lambda config: {}, self.acts, "ABC-8", full=True),
                         (200, {"ok": True}))
        self.assertTrue(starts.kept(self.state)["ABC-8"]["full"], "a pick unlike the switch is the ticket's own")
        kit.settings_now["tickets"] = {"auto_full": True}
        start.start(kit, self.state, lambda config: {}, self.acts, "ABC-9", auto=start.BY_PLAN)
        self.assertNotIn("full", starts.kept(self.state)["ABC-9"], "Plan's start follows the switch")
        files.write_json(starts.path(self.state), {"ABC-8": dict(starts.kept(self.state)["ABC-8"], state="ended")})
        kit.settings_now["tickets"] = {"auto_full": False}
        self.start(kit, "ABC-8")
        self.assertTrue(starts.kept(self.state)["ABC-8"]["full"], "a Resume keeps the record's own choice")

    def test_a_start_on_another_subtask_keeps_the_storys_prs_seen(self):
        kit = self.kit([row("ABC-8", subtask=True), row("ABC-9", subtask=True)])
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-8", "repo": "api", "state": "ended",
                                                              "full": True, "prs": ["api#201"]}})
        self.assertEqual(self.start(kit, "ABC-9"), (200, {"ok": True}))
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["full"], kept["prs"]), ("ABC-9", True, ["api#201"]))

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

    def test_a_subtask_with_no_clue_takes_its_storys_title_a_name_bar_tag_counting_like_a_bracket_tag(self):
        story = dict(row("ABC-5", parent=None), title="Orders | Pass Player Session Token", description="")

        def sub(title, key="ABC-9"):
            return dict(row(key, parent="ABC-5"), title=title, parent={"key": "ABC-5", "title": story["title"]})
        watched, rows = ["api", "orders", "trading"], [story]
        self.assertEqual(pick.pick(watched, sub("Send the token"), rows, {}, NO_CLONE),
                         ("orders", "its story's title names orders"))
        self.assertEqual(pick.pick(watched, sub("Send the token"), [], {}, NO_CLONE),
                         ("orders", "its story's title names orders"), "the parent's title on the row is enough")
        self.assertEqual(pick.pick(watched, sub("[Trading] Send the token"), rows, {}, NO_CLONE),
                         ("trading", "the title names trading"), "its own title first")
        self.assertEqual(pick.pick(watched, sub("Send the token"), [dict(story, title="Pass the token")], {}, NO_CLONE)[1],
                         pick.FIRST, "no clue anywhere: the first repo, said so")

    def test_the_code_names_the_ticket_uses_then_the_linked_tickets_merged_prs_pick_the_repo(self):
        text = "Add event_name, selection_name and market_type_code to order_legs"
        ticket = dict(row("ABC-9", parent=None), title="Legs", description=text, linked=["ABC-5"])
        searches = []

        def holds(repo_names):
            searches.append(repo_names)
            return {"orders": ["order_legs", "event_name"]}                           # only orders holds order_legs and its columns
        self.assertEqual(pick.pick(["billing", "orders"], ticket, [], {}, NO_CLONE, holds=holds),
                         ("orders", "orders holds order_legs, event_name"))
        self.assertIn("order_legs", searches[0], "the table name is looked up")
        self.assertEqual(pick.pick(["billing", "orders"], dict(ticket, description=""), [], {}, NO_CLONE,
                                   merged=lambda keys: {"orders": ["ABC-5"]} if keys == ["ABC-5"] else {}),
                         ("orders", "ABC-5 merged in orders"), "no code names: the linked ticket's merged PR")
        self.assertEqual(pick.pick(["billing", "orders"], ticket, [], {}, NO_CLONE, holds=lambda names: {"billing": ["a_b", "c_d"], "orders": ["a_b", "c_d"]}),
                         ("billing", pick.FIRST), "a tie is no clue")
        self.assertEqual(pick.pick(["billing", "orders"], ticket, [], {}, NO_CLONE, holds=lambda names: None),
                         ("billing", pick.FIRST), "a search that fails is no clue")
        self.assertEqual(pick.pick(["orders"], ticket, [], {}, NO_CLONE, holds=holds), ("orders", pick.ONLY), "one repo: no search")

    def test_a_title_starting_with_a_service_or_a_deployable_in_the_text_beats_the_parents_merged_prs(self):
        merged = lambda keys: {"ops": ["ABC-1"]}                                    # the sweep's PRs, in ops
        watched = ["ops", "orders", "trading"]
        ticket = dict(row("ABC-9", parent="ABC-1"), title="Orders log lines are only partly correlated", description="")
        self.assertEqual(pick.pick(watched, ticket, [], {}, NO_CLONE, merged=merged),
                         ("orders", "the title names orders"))
        text = dict(ticket, title="Log lines have no trace", description="Fix the listener in orders-orders.")
        self.assertEqual(pick.pick(watched, text, [], {}, NO_CLONE, merged=merged),
                         ("orders", "its text names orders"))
        plain = dict(ticket, title="Log lines have no trace")
        self.assertEqual(pick.pick(watched, plain, [], {}, NO_CLONE, merged=merged),
                         ("ops", "ABC-1 merged in ops"), "no title clue: the parent's PRs still pick")

    def test_a_merged_pr_that_only_adds_results_or_docs_is_no_clue_but_a_code_one_is(self):
        files = {1: ["observability/signal-coverage/results/team-repo.md"], 2: ["src/A.java", "README.md"]}

        class Github:
            def gh(self, host, *args, timeout=0):
                if args[:2] == ("search", "prs"):
                    return [{"number": 1}] if "--repo" in args and args[args.index("--repo") + 1] == "o/ops" \
                        else [{"number": 2}]
                return {"files": [{"path": path} for path in files[int(args[2])]]}
        host = type("Host", (), {"github": Github()})()
        config = {"repos": [{"name": "ops", "repo": "o/ops", "host": "h"}, {"name": "orders", "repo": "o/orders", "host": "h"}]}
        self.assertEqual(repoclues.merged(host, config)(["ABC-1"]), {"orders": ["ABC-1"]})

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

    def test_a_full_name_or_a_github_link_in_the_description_names_the_repo(self):
        full = {"api": "acme/api", "orders": "acme/orders", "web": "acme/web"}
        def ticket(text):
            return dict(row("ABC-9", parent=None), description=text)
        def picked(text):
            return pick.pick(list(full), ticket(text), [], {}, NO_CLONE, full)
        self.assertEqual(picked("See https://github.com/acme/orders/blob/main/A.java"),
                         ("orders", "the ticket names orders"), "a link")
        self.assertEqual(picked("The timeout in acme/web."), ("web", "the ticket names web"), "a full name")
        self.assertEqual(picked("In acme/web and https://github.com/acme/orders/pull/3"),
                         ("orders", "two repos named: orders, web; it checks and asks you"), "Settings' order")
        self.assertEqual(picked("Moved from notacme/web-old and acme/webhook"), ("api", pick.FIRST), "inside a word")
        self.assertEqual(picked(""), ("api", pick.FIRST))

    def test_the_title_still_wins_over_the_description(self):
        full = {"api": "acme/api", "web": "acme/web"}
        ticket = dict(row("ABC-9", parent=None), title="[Web] Retry", description="acme/api")
        self.assertEqual(pick.pick(["api", "web"], ticket, [], {}, NO_CLONE, full), ("web", "the title names web"))

    def test_the_description_is_the_text_and_links_of_jiras_document(self):
        doc = {"type": "doc", "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": "Timeout in "},
                                              {"type": "text", "text": "x", "marks": [{"type": "link", "attrs": {"href": "https://h/acme/web/blob/m/A.java"}}]},
                                              {"type": "inlineCard", "attrs": {"url": "https://h/acme/api/pull/1"}}]}]}
        text = search.flat_text(doc)
        for part in ("Timeout in", "https://h/acme/web/blob/m/A.java", "https://h/acme/api/pull/1"):
            self.assertIn(part, text)
        self.assertEqual(search.flat_text("plain"), "plain")
        self.assertEqual(search.flat_text(None), "")

    def test_the_parents_prs_and_branches_still_win_over_every_other_clue(self):
        rows = [dict(row("ABC-8"), title="[Trading] FooServiceTest fails", components=["Orders"]), row("ABC-7")]
        found = {"ABC-7": {"branch": [{"repo": "web", "branch": "abc-7"}]}}
        self.assertEqual(pick.pick(["api", "orders", "trading", "web"], rows[0], rows, found,
                                   {"trading": {"FooServiceTest.java"}}.get), ("web", pick.FROM_PARENT))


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
        self.assertTrue(kept["ABC-8"]["crashed"], "its window ended without Stop or a merge")
        self.assertEqual((kept["ABC-9"]["state"], kept["ABC-9"]["error"]), ("failed", "its start did not finish"))
        self.assertEqual(kit.lines, ["ABC-8: PR Watch's session on it ended: exited with status 1",
                                     "ABC-9: PR Watch's session on it failed: its start did not finish"])


class Routes(Setup):

    def test_start_and_build_it_answer_with_the_tab_drawn_again(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        table = api.routes(kit, lambda config: {}, self.acts)
        status, got = table["POST", api.START]({"key": "ABC-8"}, self.state)
        self.assertEqual((status, got["ok"], got["answer"]["groups"][0]["rows"][0]["now"]["text"]),
                         (200, True, "PR Watch starts its session in api."))
        status, got = table["POST", api.BUILD]({"key": "ABC-8"}, self.state)
        self.assertEqual((status, got["ok"], got["message"]), (409, False, "PR Watch's session is not on ABC-8"))
        self.assertIn("groups", got["answer"])


if __name__ == "__main__":
    unittest.main()
