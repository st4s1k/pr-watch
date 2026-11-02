"""The short passes' frame alone (bin/shortpasses/), with two kinds of its own, "fix" and "lint": the kinds' table,
their commands as watch-prs.py runs them, a pass decided as an event, and the looks, a step of the watcher's check,
on the test kit. What it takes of the top is a Top of the test's (top.py). Seconds: no install, no dashboard, no
Chrome, none of the app's kinds."""
import copy
import io
import json
import os
import sys
import types
import unittest
from contextlib import redirect_stdout
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from settings import api as settings  # noqa: E402
from shortpasses import api, shortpass  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
WEB = {"name": "web", "repo": "acme/web", "host": "github.com", "me": "me"}
OUTSIDE = "notify only (outside 08:00–19:00)"


class Top:
    """The top as the frame takes it (top.py): what it was asked, in `calls`; automatic review's decision is
    `decision`."""

    def __init__(self, decision=(True, "auto")):
        self.decision, self.calls, self.switches = decision, [], []

    def review_decision(self, config, repo, lines, author):
        self.calls.append(("decision", repo["name"], lines, author))
        return self.decision

    def waits_for_hours(self, decision):
        return decision == OUTSIDE

    def count_auto(self, config):
        self.calls.append(("counted",))

    def put_in_line(self, config, settings, repo, number, lines, why, private, short_pass):
        self.calls.append(("in line", repo["name"], number, lines, why, private, short_pass))
        self.switches.append(settings)

    def own(self, config, repo_name, number):
        return os.path.join(config["state_dir"], f"{repo_name}-{number}")

    def begun(self, config, session):
        self.calls.append(("begun", session))

    def ended(self, config, session):
        self.calls.append(("ended", session))


def kind_module(noun, **more):
    """A kind's module: its words, and what its command() was asked, in `ran`, answering `answer`."""
    found = types.SimpleNamespace(**dict({"NOUN": noun, "SOURCE": f"{noun} source", "FAILED": f"{noun} look failed",
                                          "READS": "prs", "ran": [], "answer": (0, "")}, **more))
    found.command = lambda config, action, args, repo, number, session, own: (
        found.ran.append((action, args[3:], repo["name"], number, session, own)) or found.answer)
    return found


class Kinds(unittest.TestCase):
    """Two kinds of the test's own: the table holds only them while it runs."""

    def setUp(self):
        table = mock.patch.dict(shortpass.TABLE, clear=True)
        table.start()
        self.addCleanup(table.stop)
        self.loads = []
        self.fix = kind_module("fix pass", READ_COMMANDS={"fix-why": (" <run>", lambda args: len(args) == 4)},
                               denied_tools=lambda spelled: [f"Bash({spelled('git')[0]} push *)"])
        self.lint = kind_module("lint pass", READS="cards")
        api.register_kind("fix", "fixes", "fixQueued", lambda: self.loads.append("fix") or self.fix)
        api.register_kind("lint", "lints", "lintQueued", lambda: self.loads.append("lint") or self.lint)


class Table(Kinds):

    def test_a_kind_is_named_by_the_key_that_carries_its_data_and_its_module_loads_only_when_used(self):
        self.assertEqual(api.kinds(), ["fix", "lint"])
        self.assertEqual(api.kind({"pr": 1, "fix": {"head": "a"}}), "fix")
        self.assertEqual(api.kind({"lint": {"files": ["a"]}}), "lint")
        self.assertIsNone(api.kind({"private": True}), "a review")
        self.assertIsNone(api.kind({"fix": None}), "no data: no pass")
        self.assertIsNone(api.kind("fix"))
        self.assertEqual(self.loads, [], "naming a kind loads no module")
        self.assertIs(api.module({"lint": {"files": ["a"]}}), self.lint)
        self.assertIsNone(api.module({"pr": 1}))
        self.assertEqual(self.loads, ["lint"])
        self.assertEqual(api.noun({"fix": {"head": "a"}}), "fix pass")
        self.assertIsNone(api.noun({"pr": 1}))
        self.assertEqual(api.nouns(), ["fix pass", "lint pass"])

    def test_its_entry_in_line_is_its_data_under_its_key_and_its_drop_true(self):
        self.assertEqual(api.slot({"fix": {"head": "a"}, "pr": 1}), {"fix": {"head": "a"}})
        self.assertEqual(api.slot({"pr": 1}), {})
        self.assertEqual(api.taken({"fix": {"head": "a"}}), {"fix": True})
        self.assertEqual(api.taken({"pr": 1}), {})
        self.assertEqual(api.data({"fix": {"head": "a"}}), {"head": "a"})
        self.assertIsNone(api.data({"fix": True}), "a drop carries no data")
        self.assertIsNone(api.data(None))

    def test_a_card_reads_each_kind_in_line_under_its_own_key(self):
        self.assertEqual(api.listed("lint"), "lints")
        listing = {"fixes": {"api#12": {"why": "auto"}}, "lints": {"web#3": {"why": "hours"}}}
        self.assertEqual(api.queued(listing, "api#12"), {"fixQueued": {"why": "auto"}, "lintQueued": None})
        self.assertEqual(api.queued({}, "api#12"), {"fixQueued": None, "lintQueued": None})

    def test_its_launch_refuses_what_its_module_denies_and_nothing_else(self):
        spelled = lambda command: [command, f"/usr/bin/{command}"]   # noqa: E731
        self.assertEqual(api.launch_flags(self.fix, spelled), ["--disallowedTools", "Bash(git push *)"])
        self.assertEqual(api.launch_flags(self.lint, spelled), [])

    def test_its_launch_adds_its_own_folder_as_one_of_its_folders(self):
        """Seen 2026-10-20 (v1.213.0): a failing-check pass's grep of its saved log in its own folder was refused."""
        self.assertEqual(api.folder_flags("/state/background/api-12"), ["--add-dir", "/state/background/api-12"])

    def test_a_kind_registered_again_takes_its_place(self):
        other = kind_module("lint pass, again")
        api.register_kind("lint", "lints", "lintQueued", lambda: other)
        self.assertEqual(api.kinds(), ["fix", "lint"])
        self.assertIs(api.module({"lint": {"a": 1}}), other)


class Commands(Kinds):

    def setUp(self):
        super().setUp()
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.top, self.config = Top(), self.kit.config()

    def run_command(self, action, *args):
        """(exit code, what it printed) of `watch-prs.py <action> api 12 s1 <args>`."""
        printed = io.StringIO()
        with redirect_stdout(printed), self.assertRaises(SystemExit) as ended:
            api.run_command(self.top, self.config, action, ["api", "12", "s1", *args],
                            lambda config, args: (API, int(args[1])), lambda text: f"session-{text}")
        return ended.exception.code, printed.getvalue()

    def test_each_kind_has_its_start_and_end_and_the_reads_its_module_gives(self):
        found = {name: api.command_of(name) for name in ("fix-start", "fix-why", "fix-end", "lint-start", "lint-end")}
        self.assertEqual({name: (kind, more) for name, (kind, more, _) in found.items()},
                         {"fix-start": ("fix", ""), "fix-why": ("fix", " <run>"), "fix-end": ("fix", " [--none]"),
                          "lint-start": ("lint", ""), "lint-end": ("lint", " [--none]")})
        for none in ("fix-other", "lint-why", "fix", "check", "release"):
            self.assertIsNone(api.command_of(none), none)
        fits = lambda name, *more: found[name][2](["api", "12", "s1", *more])   # noqa: E731
        self.assertTrue(fits("fix-start"))
        self.assertFalse(fits("fix-start", "x"))
        self.assertTrue(fits("lint-end"))
        self.assertTrue(fits("lint-end", "--none"))
        self.assertFalse(fits("lint-end", "--all"))
        self.assertTrue(fits("fix-why", "7"))

    def test_another_command_loads_no_kind_and_a_start_or_end_none(self):
        """watch-prs.py asks at each of its commands, a heartbeat too: a kind's module that does not load fails only
        its own reads."""
        for name in ("heartbeat", "claim", "fix-start", "lint-end"):
            api.command_of(name)
        self.assertEqual(self.loads, [])
        api.command_of("fix-why")
        self.assertEqual(self.loads, ["fix"])

    def test_a_start_that_fails_leaves_the_pass_not_begun(self):
        self.fix.answer = (3, "the PR moved on")
        self.assertEqual(self.run_command("fix-start"), (3, "the PR moved on\n"))
        self.assertEqual(self.top.calls, [])

    def test_a_start_that_works_marks_the_pass_begun_in_the_pr_s_own_folder(self):
        self.fix.answer = (0, "what the session needs")
        self.assertEqual(self.run_command("fix-start"), (0, "what the session needs\n"))
        self.assertEqual(self.fix.ran, [("fix-start", [], "api", 12, "session-s1",
                                         os.path.join(self.kit.state_dir, "api-12"))])
        self.assertEqual(self.top.calls, [("begun", "session-s1")])

    def test_an_end_that_works_makes_the_pass_over_and_one_that_fails_leaves_it_running(self):
        self.lint.answer = (1, "not posted: HTTP 502")
        self.assertEqual(self.run_command("lint-end"), (1, "not posted: HTTP 502\n"))
        self.assertEqual(self.top.calls, [])
        self.lint.answer = (0, "")
        self.assertEqual(self.run_command("lint-end", "--none"), (0, ""))
        self.assertEqual(self.lint.ran[-1][:2], ("lint-end", ["--none"]))
        self.assertEqual(self.top.calls, [("ended", "session-s1")])

    def test_a_read_between_them_neither_begins_nor_ends_the_pass(self):
        self.fix.answer = (0, "the run's log")
        self.assertEqual(self.run_command("fix-why", "7"), (0, "the run's log\n"))
        self.assertEqual(self.fix.ran[-1][:2], ("fix-why", ["7"]))
        self.assertEqual(self.top.calls, [])

    def test_wrong_arguments_say_its_usage_and_run_nothing(self):
        self.assertEqual(self.run_command("fix-end", "--all"),
                         ("usage: watch-prs.py fix-end <repo> <pr> <session> [--none]", ""))
        self.assertEqual(self.run_command("fix-why"), ("usage: watch-prs.py fix-why <repo> <pr> <session> <run>", ""))
        self.assertEqual((self.fix.ran, self.top.calls), ([], []))


class Decide(unittest.TestCase):
    """A short pass decided as an event, by the rules every event follows: its switch, Not reviewed, automatic
    review, then automatic review's own decision (the top's: the hours, the size, the daily limit)."""

    def setUp(self):
        self.config = dict(copy.deepcopy(settings.DEFAULTS), state_dir="/s", repos=[API])
        self.queued = []

    def decide(self, top, pr, background_on=True, queue=True):
        return api.decide(top, self.config, API, dict({"number": "12", "lines": 40, "author": "ann"}, **pr),
                          "suggest_conflicts", "fix pass", background_on,
                          (lambda *args: self.queued.append(args)) if queue else None, {"head": "a"})

    def test_a_pass_due_now_goes_in_line_and_is_counted(self):
        top = Top()
        self.assertEqual(self.decide(top, {}), "fix pass")
        self.assertEqual(self.queued, [(API, 12, 40, "auto", {"head": "a"}, False)])
        self.assertEqual(top.calls, [("decision", "api", 40, "ann"), ("counted",)])

    def test_one_outside_the_hours_goes_in_line_for_their_start_uncounted(self):
        top = Top((False, OUTSIDE))
        self.assertEqual(self.decide(top, {"mine": True}), f"fix pass {OUTSIDE}")
        self.assertEqual(self.queued, [(API, 12, 40, "hours", {"head": "a"}, True)])
        self.assertNotIn(("counted",), top.calls)

    def test_one_automatic_review_holds_is_only_said(self):
        top = Top((False, "notify only (over 500 lines)"))
        self.assertEqual(self.decide(top, {}), "fix pass notify only (over 500 lines)")
        self.assertEqual(self.queued, [])

    def test_a_look_that_only_notes_puts_nothing_in_line(self):
        self.assertEqual(self.decide(Top(), {}, queue=False), "fix pass")
        self.assertEqual(self.queued, [])

    def test_its_switch_off_or_a_not_reviewed_pr_of_another_is_none(self):
        self.config["suggest_conflicts"] = False
        top = Top()
        self.assertEqual(self.decide(top, {}), "no fix pass (off)")
        self.assertFalse(api.wanted(self.config, API, "ann", False, "suggest_conflicts"))
        self.config["suggest_conflicts"] = True
        self.config["review_level"] = "none"
        self.assertEqual(self.decide(top, {}), "no fix pass (off)")
        self.assertFalse(api.wanted(self.config, API, "ann", False, "suggest_conflicts"))
        self.assertTrue(api.wanted(self.config, API, "me", True, "suggest_conflicts"), "yours: never Not reviewed")
        self.assertEqual((self.queued, top.calls), ([], []))

    def test_none_while_automatic_review_is_off(self):
        top = Top()
        self.assertEqual(self.decide(top, {}, background_on=False), "no fix pass (automatic review off)")
        self.assertEqual((self.queued, top.calls), ([], []))


class Looks(Kinds):
    """The looks, a step of the watcher's check: each kind's look at each repo its check read well."""

    def setUp(self):
        super().setUp()
        defaults = {key: value for key, value in copy.deepcopy(settings.DEFAULTS).items() if key != "state_dir"}
        self.kit = Kit(config=dict(defaults, repos=[API, WEB]))
        self.addCleanup(self.kit.close)
        unread = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": os.path.join(self.kit.folder, "config.json")})
        unread.start()                                 # no config.json: the switches as the check began
        self.addCleanup(unread.stop)
        self.top, self.swaps, self.events = Top(), [], []
        self.reads = {"prs": {"api": ["api's PRs"], "web": ["web's PRs"]}, "cards": {"api": {"prs": []}}}

    def run_looks(self, background_on=True, ran_ok=("api watch", "web watch", "api login"), full=("web",)):
        api.run_looks(self.kit, self.top, self.kit.config(), self.reads, background_on, set(ran_ok), set(full),
                      self.events.append, lambda: self.swaps.append(True), "2026-10-14T10:00:00Z")

    def test_each_kind_looks_at_each_repo_it_read_and_its_lines_go_to_the_actions_log(self):
        seen = []

        def look(name):
            def looked(config, repo, read, background_on, posts, forget, queue, log):
                seen.append((name, repo["name"], read, background_on, posts, forget))
                log(f"{repo['name']} event")
                return [f"{name}: {repo['name']} looked"]
            return looked
        self.fix.look, self.lint.look = look("fix"), look("lint")
        self.run_looks()
        self.assertEqual(seen, [("fix", "api", ["api's PRs"], True, True, True),
                                ("fix", "web", ["web's PRs"], True, False, False),
                                ("lint", "api", {"prs": []}, True, True, True)], "lint read no cards of web")
        self.assertEqual(self.kit.lines, ["fix: api looked", "fix: web looked", "lint: api looked"])
        self.assertEqual(self.events, ["api event", "web event", "api event"])
        self.assertEqual([(kind, args) for kind, args, _ in self.kit.reported],
                         [("recovered", ("fix pass source", "api: fix pass look failed")),
                          ("recovered", ("fix pass source", "web: fix pass look failed")),
                          ("recovered", ("lint pass source", "api: lint pass look failed"))])

    def test_a_repo_its_check_did_not_watch_is_not_looked_at(self):
        seen = []
        self.fix.look = lambda config, repo, *rest, **more: seen.append(repo["name"]) or []
        self.lint.look = self.fix.look
        self.run_looks(ran_ok=("web watch",))
        self.assertEqual(seen, ["web"])

    def test_a_look_that_fails_is_one_record_and_the_others_go_on(self):
        def fails(config, repo, *rest, **more):
            if repo["name"] == "api":
                raise RuntimeError("merge-tree failed")
            return []
        self.fix.look, self.lint.look = fails, lambda *args, **more: []
        self.run_looks()
        self.assertEqual(self.swaps, [True], "an update that swapped the code meanwhile ends the check")
        kind, args, fields = self.kit.reported[0]
        self.assertEqual((kind, args), ("report", ("fix pass source", "warning", "api: fix pass look failed")))
        self.assertTrue(fields["detail"].startswith("merge-tree failed\n"), fields["detail"])
        self.assertEqual((fields["repo"], fields["recovers"], fields["at"]), ("api", True, "2026-10-14T10:00:00Z"))
        self.assertEqual([(kind, args[1]) for kind, args, _ in self.kit.reported[1:]],
                         [("recovered", "web: fix pass look failed"), ("recovered", "api: lint pass look failed")])

    def test_the_switches_as_they_are_now_reach_each_look_and_each_pass_in_line(self):
        """A check takes a while: a switch turned meanwhile counts for what it does next (settings' reread)."""
        now = dict(self.kit.config(), suggest_conflicts=False, repos=[dict(API, auto_review=False), WEB])
        now.pop("state_dir")
        with open(os.environ["PR_WATCH_CONFIG"], "w") as saved:
            json.dump(now, saved)
        seen = []

        def look(config, repo, read, background_on, posts, forget, queue, log):
            seen.append((settings.switch_on(config, "suggest_conflicts"), repo["name"], repo["auto_review"]))
            queue(repo, 12, 40, "auto", {"head": "a"}, False)
            return []
        self.fix.look, self.lint.look = look, lambda *args, **more: []
        self.reads["prs"].pop("web")
        self.run_looks()
        self.assertEqual(seen, [(False, "api", False)])
        self.assertEqual([(settings.switch_on(switches, "suggest_conflicts"), switches["state_dir"]) for switches in self.top.switches],
                         [(False, self.kit.state_dir)], "the switches now, the rest as the check began")

    def test_a_pass_goes_in_line_through_the_top_under_its_kind_and_a_drop_even_with_automatic_review_off(self):
        def look(config, repo, read, background_on, posts, forget, queue, log):
            queue(repo, 12, 40, "auto", {"head": "a"}, False)
            queue(repo, 13, None, None, True, True)
            return []
        self.fix.look, self.lint.look = look, lambda *args, **more: []
        self.reads["prs"].pop("web")
        self.run_looks()
        self.assertEqual([call[1:] for call in self.top.calls],
                         [("api", 12, 40, "auto", False, {"fix": {"head": "a"}}),
                          ("api", 13, None, None, True, {"fix": True})])
        self.top.calls.clear()
        self.run_looks(background_on=False)
        self.assertEqual([call[1:] for call in self.top.calls], [("api", 13, None, None, True, {"fix": True})])


if __name__ == "__main__":
    unittest.main()
