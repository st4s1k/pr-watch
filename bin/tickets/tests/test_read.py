"""My tickets' read of Jira, on the test kit with its fake Jira: the field ids found by their schema and kept a day,
every page of the search in rank order, Done tickets too, a ticket's sprint (active first, a closed one not counted)
with its dates, its last closed sprint, its points, its blockers; the stories of your open subtasks and their other
subtasks, one more search; at each check, in a process of its own the check never waits for, one at a time, only
with a login; Jira down or the login refused keeps the last rows and goes to the Errors panel, a read that works again
says so. Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, jira  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, family, fields, read, search, testing  # noqa: E402
from tickets.tests.startfixtures import FakeActs  # noqa: E402

SITE = "https://acme.atlassian.net"
SPRINT, POINTS, NUMBER = "customfield_10020", "customfield_10016", "customfield_10028"
FIELDS = [{"id": "summary", "name": "Summary", "schema": {"type": "string", "system": "summary"}},
          {"id": "customfield_10099", "name": "Sprint", "schema": {"type": "string"}},   # a name, not the schema
          {"id": SPRINT, "name": "Sprint", "schema": {"type": "array", "custom": fields.SPRINT}},
          {"id": POINTS, "name": "Story point estimate", "schema": {"type": "number", "custom": fields.POINTS}},
          {"id": NUMBER, "name": "Story Points", "schema": {"type": "number", "custom": fields.NUMBER}},
          {"id": "customfield_10030", "name": "Risk", "schema": {"type": "number", "custom": fields.NUMBER}}]
ACTIVE = {"id": 42, "name": "Sprint 42", "state": "active", "endDate": "2026-10-14T15:00:00.000Z"}
CLOSED = {"id": 41, "name": "Sprint 41", "state": "closed", "endDate": "2026-09-30T15:00:00.000Z"}
FUTURE = {"id": 43, "name": "Sprint 43", "state": "future", "startDate": "2026-10-15T08:00:00.000Z"}


def issue(key, title="A ticket", status="To Do", category="new", sprints=None, points=None, **fields_too):
    """One issue as /rest/api/3/search/jql gives it, with the fields a row reads."""
    found = {"summary": title, "status": {"name": status, "statusCategory": {"key": category}},
             "issuetype": {"name": "Story"}, "priority": {"name": "Medium"}, "parent": None, "issuelinks": [],
             SPRINT: sprints, POINTS: points}
    return {"key": key, "fields": dict(found, **fields_too)}


def pages(*parts):
    """The search's answers, one per page, by the body's nextPageToken: "p1" asks the second, "p2" the third."""
    def answer(body):
        at = int((body.get("nextPageToken") or "p0")[1:])
        last = at == len(parts) - 1
        return dict({"issues": parts[at], "isLast": last}, **({} if last else {"nextPageToken": f"p{at + 1}"}))
    return answer


def mine(body):
    """True for My tickets' own search (testing.jql()), not the family's."""
    return body["jql"].startswith(testing.MINE)


class Reading:
    """A kit with the fake Jira, the read's process run here and now (launch()), and what it asked (paths())."""

    def kit(self, *parts, listed=FIELDS, signed=("me@example.com", "token"), statuses=()):
        def answer(body):                                 # your tickets' pages; the family search finds none
            return pages(*(parts or ([],)))(body) if mine(body) else {"issues": [], "isLast": True}
        return self.plugged(fakes.Jira({fields.FIELDS: listed, search.SEARCH: answer, testing.STATUSES: list(statuses)},
                                       signed=signed))

    def plugged(self, found):
        """The kit with `found`, a fakes.Jira, and the read's process run here and now."""
        self.jira = found
        kit = Kit(config={"jira_site": SITE + "/"}, jira=self.jira).plug(api)
        self.addCleanup(kit.close)
        self.launched = []
        self.launch(lambda state_dir, at: read.run(kit, kit.config(), state_dir, at))
        return kit

    def launch(self, run):
        """read.launch(): the read's own process, here `run`(state_dir, at), each launch kept in `launched`."""
        def launched(state_dir, at):
            self.launched.append(at)
            run(state_dir, at)
        patched = mock.patch.object(read, "launch", launched)
        patched.start()
        self.addCleanup(patched.stop)

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        return read.kept(kit.state_dir)

    def paths(self):
        """The calls' paths, but the statuses' and the family search's (their own tests)."""
        return [path for _, path, body in self.jira.calls if path != testing.STATUSES and (body is None or mine(body))]


class Read(Reading, unittest.TestCase):

    def test_the_field_ids_are_found_by_their_schema_never_by_a_name(self):
        self.assertEqual(fields.found(FIELDS), {"sprint": SPRINT, "points": [POINTS, NUMBER]})
        self.assertEqual(fields.found(FIELDS[:2]), {"sprint": None, "points": []}, "none found: none, never a guess")

    def test_a_check_reads_every_page_in_rank_order_with_the_fields_found(self):
        kit = self.kit([issue("API-3"), issue("API-1")], [issue("API-2")])
        kept = self.check(kit)
        self.assertEqual([row["key"] for row in kept["rows"]], ["API-3", "API-1", "API-2"], "Jira's rank, every page")
        self.assertEqual(self.paths(), [fields.FIELDS, search.ME, search.SEARCH, search.SEARCH])
        bodies = [body for _, path, body in self.jira.calls if path == search.SEARCH and mine(body)]
        self.assertEqual([body.get("nextPageToken") for body in bodies], [None, "p1"])
        self.assertEqual(bodies[0]["jql"], "assignee = currentUser() ORDER BY Rank ASC", "Done tickets too")
        self.assertTrue({SPRINT, POINTS, NUMBER, "summary", "status", "priority", "parent", "issuelinks",
                         "components"} <= set(bodies[0]["fields"]))
        self.assertEqual((kept["site"], kept["at"], kept["sprints"], kept["points"]), (SITE, kit.clock.stamp(), True, True))
        self.assertEqual(kept["rows"][0]["url"], SITE + "/browse/API-3")
        self.assertEqual(sorted(kit.files()), ["tickets/fields.json", "tickets/read.json", "tickets/read.json.lock",
                                               "tickets/statuses.json"])

    def test_your_rows_carry_your_jira_name_read_once_a_read(self):
        kit = self.kit([issue("API-1")], [issue("API-2")])
        self.jira.answers[search.ME] = {"accountId": "a1", "displayName": "Sam Ortiz"}
        kept = self.check(kit)
        self.assertEqual([row["me"] for row in kept["rows"]], ["Sam Ortiz", "Sam Ortiz"])
        self.assertEqual([path for _, path, _ in self.jira.calls].count(search.ME), 1)

    def test_a_name_jira_does_not_give_leaves_your_rows_without_one(self):
        kept = self.check(self.kit([issue("API-1")]))        # the fake Jira has no /myself: it fails
        self.assertEqual(kept["rows"][0].get("me", ""), "")
        self.assertEqual(kept["rows"][0]["key"], "API-1", "the read still works")

    def test_the_stories_of_your_open_subtasks_and_their_other_subtasks_are_one_more_search(self):
        def sub(story):
            return {"issuetype": {"name": "Sub-task", "subtask": True},
                    "parent": {"key": story, "fields": {"summary": "The story"}}}
        mine = [issue("API-2", **sub("API-1")), issue("API-3", status="Done", category="done", **sub("API-9")),
                issue("API-4")]
        family = [issue("API-1", assignee={"displayName": "Ana Lopes"}), issue("API-2", **sub("API-1")),
                  issue("API-5", assignee=None, **sub("API-1"))]

        def answer(body):                                 # yours, then the family's two pages
            if body["jql"] == testing.jql([]):
                return {"issues": mine, "isLast": True}
            return pages(family[:2], family[2:])(body)
        kit = self.plugged(fakes.Jira({fields.FIELDS: FIELDS, search.SEARCH: answer, testing.STATUSES: []}))
        kept = self.check(kit)
        bodies = [body for _, path, body in self.jira.calls if path == search.SEARCH]
        asked = "key in (API-1) OR (parent in (API-1, API-4) AND issuetype in subTaskIssueTypes()) ORDER BY Rank ASC"
        self.assertEqual([body["jql"] for body in bodies], [testing.jql([]), asked, asked],
                         "every page; a Done subtask's story is not asked; your open ticket's subtasks are")
        self.assertIn("assignee", bodies[1]["fields"])
        self.assertEqual([(row["key"], row["assignee"]) for row in kept["family"]],
                         [("API-1", "Ana Lopes"), ("API-5", "")], "yours not twice")
        self.assertEqual([row["key"] for row in kept["rows"]], ["API-2", "API-3", "API-4"])

    def test_the_subtasks_of_many_tickets_are_read_a_hundred_tickets_a_search(self):
        kit = self.kit([issue(f"API-{at}") for at in range(1, 151)])
        self.check(kit)
        asked = [body["jql"] for _, path, body in self.jira.calls if path == search.SEARCH and not mine(body)]
        self.assertEqual([one.count("API-") for one in asked], [100, 50])
        self.assertTrue(asked[0].startswith("(parent in (API-1, API-2, "), asked[0])

    def test_a_family_search_that_fails_holds_only_the_tickets_it_asked_for(self):
        def answer(body):
            if mine(body):
                return {"issues": [issue(f"API-{at}") for at in range(1, 151)], "isLast": True}
            if "API-1," in body["jql"]:
                raise jira.Failed(400, "HTTP 400: an issue does not exist or you do not have permission to see it")
            return {"issues": [], "isLast": True}
        kit = self.kit()
        self.jira.answers[search.SEARCH] = answer
        kept = self.check(kit)
        self.assertEqual((len(kept["familyUnread"]), kept["familyUnread"][0], "failedAt" in kept), (100, "API-1", False))
        self.assertEqual(set(family.held(kept)), set(kept["familyUnread"]), "the other 50 may start as themselves")

    def test_your_tickets_in_testing_stay_on_my_tickets_whoever_has_them(self):
        statuses = [{"name": "To Do"}, {"name": "In Testing"}, {"name": "Ready for QA"}, {"name": "Verify"},
                    {"name": "Aquarium"}]
        kit = self.kit([issue("API-1")], statuses=statuses)
        kit.settings_now["tickets"] = {"testing_statuses": "verify, UAT"}
        self.check(kit)
        [jql] = [body["jql"] for _, path, body in self.jira.calls if path == search.SEARCH and mine(body)]
        self.assertEqual(jql, 'assignee = currentUser() OR (assignee was currentUser() AND status in ("In Testing", '
                              '"Ready for QA", "Verify")) ORDER BY Rank ASC',
                         "a status named in Settings too, as Jira spells it; UAT, which Jira has not, stays out")
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertEqual([path for _, path, _ in self.jira.calls].count(testing.STATUSES), 1, "once a day")

    def test_a_status_name_of_testing(self):
        config = {"tickets": {"testing_statuses": "Verify , uat"}}
        self.assertEqual([name for name in ("In Testing", "Ready for QA", "QA", "Tested", "UAT", "Verify", "In Progress",
                                            "Aquarium", "Done", "") if testing.named(name, config)],
                         ["In Testing", "Ready for QA", "QA", "Tested", "UAT", "Verify"])
        self.assertEqual(testing.jql(['Say "hi"']), 'assignee = currentUser() OR (assignee was currentUser() AND '
                                                    'status in ("Say \\"hi\\"")) ORDER BY Rank ASC')

    def test_a_time_that_does_not_read_is_due(self):
        kit = self.kit([issue("API-1")])
        files.write_json(read.path(kit.state_dir), {"site": SITE, "triedAt": "soon"})
        files.write_json(os.path.join(kit.state_dir, "tickets", "fields.json"),
                         {"site": SITE, "at": "never", "sprint": SPRINT, "points": []})
        kept = self.check(kit)
        self.assertEqual(([row["key"] for row in kept["rows"]], self.paths()), (["API-1"], [fields.FIELDS, search.ME, search.SEARCH]))

    def test_a_read_another_reader_claimed_is_not_asked_twice(self):
        kit = self.kit([issue("API-1")])
        self.assertEqual(read.claim(kit.state_dir, SITE, kit.clock.stamp(), kit.clock()), {}, "the watcher's, say")
        self.assertEqual(self.check(kit), {"site": SITE, "triedAt": kit.clock.stamp(), "reading": kit.clock.stamp()},
                         "the check's: it runs")
        self.assertEqual(self.jira.calls, [])

    def test_no_login_reads_nothing(self):
        kit = self.kit([issue("API-1")], signed=None)
        self.assertEqual(self.check(kit), {})
        self.assertEqual((self.jira.calls, kit.files(), self.launched), ([], [], []))
        kit.settings_now["jira_site"] = ""
        self.jira.signed = ("me@example.com", "token")
        self.assertEqual((self.check(kit), self.jira.calls), ({}, []), "no site: no login either")

    def test_a_sprint_active_first_a_closed_one_never_and_the_points(self):
        kit = self.kit([issue("API-1", sprints=[CLOSED, ACTIVE], points=3), issue("API-2", sprints=[CLOSED]),
                        issue("API-3", sprints=[FUTURE], **{NUMBER: 2.5}), issue("API-4", sprints=None, points=None)])
        rows = {row["key"]: row for row in self.check(kit)["rows"]}
        self.assertEqual(rows["API-1"]["sprint"], {"id": 42, "name": "Sprint 42", "state": "active", "start": None,
                                                   "end": "2026-10-14T15:00:00.000Z"})
        self.assertIsNone(rows["API-2"]["sprint"], "a closed sprint does not count")
        self.assertEqual(rows["API-2"]["past"], {"id": 41, "name": "Sprint 41", "state": "closed", "start": None,
                                                 "end": "2026-09-30T15:00:00.000Z"}, "its last closed sprint")
        self.assertEqual((rows["API-3"]["sprint"]["state"], rows["API-3"]["sprint"]["start"]),
                         ("future", "2026-10-15T08:00:00.000Z"), "a future sprint keeps its start")
        self.assertEqual((rows["API-3"]["past"], rows["API-4"]["past"]), (None, None))
        self.assertEqual([rows[key]["points"] for key in ("API-1", "API-3", "API-4")], [3, 2.5, None])

    def test_a_done_ticket_counts_in_its_last_closed_sprint(self):
        s18 = {"id": 18, "name": "Sprint 18", "state": "closed", "endDate": "2026-09-14T15:00:00.000Z",
               "completeDate": "2026-09-14T16:00:00.000Z"}
        s19 = {"id": 19, "name": "Sprint 19", "state": "closed", "endDate": "2026-09-28T15:00:00.000Z",
               "completeDate": "2026-09-29T09:00:00.000Z"}
        kit = self.kit([issue("API-1", status="Done", category="done", sprints=[s19, s18])])
        found = self.check(kit)["rows"][0]
        self.assertEqual((found["category"], found["sprint"]), ("done", None))
        self.assertEqual((found["past"]["name"], found["past"]["end"]), ("Sprint 19", "2026-09-29T09:00:00.000Z"),
                         "the last one, ended when it was completed")

    def test_no_points_field_hides_the_column(self):
        kit = self.kit([issue("API-1", points=5)], listed=FIELDS[:3])
        kept = self.check(kit)
        self.assertEqual((kept["points"], kept["rows"][0]["points"]), (False, None))

    def test_a_row_names_its_parent_type_and_the_open_tickets_that_block_it(self):
        blocks = {"name": "Blocks", "inward": "is blocked by", "outward": "blocks"}
        links = [{"type": blocks, "inwardIssue": {"key": "API-8", "fields": {"status": {"statusCategory": {"key": "new"}}}}},
                 {"type": blocks, "inwardIssue": {"key": "API-9", "fields": {"status": {"statusCategory": {"key": "done"}}}}},
                 {"type": blocks, "outwardIssue": {"key": "API-10", "fields": {}}},
                 {"type": {"name": "Relates", "inward": "relates to"}, "inwardIssue": {"key": "API-11", "fields": {}}}]
        parent = {"key": "API-1", "fields": {"summary": "Payouts"}}
        kit = self.kit([issue("API-5", "Retry the call", "In Progress", "indeterminate", issuelinks=links, parent=parent,
                              priority={"name": "High"})])
        row = self.check(kit)["rows"][0]
        self.assertEqual({key: row[key] for key in ("title", "status", "category", "type", "priority", "parent", "blockedBy")},
                         {"title": "Retry the call", "status": "In Progress", "category": "indeterminate", "type": "Story",
                          "priority": "High", "parent": {"key": "API-1", "title": "Payouts"}, "blockedBy": ["API-8"]})

    def test_a_row_names_the_open_tickets_it_depends_on(self):
        depends = {"name": "Dependency", "inward": "is depended on by", "outward": "Depends on"}
        links = [{"type": depends, "outwardIssue": {"key": "API-8", "fields": {"status": {"statusCategory": {"key": "new"}}}}},
                 {"type": depends, "outwardIssue": {"key": "API-9", "fields": {"status": {"statusCategory": {"key": "done"}}}}},
                 {"type": depends, "inwardIssue": {"key": "API-10", "fields": {}}}]
        row = self.check(self.kit([issue("API-5", issuelinks=links)]))["rows"][0]
        self.assertEqual((row["dependsOn"], row["blockedBy"]), (["API-8"], []))

    def test_a_row_names_its_jira_components_for_starts_pick_of_a_repo(self):
        orders, trading = {"id": "10001", "name": "Orders"}, {"id": "10002", "name": "Trading"}
        kit = self.kit([issue("API-5", components=[orders, trading]), issue("API-6"), issue("API-7", components=[])])
        self.assertEqual([row["components"] for row in self.check(kit)["rows"]], [["Orders", "Trading"], [], []])

    def test_jira_down_keeps_the_last_rows_and_reports_once_then_it_works_again(self):
        kit = self.kit([issue("API-1")])
        before = self.check(kit)
        self.jira.answers[search.SEARCH] = jira.Failed(503, "HTTP 503")
        kit.clock.move(minutes=5)
        kept = self.check(kit)
        self.assertEqual((kept["rows"], kept["at"], kept["failedAt"], kept["refused"]),
                         (before["rows"], before["at"], kit.clock.stamp(), False))
        reported = [args for kind, args, _ in kit.reported if kind == "report"]
        self.assertEqual([args[:2] for args in reported], [("Jira", "warning")])
        self.assertIn("HTTP 503", reported[0][2])
        self.jira.answers[search.SEARCH] = pages([issue("API-2")])
        kit.clock.move(minutes=5)
        kept = self.check(kit)
        self.assertEqual(([row["key"] for row in kept["rows"]], "failedAt" in kept), (["API-2"], False))
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "recovered"][-1], ("Jira", read.FAILED))

    def test_a_family_search_that_fails_keeps_your_rows_and_the_last_family_and_says_so(self):
        sub = {"issuetype": {"name": "Sub-task", "subtask": True},
               "parent": {"key": "API-1", "fields": {"summary": "The story"}}}
        family = {"issues": [issue("API-1", assignee={"displayName": "Ana Lopes"})], "isLast": True}

        def answer(body):
            return {"issues": [issue("API-2", **sub)], "isLast": True} if body["jql"] == testing.jql([]) else family
        kit = self.kit()
        self.jira.answers[search.SEARCH] = answer
        self.assertEqual([row["key"] for row in self.check(kit)["family"]], ["API-1"])
        family = jira.Failed(400, "HTTP 400: an issue does not exist")
        kit.clock.move(minutes=5)
        kept = self.check(kit)
        self.assertEqual(([row["key"] for row in kept["rows"]], [row["key"] for row in kept["family"]],
                          "failedAt" in kept, kept["at"], kept["familyUnread"]),
                         (["API-2"], ["API-1"], False, kit.clock.stamp(), ["API-1"]),
                         "the rows are read: the family keeps its last, and says it failed")
        reported = [args for kind, args, _ in kit.reported if kind == "report"]
        self.assertEqual([args[:2] for args in reported], [("Jira", "warning")])
        self.assertTrue(reported[0][2].startswith(read.FAMILY + ": HTTP 400"), reported)
        family = {"issues": [], "isLast": True}
        kit.clock.move(minutes=5)
        self.assertNotIn("familyUnread", self.check(kit), "it works again")

    def test_a_refused_login_says_so(self):
        kit = self.kit()
        self.jira.answers[fields.FIELDS] = jira.Refused(401, "HTTP 401")
        kept = self.check(kit)
        self.assertEqual((kept["refused"], kept.get("rows")), (True, None))
        self.assertEqual([more["fix_hint"] for kind, _, more in kit.reported if kind == "report"], [read.LOGIN])

    def test_another_sites_read_is_none_of_yours(self):
        kit = self.kit([issue("API-1")])
        self.check(kit)
        kit.settings_now["jira_site"] = "https://other.atlassian.net"
        self.jira.answers[search.SEARCH] = pages([issue("OTH-1")])
        answer = api.answer(kit, kit.state_dir, lambda config: {}, FakeActs())
        self.assertEqual((answer["count"], answer["lastRead"], answer["note"]), (0, "Reading Jira…", ""),
                         "the kept read is the old site's")
        self.assertEqual(api.answer(kit, kit.state_dir, lambda config: {}, FakeActs(), fresh=True)["count"], 1,
                         "read at once")

    def test_a_full_disk_is_reported_and_the_check_goes_on(self):
        kit = self.kit([issue("API-1")])
        os.makedirs(os.path.join(kit.state_dir, "tickets"))
        files.write_text(os.path.join(kit.state_dir, "tickets", "fields.json"), "{}")
        os.chmod(os.path.join(kit.state_dir, "tickets"), 0o500)
        self.addCleanup(os.chmod, os.path.join(kit.state_dir, "tickets"), 0o700)
        self.assertEqual(self.check(kit), {})
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "report"], [("Jira", "error")])


if __name__ == "__main__":
    unittest.main()
