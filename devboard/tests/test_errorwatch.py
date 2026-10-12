"""runner/errorwatch.py and runner/errorstore.py, from an errors.log made up here: what the runner's errors loop takes
for its triage and when, what it keeps of each (state/errors.json, made up here too), and how far a bug it queued got,
from made-up queue.log lines; one that came back after its fix shipped (runner/cameback.py), from a made-up PR Watch
actions.log, queue-add.py not run. The board's rows and counts are in reader-errors.test.ts.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import contextlib
import datetime
import importlib.util
import io
import json
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("errorwatch", os.path.join(HERE, "..", "..", "runner", "errorwatch.py"))
ew = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ew)
store = ew.errorstore
cb = ew.cameback

NOW = datetime.datetime(2026, 10, 6, 21, 0)
TITLE = "Background reviews may run git log."
# PR Watch's updates: v1.155.0 until 08:00 UTC, v1.156.0 until 16:00, then v1.156.3
UPDATES = ("2026-10-06T08:00:00Z pr-watch auto-updated v1.155.0 -> v1.156.0 (app): downloaded; PR Watch.app swapped\n"
           "2026-10-06T12:30:00Z web PR 7: background review started\n"
           "2026-10-06T16:00:00Z pr-watch updated v1.156.0 -> v1.156.3 (app): swapped\n")
FIX, AGAIN = "Background reviews may run git log", "Background reviews still run git log."
ITEM = f"**{AGAIN}** *(S · bug)* The record says a step was refused: git log.\n"


def record(i, failing="2026-10-06T17:00:00Z", **more):
    return {"id": i, "severity": "warning", "source": "background reviews", "message": f"record {i}", "detail": "d",
            "failingSince": failing, "firstSeen": failing, "recoveredAt": None, "acknowledged": False, **more}


class Base(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.sd = os.path.join(self.dir, "state")
        os.makedirs(self.sd)
        ew.STATE, ew.HEALTH = os.path.join(self.dir, "told.json"), os.path.join(self.dir, "health.json")
        store.STORE = os.path.join(self.dir, "errors.json")
        self.log = []
        ew.log_lines = lambda: self.log
        self.calls = []
        test = self

        def ctl(*args):                                 # PR Watch's command, as the runner calls it
            test.calls.append(args)
            if args[:2] == ("errors", "--json"):
                with open(os.path.join(test.sd, "errors.log")) as f:
                    return 0, json.dumps([json.loads(l) for l in f if l.strip()])
            if args[:1] == ("errors-ack",):
                return 0, str(len(args) - 1)
            return 2, ""
        ew.ctl = ctl
        prw = os.path.join(self.dir, "pr-watch-state")                 # PR Watch's own state, its actions.log
        os.makedirs(prw)
        cb.CONFIG = os.path.join(self.dir, "config.json")
        with open(cb.CONFIG, "w") as f:
            json.dump({"state_dir": prw}, f)
        self.actions = os.path.join(prw, "actions.log")
        with open(self.actions, "w") as f:
            f.write(UPDATES)
        self.queued = []

        def queue_add(name, item):                      # queue-add.py --force, not run: what it was given
            with open(item) as f:
                test.queued.append((name, f.read()))
            return 0, "bugs place 3 of 9: after 'x', before 'y'"
        ew.queue_add = queue_add

    def write(self, *rows):
        with open(os.path.join(self.sd, "errors.log"), "w") as f:
            f.write("".join(json.dumps(r) + "\n" for r in rows))

    def take(self, minutes=0):
        return [r["id"] for r in ew.take(NOW + datetime.timedelta(minutes=minutes))]

    def cli(self, *argv, minutes=0):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ew.main(list(argv), NOW + datetime.timedelta(minutes=minutes))
        return out.getvalue().strip()

    def taken(self, *ids):
        """Records <ids> taken by a batch at NOW (the first run, before, noted nothing)."""
        self.write()
        self.take(-30)
        self.write(*[record(i) for i in ids])
        self.assertEqual(self.take(), list(ids))


class Take(Base):
    def test_the_first_run_notes_what_is_there_and_tells_only_what_comes_after(self):
        self.write(record("a"), record("b"))
        self.assertEqual(self.take(), [])
        self.write(record("a"), record("b"), record("c"))
        self.assertEqual(self.take(), ["c"])
        self.assertEqual(self.take(20), [])                                        # told once

    def test_new_records_within_ten_minutes_of_a_batch_wait_for_the_next(self):
        self.write(record("a"))
        self.take()
        self.write(record("a"), record("b"))
        self.assertEqual(self.take(), ["b"])
        self.write(record("a"), record("b"), record("c"))
        self.assertEqual(self.take(5), [])
        self.assertEqual(self.take(11), ["c"])

    def test_recovered_acknowledged_and_info_records_are_not_told_one_failing_again_is(self):
        self.write(record("a"))
        self.take()
        self.write(record("a", recoveredAt="2026-10-06T18:00:00Z"), record("b", acknowledged=True),
                   record("c", severity="info"))
        self.assertEqual(self.take(), [])
        self.write(record("a", failing="2026-10-06T19:00:00Z", recoveredAt="2026-10-06T18:00:00Z"))
        self.assertEqual(self.take(), ["a"])

    def test_nothing_is_told_while_the_health_check_is_red_and_what_recovered_meanwhile_never(self):
        self.write(record("a"))
        self.take()
        with open(ew.HEALTH, "w") as f:
            json.dump({"green": False, "at": NOW.isoformat(), "failing": ["GitHub"]}, f)
        self.write(record("a"), record("b"), record("c"))
        self.assertEqual(self.take(), [])
        with open(ew.HEALTH, "w") as f:
            json.dump({"green": True, "at": NOW.isoformat(), "failing": []}, f)
        self.write(record("a"), record("b", recoveredAt="2026-10-06T18:00:00Z"), record("c"))
        self.assertEqual(self.take(), ["c"])

    def test_a_batch_given_back_is_new_again(self):
        self.taken("b")
        ew.untake(["b"], NOW)
        self.assertEqual(self.take(1), ["b"])

    def test_records_are_acknowledged_through_pr_watchs_command(self):
        self.assertEqual(ew.ack(["z", "y"]), 2)
        self.assertEqual(self.calls, [("errors-ack", "z", "y")])

    def test_without_pr_watchs_command_nothing_is_read_or_acknowledged(self):
        ew.ctl = lambda *args: (2, "")
        self.assertIsNone(ew.records())
        self.assertEqual(ew.ack(["a"]), 0)


class Store(Base):
    def test_each_record_taken_is_kept_as_taken_with_no_outcome_yet(self):
        self.taken("a", "b")
        self.assertEqual([(e["id"], e["message"], e["failingSince"], e["taken"], e["outcome"]) for e in store.load()],
                         [("a", "record a", "2026-10-06T17:00:00Z", "2026-10-06T21:00:00", None),
                          ("b", "record b", "2026-10-06T17:00:00Z", "2026-10-06T21:00:00", None)])
        self.assertEqual([(r["status"], r["done"]) for r in json.loads(self.cli("--list"))], [("being looked at", False)] * 2)

    def test_outcome_records_the_triages_word_and_refuses_a_kind_or_a_record_it_does_not_know(self):
        self.taken("a")
        self.cli("--outcome", "a", "bug", TITLE)
        self.assertEqual(store.load()[0]["outcome"], {"kind": "bug", "text": TITLE, "title": TITLE, "at": "2026-10-06T21:00:00"})
        with self.assertRaises(SystemExit):
            self.cli("--outcome", "a", "maybe", "x")
        with self.assertRaises(SystemExit):
            self.cli("--outcome", "zz", "network", "x")

    def test_settle_acknowledges_what_has_an_outcome_and_gives_back_what_has_none(self):
        self.taken("a", "b", "c")
        self.cli("--outcome", "a", "bug", TITLE)
        self.cli("--outcome", "b", "network", "GitHub did not answer")
        self.assertEqual(self.cli("--settle", "a", "b", "c"), "1 bug queued, 1 network, 1 with no outcome: again in the next batch")
        self.assertEqual(self.calls[-1], ("errors-ack", "a", "b"))
        self.assertEqual(self.take(11), ["c"])                                     # given back: the next batch

    def test_untake_with_no_ids_gives_back_what_a_stopped_loop_was_triaging(self):
        self.taken("a", "b")
        self.cli("--outcome", "a", "known", "the nightly restart")
        self.cli("--untake")
        self.assertEqual([(r["id"], r["status"]) for r in json.loads(self.cli("--list"))],
                         [("a", "done"), ("b", "again in the next batch")])
        self.assertEqual(self.take(1), ["b"])

    def test_one_given_back_and_closed_in_pr_watch_meanwhile_is_settled_as_gone(self):
        self.taken("a")
        ew.untake(["a"], NOW)
        self.write(record("a", acknowledged=True))
        self.assertEqual(self.take(1), [])
        self.assertEqual(store.load()[0]["outcome"]["kind"], "gone")

    def test_a_record_failing_again_is_a_new_entry_the_old_one_kept(self):
        self.taken("a")
        self.cli("--outcome", "a", "network", "x")
        self.write(record("a", failing="2026-10-06T21:05:00Z"))
        self.assertEqual(self.take(11), ["a"])
        self.assertEqual([(r["failingSince"], r["status"]) for r in json.loads(self.cli("--list"))],
                         [("2026-10-06T21:05:00Z", "being looked at"), ("2026-10-06T17:00:00Z", "done")])

    def test_clear_takes_one_finished_record_out_and_clear_done_every_finished_one(self):
        self.taken("a", "b", "c", "d")
        self.cli("--outcome", "a", "network", "x")
        self.cli("--outcome", "b", "already", TITLE)
        self.cli("--outcome", "c", "bug", TITLE)                                   # queued, not fixed: not finished
        self.assertEqual(self.cli("--clear", "c"), "0")
        self.assertEqual(self.cli("--clear", "a"), "1")
        self.assertEqual([e["id"] for e in store.load()], ["b", "c", "d"])
        self.assertEqual(self.cli("--clear-done"), "1")
        self.assertEqual([e["id"] for e in store.load()], ["c", "d"])


class Back(Base):
    def item(self, text=ITEM):
        path = os.path.join(self.dir, "error-a.item")
        with open(path, "w") as f:
            f.write(text)
        return path

    def refused(self, *argv):
        with self.assertRaises(SystemExit) as said:
            self.cli(*argv)
        return str(said.exception.code)

    def test_each_record_taken_has_the_version_it_happened_on_its_own_else_the_one_installed_then(self):
        self.write()
        self.take(-30)
        self.write(record("a"), record("b", failing="2026-10-06T12:00:00Z"), record("c", failing="2026-10-06T07:00:00Z"),
                   record("d", version="v1.150.0"))
        self.assertEqual([r["version"] for r in ew.take(NOW)], ["v1.156.3", "v1.156.0", "v1.155.0", "v1.150.0"])
        self.assertEqual([e["version"] for e in store.load()], ["v1.156.3", "v1.156.0", "v1.155.0", "v1.150.0"])
        os.remove(self.actions)
        self.assertIsNone(cb.version_of(record("e"), cb.updates()))              # nothing tells

    def test_versions_compare_by_their_numbers(self):
        self.assertTrue(cb.holds("v1.156.10", "v1.156.9"))
        self.assertTrue(cb.holds("v1.156.3", "v1.156.3"))
        self.assertTrue(cb.holds("v1.156", "v1.156.0"))
        self.assertFalse(cb.holds("v1.99.0", "v1.100.0"))
        self.assertFalse(cb.holds(None, "v1.100.0"))

    def test_one_on_the_fixs_version_or_later_came_back_its_item_opens_with_that_fix_and_is_queued(self):
        self.taken("a")                                                          # failing at 17:00 UTC: on v1.156.3
        item = self.item()
        self.assertEqual(self.cli("--back", "a", item, "v1.156.0", "abcdef1234567", FIX), "bugs place 3 of 9: after 'x', before 'y'")
        self.assertEqual(self.queued, [("error-a", f"**{AGAIN}** *(S · bug)* Came back after {FIX} (v1.156.0), commit abcdef1: "
                                                   "start from why that fix did not hold. The record says a step was refused: git log.\n")])
        self.assertEqual(store.load()[0]["outcome"], {"kind": "back", "text": AGAIN, "title": AGAIN, "at": "2026-10-06T21:00:00",
                                                      "fix": FIX, "fixedIn": "v1.156.0", "commit": "abcdef1234567"})
        e = store.load()[0]
        self.assertEqual(store.status(e, store.follow([e], [f"2026-10-06 21:10 [bugs] start: {AGAIN}"])), ("building", False))
        self.assertEqual(self.cli("--settle", "a"), "1 came back")

    def test_one_from_before_the_fix_is_not_back_nothing_queued_nothing_recorded(self):
        self.taken("a")
        item = self.item()
        self.assertEqual(self.refused("--back", "a", item, "v1.157.0", "abcdef1", FIX),
                         "not back: record a happened on v1.156.3, not on v1.157.0 or later; record it already or known")
        with open(item) as f:
            self.assertEqual(f.read(), ITEM)
        self.assertEqual((self.queued, store.load()[0]["outcome"]), ([], None))
        store.save([dict(store.load()[0], version=None)])                       # no version known: not back either
        self.assertIn("happened on a version nothing tells", self.refused("--back", "a", item, "v1.150.0", "abcdef1", FIX))

    def test_back_is_recorded_only_by_back_and_a_queue_add_that_fails_records_nothing(self):
        self.taken("a")
        self.assertIn("(one that came back: --back)", self.refused("--outcome", "a", "back", AGAIN))
        ew.queue_add = lambda name, item: (1, "not queued: its first line does not begin with its bold title")
        item = self.item()
        self.assertIn("not queued: its first line", self.refused("--back", "a", item, "v1.156.0", "abcdef1", FIX))
        self.assertIsNone(store.load()[0]["outcome"])
        with open(item) as f:
            once = f.read()
        self.assertEqual(cb.opened(once, cb.opening(FIX, "v1.156.0", "abcdef1")), once)   # tried again: it opens once


class Follow(Base):
    def entry(self, taken="2026-10-06T21:00:00"):
        return {"id": "a", "taken": taken, "outcome": {"kind": "bug", "text": TITLE, "title": TITLE, "at": taken}}

    def status(self, *lines):
        return store.status(self.entry(), store.follow([self.entry()], list(lines)))

    def test_a_queued_bug_is_followed_through_the_bug_runners_lines(self):
        start = f"2026-10-06 21:10 [bugs] start: {TITLE}"
        ready = f"2026-10-06 21:20 [bugs]   build session: READY abcdef1234 {TITLE} · 1.00 M units since x (40 replies)"
        nothing = "2026-10-06 21:22 [bugs]   nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)"
        parked = f'2026-10-06 21:30 [bugs]   parked "{TITLE}": it still does not parse after a fix session (Waiting for the maintainer)'
        self.assertEqual(self.status(), ("queued", False))
        self.assertEqual(self.status(start), ("building", False))
        self.assertEqual(self.status(start, ready, "2026-10-06 21:21 [bugs]   pushed abcdef1 to main"), ("shipping", False))
        self.assertEqual(self.status(start, ready, "2026-10-06 21:21 [bugs] start: Another bug. (while the item before is tested)",
                                     "2026-10-06 21:24 [bugs]   released v1.88.1"), ("fixed in v1.88.1", True))
        self.assertEqual(self.status(start, ready, nothing), ("pushed", False))
        self.assertEqual(self.status(start, ready, nothing, "2026-10-06 22:00   released v1.89.0"), ("fixed in v1.89.0", True))
        self.assertEqual(self.status(start, "2026-10-06 21:12 [bugs] stopping: the build session did not finish"), ("queued", False))
        self.assertEqual(self.status(start, ready, parked), ("parked", True))

    def test_only_the_bug_runners_lines_after_it_was_taken_count(self):
        self.assertEqual(self.status(f"2026-10-06 20:10 [bugs] start: {TITLE}"), ("queued", False))        # before: another
        self.assertEqual(self.status(f"2026-10-06 21:10 start: {TITLE}"), ("queued", False))               # the feature runner's
        self.assertEqual(self.status(f"2026-10-06 21:10 [bugs] start: {TITLE[:-1]}"), ("building", False))   # its . or not

if __name__ == "__main__":
    unittest.main()
