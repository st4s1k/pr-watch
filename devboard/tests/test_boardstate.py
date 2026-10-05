"""boardstate.py's readers, from files and screens made up here: nothing real is read, no session is touched.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import json
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("boardstate", os.path.join(HERE, "..", "..", "boardstate.py"))
bs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bs)

NOW = datetime.datetime(2026, 10, 5, 12, 40)
SCREEN = """⏺ I reviewed PR 72 and approved it.

─────────────────────────────────────────────── review billing #72 ─
❯ [Pasted text #1][Pasted text #2 +1 lines]
  and one more line
────────────────────────────────────────────────────────────────────────
  ⏵⏵ don't ask on (shift+tab to cycle)
"""
EMPTY = SCREEN.replace("❯ [Pasted text #1][Pasted text #2 +1 lines]\n  and one more line", "❯ ")


def channel(lines):
    f = tempfile.NamedTemporaryFile("w", suffix=".md", delete=False)
    f.write("# channel\n\n" + "\n\nbody\n\n".join(lines) + "\n")
    f.close()
    return f.name


class Channels(unittest.TestCase):
    def test_a_question_nobody_answered_for_five_minutes_is_stuck(self):
        path = channel(["### [2026-10-05 12:20] orders → pr-watch: should 0.1.60 ship?",
                        "### [2026-10-05 12:21] platform → orders: installed"])
        rows = bs.channel_waits("orders-platform", path, NOW)
        self.assertEqual([(r["tone"], r["since"], r["minutes"]) for r in rows], [("warning", "12:20", 20)])
        self.assertIn("orders → pr-watch has no answer: should 0.1.60 ship?", rows[0]["what"])

    def test_a_later_message_from_the_one_asked_answers_it(self):
        path = channel(["### [2026-10-05 12:20] orders → pr-watch: should 0.1.60 ship?",
                        "### [2026-10-05 12:25] pr-watch → orders: yes"])
        self.assertEqual(bs.channel_waits("c", path, NOW), [])

    def test_acks_leaves_closes_and_messages_to_all_ask_nothing(self):
        path = channel(["### [2026-10-05 12:00] pr-watch → all: leave",
                        "### [2026-10-05 12:00] orders → pr-watch: ack",
                        "### [2026-10-05 12:01] web → all: the schema is merged"])
        self.assertEqual(bs.channel_waits("c", path, NOW), [])

    def test_a_fresh_question_waits_five_minutes_and_an_old_one_turns_red(self):
        fresh = channel(["### [2026-10-05 12:38] orders → review: ready?"])
        self.assertEqual(bs.channel_waits("c", fresh, NOW), [])
        old = channel(["### [2026-10-05 11:50] orders → review: ready?"])
        self.assertEqual(bs.channel_waits("c", old, NOW)[0]["tone"], "error")

    def test_a_message_to_one_of_your_own_sessions_is_not_stuck(self):
        path = channel(["### [2026-10-05 12:00] review → billing: the open findings of the private review of #74",
                        "### [2026-10-05 12:01] orders → platform: should 0.1.60 ship?"])
        self.assertEqual(bs.channel_waits("billing-74", path, NOW), [])

    def test_pr_watchs_own_no_answer_line_is_a_sign(self):
        path = channel(["### [2026-10-05 12:30] orders → review: fixed",
                        "### [2026-10-05 12:35] review → orders: ack",
                        "### [2026-10-05 12:36] pr-watch → orders: no answer from review for 5 min"])
        rows = bs.channel_waits("billing-72", path, NOW)
        self.assertEqual(rows[0]["what"], "channel billing-72: no answer from review for 5 min")

    def test_the_registry_names_the_open_channels(self):
        sd = tempfile.mkdtemp()
        os.makedirs(os.path.join(sd, "channels"))
        with open(os.path.join(sd, "channels", "REGISTRY.md"), "w") as f:
            f.write("| name | file |\n|---|---|\n| billing-72 | /x/CHANNEL-REVIEW-billing-billing-72.md |\n")
        self.assertEqual(bs.open_channels(sd), [("billing-72", "/x/CHANNEL-REVIEW-billing-billing-72.md")])


class Sessions(unittest.TestCase):
    def setUp(self):
        self.sd = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.sd, "background"))
        os.makedirs(os.path.join(self.sd, "channels"))
        records = {
            "pr-watch-accounts-159": {"repo": "accounts", "pr": 159, "session": "aaaa", "startedAt": "2026-10-05T09:00:00Z",
                                      "passEndedAt": "2026-10-05T09:15:00Z", "stay": 30, "where": os.path.expanduser("~/w/accounts-159")},
            "pr-watch-billing-72": {"repo": "billing", "pr": 72, "session": "bbbb", "startedAt": "2026-10-05T09:20:00Z", "private": True},
        }
        with open(os.path.join(self.sd, "background", "sessions.json"), "w") as f:
            json.dump(records, f)
        with open(os.path.join(self.sd, "channels", "pr-channels.json"), "w") as f:
            json.dump({"orders#151": {"name": "orders-151", "tmux": "pr-watch-orders-151-channel", "session": "cccc"}}, f)
        self.screens = {"pr-watch-billing-72:0": SCREEN}
        self.calls = []
        activity = int(NOW.timestamp()) - 30 * 60

        def run(*c):
            self.calls.append(c)
            if "list-windows" in c:
                return "".join(f"{n}\t{n}:0\t{p}\t{activity}\n" for n, p in
                               [("pr-watch-timer", "7"), ("pr-watch-accounts-159", "11"), ("pr-watch-billing-72", "12"),
                                ("pr-watch-orders-151-channel", "13")])
            if "capture-pane" in c:
                return self.screens.get(c[-1], EMPTY)
            return ""
        self.real, bs.run = bs.run, run

    def tearDown(self):
        bs.run = self.real

    def test_named_from_pr_watchs_records_and_matched_to_claude_codes_list(self):
        agents = [{"sessionId": "aaaa", "pid": 900, "status": "idle", "startedAt": NOW.timestamp() * 1000 - 15 * 60000},
                  {"sessionId": "zzzz", "pid": 12, "status": "busy"},
                  {"sessionId": "cccc", "pid": 950, "status": "busy"},
                  {"sessionId": "mine", "pid": 1, "status": "busy"}]
        found, taken = bs.pr_watch(self.sd, agents, NOW)
        names = {s["name"]: s for s in found}
        self.assertEqual(sorted(names), ["PR Watch's review timer", "channel orders-151 · review side",
                                         "private review billing #72", "review accounts #159"])
        until = (datetime.datetime(2026, 10, 5, 9, 45, tzinfo=datetime.timezone.utc).astimezone()).strftime("%H:%M")
        self.assertEqual(names["review accounts #159"]["detail"], f"open for questions until {until}")
        self.assertEqual(names["review accounts #159"]["state"], "idle")
        self.assertEqual(names["review accounts #159"]["folder"], "~/w/accounts-159")
        self.assertEqual(names["private review billing #72"]["state"], "busy")            # matched by its pane's pid
        self.assertEqual(taken, {"aaaa", "zzzz", "cccc"})                                    # each shows once: not "mine"

    def test_input_typed_and_not_sent_is_read_from_the_screen_and_is_stuck(self):
        found, _ = bs.pr_watch(self.sd, [], NOW)
        typed = {s["name"]: s["unsent"] for s in found}
        self.assertEqual(typed["private review billing #72"], "[Pasted text #1][Pasted text #2 +1 lines] and one more line")
        self.assertEqual(typed["review accounts #159"], "")
        self.assertFalse(any("capture-pane" in c and c[-1] == "pr-watch-timer:0" for c in self.calls))
        self.assertTrue(all("send-keys" not in c for c in self.calls))                       # never types into a session
        d = {"runner": {"running": True}, "watchdog": {"running": True, "doctors": 0, "doctors_max": 3}, "failing": [], "testing": None}
        rows = bs.stuck(d, "", found, NOW)
        self.assertEqual([(r["tone"], r["minutes"]) for r in rows], [("warning", 30)])
        self.assertTrue(rows[0]["what"].startswith("private review billing #72: input typed, not sent: [Pasted text #1]"))

    def test_only_sessions_in_pr_watchs_folders_are_listed(self):
        work = os.path.join(bs.HOME, "Workspace")
        sd = os.path.join(work, "tickets", ".pr-watch")
        for folder in ["pr-watch", "pr-watch/bin", "pr-watch-dev", "pr-watch-tools/devboard", "tickets/.pr-watch/checkouts"]:
            self.assertTrue(bs.related(os.path.join(work, folder), sd), folder)
        for folder in ["acme-orders", "tickets", "tickets/acme-auth", "pr-watcher", "other/pr-watch"]:
            self.assertFalse(bs.related(os.path.join(work, folder), sd), folder)
        self.assertFalse(bs.related("", sd))
        self.assertFalse(bs.related(os.path.join(work, "tickets", ".pr-watch"), ""))

    def test_the_input_line_reads_empty_when_nothing_is_typed(self):
        self.assertEqual(bs.unsent(EMPTY), "")
        self.assertEqual(bs.unsent("no box here\n"), "")


class Stuck(unittest.TestCase):
    def test_the_runner_stopped_a_failed_test_and_the_doctors_used_up_come_first_in_red(self):
        d = {"runner": {"running": False, "stopped": {"time": "00:37", "why": "the build session did not finish", "item": "x"}},
             "watchdog": {"running": True, "doctors": 3, "doctors_max": 3},
             "failing": [{"test": "test_pages.Pages.test_x", "error": "AssertionError: 1 != 0"}], "testing": None}
        rows = bs.stuck(d, "", [], NOW)
        self.assertEqual([r["tone"] for r in rows], ["error"] * 3)
        self.assertEqual([r["what"] for r in rows], ["runner stopped: the build session did not finish",
                                                    "test_x failed: AssertionError: 1 != 0",
                                                    "the watchdog used 3 of 3 doctor sessions in 12 h"])


class Costs(unittest.TestCase):
    def test_each_item_costs_its_build_and_a_fix_that_renamed_it_and_the_usual_build_is_the_middle(self):
        log = ["2026-10-04 22:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-04T19:00:00Z (80 replies)",
               "2026-10-04 23:05   suite 2222222: failed test_x",
               "2026-10-04 23:21   fix session: READY 3333333bbbb fix · 1.22 M units since 2026-10-04T20:00:00Z (32 replies)",
               "2026-10-05 11:15   build session: READY 4444444cccc second · 8.60 M units since 2026-10-05T07:32:34Z (356 replies)",
               "2026-10-05 12:33   build session: READY 5555555dddd third · 4.90 M units since 2026-10-05T09:00:00Z (200 replies)"]
        subjects = {"1111111": "Old name", "2222222": "Old name", "3333333": "A late read no longer puts back older cards",
                    "4444444": "The tests never show a notification", "5555555": "Third"}
        real, bs.run = bs.run, lambda *c: "".join(f"{s[:7]}\t{s}\t{subjects[s[:7]]}\n" for s in c[6:] if s[:7] in subjects)
        try:
            paid = bs.costs(log, "/repo")
        finally:
            bs.run = real
        self.assertEqual(paid["usual"], 4.9)
        self.assertEqual(paid["by_subject"]["A late read no longer puts back older cards"], 2.88)
        self.assertEqual(paid["by_subject"]["The tests never show a notification"], 8.6)
        self.assertNotIn("Old name", paid["by_subject"])

    def test_a_fix_after_a_check_that_did_not_parse_takes_the_build_with_it(self):
        log = ["2026-10-06 01:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-06T19:00:00Z (80 replies)",
               "2026-10-06 01:11   1111111 does not parse: bin/x.py",
               "2026-10-06 01:15   fix session: READY 3333333bbbb fix · 0.20 M units since 2026-10-06T20:00:00Z (12 replies)",
               "2026-10-06 01:15   3333333 parses (the tests job tests its release)"]
        subjects = {"1111111": "Old name", "3333333": "New name"}
        real, bs.run = bs.run, lambda *c: "".join(f"{s[:7]}\t{s}\t{subjects[s[:7]]}\n" for s in c[6:] if s[:7] in subjects)
        try:
            paid = bs.costs(log, "/repo")
        finally:
            bs.run = real
        self.assertEqual(paid["by_subject"], {"New name": 1.86})


if __name__ == "__main__":
    unittest.main()
