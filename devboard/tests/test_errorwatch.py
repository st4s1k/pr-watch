"""runner/errorwatch.py, from an errors.log made up here: what the dev board hands to its session, and when.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import json
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("errorwatch", os.path.join(HERE, "..", "..", "runner", "errorwatch.py"))
ew = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ew)

NOW = datetime.datetime(2026, 10, 6, 21, 0)


def record(i, failing="2026-10-06T17:00:00Z", **more):
    return {"id": i, "severity": "warning", "source": "background reviews", "message": f"record {i}", "detail": "d",
            "failingSince": failing, "firstSeen": failing, "recoveredAt": None, "acknowledged": False, **more}


class ErrorWatch(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.sd = os.path.join(self.dir, "state")
        os.makedirs(self.sd)
        ew.STATE, ew.HEALTH = os.path.join(self.dir, "told.json"), os.path.join(self.dir, "health.json")
        self.acked = []
        test = self

        class App:                                      # the installed PR Watch's code, as the board uses it
            @staticmethod
            def read_errors(sd):
                with open(os.path.join(sd, "errors.log")) as f:
                    return [json.loads(l) for l in f if l.strip()]

            @staticmethod
            def acknowledge(sd, ids):
                test.acked.append((sd, sorted(ids)))
                return len(ids)
        ew.app = lambda: App

    def write(self, *rows):
        with open(os.path.join(self.sd, "errors.log"), "w") as f:
            f.write("".join(json.dumps(r) + "\n" for r in rows))

    def take(self, minutes=0):
        return [r["id"] for r in ew.take(NOW + datetime.timedelta(minutes=minutes), self.sd)]

    def test_the_first_run_notes_what_is_there_and_tells_only_what_comes_after(self):
        self.write(record("a"), record("b"))
        self.assertEqual(self.take(), [])
        self.write(record("a"), record("b"), record("c"))
        self.assertEqual(self.take(), ["c"])
        self.assertEqual(self.take(20), [])                                        # told once

    def test_new_records_within_ten_minutes_of_a_message_wait_for_the_next(self):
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

    def test_a_hand_over_that_failed_is_new_again(self):
        self.write(record("a"))
        self.take()
        self.write(record("a"), record("b"))
        self.assertEqual(self.take(), ["b"])
        ew.untake(["b"])
        self.assertEqual(self.take(1), ["b"])


    def test_handed_over_records_are_acknowledged_through_pr_watchs_own_code(self):
        self.assertEqual(ew.ack(self.sd, ["z", "y"]), 2)
        self.assertEqual(self.acked, [(self.sd, ["y", "z"])])

    def test_without_pr_watch_installed_nothing_is_read_or_acknowledged(self):
        ew.app = lambda: None
        self.assertEqual(ew.records(self.sd), [])
        self.assertEqual(ew.ack(self.sd, ["a"]), 0)

if __name__ == "__main__":
    unittest.main()
