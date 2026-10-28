"""A push the review answering your session reads counts as that head's review (bin/threadread.py): the review records
its reading of a pushed head as that head's private review, in files of its own, and the private review queued for
that head leaves the queue. No sandbox: a temporary state folder, gh's answer given, the clock given, its window's
tmux answers given."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import tmux  # noqa: E402
import background  # noqa: E402
import newerreview  # noqa: E402
import prwatch  # noqa: E402
import readsnow  # noqa: E402
from reviews import api as reviews  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import selfstart  # noqa: E402
import threadread  # noqa: E402
import threadreview  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 5, 14, 0, tzinfo=timezone.utc)
OLD, NEW = "a" * 40, "b" * 40
PR = {"number": 199, "title": "Retry the upload", "body": "Bounds the retry.", "state": "OPEN", "author": {"login": "me"},
      "headRefOid": NEW, "headRefName": "feature/retry", "baseRefName": "main", "additions": 9, "deletions": 1,
      "changedFiles": 2, "url": "https://github.com/acme/api/pull/199"}
WINDOW, SESSION = "review-api-199-2", "s-review"   # the review's window, answering your session
READ_IN = threadread.READ_IN
FINDINGS = [{"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "with connect() as db:"}]


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [self.repo], "session_list": True, "title": "PR Watch"}
        os.makedirs(selfreview.folder(self.config, "api"))
        os.makedirs(background.home(self.config))
        self.at(T0)
        self.write_pass(OLD, FINDINGS)                    # the first private review
        prwatch.write_json(background.home(self.config, "reopened.json"), {WINDOW: {
            "repo": "api", "pr": 199, "session": SESSION, "private": True, "thread": True}})
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "pushed: please read it",
                   T0)
        self.alive = True                                 # its window runs
        for patch in (mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": WINDOW}),
                      mock.patch.object(tmux, "alive", side_effect=lambda name: self.alive and name == WINDOW)):
            patch.start()
            self.addCleanup(patch.stop)

    def at(self, moment):
        patch = mock.patch.dict(os.environ, {"PR_WATCH_NOW": moment.strftime(prwatch.STAMP)})
        patch.start()
        self.addCleanup(patch.stop)

    def write_pass(self, head, findings, fixed=()):
        """A private review's own start and findings files, then its self-end."""
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": head, "text": selfreview.text_hash(PR), "branch": "feature/retry", "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": head, "summary": "one line", "findings": findings, "fixed": list(fixed)})
        code, said = selfreview.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, said)

    def start(self, pr=None):
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=dict(pr or PR)), redirect_stdout(out):
            code = threadread.start(self.config, self.repo, 199)
        return code, out.getvalue()

    def draft(self, findings, fixed):
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD),
                           {"head": NEW, "summary": "the push", "findings": findings, "fixed": fixed})

    def queued(self, head=NEW, **more):
        """A private review queued for `head`, as the watcher queues a push of yours."""
        path = background.home(self.config, "queue.json")
        entries = background.load(path, [])
        entries.append(dict({"repo": "api", "pr": 199, "private": True, "pushed": True, "why": "auto", "head": head,
                             "text": selfreview.text_hash(PR), "lines": 10, "at": T0.strftime(prwatch.STAMP)}, **more))
        prwatch.write_json(path, entries)

    def queue(self):
        return background.load(background.home(self.config, "queue.json"), [])

    def record(self):
        return selfreview.read(self.config, "api", 199)

    def actions(self):
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            return log.read()


class RecordsThePushItReads(Base):

    def test_the_reading_is_that_heads_review_and_its_queued_pass_leaves_the_queue(self):
        self.queued()
        self.queued(head="c" * 40)                        # a newer push: still to be reviewed
        code, said = self.start()
        self.assertEqual(code, 0, said)
        self.assertIn(f"git diff {OLD[:7]}..{NEW[:7]}", said)
        self.assertIn(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD), said)
        self.assertIn('"earlier" (the id of the earlier finding it is', said, "how to write the file")
        self.assertIn("threadread.py end api 199", said)
        self.draft([dict(FINDINGS[1], earlier="f2"), {"file": "src/retry.py", "line": 44, "problem": "The bound is "
                    "off by one.", "fix": "range(3)"}], ["f1"])
        code, said = threadread.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, said)
        record = self.record()
        self.assertEqual((record["head"], record["previousHead"], record["readIn"]), (NEW, OLD, READ_IN))
        self.assertEqual([(item["id"], item["since"]) for item in record["findings"]], [("f2", "earlier"), ("f3", "new")])
        self.assertEqual([item["id"] for item in record["fixed"]], ["f1"])
        self.assertEqual([entry["head"] for entry in self.queue()], ["c" * 40], "only the pass for that head leaves")
        self.assertIn(f"api PR 199: private review not started: already read by the {READ_IN} at {NEW[:7]}",
                      self.actions())
        self.assertIn(f"api PR 199: {READ_IN} at {NEW[:7]}: 2 findings (1 new, 1 fixed)", self.actions())
        self.assertFalse(os.path.exists(selfreview.start_path(self.config, "api", 199, readsnow.THREAD)))
        self.assertFalse(os.path.exists(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)))

    def test_it_reads_the_push_and_never_fetches_the_ticket(self):
        """The first private review fetches the ticket (bin/myprs/); the reading of a push reads only what the
        push changed: no fetch line, also for a PR with a ticket and no table yet."""
        code, said = self.start(dict(PR, title="ABC-7: Retry the upload"))
        self.assertEqual(code, 0, said)
        self.assertIn("ticket: ABC-7 (named in the title)", said)
        self.assertNotIn("jira-fetch.sh", said)
        self.assertEqual(background.load(selfreview.start_path(self.config, "api", 199, readsnow.THREAD), {})["ticket"],
                         "ABC-7")

    def test_its_files_are_its_own_a_private_reviews_draft_stays(self):
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199), {"head": NEW, "findings": []})
        self.assertEqual(self.start()[0], 0)
        self.assertTrue(os.path.exists(selfreview.draft_path(self.config, "api", 199)), "the pass's draft is not touched")
        self.assertEqual(background.load(selfreview.start_path(self.config, "api", 199, readsnow.THREAD), {})["head"], NEW)
        self.assertFalse(os.path.exists(selfreview.start_path(self.config, "api", 199)), "no private pass began")

    def test_while_it_reads_its_head_is_not_shown_and_no_private_review_of_the_pr_starts(self):
        self.queued()
        entry = self.queue()[0]
        self.assertTrue(background.shown(self.config, entry, {}, {}, {"api": self.repo}))
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(readsnow.reads_now(self.config, "api", 199, {}, {}), (NEW, selfreview.text_hash(PR)))
        self.assertFalse(background.shown(self.config, entry, {}, {}, {"api": self.repo}), "the running review reads it")
        self.assertIn("api#199", background.slots(self.config, {})[2], "no private review of the PR starts meanwhile")
        self.assertEqual(readsnow.of_pass(self.config, {"repo": "api", "pr": 199, "private": True,
                                                        "passEndedAt": "x"}), (None, None),
                         "a stopped pass never takes the reading's head off with it")

    def test_ended_with_nothing_recorded_the_queued_pass_shows_and_starts_again(self):
        self.queued()
        self.assertEqual(self.start()[0], 0)
        code, said = threadread.end(self.config, self.repo, 199, none=True)
        self.assertEqual(code, 0, said)
        self.assertEqual(self.record()["head"], OLD)
        self.assertEqual(len(self.queue()), 1)
        self.assertTrue(background.shown(self.config, self.queue()[0], {}, {}, {"api": self.repo}))
        self.assertNotIn("api#199", background.slots(self.config, {})[2])

    def test_its_reading_lasts_a_passs_time_limit_and_only_while_its_session_runs_in_its_window(self):
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(readsnow.thread_reads(self.config, "api", 199)[0], NEW)
        self.assertEqual(readsnow.thread_busy(self.config), {"api#199"})
        self.assertIsNone(readsnow.thread_reads(self.config, "api", 199, T0 + timedelta(minutes=30))[0])
        prwatch.write_json(background.home(self.config, "reopened.json"), {WINDOW: {
            "repo": "api", "pr": 199, "session": "s-newer", "private": True}})   # another session in that window
        self.assertIsNone(readsnow.thread_reads(self.config, "api", 199)[0])

    def test_a_queued_pass_from_before_heads_were_kept_leaves_and_one_for_another_text_stays(self):
        prwatch.write_json(background.home(self.config, "queue.json"),   # an entry from before heads were kept
                           [{"repo": "api", "pr": 199, "private": True, "why": "auto", "lines": 10}])
        self.queued(text="edited", textOnly=True)        # an edit of the description after the push: still to read
        self.assertEqual(self.start()[0], 0)
        self.draft([], ["f1", "f2"])
        self.assertEqual(threadread.end(self.config, self.repo, 199)[0], 0)
        self.assertEqual([entry.get("text") for entry in self.queue()], ["edited"])

    def test_a_session_whose_window_ended_reads_nothing_any_more(self):
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(readsnow.thread_reads(self.config, "api", 199)[0], NEW)
        self.alive = False
        self.assertIsNone(readsnow.thread_reads(self.config, "api", 199)[0], "the queued review may start")

    def test_a_push_of_work_read_before_it_moves_the_review_first_and_the_reading_is_of_the_text(self):
        def landed(config, repo, number, head, record, fetch=False):   # localreview.landed(): the record moves to the push
            moved = dict(record, head=NEW, text="before the edit")
            prwatch.write_json(selfreview.record_path(config, "api", 199), moved)
            return moved
        with mock.patch.object(selfstart.localreview, "record_at", landed):
            code, said = self.start()
        self.assertEqual(code, 0, said)
        self.assertIn(f"they changed since the review of {NEW[:7]}, the code did not", said)
        self.draft([dict(FINDINGS[1], earlier="f2")], ["f1"])
        code, said = threadread.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, said)
        self.assertEqual((self.record()["head"], self.record()["text"]), (NEW, selfreview.text_hash(PR)))


class Refuses(Base):

    def test_no_reading_outside_a_review_window(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": ""}):
            code, said = self.start()
        self.assertEqual(code, 3)
        self.assertIn("only by the review answering your session, in its window", said)

    def test_no_reading_while_a_private_review_of_the_pr_runs(self):
        prwatch.write_json(background.home(self.config, "sessions.json"), {background.session_name("api", 199): {
            "repo": "api", "pr": 199, "private": True, "session": "s1", "head": NEW}})
        code, said = self.start()
        self.assertEqual(code, 3)
        self.assertIn("a private review of api PR 199 runs now", said)
        self.assertFalse(os.path.exists(selfreview.start_path(self.config, "api", 199, readsnow.THREAD)))

    def test_nothing_recorded_while_a_private_review_of_the_pr_runs(self):
        self.assertEqual(self.start()[0], 0)
        self.draft([], ["f1", "f2"])
        prwatch.write_json(background.home(self.config, "sessions.json"), {background.session_name("api", 199): {
            "repo": "api", "pr": 199, "private": True, "session": "s1", "head": NEW}})
        code, said = threadread.end(self.config, self.repo, 199)
        self.assertEqual(code, 3, said)
        self.assertIn("a private review of api PR 199 runs now", said)
        self.assertEqual(self.record()["head"], OLD)

    def test_review_now_on_the_head_it_reads_says_the_review_answering_your_session_reads_it(self):
        self.assertEqual(self.start()[0], 0)
        with mock.patch.object(background, "active", return_value=(True, "")), \
                mock.patch.object(prwatch, "gh", return_value=dict(PR)):
            ok, said, start = background.review_mine(dict(self.config, check_interval=60), self.repo, 199)
        self.assertEqual((ok, start), (False, False))
        self.assertIn(f"the review answering your session reads {NEW[:7]} now", said)
        self.assertEqual(self.queue(), [])

    def test_review_now_on_a_newer_push_queues_it_for_after_the_reading(self):
        self.assertEqual(self.start()[0], 0)
        with mock.patch.object(background, "active", return_value=(True, "")), \
                mock.patch.object(prwatch, "gh", return_value=dict(PR, headRefOid="c" * 40)):
            ok, said, start = background.review_mine(dict(self.config, check_interval=60), self.repo, 199)
        self.assertTrue(ok, said)
        self.assertEqual([entry.get("asked") for entry in self.queue()], [True])
        self.assertIn("api#199", background.slots(self.config, {})[2], "it starts once the reading ends")

    def test_a_private_review_that_starts_while_gh_answers_wins(self):
        def view(*args, **kwargs):                        # the queue starts a private review meanwhile
            prwatch.write_json(background.home(self.config, "sessions.json"), {background.session_name("api", 199): {
                "repo": "api", "pr": 199, "private": True, "session": "s1", "head": NEW}})
            return dict(PR)
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", side_effect=view), redirect_stdout(out):
            self.assertEqual(threadread.start(self.config, self.repo, 199), 3)
        self.assertIn("a private review of api PR 199 runs now", out.getvalue())
        self.assertFalse(os.path.exists(selfreview.start_path(self.config, "api", 199, readsnow.THREAD)))
        self.assertFalse(os.path.exists(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)))

    def test_no_reading_of_a_head_reviewed_already(self):
        code, said = self.start(dict(PR, headRefOid=OLD))
        self.assertEqual(code, 3)
        self.assertIn(f"is reviewed at {OLD[:7]} already", said)

    def test_a_review_moved_meanwhile_is_never_put_back(self):
        self.queued()
        self.assertEqual(self.start()[0], 0)
        self.draft([], ["f1", "f2"])
        self.assertTrue(selfcarry.carry(self.config, self.repo, 199, OLD, "d" * 40, "e" * 40, "main",
                                        lambda path, line: line))
        code, said = threadread.end(self.config, self.repo, 199)
        self.assertEqual(code, 3, said)
        self.assertIn("its review moved to ddddddd", said)
        self.assertEqual(self.record()["head"], "d" * 40)
        self.assertEqual(len(self.queue()), 1, "the queued pass stays")
        self.assertFalse(os.path.exists(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)))


class AReopenedWindowWritesWhatItReads(Base):
    """Errors record 09868bfc4b67 (2026-10-08): threadread.py start handed a reopened window a newer push and its
    findings file, then the hook refused that file because a review of the same push was queued (bin/newerreview.py).
    The two now agree: the window may write the findings file of the push it reads; all else from it stays refused."""

    def setUp(self):
        super().setUp()
        prwatch.write_json(background.home(self.config, "reopened.json"), {WINDOW: {   # opened for the older head
            "repo": "api", "pr": 199, "session": SESSION, "private": True, "thread": True, "head": OLD}})

    def hook(self, path, tool="Write"):
        """`background.py why` on an edit of `path` from the reopened window: (exit code, what it says)."""
        call = {"session_id": SESSION, "tool_name": tool, "tool_input": {"file_path": path, "content": "{}"}}
        said = io.StringIO()
        with mock.patch.object(sys, "argv", ["background.py", "why"]), \
                mock.patch.object(sys, "stdin", io.StringIO(json.dumps(call))), \
                mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": os.path.join(self.tmp, "config.json")}), \
                mock.patch.object(prwatch, "load", return_value=self.config), redirect_stderr(said):
            try:
                background.main()
            except SystemExit as stop:
                return stop.code, said.getvalue()
        return 0, said.getvalue()

    def test_its_findings_file_goes_through_while_that_heads_review_is_queued_and_its_record_takes_it_off(self):
        self.queued()                                     # the private review of the push it is handed
        draft = selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)
        code, said = self.start()
        self.assertEqual(code, 0, said)
        self.assertIn(draft, said)
        self.assertEqual(self.hook(draft), (0, ""), "the file threadread.py start told it to write")
        self.assertEqual(self.hook(draft, "Edit")[0], 0)
        for path in (selfreview.start_path(self.config, "api", 199, readsnow.THREAD),
                     selfreview.draft_path(self.config, "api", 199), selfreview.record_path(self.config, "api", 199),
                     os.path.join(self.tmp, "src", "retry.py")):
            with self.subTest(path=path):
                code, refused = self.hook(path)
                self.assertEqual(code, 2, "any other file stays refused")
                self.assertIn(f"A newer review of this PR ({NEW[:7]}) is queued since", refused)
                self.assertIn(f"This session is about {OLD[:7]}", refused)
        self.draft([dict(FINDINGS[1], earlier="f2")], ["f1"])
        code, said = threadread.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, said)
        self.assertEqual((self.record()["head"], self.record()["readIn"]), (NEW, READ_IN))
        self.assertEqual(self.queue(), [], "the queued pass for that head leaves the queue")

    def test_a_newer_push_queued_meanwhile_waits_for_the_reading_and_stays_in_the_queue(self):
        self.queued()
        self.assertEqual(self.start()[0], 0)
        self.queued(head="c" * 40)                        # pushed while it reads: no private review starts meanwhile
        self.assertEqual(self.hook(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD))[0], 0)
        self.draft([], ["f1", "f2"])
        self.assertEqual(threadread.end(self.config, self.repo, 199)[0], 0)
        self.assertEqual([entry["head"] for entry in self.queue()], ["c" * 40])

    def test_its_findings_file_is_refused_once_it_reads_nothing(self):
        self.queued()
        draft = selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)
        self.assertEqual(self.hook(draft)[0], 2, "before threadread.py start")
        self.assertEqual(self.start()[0], 0)
        started = selfreview.start_path(self.config, "api", 199, readsnow.THREAD)
        begun = background.load(started, {})
        prwatch.write_json(started, dict(begun, session="s-other"))   # another session's reading
        self.assertEqual(self.hook(draft)[0], 2)
        prwatch.write_json(started, begun)
        self.alive = False                                # its window ended: the queued review may start
        self.assertEqual(self.hook(draft)[0], 2)
        self.alive = True
        prwatch.write_json(background.home(self.config, "sessions.json"), {background.session_name("api", 199): {
            "repo": "api", "pr": 199, "private": True, "session": "s1", "head": NEW, "startedAt": "2026-10-05T14:01:00Z"}})
        code, refused = self.hook(draft)
        self.assertEqual(code, 2, "a private review runs")
        self.assertIn("is running since", refused)

    def test_start_hands_no_push_whose_findings_file_the_hook_refuses(self):
        newer = {"session": "s-newer", "repo": "api", "pr": 199, "head": "d" * 40,
                 "startedAt": "2026-10-05T13:40:00Z", "passEndedAt": "2026-10-05T13:50:00Z"}
        prwatch.write_json(background.home(self.config, "past.json"), {"api#199": [newer]})   # a review ran since
        code, said = self.start()
        self.assertEqual(code, 3, said)
        self.assertIn("refused: A newer review of this PR (ddddddd) ran at", said)
        self.assertIn("Close this terminal and reopen it", said)
        self.assertFalse(os.path.exists(selfreview.start_path(self.config, "api", 199, readsnow.THREAD)))
        self.assertFalse(os.path.exists(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)))

    def test_start_of_a_replaced_session_is_refused_before_any_gh_call(self):
        newer = {"session": "s-newer", "repo": "api", "pr": 199, "head": "d" * 40,
                 "startedAt": "2026-10-05T13:40:00Z", "passEndedAt": "2026-10-05T13:50:00Z"}
        prwatch.write_json(background.home(self.config, "past.json"), {"api#199": [newer]})
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", side_effect=AssertionError("gh was called")), redirect_stdout(out):
            self.assertEqual(threadread.start(self.config, self.repo, 199), 3)
        self.assertIn("refused: A newer review of this PR", out.getvalue())

    def test_a_message_goes_to_no_reopened_window_whose_review_was_replaced(self):
        mine = background.load(background.home(self.config, "reopened.json"), {})[WINDOW]
        with mock.patch.object(tmux, "alive", return_value=True):
            self.assertEqual(threadreview.window(self.config, "api", 199)[0], WINDOW, "still the newest")
            newer = {"session": "s-newer", "repo": "api", "pr": 199, "head": "d" * 40,
                     "startedAt": "2026-10-05T13:40:00Z", "passEndedAt": "2026-10-05T13:50:00Z"}
            prwatch.write_json(background.home(self.config, "past.json"), {"api#199": [newer]})
            self.assertTrue(newerreview.replaced(self.config, mine))
            self.assertIsNone(threadreview.window(self.config, "api", 199))

    def test_a_fresh_window_is_newer_than_the_passes_before_it(self):
        """A new session answers when the review's own cannot be opened again (threadreview.fresh_session()): no pass
        that started before it opened is newer than it."""
        prwatch.write_json(background.home(self.config, "reopened.json"), {WINDOW: {
            "repo": "api", "pr": 199, "session": SESSION, "private": True, "thread": True, "fresh": True,
            "openedAt": "2026-10-05T13:55:00Z"}})
        before = {"session": "s-pass", "repo": "api", "pr": 199, "head": OLD,
                  "startedAt": "2026-10-05T13:30:00Z", "passEndedAt": "2026-10-05T13:40:00Z"}
        prwatch.write_json(background.home(self.config, "past.json"), {"api#199": [before]})
        self.queued()
        draft = selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)
        code, said = self.start()
        self.assertEqual(code, 0, said)
        self.assertEqual(self.hook(draft), (0, ""))
        self.assertEqual(self.hook(selfreview.record_path(self.config, "api", 199))[0], 2, "the queued one is newer")
        after = dict(before, session="s-after", head="d" * 40, startedAt="2026-10-05T13:58:00Z", passEndedAt=None)
        prwatch.write_json(background.home(self.config, "past.json"), {"api#199": [before, after]})
        code, refused = self.hook(draft)
        self.assertEqual(code, 2, "a pass that started after it opened is newer")
        self.assertIn("(ddddddd) ran at", refused)

    def test_the_hook_reads_the_file_an_edit_changes(self):
        for call, path in (({"tool_name": "Write", "tool_input": {"file_path": "/a/b.json"}}, "/a/b.json"),
                           ({"tool_name": "MultiEdit", "tool_input": {"file_path": "/a/b.json"}}, "/a/b.json"),
                           ({"tool_name": "NotebookEdit", "tool_input": {"notebook_path": "/a/n.ipynb"}}, "/a/n.ipynb"),
                           ({"tool_name": "Bash", "tool_input": {"command": "rm /a/b.json"}}, None),
                           ({"tool_name": "Write", "tool_input": "not a dict"}, None), (None, None)):
            with self.subTest(call=call):
                self.assertEqual(newerreview.edited_file(call), path)


class TheReviewIsToldHow(Base):

    def test_what_it_is_told_names_the_reading_and_its_list_allows_it(self):
        text = threadreview.text_of(self.config, "api", 199, thread.of(self.config["state_dir"], "api", 199)["log"])
        here = os.path.join(REPO, "bin", "threadread.py")
        self.assertIn(f"{here} start api 199", text)
        self.assertIn(f"{here} end api 199", text)
        self.assertIn(f"Bash({here} *)", selftools.thread_tools(lambda path: [path]))
        self.assertIn("threadread.py", reviews.OWN_STEPS, "its description needs no why")


class AnOlderVersionsWindow(Base):

    def test_a_window_reopened_to_answer_your_session_holds_no_folder_under_its_former_flag_too(self):
        """A reopened window that only answers your session holds none of your folders: its record says "thread",
        one an older version reopened "talk" (the thread's name before). The maintainer (2026-10-06): "ok" to
        "thread"; what was kept reads on."""
        self.repo["folder"] = "/work/api"
        window = {"repo": "api", "pr": 199, "session": SESSION, "private": True, "where": "/work/api"}
        for flag, held in (("thread", False), ("talk", False), (None, True)):
            prwatch.write_json(background.home(self.config, "reopened.json"),
                               {WINDOW: dict(window, **({flag: True} if flag else {}))})
            self.assertEqual("/work/api" in background.slots(self.config, {})[1], held, flag)

    def test_a_reading_keeps_its_files_names_from_before_threads(self):
        """A reading begun before the update reads on: its files keep the names they had."""
        self.assertEqual(self.start()[0], 0)
        started = selfreview.start_path(self.config, "api", 199, readsnow.THREAD)
        self.assertEqual(os.path.basename(started), "199.talk.start.json")
        self.assertTrue(os.path.exists(started))
        self.assertEqual(os.path.basename(selfreview.draft_path(self.config, "api", 199, readsnow.THREAD)),
                         "199.talk.new.json")


if __name__ == "__main__":
    unittest.main()
