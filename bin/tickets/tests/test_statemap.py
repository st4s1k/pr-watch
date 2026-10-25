"""The state map's data (statemap.py, GET /api/map): the rows done, the state now, the way to go with who takes each
step, from a PR's kept states and its ticket's step. A temporary state folder with the kept moves written through the
door; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, statedraw, statemachine  # noqa: E402
from myprs import api as myprs  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, prkeep, prstates, read, statelayout, states, statemap  # noqa: E402
from tickets.tests.startfixtures import FakeActs  # noqa: E402

KEY = "api#109"


class Map(unittest.TestCase):

    def kit(self, **config):
        kit = Kit(config=config)
        self.addCleanup(kit.close)
        self.state = kit.state_dir
        return kit

    def pr(self, *moves, ticket=None, key=KEY):
        """Each move (state, time, why) kept by the check."""
        for state, at, *why in moves:
            statemachine.move(self.state, prkeep.path(self.state), prstates.PR, key, state, "check", why=(why or [""])[0],
                              at=at, extra={"ticket": ticket})

    def step(self, *moves, ticket="ABC-1"):
        for state, at in moves:
            statemachine.move(self.state, states.path(self.state), states.STEP, ticket, state, "session", at=at)

    def story(self, *subs):
        """The kept read with story ABC-9 (the family read's) and its subtasks of yours: (key, title)."""
        parent = {"key": "ABC-9", "title": "The story"}
        files.write_json(read.path(self.state), {
            "family": [{"key": "ABC-9", "title": "The story", "subtask": False, "parent": None}],
            "rows": [{"key": key, "title": title, "subtask": True, "parent": parent,
                      "url": "https://jira.example/browse/" + key} for key, title in subs]})

    def test_a_ticket_s_map_is_its_steps_only(self):
        kit = self.kit()
        self.step(("read", "2026-10-22T07:00:00Z"), ("plan", "2026-10-22T07:10:00Z"),
                  ("planned", "2026-10-22T07:20:00Z"), ("build", "2026-10-22T07:30:00Z"))
        status, got = statemap.ticket(self.state, "ABC-1")
        self.assertEqual((status, got["ticket"]), (200, "ABC-1"))
        self.assertEqual([row["label"] for row in got["done"]], ["Reading", "Planning", "Plan ready"])
        self.assertEqual((got["now"]["label"], got["now"]["part"], got["now"]["since"]),
                         ("Building", "step", "2026-10-22T07:30:00Z"))
        self.assertEqual([row["label"] for row in got["toGo"]], ["Testing", "PR open", "Finishing", "Done"])
        self.assertEqual({row.get("table") or row["part"] for row in [*got["done"], *got["toGo"]]}, {"step"})
        self.assertIn("step:plan>planned", got["taken"])
        self.assertEqual(got["keptFrom"], "2026-10-22T07:00:00Z")

    def test_a_ticket_kept_from_its_pr_shows_the_earlier_steps_as_not_recorded(self):
        self.kit()
        self.step(("pr", "2026-10-22T07:00:00Z"))
        got = statemap.ticket(self.state, "ABC-1")[1]
        self.assertEqual([(row["label"], row["first"], row["last"], row["notRecorded"]) for row in got["done"]],
                         [(label, None, None, True) for label in ("Reading", "Planning", "Plan ready", "Building", "Testing")])
        self.assertTrue(got["partial"])
        self.assertEqual(got["keptFrom"], "2026-10-22T07:00:00Z")
        self.assertIn("step:test>pr", got["taken"])
        self.assertEqual([row["label"] for row in got["toGo"]], ["Finishing", "Done"])

    def test_a_ticket_kept_from_reading_is_not_partial(self):
        self.kit()
        self.step(("read", "2026-10-22T07:00:00Z"))
        got = statemap.ticket(self.state, "ABC-1")[1]
        self.assertFalse(got["partial"])
        self.assertFalse(any(row.get("notRecorded") for row in got["done"]))

    def test_a_done_ticket_is_not_running(self):
        self.kit()
        self.step(("pr", "2026-10-22T07:00:00Z"), ("finishing", "2026-10-22T07:10:00Z"), ("done", "2026-10-22T07:20:00Z"))
        got = statemap.ticket(self.state, "ABC-1")[1]
        self.assertEqual((got["now"]["label"], got["now"]["running"], got["toGo"]), ("Done", False, []))

    def test_a_ticket_kept_with_a_state_and_no_moves_still_has_a_map(self):
        kit = self.kit().plug(api)
        files.write_json(states.path(self.state), {states.STEP.name: {"ABC-1": {"state": "done"}}})
        status, got = statemap.ticket(self.state, "ABC-1")
        self.assertEqual((status, got["now"]["state"], got["toGo"], got["partial"], got["keptFrom"]),
                         (200, "done", [], False, None))
        table = api.routes(kit, lambda config: {}, FakeActs())
        self.assertEqual(table["GET", statemap.MAP]({"ticket": ["ABC-1"]}, self.state)[0], 200)

    def test_a_ticket_with_nothing_kept_is_a_404(self):
        self.kit()
        self.assertEqual(statemap.ticket(self.state, "ABC-1"), (404, {"ok": False, "message": "No states kept for ABC-1"}))

    def test_a_ticket_s_map_lists_its_prs_with_their_states(self):
        self.kit()
        self.step(("pr", "2026-10-22T07:00:00Z"))
        self.pr(("Waits for GitHub", "2026-10-22T09:00:00Z"), ticket="ABC-1")
        self.pr(("In review", "2026-10-22T09:00:00Z"), ticket="ABC-2", key="web#8")
        got = statemap.ticket(self.state, "ABC-1")[1]
        self.assertEqual(got["prs"], [{"pr": KEY, "state": "Waits for GitHub", "label": "Waits for GitHub"}])

    def test_a_story_lists_its_subtasks_with_their_states(self):
        self.kit()
        self.story(("ABC-2", "One"), ("ABC-3", "Two"), ("ABC-4", "Three"), ("ABC-5", "Four"))
        self.step(("plan", "2026-10-22T07:00:00Z"), ticket="ABC-2")
        self.step(("build", "2026-10-22T08:00:00Z"), ticket="ABC-3")
        self.step(("pr", "2026-10-22T09:00:00Z"), ticket="ABC-4")
        status, got = statemap.ticket(self.state, "ABC-9")
        self.assertEqual((status, got["story"], got["title"]), (200, "ABC-9", "The story"))
        self.assertEqual([(one["key"], one["title"], one["label"], one["since"]) for one in got["subtasks"]],
                         [("ABC-2", "One", "Planning", "2026-10-22T07:00:00Z"),
                          ("ABC-3", "Two", "Building", "2026-10-22T08:00:00Z"),
                          ("ABC-4", "Three", "PR open", "2026-10-22T09:00:00Z"),
                          ("ABC-5", "Four", "not started", None)])

    def test_a_story_whose_subtasks_kept_nothing_is_a_404(self):
        self.kit()
        self.story(("ABC-2", "One"))
        self.assertEqual(statemap.ticket(self.state, "ABC-9")[0], 404)

    def test_the_route_answers_a_ticket(self):
        kit = self.kit().plug(api)
        self.step(("build", "2026-10-22T07:00:00Z"))
        table = api.routes(kit, lambda config: {}, FakeActs())
        status, got = table["GET", statemap.MAP]({"ticket": ["ABC-1"]}, self.state)
        self.assertEqual((status, got["ticket"], got["now"]["state"]), (200, "ABC-1", "build"))

    def test_the_step_diagram_has_only_step_boxes_and_a_plain_pr_box(self):
        self.kit()
        svg = statemap.diagram("step")
        for state in states.STEP.labels:
            self.assertIn(f'data-state="step:{state}"', svg)
        self.assertNotIn('data-state="pr:', svg)
        self.assertNotIn('data-state="session:', svg)
        self.assertFalse(statelayout.TICKET.boxes["pr"].frame)
        x, y, w, h = statelayout.VIEWS["step"]
        self.assertIn(f'viewBox="{x} {y} {w} {h}"', svg)

    def test_every_step_box_sits_inside_its_view(self):
        x, y, w, h = statelayout.VIEWS["step"]
        self.assertEqual(set(statelayout.TICKET.boxes), set(states.STEP.labels))
        for state, box in statelayout.TICKET.boxes.items():
            self.assertTrue(x <= box.x and box.x + box.w <= x + w and y <= box.y and box.y + box.h <= y + h,
                            f"{state} is outside the ticket's view")

    def test_every_edge_label_sits_inside_its_view(self):
        for part in ("pr", "step"):
            x, y, w, h = statelayout.VIEWS[part]
            for name, table, layout in statelayout.ALONE.get(part) or [one for one in statelayout.PARTS if one[0] == part]:
                for arrow in statedraw.arrows(name, table, layout):
                    if arrow.label:
                        left, top, right, bottom = statedraw.label_box(arrow.label)
                        self.assertTrue(x <= left and right <= x + w and y <= top and bottom <= y + h,
                                        f"{part}: the words of {arrow.ends} run outside the view")

    def test_mark_sets_map_on_kept_rows_and_their_story(self):
        self.kit()
        self.step(("build", "2026-10-22T07:00:00Z"), ticket="ABC-2")
        answer = {"groups": [{"rows": [{"key": "ABC-9", "subtasks": [{"key": "ABC-2"}, {"key": "ABC-3"}]},
                                       {"key": "ABC-7", "subtasks": []}]}]}
        statemap.mark(answer, self.state)
        story, other = answer["groups"][0]["rows"]
        self.assertEqual((story.get("map"), story["subtasks"][0].get("map"), story["subtasks"][1].get("map"),
                          other.get("map")), (True, True, None, None))

    def test_a_merged_prs_to_go_is_empty(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Waits for GitHub", "2026-10-22T09:10:00Z"),
                ("Merging", "2026-10-22T09:20:00Z"), ("Merged", "2026-10-22T09:30:00Z", "merged by kim"))
        status, got = statemap.answer(kit, self.state, "api", "109")
        self.assertEqual((status, got["toGo"], got["now"]["state"], got["now"]["running"]), (200, [], "Merged", False))
        self.assertEqual([row["state"] for row in got["done"]], ["In review", "Waits for GitHub", "Merging"])

    def test_a_pr_with_no_ticket_has_no_ticket_rows(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertEqual((got["ticket"], got["story"], got["prs"], got["done"]), (None, None, [KEY], []))
        self.assertEqual([row["state"] for row in got["toGo"]], ["Waits for GitHub", "Merging", "Merged"])
        self.assertNotIn("finishing", [row["state"] for row in got["toGo"]])
        self.assertEqual(got["keptFrom"], "2026-10-22T09:00:00Z")

    def test_a_state_reached_three_times_is_one_row_with_count_3(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Fixing", "2026-10-22T09:01:00Z"), ("Staged", "2026-10-22T09:02:00Z"),
                ("Pushing", "2026-10-22T09:03:00Z"), ("In review", "2026-10-22T09:04:00Z"),
                ("Fixing", "2026-10-22T09:05:00Z"), ("Staged", "2026-10-22T09:06:00Z"), ("Pushing", "2026-10-22T09:07:00Z"),
                ("In review", "2026-10-22T09:08:00Z"), ("Fixing", "2026-10-22T09:09:00Z", "a comment"),
                ("Waits for GitHub", "2026-10-22T09:10:00Z", "nothing open"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        fixing = next(row for row in got["done"] if row["state"] == "Fixing")
        self.assertEqual((fixing["count"], fixing["first"], fixing["last"], fixing["why"], fixing["by"]),
                         (3, "2026-10-22T09:01:00Z", "2026-10-22T09:09:00Z", "a comment", "check"))
        self.assertEqual([row["state"] for row in got["done"]], ["In review", "Fixing", "Staged", "Pushing"])
        self.assertEqual((got["now"]["state"], got["now"]["since"], got["now"]["words"], got["now"]["running"]),
                         ("Waits for GitHub", "2026-10-22T09:10:00Z", "nothing open", False))

    def test_auto_merge_off_says_you_for_merging_and_on_says_auto_merge(self):
        for config, who in [({}, "you"), ({"auto_merge": {"on": True}}, "Auto-merge")]:
            kit = self.kit(**config)
            self.pr(("Waits for GitHub", "2026-10-22T09:00:00Z"))
            got = statemap.answer(kit, self.state, "api", "109")[1]
            self.assertEqual([(row["state"], row["who"]) for row in got["toGo"] if row["state"] == "Merging"],
                             [("Merging", who)])

    def test_a_running_state_is_running_and_the_pushing_switch_names_auto_push(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Staged", "2026-10-22T09:01:00Z"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertTrue(got["now"]["running"])
        self.pr(("Chat", "2026-10-22T09:00:00Z"), ("Reworking", "2026-10-22T09:01:00Z"), key="api#110")
        got = statemap.answer(kit, self.state, "api", "110")[1]    # Staged skips Pushing (a new head goes to In review)
        self.assertEqual({row["state"]: row["who"] for row in got["toGo"]}["Pushing"], "Auto-push")

    def test_fixing_with_auto_fix_off_waits(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Fixing", "2026-10-22T09:01:00Z"))
        self.assertFalse(statemap.answer(kit, self.state, "api", "109")[1]["now"]["running"])
        myprs.put_auto_fix(dict(kit.config(), state_dir=self.state), "api", "109", True, "test")
        self.assertTrue(statemap.answer(kit, self.state, "api", "109")[1]["now"]["running"])

    def test_staged_with_auto_push_off_waits(self):
        kit = self.kit(auto_push={"on": False})
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Fixing", "2026-10-22T09:01:00Z"), ("Staged", "2026-10-22T09:02:00Z"))
        self.assertFalse(statemap.answer(kit, self.state, "api", "109")[1]["now"]["running"])

    def test_rows_name_their_owner_kind(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Fixing", "2026-10-22T09:01:00Z"), ("Staged", "2026-10-22T09:02:00Z"),
                ("Pushing", "2026-10-22T09:03:00Z"), ("Waits for GitHub", "2026-10-22T09:04:00Z"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertEqual({row["state"]: row["kind"] for row in got["done"]},
                         {"In review": "session", "Fixing": "session", "Staged": "app", "Pushing": "app"})

    def test_history_kept_after_the_pr_opened_is_partial(self):
        kit = self.kit()
        self.pr(("Fixing", "2026-10-22T09:00:00Z"), ("Staged", "2026-10-22T09:01:00Z"))
        self.assertTrue(statemap.answer(kit, self.state, "api", "109")[1]["partial"])
        self.pr(("Draft", "2026-10-22T09:00:00Z"), ("In review", "2026-10-22T09:01:00Z"), key="web#7")
        self.assertFalse(statemap.answer(kit, self.state, "web", "7")[1]["partial"])

    def test_a_prs_map_has_no_ticket_step(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ticket="ABC-1")
        self.step(("read", "2026-10-22T07:00:00Z"), ("plan", "2026-10-22T07:10:00Z"), ("pr", "2026-10-22T08:30:00Z"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertEqual((got["ticket"], got["prs"]), ("ABC-1", [KEY]))
        self.assertEqual([row for row in got["done"] if row["table"] == "step"], [])
        self.assertEqual([(row["part"], row["state"]) for row in got["toGo"] if row["part"] != "pr"], [])
        self.assertEqual([row["state"] for row in got["toGo"]][-2:], ["Merging", "Merged"])
        self.assertEqual(got["keptFrom"], "2026-10-22T09:00:00Z")

    def test_a_merged_prs_now_is_merged(self):
        kit = self.kit()
        self.pr(("Merging", "2026-10-22T09:00:00Z"), ("Merged", "2026-10-22T09:05:00Z"), ticket="ABC-1")
        self.step(("pr", "2026-10-22T08:30:00Z"), ("finishing", "2026-10-22T09:06:00Z"))
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertEqual((got["now"]["state"], got["now"]["label"], got["now"]["part"]), ("Merged", "Merged", "pr"))
        self.assertEqual(got["toGo"], [])
        self.assertEqual([row["state"] for row in got["done"]], ["Merging"])

    def test_a_pr_with_other_prs_of_its_ticket_names_them(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ticket="ABC-1")
        self.pr(("In review", "2026-10-22T09:00:00Z"), ticket="ABC-1", key="web#7")
        self.pr(("In review", "2026-10-22T09:00:00Z"), ticket="ABC-2", key="web#8")
        self.assertEqual(statemap.answer(kit, self.state, "api", "109")[1]["prs"], [KEY, "web#7"])

    def test_no_states_kept_is_a_404(self):
        kit = self.kit()
        self.assertEqual(statemap.answer(kit, self.state, "api", "109"),
                         (404, {"ok": False, "message": "No states kept for api#109"}))

    def test_the_route_answers_through_tickets_routes(self):
        kit = self.kit().plug(api)
        self.pr(("In review", "2026-10-22T09:00:00Z"))
        table = api.routes(kit, lambda config: {}, FakeActs())
        status, got = table["GET", statemap.MAP]({"repo": ["api"], "number": ["109"]}, self.state)
        self.assertEqual((status, got["pr"], got["now"]["state"]), (200, KEY, "In review"))
        self.assertEqual(statemap.MAP, "/api/map")

    def test_every_row_names_its_part_and_the_moves_taken_are_listed(self):
        kit = self.kit()
        self.pr(("In review", "2026-10-22T09:00:00Z"), ("Fixing", "2026-10-22T09:01:00Z"),
                ("Staged", "2026-10-22T09:02:00Z"), ("Pushing", "2026-10-22T09:03:00Z"),
                ("Waits for GitHub", "2026-10-22T09:04:00Z"), ticket="ABC-1")
        got = statemap.answer(kit, self.state, "api", "109")[1]
        self.assertEqual(got["now"]["part"], "pr")
        self.assertEqual([(row["part"], row["state"]) for row in got["toGo"]],
                         [("pr", "Merging"), ("pr", "Merged")])
        self.assertIn("pr:In review>Fixing", got["taken"])
        self.assertIn("pr:Pushing>Waits for GitHub", got["taken"])
        self.assertNotIn("pr:Waits for GitHub>Merging", got["taken"])

    def test_the_diagram_is_statedraws_pr_part_without_its_own_style(self):
        kit = self.kit().plug(api)
        route = api.routes(kit, lambda config: {}, FakeActs())["GET", statemap.DIAGRAM]
        status, got = route({"part": ["pr"]}, self.state)
        self.assertEqual((status, statemap.DIAGRAM), (200, "/api/map/diagram"))
        self.assertTrue(got["svg"].startswith("<svg"))
        self.assertNotIn("<style", got["svg"])
        self.assertIn('data-state="pr:Waits for GitHub"', got["svg"])
        self.assertNotIn('data-state="session:', got["svg"])
        self.assertNotIn('data-state="step:', got["svg"])
        self.assertEqual(got["svg"], statemap.diagram("pr"))
        self.assertEqual(route({}, self.state)[1]["svg"], got["svg"], "the PR's part is the default")
        self.assertIn(".smap svg .b rect {", got["css"], "its class rules, under the page's own frame")
        self.assertNotIn("--surface:", got["css"], "its colours are the page's")
        self.assertNotIn("\n.", got["css"].replace("\n.smap svg ", ""), "every rule is scoped")
        self.assertEqual(route({"part": ["moon"]}, self.state), (400, {"ok": False, "message": "No such part: moon"}))

    def test_every_pr_box_sits_inside_its_view(self):
        x, y, w, h = statelayout.VIEWS["pr"]
        for state, box in statelayout.PR.boxes.items():
            self.assertTrue(x <= box.x and box.x + box.w <= x + w and y <= box.y and box.y + box.h <= y + h,
                            f"{state} is outside the PR's view")
        self.assertIn(f'viewBox="{x} {y} {w} {h}"', statemap.diagram("pr"))


if __name__ == "__main__":
    unittest.main()
