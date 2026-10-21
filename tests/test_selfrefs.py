"""A reference repo change after the private review makes the PR not ready when it touches files the review read, and a
short pass checks it (bin/selfrefs.py, bin/myprs/refschange.py, bin/refs/): the review keeps which reference-repo files
it read, each check fetches those repos, and a change to a read file marks the review out of date; the next check
queues one short pass that only asks whether that change contradicts the PR (bin/selfnews.py). The maintainer,
2026-10-19: ready is "the latest status quo, architecture + ticket + slack + jira corrections". On the test kit, with
local bare "remotes" for the reference repos. Seconds."""
import io
import json
import os
import sys
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
from myprs import api as myprs  # noqa: E402
from refs import api as refs  # noqa: E402
from refs import reads  # noqa: E402
import mineevent  # noqa: E402
import passfound  # noqa: E402
import prwatch  # noqa: E402
import selfnews  # noqa: E402
import selfrecheck  # noqa: E402
import selfrefs  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
from kit import Kit  # noqa: E402
from sandbox import Sandbox  # noqa: E402

HEAD, TEXT = "1990000aaaa", "texthash0001"
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
ADR = "docs/adr/0001-use-events.md"
OTHER = "docs/adr/0002-one-schema-repo.md"
SESSION = "pr-watch-api-5"


class Base(unittest.TestCase):
    """A reviewed PR of yours that read an ADR of the architecture repo, and the repos fetched."""

    def setUp(self):
        self.box = box = Sandbox(config=False, seed=False)
        self.addCleanup(box.close)
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        arch = box.reference_repo("architecture", {ADR: "# Use events\nStatus: proposed\n", OTHER: "# One repo\n"})
        platform = box.reference_repo("platform", {"schemas/account.json": "{}\n"})
        self.config = {"state_dir": self.kit.state_dir, "repos": [API], "reference_repos": [arch, platform]}
        patch = mock.patch.dict(os.environ, {"PR_WATCH_LOCAL_REMOTES_ONLY": "1"})
        patch.start()
        self.addCleanup(patch.stop)
        self.first = {record["name"]: record["sha"] for record in refs.sync(self.kit, self.config)}
        with open(os.path.join(self.kit.state_dir, "dashboard-cards.json"), "w") as cards:
            json.dump({"fetchedAt": None, "repos": {"api": {"mine": [{"number": 5, "head": HEAD}]}}}, cards)
        self.reviewed()

    def reviewed(self, number=5, read=True):
        """A record of PR `number` reviewed at HEAD, with the architecture's ADR it read at the first commit."""
        record = {"repo": "api", "pr": number, "head": HEAD, "text": TEXT, "findings": [], "acs": [
            {"ac": "1", "verdict": "met", "says": "Retries"}], "summary": "Looks right.", "fullHead": HEAD}
        if read:
            record[myprs.REFS_READ] = {"architecture": {ADR: self.first["architecture"]}}
        path = selfreview.record_path(self.config, "api", number)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            json.dump(record, out)

    def record(self):
        return selfreview.read(self.config, "api", 5)

    def news(self):
        return selfnews.news(self.config, API, 5, HEAD, TEXT)

    def push(self, files, name="architecture"):
        return self.box.push_to(name, files)


class Check(Base):
    """The check marks, the next check queues."""

    def test_a_change_to_a_read_file_marks_the_pr_not_ready_and_queues_one_short_pass(self):
        self.assertTrue(selfreview.up_to_date(self.record(), HEAD, TEXT), "reviewed as it is")
        self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)
        self.assertEqual(myprs.refs_words(self.record()), "architecture changed")
        self.assertFalse(selfreview.up_to_date(self.record(), HEAD, TEXT), "not ready: its review is out of date")
        self.assertIn("api PR 5: architecture changed since its private review: a short pass goes in line at the "
                      "next check", self.kit.lines[-1])
        self.assertEqual(selfnews.unseen(self.config, "api", 5, HEAD), "refs", "Starts by itself")
        self.assertEqual(self.news(), "refs")
        self.assertIsNone(self.news(), "one short pass per change")
        selfrefs.check(self.kit, self.config)
        self.assertIsNone(self.news(), "the same change seen again: no second pass")
        self.assertIsNone(selfnews.unseen(self.config, "api", 5, HEAD), "queued")

    def test_a_change_to_another_file_queues_none(self):
        self.push({OTHER: "# One repo, changed\n"})
        self.push({"schemas/account.json": "{\"id\": 1}\n"}, "platform")      # a repo it read nothing of
        selfrefs.check(self.kit, self.config)
        self.assertFalse(myprs.refs_marked(self.record()))
        self.assertIsNone(self.news())
        self.assertTrue(selfreview.up_to_date(self.record(), HEAD, TEXT))

    def test_no_reference_repos_record_check_and_say_nothing(self):
        config = dict(self.config, reference_repos=[])
        self.kit.settings_now.update(config)
        with mock.patch.object(selfrefs.subprocess, "Popen") as launched:
            selfrefs.register(self.kit)
            self.kit.fire("check", config, self.kit.state_dir, self.kit.clock.stamp())
            self.assertFalse(launched.called, "no reference repos: no process")
            other = Kit()                                   # and with some, the check starts one, detached
            self.addCleanup(other.close)
            selfrefs.register(other)
            other.fire("check", self.config, other.state_dir, other.clock.stamp())
            self.assertEqual(launched.call_count, 1)
        before = self.record()
        selfrefs.check(self.kit, config)
        self.assertEqual(self.record(), before)
        self.assertEqual(self.kit.reported, [])
        with self.assertRaises(RuntimeError):                # nothing to read, so nothing noted
            reads.reading(self.kit, config, "architecture")
        merged = selfreview.merge(API, 5, {}, {"head": HEAD, "findings": []}, "2026-10-19T12:00:00Z", False,
                                  refs.reads_of(config, SESSION))
        self.assertNotIn(myprs.REFS_READ, merged, "a review that read no reference repo keeps no reads")
        self.assertIsNone(myprs.changed_words(self.record()))

    def test_a_pr_with_no_reads_fetches_nothing(self):
        self.reviewed(read=False)
        mark = os.path.join(self.kit.state_dir, "refs.json")
        os.remove(mark)
        selfrefs.check(self.kit, self.config)
        self.assertFalse(os.path.exists(mark), "no fetch for a PR that read none")

    def test_changed_back_unmarks(self):
        self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)
        self.assertTrue(myprs.refs_marked(self.record()))
        self.push({ADR: "# Use events\nStatus: proposed\n"})                      # as the review read it
        selfrefs.check(self.kit, self.config)
        self.assertFalse(myprs.refs_marked(self.record()))
        self.assertIsNone(self.news())

    def test_a_force_pushed_main_is_checked_again_never_missed(self):
        self.reviewed()
        record = self.record()
        record[myprs.REFS_READ]["architecture"][ADR] = "0123456789abcdef0123456789abcdef01234567"   # no longer there
        prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        selfrefs.check(self.kit, self.config)
        self.assertEqual(myprs.refs_words(self.record()), "architecture changed")

    def test_a_second_change_before_the_pass_moves_the_mark_to_the_newest_commit(self):
        self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)
        self.assertEqual(self.news(), "refs")
        newest = self.push({ADR: "# Use events\nStatus: superseded\n"})
        selfrefs.check(self.kit, self.config)
        mark = self.record()[myprs.REFS_CHANGED]
        self.assertEqual(mark["repos"], {"architecture": newest}, "a pass that ends there has checked all of it")
        self.assertTrue(mark["queued"], "still the one short pass in line")
        self.assertIsNone(self.news())

    def test_the_cards_words_join_the_ticket_and_the_reference_repos(self):
        self.assertIsNone(myprs.changed_words(self.record()))
        self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)
        record = dict(self.record(), ticketChanged={"say": "API-4816 edited"})
        self.assertEqual(myprs.changed_words(record), "API-4816 edited, architecture changed")

    def test_a_short_pass_that_ended_unread_goes_in_line_again(self):
        self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)
        self.assertEqual(self.news(), "refs")
        record = self.record()                            # its pass ended with no reads: the mark stays
        record["reviewedAt"] = "2026-10-19T11:00:00Z"
        prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        selfrefs.check(self.kit, self.config)
        self.assertEqual(myprs.refs_words(self.record()), "architecture changed")
        self.assertEqual([self.news(), self.news()], ["refs", None], "one more short pass")

    def test_the_short_pass_goes_in_line_with_no_wait_for_pushes(self):
        self.assertEqual(mineevent.EVENTS["refs"][1], "short pass on the change")
        queued = []
        with mock.patch.object(mineevent.background, "active", return_value=(True, "")), \
                mock.patch.object(mineevent.minereview, "on", return_value=True), \
                mock.patch.object(mineevent.localreview, "news", return_value="refs"), \
                mock.patch.object(mineevent.background, "listing", return_value={"queue": {}, "sessions": {}}), \
                mock.patch.object(mineevent.prwatch, "review_decision", return_value=(True, "")), \
                mock.patch.object(mineevent.prwatch, "count_auto"), \
                mock.patch.object(mineevent.background, "queue", lambda *a, **kw: queued.append(kw) or []):
            said = mineevent.seen(self.config, API, 5, HEAD, 9, TEXT)
        self.assertEqual(queued[0]["pushed"], False)
        self.assertIn("reference repo changed since its private review: short pass on the change queued", said[0][0])


class Pass(Base):
    """The short pass the mark queued: it reads only the change, and keeps the findings and the criteria."""

    def setUp(self):
        super().setUp()
        record = self.record()
        record["text"] = selfreview.text_hash(self.pr())
        record["findings"] = [{"id": "f1", "file": "A.java", "line": 3, "problem": "Retry never stops.", "fix": "Stop.",
                               "since": "new", "mark": "", "link": "https://github.com/acme/api/pull/5"}]
        prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        self.second = self.push({ADR: "# Use events\nStatus: accepted\n"})
        selfrefs.check(self.kit, self.config)

    def pr(self, head=HEAD + "0" * 29, title="Retry the upload"):
        return {"number": 5, "title": title, "body": "Bounds the retry.", "state": "OPEN",
                "author": {"login": "me"}, "headRefOid": head, "headRefName": "retry-upload",
                "baseRefName": "main", "additions": 9, "deletions": 1, "changedFiles": 1,
                "url": "https://github.com/acme/api/pull/5"}

    def started(self, pr=None):
        pr = pr or self.pr()
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=pr), \
                mock.patch.object(selfrecheck, "compare") as compared, redirect_stdout(out):
            self.assertEqual(selfstart.start_info(self.config, API, 5, recheck=True), 0, out.getvalue())
        with open(selfreview.start_path(self.config, "api", 5)) as begun:
            return out.getvalue(), json.load(begun), compared

    def test_the_short_pass_reads_only_the_change_and_keeps_findings_and_criteria(self):
        said, begun, compared = self.started()
        self.assertFalse(compared.called, "a short pass measures no compare")
        line = [one for one in said.splitlines() if one.startswith("pass: a short pass")]
        self.assertEqual(len(line), 1, said)
        self.assertIn("only architecture changed", line[0])
        self.assertIn(f"refs.py diff architecture {self.first['architecture']} -- {ADR}", line[0])
        self.assertIn("does it contradict this PR", line[0])
        self.assertEqual(begun[myprs.REFS_TO], {"architecture": self.second})
        self.assertTrue(begun[myprs.REFS_ONLY])
        # the session reads the diff, and notes the file at the new commit
        with mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": SESSION}):
            reads.noted(self.config, "architecture", self.second, [ADR])
        draft = selfreview.draft_path(self.config, "api", 5)
        with open(draft, "w") as out:
            json.dump({"summary": "Changed", "acs": [{"ac": "1", "verdict": "missed", "says": "x"}], "findings": [
                {"file": "B.java", "line": 9, "problem": "The ADR now says accepted, so the retry must be an event.",
                 "fix": "Publish an event."}]}, out)
        code, message = selfreview.end(self.config, API, 5)
        self.assertEqual(code, 0, message)
        record = self.record()
        self.assertEqual([(item["id"], item["since"]) for item in record["findings"]],
                         [("f1", "earlier"), ("f2", "new")], "the earlier finding stays, the new one is added")
        self.assertEqual(record["acs"], [{"ac": "1", "verdict": "met", "says": "Retries"}], "the criteria stay")
        self.assertEqual(record["summary"], "Looks right.")
        self.assertFalse(myprs.refs_marked(record), "the mark is gone")
        self.assertEqual(record[myprs.REFS_READ], {"architecture": {ADR: self.second}}, "the file at the new commit")
        self.assertEqual(refs.reads_of(self.config, SESSION), {}, "its reads are gone with the pass")

    def test_the_short_pass_names_only_the_read_files_that_changed(self):
        record = self.record()
        record[myprs.REFS_READ] = {"architecture": {ADR: self.first["architecture"], OTHER: self.first["architecture"]}}
        prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        said, _, _ = self.started()
        line = [one for one in said.splitlines() if one.startswith("pass: a short pass")][0]
        self.assertIn(f"-- {ADR}", line)
        self.assertNotIn(OTHER, line, "a read file with no diff is not the change")

    def test_an_edit_of_the_title_since_is_not_swallowed_by_the_short_pass(self):
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=self.pr(title="Retry the upload, bounded")), \
                mock.patch.object(selfrecheck, "decide", return_value=("recheck", ["pass: a recheck since 1990000"])) \
                as decided, redirect_stdout(out):
            self.assertEqual(selfstart.start_info(self.config, API, 5, recheck=True), 0, out.getvalue())
        self.assertTrue(decided.called, "the pass reads the edit too")
        self.assertNotIn("a short pass", out.getvalue())
        self.assertIn("refs.py diff architecture", out.getvalue(), "and checks the change as one more ask")

    def test_a_short_pass_counts_no_miss_of_the_code_pass_before_it(self):
        record = dict(self.record(), **{myprs.REFS_ONLY: True}, reviewedAt="2026-10-19T12:00:00Z")
        prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        with mock.patch.object(passfound.reviews, "pass_found") as counted:
            passfound.record(self.config, {"repo": "api", "pr": 5, "startedAt": "2026-10-19T11:00:00Z"})
        self.assertFalse(counted.called)

    def test_a_pass_that_reads_the_pr_anyway_also_checks_the_change(self):
        pr = self.pr("2000000bbbb" + "0" * 29)            # pushed since: a normal recheck, the change as one more ask
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=pr), \
                mock.patch.object(selfrecheck, "decide", return_value=("recheck", ["pass: a recheck since 1990000"])), \
                redirect_stdout(out):
            self.assertEqual(selfstart.start_info(self.config, API, 5, recheck=True), 0, out.getvalue())
        lines = out.getvalue().splitlines()
        self.assertIn("pass: a recheck since 1990000", lines)
        self.assertEqual(sum("refs.py diff architecture" in one for one in lines), 1, "the change, as one more ask")
        self.assertFalse([one for one in lines if one.startswith("pass: a short pass")])
        with open(selfreview.start_path(self.config, "api", 5)) as begun:
            self.assertNotIn(myprs.REFS_ONLY, json.load(begun))


if __name__ == "__main__":
    unittest.main()
