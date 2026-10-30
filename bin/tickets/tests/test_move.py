"""Jira moves (move.py, jiramoves.py): each point of a ticket's work (its session started, its PR opened, its PR merged,
a story's last subtask merged) moves the ticket to the Jira status Settings › Tickets › Jira moves maps it to, by itself
or asked first on its row; "—" moves nothing, a status Jira cannot reach from where the ticket is moves nothing and
says why, a failed call is tried again at the next check, along the shortest allowed path. On the test kit; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, jira, statemachine  # noqa: E402
from tickets import api, finish, move, pick, read, search, starts  # noqa: E402
from tickets.tests.startfixtures import SITE, row, Setup  # noqa: E402

IN_REVIEW = {"fields": {"status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}}}}
TO_DO = {"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}}}}
DONE = {"fields": {"status": {"name": "Closed", "statusCategory": {"key": "done"}}}}


def to(name, number, category="indeterminate"):
    return {"id": str(number), "to": {"name": name, "statusCategory": {"key": category}}}


OFFERED = {"transitions": [to("Blocked", 11), to("In Progress", 21), to("Pending", 41), to("Closed", 51, "done"),
                           to("Ready to Test", 61)]}
SUB = dict(parent="ABC-1", subtask=True)
STORY = row("ABC-1", "In Progress", "indeterminate", parent=None)


def answers(key, status=IN_REVIEW, offered=OFFERED, comments=()):
    return {move.issue(key): status, move.issue(key) + "/transitions": offered,
            move.issue(key) + "/comment": {"total": len(comments), "comments": list(comments)}}


def status_comment(can_test=None):
    """The story's status comment in Jira's format, its For QA part saying "Can QA test it: <can_test>" (None: no For
    QA part)."""
    def block(kind, *parts, **attrs):
        return dict({"type": kind, "content": list(parts)}, **({"attrs": attrs} if attrs else {}))
    text = [block("heading", {"type": "text", "text": "Summary"}, level=4),
            block("paragraph", {"type": "text", "text": "Orders keep their notes."})]
    if can_test:
        text += [block("heading", {"type": "text", "text": "For QA"}, level=4),
                 block("paragraph", {"type": "text", "text": "Can QA test it:", "marks": [{"type": "strong"}]},
                       {"type": "text", "text": f" {can_test}. Only test code changes."})]
    return {"id": "100", "created": "2026-10-06T09:00:00.000+0000", "body": block("doc", *text, version=1)}


class Workflow:
    """A ticket's Jira workflow as a stateful fake: `edges` {status: [to(...)]}, `at` where the ticket is, `samples`
    {status: key of another ticket in it}. Its answers (core/fakes.Jira's functions): the ticket's status, its
    transitions (a POST moves it), the search for samples, each sample's transitions."""

    def __init__(self, key, at, edges, samples):
        self.key, self.at, self.edges, self.samples = key, at, edges, samples

    def status(self, name):
        category = next((one["to"]["statusCategory"]["key"] for edges in self.edges.values() for one in edges
                         if one["to"]["name"] == name), "indeterminate")
        return {"name": name, "statusCategory": {"key": category}}

    def answers(self):
        found = {move.issue(self.key): lambda body: {"fields": {"status": self.status(self.at),
                                                                   "issuetype": {"name": "Sub-task"},
                                                                   "project": {"key": "ABC"}}},
                 move.issue(self.key) + "/transitions": self.transitions, search.SEARCH: self.search}
        for name, sample in self.samples.items():
            found[move.issue(sample) + "/transitions"] = lambda body, name=name: {"transitions": self.edges[name]}
        return found

    def transitions(self, body):
        if body is None:
            return {"transitions": self.edges[self.at]}
        self.at = next(one["to"]["name"] for edges in self.edges.values() for one in edges
                       if one["id"] == body["transition"]["id"])
        return {}

    def search(self, body):
        return {"issues": [{"key": sample, "fields": {"status": {"name": name}}}
                           for name, sample in self.samples.items()], "isLast": True}


class Moves(Setup):

    def setup(self, rows, family=(), jira_answers=None, tickets=None, entries=None, started=None, story=STORY):
        """A kit with the kept read (`rows` and the `story` of yours, the story's other subtasks `family`), the PRs
        `entries` (finish.json) and the starts `started`; `tickets` Settings' block."""
        rows = [*rows, *([story] if story else [])]
        kit = self.kit(rows, jira_answers=jira_answers or {})
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": rows,
                                                 "family": list(family)})
        if tickets is not None:
            kit.settings_now["tickets"] = tickets
        if entries:
            files.write_json(finish.path(self.state), entries)
        if started:
            files.write_json(starts.path(self.state), started)
        return kit

    def posted(self):
        return [(path.split("/")[-2], body["transition"]["id"]) for _, path, body in self.jira.calls
                if body is not None and "transition" in body]

    def opened(self, **more):
        return {"ABC-8": dict({"story": "ABC-1", "repo": "api", "since": ""}, **more)}

    def test_pr_open_by_itself_moves_to_pending_through_transitions(self):
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [("ABC-8", "41")], "to Pending by its name, not Blocked")
        self.assertEqual(move.kept(self.state)["ABC-8:pr"]["state"], "done")
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"], {"text": "Moved to Pending", "ask": None, "failed": False, "stuck": False, "hover": ""})
        self.assertEqual(kit.lines, ["ABC-8: moved to Pending in Jira, its PR opened"])
        asked = len(self.jira.calls)
        move.follow(kit, self.state)
        self.assertEqual(len(self.jira.calls), asked, "a second check asks Jira nothing")

    def test_ask_me_asks_and_moves_only_on_move(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(self.jira.calls, [], "nothing asked of Jira, nothing moved")
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"],
                         {"text": "its PR opened. Move it to Pending?", "ask": {"point": "pr"}, "failed": False, "stuck": False,
                          "hover": ""})
        move.follow(kit, self.state)
        self.assertEqual(self.jira.calls, [], "asked once")
        self.assertEqual(move.answer(kit, self.state, "ABC-8", "pr", True)[1]["ok"], True)
        self.assertEqual(self.posted(), [("ABC-8", "41")])
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"], {"text": "Moved to Pending", "ask": None, "failed": False, "stuck": False, "hover": ""})

    def jira_lines(self):
        with open(os.path.join(self.state, statemachine.LOG)) as source:
            return [line.split(" ", 1)[1] for line in source.read().splitlines() if line.split(" ", 1)[1].startswith("jira ")]

    def test_each_point_kept_is_one_jira_line_and_a_move_asked_is_its_own_state(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        move.follow(kit, self.state)
        self.assertEqual(self.jira_lines(), [
            "jira ABC-8: none → asked by check v1 · Its PR opened: its PR opened. Move it to Pending?"])
        move.answer(kit, self.state, "ABC-8", "pr", True)
        self.assertEqual(self.jira_lines()[1:], ["jira ABC-8: asked → pr by you v2 · Its PR opened: Moved to Pending"])
        move.follow(kit, self.state)
        self.assertEqual(len(self.jira_lines()), 2, "a second check logs nothing")

    def test_not_now_logs_the_point_as_declined(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        move.answer(kit, self.state, "ABC-8", "pr", False)
        self.assertEqual(self.jira_lines()[1:], ["jira ABC-8: asked → pr by you v2 · Its PR opened: declined"])

    def test_not_now_moves_nothing(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(move.answer(kit, self.state, "ABC-8", "pr", False)[1]["ok"], True)
        move.follow(kit, self.state)
        self.assertEqual((self.jira.calls, move.kept(self.state)["ABC-8:pr"]["state"]), ([], "declined"))
        self.assertNotIn("ABC-8", move.said(self.state, kit.clock()))

    def test_no_move_asks_jira_nothing(self):
        none = {"jira_moves": {"pr": {"status": "—", "how": "auto"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=none, entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual((self.jira.calls, move.kept(self.state)), ([], {}))

    def test_unreachable_status_moves_nothing_and_says_why(self):
        listed = {"transitions": [to("Blocked", 11)]}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)],
                         jira_answers=answers("ABC-8", offered=listed), entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [])
        self.assertEqual(move.kept(self.state)["ABC-8:pr"]["state"], "unreachable")
        said = move.said(self.state, kit.clock())["ABC-8"]
        self.assertEqual((said["text"], said["hover"], said["stuck"], said["failed"]),
                         ("Jira has no way from In Review to Pending.", "Jira offers Blocked from In Review.", True, False))
        asked = len(self.jira.calls)
        move.follow(kit, self.state)
        self.assertEqual(len(self.jira.calls), asked, "final for that point")

    def walk(self, edges, samples=None, point="Ready to Test"):
        """The kit for ABC-8 at Pending in `edges`' workflow, its PR open and moving to `point` by itself."""
        flow = Workflow("ABC-8", "Pending", edges, samples or {"Deployed on DEV": "ABC-91"})
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=flow.answers(),
                         entries=self.opened(), tickets={"jira_moves": {"pr": {"status": point, "how": "auto"}}})
        return kit, flow

    def test_a_move_walks_through_a_status_to_reach_its_target(self):
        edges = {"Pending": [to("Closed", 51, "done"), to("Won't Do", 52), to("Blocked", 11), to("Reopened", 53),
                             to("Deployed on DEV", 71)],
                 "Deployed on DEV": [to("Ready to Test", 61)]}
        kit, _ = self.walk(edges)
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [("ABC-8", "71"), ("ABC-8", "61")])
        self.assertEqual(move.kept(self.state)["ABC-8:pr"]["state"], "done")
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"]["text"], "Moved to Ready to Test")
        self.assertEqual(kit.lines, ["ABC-8: moved to Deployed on DEV in Jira, on its way to Ready to Test, its PR opened",
                                     "ABC-8: moved to Ready to Test in Jira, its PR opened"])

    def test_a_path_only_through_won_t_do_stays_unreachable_and_names_what_jira_offers(self):
        kit, _ = self.walk({"Pending": [to("Won't Do", 52)], "Won't Do": [to("Ready to Test", 61)]},
                           {"Won't Do": "ABC-92"})
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [])
        self.assertEqual(move.kept(self.state)["ABC-8:pr"]["state"], "unreachable")
        said = move.said(self.state, kit.clock())["ABC-8"]
        self.assertEqual((said["text"], said["hover"]),
                         ("Jira has no way from Pending to Ready to Test.", "Jira offers Won't Do from Pending."))

    def test_a_path_through_a_done_status_that_is_not_the_target_is_refused(self):
        kit, _ = self.walk({"Pending": [to("Done", 31, "done")], "Done": [to("Ready to Test", 61)]}, {"Done": "ABC-93"})
        move.follow(kit, self.state)
        self.assertEqual((self.posted(), move.kept(self.state)["ABC-8:pr"]["state"]), ([], "unreachable"))

    def test_a_step_jira_no_longer_offers_mid_path_fails_and_is_tried_again(self):
        edges = {"Pending": [to("Deployed on DEV", 71)], "Deployed on DEV": [to("Ready to Test", 61)]}
        kit, flow = self.walk(edges)
        later = flow.transitions

        def lacking(body):                              # once the ticket moved, its own list lacks the next step
            found = later(body)
            if body is not None:
                flow.edges = {**edges, "Deployed on DEV": []}
            return found
        self.jira.answers[move.issue("ABC-8") + "/transitions"] = lacking
        move.follow(kit, self.state)
        self.assertEqual((self.posted(), move.kept(self.state)["ABC-8:pr"]["state"]), ([("ABC-8", "71")], "failed"))
        flow.edges = edges
        move.follow(kit, self.state)
        self.assertEqual((self.posted()[1:], move.kept(self.state)["ABC-8:pr"]["state"]), ([("ABC-8", "61")], "done"))

    def test_a_ticket_in_the_status_or_done_is_left_and_says_so(self):
        for status, said in ((dict(IN_REVIEW, fields={"status": {"name": "pending", "statusCategory": {"key": "indeterminate"}}}),
                              "Already in Pending"), (DONE, "Left in Closed: done")):
            kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)],
                             jira_answers=answers("ABC-8", status), entries=self.opened())
            move.follow(kit, self.state)
            self.assertEqual((self.posted(), move.said(self.state, kit.clock())["ABC-8"]["text"]), ([], said))
            os.remove(move.path(self.state))

    def test_a_failed_move_keeps_nothing_and_is_tried_again(self):
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)],
                         jira_answers=dict(answers("ABC-8"), **{move.issue("ABC-8"): jira.Failed(502, "HTTP 502")}),
                         entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [])
        [(kind, args, _)] = kit.reported
        self.assertEqual((kind, args[:3]), ("report", ("My tickets", "warning",
                                                       "ABC-8: its move to Pending in Jira failed: HTTP 502")))
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"]["text"],
                         "Move to Pending failed: HTTP 502; tried again at the next check")
        self.jira.answers[move.issue("ABC-8")] = IN_REVIEW
        move.follow(kit, self.state)
        self.assertEqual((self.posted(), kit.reported[-1][0], move.kept(self.state)["ABC-8:pr"]["state"]),
                         ([("ABC-8", "41")], "recovered", "done"))

    def test_a_merge_moves_a_subtask_to_closed_and_the_story_asks_once_its_last_subtask_merged(self):
        other = row("ABC-9", "Closed", "done", **SUB)
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], family=[other],
                         jira_answers={**answers("ABC-8"), **answers("ABC-1")},
                         entries=self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}),
                         tickets={"jira_moves": {"pr": {"status": "—", "how": "auto"}}})
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [("ABC-8", "51")], "the merge row: Closed, by itself")
        self.assertEqual(move.said(self.state, kit.clock())["ABC-1"],
                         {"text": "its last subtask merged. Move it to Ready to Test?",
                          "ask": {"point": "story"}, "failed": False, "stuck": False, "hover": ""})

    def qa_says(self, can_test, parent=True):
        """A merge of ABC-8 (a subtask of ABC-1, else a ticket with no parent) whose row says Ready to Test, by itself;
        the story's status comment says "Can QA test it: <can_test>" (None: no For QA part). The moves made."""
        story = "ABC-1" if parent else "ABC-8"
        jira_answers = {**answers("ABC-8"), **answers(story, comments=[status_comment(can_test)])}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **(SUB if parent else {"parent": None}))],
                         story=STORY if parent else None, jira_answers=jira_answers,
                         entries=self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}),
                         tickets={"jira_moves": {"pr": {"status": "—", "how": "auto"},
                                                 "merge": {"status": "Ready to Test", "how": "ask"},
                                                 "story": {"status": "Ready to Test", "how": "auto"}}})
        move.follow(kit, self.state)
        return self.posted(), move.said(self.state, kit.clock())["ABC-8"]["text"]

    def test_a_merge_qa_cannot_test_goes_to_closed_whatever_the_merge_row_says(self):
        self.assertEqual(self.qa_says("No"), ([("ABC-8", "51"), ("ABC-1", "51")], "Closed: QA cannot test it"),
                         "a subtask, and its story as its last subtask merged")
        os.remove(move.path(self.state))
        self.jira.calls.clear()
        self.assertEqual(self.qa_says("No", parent=False), ([("ABC-8", "51")], "Closed: QA cannot test it"),
                         "a ticket with no parent, as API-5151")

    def test_a_merge_qa_can_test_or_with_no_for_qa_part_takes_the_merge_row(self):
        self.assertEqual(self.qa_says("Yes", parent=False), ([("ABC-8", "61")], "Moved to Ready to Test"))
        os.remove(move.path(self.state))
        self.jira.calls.clear()
        self.assertEqual(self.qa_says(None, parent=False), ([("ABC-8", "61")], "Moved to Ready to Test"))
        os.remove(move.path(self.state))
        self.assertEqual(self.qa_says("Yes")[1], "its PR merged. Move it to Ready to Test?", "a subtask: asked")

    def test_a_merge_whose_status_comment_cannot_be_read_moves_nothing_and_is_tried_again(self):
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", parent=None)], story=None,
                         jira_answers={**answers("ABC-8"), move.issue("ABC-8") + "/comment": jira.Failed(502, "HTTP 502")},
                         entries=self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}),
                         tickets={"jira_moves": {"pr": {"status": "—", "how": "auto"},
                                                 "story": {"status": "Ready to Test", "how": "auto"}}})
        move.follow(kit, self.state)
        self.assertEqual((self.posted(), move.kept(self.state)["ABC-8:story"]["state"]), ([], "failed"))
        self.jira.answers.update(answers("ABC-8", comments=[status_comment("No")]))
        move.follow(kit, self.state)
        self.assertEqual((self.posted(), kit.reported[-1][0]), ([("ABC-8", "51")], "recovered"))

    def test_a_story_with_a_subtask_still_open_is_not_asked(self):
        open_one = row("ABC-9", "In Progress", "indeterminate", **SUB)
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], family=[open_one],
                         jira_answers={**answers("ABC-8"), **answers("ABC-1")},
                         entries=self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}))
        move.follow(kit, self.state)
        self.assertNotIn("ABC-1:story", move.kept(self.state))

    def test_a_ticket_with_no_parent_takes_the_story_row_when_its_pr_merges(self):
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", parent=None)], jira_answers=answers("ABC-8"),
                         story=None, entries=self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}),
                         tickets={"jira_moves": {"pr": {"status": "—", "how": "auto"},
                                                 "story": {"status": "Ready to Test", "how": "auto"}}})
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [("ABC-8", "61")])

    def test_the_story_still_moves_when_a_subtask_s_merge_row_is_no_move_and_its_entry_is_gone(self):
        other = row("ABC-9", "Pending", "indeterminate", **SUB)
        merged = {"number": 6, "sha": "", "at": "2026-10-06T09:00:00Z"}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], family=[other],
                         jira_answers={**answers("ABC-8"), **answers("ABC-1")},
                         entries={"ABC-9": dict(self.opened()["ABC-8"], merged=merged)},
                         tickets={"jira_moves": {"pr": {"status": "—", "how": "auto"}, "merge": {"status": "—", "how": "auto"}}})
        move.follow(kit, self.state)
        self.assertNotIn("ABC-1:story", move.kept(self.state), "ABC-8 is still open")
        files.write_json(finish.path(self.state), self.opened(merged=dict(merged, number=7)))   # ABC-9's entry went at its `done`
        move.follow(kit, self.state)
        self.assertEqual(move.kept(self.state)["ABC-1:story"]["state"], "asked")

    def test_a_later_move_takes_back_the_question_of_an_earlier_point(self):
        tickets = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}, "story": {"status": "Ready to Test", "how": "auto"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", parent=None)], jira_answers=answers("ABC-8"),
                         story=None, tickets=tickets, entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"]["ask"], {"point": "pr"})
        files.write_json(finish.path(self.state), self.opened(merged={"number": 7, "sha": "", "at": "2026-10-06T09:59:00Z"}))
        kit.clock.move(minutes=1)
        move.follow(kit, self.state)
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"], {"text": "Moved to Ready to Test", "ask": None, "failed": False, "stuck": False, "hover": ""})
        self.assertEqual(move.answer(kit, self.state, "ABC-8", "pr", True)[1]["ok"], False, "nothing left to move")
        self.assertEqual(self.posted(), [("ABC-8", "61")])

    def test_a_failure_goes_from_errors_when_its_row_changed_or_its_point_is_gone(self):
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)],
                         jira_answers=dict(answers("ABC-8"), **{move.issue("ABC-8"): jira.Failed(502, "HTTP 502")}),
                         entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(kit.reported[-1][0], "report")
        kit.settings_now["tickets"] = {"jira_moves": {"pr": {"status": "—", "how": "auto"}}}
        move.follow(kit, self.state)
        self.assertEqual((kit.reported[-1][0], "ABC-8:pr" in move.kept(self.state)), ("recovered", False))

    def started(self, key="ABC-8", **more):
        return {"ABC-1": dict({"key": key, "repo": "api", "why": pick.ONLY, "state": "started", "session": "s1",
                               "at": "2026-10-06T09:59:00Z"}, **more)}

    def test_start_moves_the_subtask_and_its_story_while_to_do(self):
        kit = self.setup([row("ABC-8")], story=row("ABC-1", "To Do", "new", parent=None), started=self.started(),
                         jira_answers={**answers("ABC-8", TO_DO), **answers("ABC-1", TO_DO)})
        move.follow(kit, self.state)
        self.assertEqual(sorted(self.posted()), [("ABC-1", "21"), ("ABC-8", "21")])
        self.assertEqual(starts.kept(self.state)["ABC-1"].get("moved"), None, "its words are in moves.json now")

    def test_start_leaves_a_story_already_started_and_a_ticket_not_in_to_do(self):
        kit = self.setup([row("ABC-8")], started=self.started(),
                         jira_answers={**answers("ABC-8", IN_REVIEW), **answers("ABC-1", TO_DO)})
        move.follow(kit, self.state)
        self.assertEqual(self.posted(), [])
        self.assertEqual(move.said(self.state, kit.clock())["ABC-8"]["text"], "Left in In Review: not To Do")

    def test_a_start_that_moved_before_or_is_not_running_moves_nothing(self):
        for record in ({"moved": "Moved to In Progress"}, {"state": "starting"}, {"state": "ended"}):
            kit = self.setup([row("ABC-8")], started=self.started(**record), jira_answers=answers("ABC-8", TO_DO))
            move.follow(kit, self.state)
            self.assertEqual(self.jira.calls, [], record)

    def test_old_in_progress_switch_off_moves_nothing(self):
        kit = self.setup([row("ABC-8")], started=self.started(), jira_answers=answers("ABC-8", TO_DO),
                         tickets={"in_progress_at_start": False})
        move.follow(kit, self.state)
        self.assertEqual(self.jira.calls, [])

    def test_nothing_moves_under_a_story_that_is_not_yours(self):
        theirs = dict(row("ABC-1", "To Do", "new", parent=None), assignee="Ana Lopes")
        kit = self.setup([row("ABC-8", "To Do", "new", **SUB)], family=[theirs], story=None, started=self.started(),
                         jira_answers=answers("ABC-8", TO_DO), entries=self.opened())
        move.follow(kit, self.state)
        self.assertEqual(self.jira.calls, [])

    def test_a_move_the_ticket_cannot_make_any_more_answers_why_and_a_failure_stays_asked(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        self.jira.answers[move.issue("ABC-8")] = jira.Failed(502, "HTTP 502")
        status, said = move.answer(kit, self.state, "ABC-8", "pr", True)
        self.assertEqual((said["ok"], move.kept(self.state)["ABC-8:pr"]["state"]), (False, "asked"))
        self.assertIn("HTTP 502", said["message"])
        self.assertEqual(move.answer(kit, self.state, "ABC-8", "gone", True)[1]["ok"], False)

    def test_the_tab_draws_the_question_on_the_row_and_move_answers_with_the_tab(self):
        ask = {"jira_moves": {"pr": {"status": "Pending", "how": "ask"}}}
        kit = self.setup([row("ABC-8", "In Review", "indeterminate", **SUB)], jira_answers=answers("ABC-8"),
                         tickets=ask, entries=self.opened())
        move.follow(kit, self.state)
        shown = api.answer(kit, self.state, lambda config: {}, self.acts)
        lines = {one["key"]: one for group in shown["groups"] for one in group["rows"]}
        self.assertEqual(lines["ABC-1"]["subtasks"][0]["jira"]["ask"], {"point": "pr"})
        routes = api.routes(kit, lambda config: {}, self.acts)
        status, said = routes[("POST", "/api/tickets/jiramove")]({"key": "ABC-8", "point": "pr", "yes": True}, self.state)
        self.assertEqual((status, said["ok"], self.posted()), (200, True, [("ABC-8", "41")]))
        self.assertIn("answer", said)
        self.assertEqual(sorted(path for method, path in routes if "jiramove" in path),
                         ["/api/tickets/jiramove", "/api/tickets/jiramoves", "/api/tickets/jiramoves/read"])


if __name__ == "__main__":
    unittest.main()
