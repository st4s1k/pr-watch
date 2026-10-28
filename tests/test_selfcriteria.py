"""The first private review goes through the ticket criterion by criterion, critical first (bin/myprs/criteria.py): the
prompt asks for the table and the severities, self-start says how to fetch the ticket (or prints the earlier table),
the record keeps the table and each finding's severity, a criterion partly met or missed is a critical finding, and the
pass may print the ticket but never write it into a file; a wait for another service is a heads-up in the skill, never
"Do not merge". The maintainer: "I would hope all the critical issues related
to the ticket would be caught in the first review run". No sandbox: plain functions, a temporary folder."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
import background  # noqa: E402
import permrules  # noqa: E402
import prwatch  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
from myprs import api as myprs  # noqa: E402
import selfrecheck  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import threadsays  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD, NEXT = "1990000aaaa", "2000000bbbb"
TABLE = [{"ac": "AC 1", "says": "Retries three times", "verdict": "met", "file": "/src/retry.py", "line": "40",
          "test": "tests/test_retry.py::test_three_tries"},
         {"ac": "2", "says": "Drops a message older than max_age", "verdict": "Partly"},
         {"ac": "3", "says": "Logs each retry as retry=<n>", "verdict": "missed"},
         {"ac": "4", "says": "The admin page", "verdict": "out of scope"}]
FINDINGS = [{"file": "src/retry.py", "line": 12, "problem": "max_age is read but never compared.", "ac": "2",
             "severity": "minor"},
            {"file": "src/retry.py", "line": 30, "problem": "No log line for a retry.", "ac": "AC 3"},
            {"where": "description", "problem": "It says every AC is met.", "severity": "minor"}]


def draft(**more):
    return dict({"head": HEAD, "summary": "one line", "findings": FINDINGS, "acs": TABLE}, **more)


class Prompt(unittest.TestCase):

    def test_the_first_pass_is_asked_for_the_table_and_each_findings_severity(self):
        said = selfreview.prompt({"state_dir": "/s"}, API, 5, "s1", "review-api-5", 30, 30, "/h")
        for words in ('"severity": "critical" or "minor"', '"acs": its criteria (under any heading), one row each',
                      '"verdict": "met", "partly", "missed" or "out of scope"', '"test" (the test that shows it)',
                      "Critical first: go through the ticket's criteria one by one before any detail",
                      "under any heading (Acceptance criteria, Definition of done, Requirements, Given/When/Then), "
                      "never made up from the description", '"says" (the ticket\'s own words, not a summary)',
                      '"acs_from" (their heading as the ticket writes it', '"acs_numbered" (true only when the ticket '
                      'numbers them)', 'neither lists criteria: "acs": [] and "acs_from": ""',
                      'each one partly met or missed is a finding with its "ac", critical',
                      "wrong logic or flow, data loss, races, security",
                      "a metric's name, type or labels that differ from what the ticket asks for",
                      "Minor: a description that misstates the code, the tests or the merge risk",
                      "Style, formatting, naming and wording are never findings"):
            self.assertIn(words, said)
        self.assertIn('"acs"', selfreview.FINDINGS_FILE, "the reading of a push by the review answering your session writes the same file")

    def test_self_start_says_how_to_fetch_the_ticket_and_its_parent_until_a_table_is_there(self):
        first = myprs.criteria_lines(("ABC-7", "branch"), {})
        self.assertEqual(len(first), 1)
        self.assertIn("ticket's text: ~/.claude/skills/jira-ticket/jira-fetch.sh ABC-7 prints it (XML; read only, "
                      "never into a file), then the same for its parent", first[0])
        self.assertEqual(myprs.criteria_lines(("ABC-7", "branch"), {"head": HEAD, "findings": []}), first,
                         "a review from before the table: the next one makes it")
        self.assertEqual(myprs.criteria_lines(None, {}), [], "no ticket: the ticket line says so already")
        self.assertEqual(myprs.criteria_lines(("ABC-7", "branch"), {}, fetch=False), [],
                         "a pass on the title and description alone fetches nothing")
        record = selfreview.merge(API, 5, None, draft(ticket="ABC-7"), "2026-10-06T10:00:00Z")
        self.assertEqual(record["ticket"], "ABC-7", "the key the table is of")
        self.assertEqual(myprs.criteria_lines(("ABC-8", "title"), record)[0], first[0].replace("ABC-7", "ABC-8"),
                         "another ticket now: its own table, from its own text")
        for fetch in (True, False):
            self.assertEqual(myprs.criteria_lines(("ABC-7", "branch"), record, fetch), [
                'criteria, at 1990000 (ac, verdict, what it asks): write again in "acs" only the rows the change '
                'touches; the others stay as they are, and so do "acs_from", "acs_key" and "acs_numbered": leave them '
                "out",
                "  AC 1 met Retries three times", "  AC 2 partly Drops a message older than max_age",
                "  AC 3 missed Logs each retry as retry=<n>", "  AC 4 out of scope The admin page"])


    def test_self_start_prints_each_criterion_whole_however_long(self):
        """A row cut at 160 characters with no mark read as the whole criterion, and a recheck that wrote the row
        again from it saved it cut (bug: self-start cuts each earlier finding at 160 characters)."""
        says = ("A message older than max_age is dropped before the retry, logged once with its key and age, and "
                "counted in the dropped total the admin page shows, so nobody retries a message the consumer refused.")
        self.assertGreater(len(says), 160)
        record = selfreview.merge(API, 5, None, draft(ticket="ABC-7", acs=[{"ac": "2", "says": says,
                                                                            "verdict": "met"}]), "2026-10-06T10:00:00Z")
        self.assertEqual(myprs.criteria_lines(("ABC-7", "branch"), record)[1:], [f"  AC 2 met {says}"])


class Record(unittest.TestCase):

    def test_the_table_is_kept_with_where_the_code_meets_each_criterion(self):
        record = selfreview.merge(API, 5, None, draft(), "2026-10-06T10:00:00Z")
        self.assertEqual(record["acs"][0], {"ac": "1", "says": "Retries three times", "verdict": "met",
                                            "file": "src/retry.py", "line": 40, "test": "tests/test_retry.py::test_three_tries",
                                            "link": f"https://github.com/acme/api/blob/{HEAD}/src/retry.py#L40"})
        self.assertEqual([(row["ac"], row["verdict"]) for row in record["acs"]],
                         [("1", "met"), ("2", "partly"), ("3", "missed"), ("4", "out of scope")])
        self.assertNotIn("acs", selfreview.merge(API, 5, None, draft(acs=None), "2026-10-06T10:00:00Z"),
                         "no ticket, no table")

    def test_a_criterion_partly_met_or_missed_is_a_critical_finding(self):
        record = selfreview.merge(API, 5, None, draft(), "2026-10-06T10:00:00Z")
        self.assertEqual([(item["id"], item.get("ac"), item.get("severity")) for item in record["findings"]],
                         [("f1", "2", "critical"), ("f2", "3", "critical"), ("f3", None, "minor")],
                         "written minor or with no severity, a finding about a gap is critical")
        alone = [item for item in FINDINGS if item.get("ac") != "AC 3"]
        with self.assertRaises(ValueError) as refused:
            selfreview.merge(API, 5, None, draft(findings=alone), "2026-10-06T10:00:00Z")
        self.assertEqual(str(refused.exception), 'AC 3 is missed: add a finding about the code with "ac": "3" '
                                                 "(critical), or write its row again if this head meets it")

    def test_a_finding_about_the_description_never_stands_for_a_criterion(self):
        """A description that misstates the code is minor, also when it names a criterion; the criterion still needs
        a finding about its code."""
        text = {"where": "description", "problem": "It says AC 3 is done.", "ac": "3", "severity": "minor"}
        with self.assertRaises(ValueError):
            selfreview.merge(API, 5, None, draft(findings=[FINDINGS[0], text]), "now")
        record = selfreview.merge(API, 5, None, draft(findings=FINDINGS + [text]), "now")
        self.assertEqual(record["findings"][-1]["severity"], "minor")

    def test_a_criterion_is_kept_by_its_number_whatever_the_ticket_calls_it(self):
        """Each name it may have: bin/myprs/tests/test_criteria.py."""
        findings = [dict(item, ac="AC-2") if item.get("ac") == "2" else item for item in FINDINGS]
        self.assertEqual(selfreview.merge(API, 5, None, draft(findings=findings), "now")["findings"][0]["ac"], "2")

    def test_a_severity_is_critical_or_minor_and_stays_with_its_finding(self):
        loose = [{"file": "a.py", "line": 1, "problem": "A race on the cache.", "severity": "Critical"},
                 {"file": "b.py", "line": 2, "problem": "The description names the wrong test.", "severity": "nit"}]
        record = selfreview.merge(API, 5, None, {"head": HEAD, "findings": loose}, "2026-10-06T10:00:00Z")
        self.assertEqual([item.get("severity") for item in record["findings"]], ["critical", None])
        again = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [{"problem": "A race on the cache.",
                                                                              "earlier": "f1", "file": "a.py"}]},
                                 "2026-10-06T11:00:00Z")
        self.assertEqual(again["findings"][0]["severity"], "critical", "an earlier one named again keeps its own")

    def test_a_recheck_writes_again_only_the_criteria_its_change_touches(self):
        record = selfreview.merge(API, 5, None, draft(), "2026-10-06T10:00:00Z")
        fixed = {"head": NEXT, "findings": [{"file": "src/retry.py", "line": 30, "problem": "No log line for a retry.",
                                             "earlier": "f2"}],
                 "fixed": ["f1"], "acs": [{"ac": "2", "says": "Drops a message older than max_age", "verdict": "met",
                                           "file": "src/retry.py", "line": 14, "test": "test_old_message_dropped"}]}
        again = selfreview.merge(API, 5, record, fixed, "2026-10-06T11:00:00Z")
        self.assertEqual([(row["ac"], row["verdict"]) for row in again["acs"]],
                         [("1", "met"), ("2", "met"), ("3", "missed"), ("4", "out of scope")])
        self.assertEqual(again["acs"][0], record["acs"][0], "a row it did not write stays as it was")
        self.assertEqual(again["acs"][1]["link"], f"https://github.com/acme/api/blob/{NEXT}/src/retry.py#L14")
        self.assertEqual(selfreview.merge(API, 5, record, {"head": NEXT, "findings": FINDINGS}, "now")["acs"],
                         record["acs"], "no table written: the earlier one stays")
        with self.assertRaises(ValueError):
            selfreview.merge(API, 5, record, dict(fixed, findings=[]), "now")   # AC 3 still missed, its finding gone

    def test_a_pass_under_a_ticket_change_reads_the_ticket_again_and_its_end_clears_the_mark(self):
        was = {"at": "2026-10-19T09:00:00Z", "keys": {"ABC-7": {"text": "a", "comments": "b", "count": 1,
                                                                "parent": None}}}
        record = dict(selfreview.merge(API, 5, None, draft(ticket="ABC-7", ticketRead=was), "2026-10-19T09:00:00Z"),
                      ticketChanged={"say": "ABC-7 edited", "at": "2026-10-19T10:00:00Z", "queued": True})
        self.assertEqual(record[myprs.TICKET_READ], was, "the print the pass took")
        self.assertEqual(myprs.criteria_lines(("ABC-7", "branch"), record, again=True)[0][:14], "ticket's text:",
                         "the start of a pass under the change fetches the ticket again")
        now = dict(was, at="2026-10-19T10:05:00Z")
        rows = [{"ac": "1", "says": "Retries five times", "verdict": "met"}]
        again = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "ticket": "ABC-7", "acs": rows,
                                                  "acs_from": "Acceptance criteria", myprs.TICKET_READ: now,
                                                  myprs.TICKET_REREAD: True}, "2026-10-19T10:10:00Z")
        self.assertNotIn(myprs.TICKET_CHANGED, again, "up to date with the ticket again")
        self.assertEqual(again[myprs.TICKET_READ], now)
        self.assertEqual([(row["ac"], row["says"]) for row in again["acs"]], [("1", "Retries five times")],
                         "the table made again from the new text")
        kept = selfreview.merge(API, 5, record, {"head": NEXT, "findings": FINDINGS[:2], "ticket": "ABC-7"}, "now")
        self.assertEqual((kept[myprs.TICKET_READ], kept[myprs.TICKET_CHANGED]["say"]), (was, "ABC-7 edited"),
                         "a pass that took no print: the earlier one and its mark stay")

    def test_a_table_of_another_ticket_starts_again(self):
        record = selfreview.merge(API, 5, None, draft(ticket="ABC-7"), "2026-10-06T10:00:00Z")
        other = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "ticket": "ABC-8",
                                                  "acs": [{"ac": "1", "says": "Exports a CSV", "verdict": "met"}]}, "now")
        self.assertEqual([(row["ac"], row["says"]) for row in other["acs"]], [("1", "Exports a CSV")])
        none = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "noTicket": True}, "now")
        self.assertNotIn("acs", none, "no ticket named any more: no table, and nothing refused for its rows")

    def test_a_pass_on_the_title_and_description_keeps_the_table(self):
        record = selfreview.merge(API, 5, None, draft(), "2026-10-06T10:00:00Z")
        text = selfreview.merge(API, 5, record, {"head": HEAD, "findings": [], "fixed": ["f3"],
                                                 "acs": [{"ac": "1", "verdict": "missed"}]},
                                "2026-10-06T11:00:00Z", text_only=True)
        self.assertEqual(text["acs"], record["acs"])
        self.assertEqual([item["id"] for item in text["findings"]], ["f1", "f2"], "the code's, kept as they are")

    def test_the_record_names_the_criteria_as_the_ticket_does(self):
        """Item: "The card calls the ticket's criteria what the ticket calls them, and says when it has none": the
        heading as the ticket writes it, the ticket they are in (its parent's here), and no numbers of its own."""
        record = selfreview.merge(API, 5, None, draft(ticket="ABC-7", acs_from="Definition of done", acs_key="ABC-1",
                                                      acs_numbered=False), "now")
        self.assertEqual({key: record.get(key) for key in ("acs_from", "acs_key", "acs_numbered", "noCriteria")},
                         {"acs_from": "Definition of done", "acs_key": "ABC-1", "acs_numbered": False, "noCriteria": None})
        self.assertEqual(len(record["acs"]), 4)
        before = selfreview.merge(API, 5, None, draft(ticket="ABC-7"), "now")
        self.assertNotIn("acs_from", before, "a pass that names no heading: the card shows it as a review from before")

    def test_a_ticket_with_no_criteria_is_recorded_as_none_and_self_end_accepts_it(self):
        state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, state, True)
        config = {"state_dir": state, "reference_repos": [], "repos": [API]}
        os.makedirs(selfreview.folder(config, "api"))
        prwatch.write_json(selfreview.start_path(config, "api", 5), {"head": HEAD, "ticket": "ABC-9"})
        prwatch.write_json(selfreview.draft_path(config, "api", 5),
                           {"head": HEAD, "summary": "No problem found.", "findings": [], "acs": [], "acs_from": ""})
        with mock.patch.object(threadsays, "reviewed"):      # the record alone: nothing goes to your session here
            code, said = selfreview.end(config, API, 5)
        self.assertEqual(code, 0, said)
        record = selfreview.read(config, "api", 5)
        self.assertEqual({key: record.get(key) for key in ("ticket", "acs", "acs_from", "acs_key", "noCriteria")},
                         {"ticket": "ABC-9", "acs": None, "acs_from": "", "acs_key": "ABC-9", "noCriteria": True})
        with self.assertRaises(ValueError) as refused:
            selfreview.merge(API, 5, None, draft(ticket="ABC-9", acs_from=""), "now")
        self.assertEqual(str(refused.exception), '"acs" written for a ticket with no criteria: write their heading in '
                                                 '"acs_from", or leave "acs" empty')

    def test_a_recheck_keeps_where_the_criteria_came_from_unless_the_ticket_changed(self):
        named = dict(ticket="ABC-7", acs_from="Acceptance criteria", acs_key="ABC-7", acs_numbered=True)
        record = selfreview.merge(API, 5, None, draft(**named), "2026-10-06T10:00:00Z")
        recheck = {"head": NEXT, "ticket": "ABC-7", "findings": [{"file": "src/retry.py", "line": 30, "earlier": "f2",
                                                                  "problem": "No log line for a retry."}],
                   "fixed": ["f1"], "acs": [{"ac": "2", "says": "Drops a message older than max_age", "verdict": "met"}]}
        again = selfreview.merge(API, 5, record, recheck, "2026-10-06T11:00:00Z")
        self.assertEqual({key: again.get(key) for key in named}, named)
        other = selfreview.merge(API, 5, record, {"head": NEXT, "ticket": "ABC-8", "findings": []}, "now")
        self.assertFalse({"acs_from", "acs_key", "acs_numbered"} & set(other), "another ticket: none of them kept")
        none = selfreview.merge(API, 5, None, {"head": HEAD, "ticket": "ABC-7", "findings": [], "acs": [],
                                               "acs_from": ""}, "now")
        kept = selfreview.merge(API, 5, none, {"head": NEXT, "ticket": "ABC-7", "findings": []}, "now")
        self.assertEqual((kept.get("noCriteria"), kept.get("acs_from"), kept.get("acs")), (True, "", None))
        for heading in ("Definition of done", ""):
            guessed = selfreview.merge(API, 5, record, dict(recheck, acs_from=heading), "now")
            self.assertEqual(({key: guessed.get(key) for key in named}, len(guessed["acs"])), (named, 4),
                             "a recheck reads no ticket: it never renames them, nor wipes the table")
        full = {"head": NEXT, "ticket": "ABC-7", "findings": [], "acs": [], "acs_from": "", selfrecheck.KEY: "full"}
        gone = selfreview.merge(API, 5, record, full, "now")
        self.assertEqual((gone.get("noCriteria"), gone.get("acs")), (True, None),
                         "a full review read the ticket: no criteria now, the earlier rows go, nothing refused")
        rows = [{"ac": "1", "says": "Exports a CSV", "verdict": "met"}]
        with self.assertRaises(ValueError):
            selfreview.merge(API, 5, none, dict(full, acs=rows, acs_from=None), "now")   # rows with no heading
        found = selfreview.merge(API, 5, none, {"head": NEXT, "ticket": "ABC-7", "findings": [], "acs": rows,
                                                "acs_from": "Requirements"}, "now")
        self.assertEqual((found.get("noCriteria"), found["acs_from"], len(found["acs"])), (None, "Requirements", 1),
                         "rows written with their heading over none: the ticket has them now")

    def test_a_row_that_is_not_one_is_refused(self):
        for row in ({"says": "no number", "verdict": "met"}, {"ac": "1", "verdict": "done"}, "AC 1 met"):
            with self.subTest(row=row), self.assertRaises(ValueError) as refused:
                selfreview.merge(API, 5, None, draft(acs=[row]), "now")
            self.assertEqual(str(refused.exception),
                             'each row of "acs" needs "ac" and a "verdict": met, partly, missed or out of scope')
        with self.assertRaises(ValueError):
            selfreview.merge(API, 5, None, draft(acs={"1": "met"}), "now")

    def test_self_end_refuses_a_missed_criterion_with_no_finding_and_records_nothing(self):
        state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, state, True)
        config = {"state_dir": state}
        os.makedirs(selfreview.folder(config, "api"))
        prwatch.write_json(selfreview.start_path(config, "api", 5), {"head": HEAD})
        prwatch.write_json(selfreview.draft_path(config, "api", 5), draft(findings=[]))
        code, said = selfreview.end(config, API, 5)
        self.assertEqual(code, 1)
        self.assertIn('AC 2 is partly: add a finding about the code with "ac": "2"', said)
        self.assertIsNone(selfreview.read(config, "api", 5))
        self.assertTrue(os.path.exists(selfreview.draft_path(config, "api", 5)), "kept, to fix and end again")

    def test_a_rebase_that_changes_no_patch_moves_the_criteria_with_the_findings(self):
        record = selfreview.merge(API, 5, None, draft(), "2026-10-06T10:00:00Z")
        selfcarry.move(API, record, NEXT, lambda item: item["line"] + 2, {"from": HEAD})
        self.assertEqual((record["acs"][0]["line"], record["acs"][0]["link"]),
                         (42, f"https://github.com/acme/api/blob/{NEXT}/src/retry.py#L42"))
        self.assertNotIn("link", record["acs"][1], "a row with no place has no link")


class Tools(unittest.TestCase):

    def test_the_pass_may_print_the_ticket_but_never_write_it_into_a_file(self):
        with mock.patch.dict(os.environ, {"HOME": "/Users/me x"}):
            rules = selftools.allowed_tools({"state_dir": "/s"}, "api", background.spelled, "/x/bin")
            denied = selftools.denied_tools(background.spelled)
        allowed = lambda command: permrules.matches(command, rules)   # noqa: E731
        refused = lambda command: permrules.matches(command, denied)   # noqa: E731
        for start in ("~/.claude/skills/jira-ticket/jira-fetch.sh", "'/Users/me x/.claude/skills/jira-ticket/jira-fetch.sh'",
                      '"/Users/me x/.claude/skills/jira-ticket/jira-fetch.sh"'):
            with self.subTest(start=start):
                self.assertTrue(allowed(f"{start} ABC-7") and not refused(f"{start} ABC-7"), "it prints the ticket")
                self.assertTrue(refused(f"{start} ABC-7 /tmp/ticket.xml"), "a second argument writes a file")
        for command in ("~/.claude/skills/jira-ticket/jira-sync.sh ABC-7", "~/.claude/skills/jira-ticket/jira-comment.py x ABC-7 f"):
            self.assertFalse(allowed(command), command)


class Skill(unittest.TestCase):

    def test_waiting_for_another_service_is_a_heads_up_and_do_not_merge_only_for_what_the_merge_breaks(self):
        """The maintainer: "not a hard blocker, just an inter service communication hiccup"."""
        with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md")) as source:
            skill = " ".join(source.read().split())
        private = skill[skill.index("## Private mode"):skill.index("## The review advises")]
        self.assertIn('**Another service is a heads-up, never "Do not merge".**', private)
        self.assertIn("say it once as a heads-up in the summary", private)
        self.assertIn('Never as a finding (an open finding holds Merge), never as "Do not merge" or "merge after": the '
                      "merge breaks nothing here", private)
        self.assertIn('"Do not merge" stays for what the merge itself breaks: the build, data, a contract.', private)


if __name__ == "__main__":
    unittest.main()
