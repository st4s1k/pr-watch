"""Model and effort per kind of review (bin/reviews/models.py; each kind's choice, its defaults, claude's flags and the
kind of a pass: bin/reviews/tests/test_models.py): Settings' rules and Save; what a private pass found and what the
pass before it missed (bin/passfound.py, sessions.log's "found" lines); Activity's numbers of the week
(bin/activity/modelweek.py), a pass's card and the Sessions sheet's model. No sandbox: a temporary state folder, git and
the session logs given, the clock fixed."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import background  # noqa: E402
from activity import modelweek  # noqa: E402
import passfound  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews, jobwait, startsoon  # noqa: E402
import selfreview  # noqa: E402
import sessionsheet  # noqa: E402
import setup  # noqa: E402

T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)
KINDS = ["full", "recheck", "mine_first", "mine_recheck", "description", "conflict", "checks", "channel", "planning",
         "building"]


def at(minutes=0):
    return (T0 + timedelta(minutes=minutes)).strftime(prwatch.STAMP)


class Settings(unittest.TestCase):
    def test_each_kind_has_two_lists_and_its_row_s_label_and_no_row_says_trial(self):
        rules = {key: rule for key, rule in setup.RULES.items() if key.startswith("auto_review.models.")}
        self.assertEqual(sorted(rules), sorted(f"auto_review.models.{kind}.{field}" for kind in KINDS
                                               for field in ("model", "effort")))
        recheck = rules["auto_review.models.mine_recheck.model"]
        self.assertEqual(recheck["match"], "^(default|opus|fable|sonnet|haiku)$", "Settings' own pattern (bin/settings/ one_of())")
        self.assertEqual((recheck["label"], recheck["choices"], recheck["rule"]),
                         ("Your private recheck", [["default", "Default (recommended)"], ["opus", "Opus"],
                                                   ["fable", "Fable"], ["sonnet", "Sonnet"], ["haiku", "Haiku"]],
                          "default, opus, fable, sonnet or haiku"))
        self.assertEqual([key for key, rule in rules.items() if "trial" in rule], [], "the trial is gone")
        self.assertEqual(rules["auto_review.models.full.effort"]["rule"], "default, low, medium, high, xhigh or max")
        self.assertFalse({"auto_review.model", "auto_review.effort"} & set(setup.RULES), "no field shows the old keys")

    def test_save_keeps_each_kind_filled_in_and_refuses_a_value_that_is_no_choice(self):
        base = {"me": "octo-reviewer", "repos": []}
        errors, clean = setup.validate(dict(base, auto_review={"models": {"mine_recheck": {"model": "opus"}}}),
                                       remote=False)
        self.assertEqual({key: value for key, value in errors.items() if key.startswith("auto_review")}, {})
        self.assertEqual(clean["auto_review"]["models"],
                         {kind: {"model": "opus" if kind == "mine_recheck" else "default", "effort": "default"}
                          for kind in KINDS},
                         "the kind chosen; every other kind its default, Claude Code's own, kept from now on")
        self.assertEqual((clean["auto_review"]["model"], clean["auto_review"]["effort"]), ("", ""), "the old keys stay")
        errors, clean = setup.validate(dict(base, auto_review={"model": "sonnet", "effort": "extreme", "models": {
            "conflict": {"model": "gpt"}, "channel": {"effort": "extreme"}}}), remote=False)
        self.assertEqual({key: value for key, value in errors.items() if key.startswith("auto_review")},
                         {"auto_review.models.conflict.model": "default, opus, fable, sonnet or haiku",
                          "auto_review.models.channel.effort": "default, low, medium, high, xhigh or max"})
        self.assertEqual((clean["auto_review"]["model"], clean["auto_review"]["effort"]), ("sonnet", ""),
                         "an old key written by hand that is no choice is dropped, never refused: no field shows it")

    def test_the_change_log_names_a_kind_only_when_its_model_or_effort_changes(self):
        base = {"me": "octo-reviewer", "title": "PR watch", "repos": []}
        for review in ({}, {"model": "sonnet", "effort": "high"}, {"model": "gpt"}):
            with self.subTest(review=review):
                old = dict(base, auto_review=review)
                _, clean = setup.validate(dict(old, title="Other title"), remote=False)
                self.assertEqual(prwatch.config_changes(old, clean), ["title"],
                                 "the first Save writes each kind's default out: no change, as sessions read it")
        _, clean = setup.validate(base, remote=False)
        models = dict(clean["auto_review"]["models"], conflict={"model": "sonnet", "effort": "default"})
        self.assertEqual([prwatch.change_text(*one) for one in prwatch.config_changes(
                             clean, dict(clean, auto_review=dict(clean["auto_review"], models=models)), values=True)],
                         ["auto_review.models.conflict.model: default → sonnet"])
        self.assertEqual(prwatch.config_changes(dict(base, auto_review={"model": "sonnet"}), clean),
                         [f"auto_review.models.{kind}.model" for kind in sorted(KINDS)],
                         "the old key gone: every kind it reached")

    def test_settings_shows_each_kind_s_default_from_the_config_s_old_keys(self):
        self.assertEqual(setup.page_defaults({"auto_review": {}})["auto_review"]["models"],
                         {kind: {"model": "default", "effort": "default"} for kind in KINDS},
                         "a new install: Default for every kind, as Claude Code runs it")
        self.assertEqual(setup.page_defaults({"auto_review": {"model": "opus", "effort": "low"}})["auto_review"]["models"],
                         {kind: {"model": "opus", "effort": "low"} for kind in KINDS})
        self.assertEqual(setup.page_defaults(None)["auto_review"]["session_minutes"], 30, "the other defaults as before")


class Case(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [], "auto_review": {}}

    def start(self, session, minutes, kind, model="opus", effort="default", pr=215, name=None):
        reviews.session_started(self.config, {"name": name or f"pr-watch-api-{pr}", "repo": "api", "pr": pr,
                                              "session": session, "kind": kind, "model": model, "effort": effort,
                                              "limit": 30, "stay": 30}, T0 + timedelta(minutes=minutes), job="review")

    def review(self, head, previous, findings, minutes):
        """The PR's private review record, as self-end wrote it `minutes` after T0."""
        path = selfreview.record_path(self.config, "api", 215)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        prwatch.write_json(path, {"repo": "api", "pr": 215, "head": head, "previousHead": previous,
                                  "findings": findings, "reviewedAt": at(minutes)})


class Found(Case):
    def test_a_start_keeps_its_kind_model_and_effort(self):
        self.start("s-1", 0, "mine_recheck", "sonnet")
        [line] = [json.loads(text) for text in open(os.path.join(self.state, "sessions.log"))]
        self.assertEqual({key: line[key] for key in ("kind", "model", "effort")},
                         {"kind": "mine_recheck", "model": "sonnet", "effort": "default"})
        [row] = reviews.session_book(self.config)
        self.assertEqual((row["kind"], row["model"], row["effort"]), ("mine_recheck", "sonnet", "default"))

    def test_what_a_later_pass_found_on_code_a_recheck_had_read_counts_against_that_recheck(self):
        self.start("s-1", 0, "mine_first")
        self.start("s-2", 60, "mine_recheck", "sonnet")
        self.start("s-3", 120, "mine_first")
        reviews.pass_found(self.config, "s-2", "2" * 40, 1, 0, "s-1", T0 + timedelta(minutes=70))
        reviews.pass_found(self.config, "s-3", "3" * 40, 3, 2, "s-2", T0 + timedelta(minutes=130))
        first, recheck, later = reviews.session_book(self.config)
        self.assertEqual((recheck["reviewed"], recheck["found"], recheck["missed"], recheck["missedLater"]),
                         ("2" * 40, 1, 0, 2))
        self.assertEqual((later["found"], later["missed"], "missedLater" in later), (3, 2, False))
        self.assertEqual(first["missedLater"], 0)

    def test_a_reopened_session_is_not_a_pass_its_findings_stay_on_the_pass(self):
        self.start("s-1", 0, "mine_recheck", "sonnet")
        self.start("s-1", 40, "mine_recheck", "sonnet", name="pr-watch-api-215-reopened")   # Open terminal: its id
        reviews.pass_found(self.config, "s-1", "1" * 40, 2, None, None, T0 + timedelta(minutes=50))
        passed, reopened = reviews.session_book(self.config)
        self.assertEqual((passed.get("found"), reopened.get("found")), (2, None))

    def test_missed_new_findings_are_on_files_the_push_since_did_not_change(self):
        new = [{"file": "a.py", "since": "new"}, {"file": "b.py", "since": "new"},
               {"where": "description", "since": "new"}]
        self.assertEqual(passfound.missed(new, "1" * 40, "1" * 40, None), 2, "the same head: every one on a file")
        with mock.patch.object(passfound.git, "run", return_value=(0, "a.py\nc.py", "")) as git:
            self.assertEqual(passfound.missed(new, "1" * 40, "2" * 40, self.state), 1, "b.py did not change")
        git.assert_called_once_with(self.state, "diff", "--name-only", "1" * 40, "2" * 40, timeout=30)
        with mock.patch.object(passfound.git, "run", return_value=(128, "", "bad revision")):
            self.assertIsNone(passfound.missed(new, "1" * 40, "2" * 40, self.state), "git cannot tell: unknown")
        self.assertIsNone(passfound.missed(new, None, "2" * 40, self.state))
        self.assertEqual(passfound.missed([{"where": "title", "since": "new"}], "1", "2", self.state), 0)

    def log(self):
        return [json.loads(text) for text in open(os.path.join(self.state, "sessions.log"))]

    def test_a_private_pass_s_end_writes_what_it_found_and_what_the_code_pass_before_it_missed(self):
        self.start("s-1", 0, "mine_recheck", "sonnet")
        reviews.pass_found(self.config, "s-1", "1" * 40, 0, None, None, T0 + timedelta(minutes=10))
        self.start("s-d", 30, "description")                # reads no code: never the pass before
        reviews.pass_found(self.config, "s-d", "1" * 40, 1, 0, "s-1", T0 + timedelta(minutes=35))
        self.start("s-2", 60, "mine_first")
        self.review("2" * 40, "c" * 40, [{"id": 1, "file": "a.py", "since": "new"},   # Auto-rebase carried it to c…
                                         {"id": 2, "file": "b.py", "since": "earlier"}], 65)
        ended = {"repo": "api", "pr": 215, "session": "s-2", "where": self.state, "startedAt": at(60)}
        with mock.patch.object(passfound.git, "run", return_value=(0, "c.py", "")) as git:
            passfound.record(self.config, ended)
        git.assert_called_once_with(self.state, "diff", "--name-only", "1" * 40, "2" * 40, timeout=30)
        self.assertEqual({key: self.log()[-1][key] for key in ("event", "session", "head", "found", "missed", "by")},
                         {"event": "found", "session": "s-2", "head": "2" * 40, "found": 1, "missed": 1, "by": "s-1"})
        self.assertEqual(reviews.session_book(self.config)[0]["missedLater"], 1, "the Sonnet recheck missed it")

    def test_a_pass_that_recorded_nothing_or_had_no_pass_before_charges_none(self):
        self.start("s-1", 0, "mine_first")
        self.review("1" * 40, None, [{"id": 1, "file": "a.py", "since": "new"}], 5)
        passfound.record(self.config, {"repo": "api", "pr": 215, "session": "s-1", "startedAt": at(0)})
        self.assertEqual({key: self.log()[-1][key] for key in ("found", "missed", "by")},
                         {"found": 1, "missed": None, "by": None}, "its first pass: nothing before it")
        self.start("s-2", 60, "mine_recheck", "sonnet")     # ended with --none: the record is still s-1's
        passfound.record(self.config, {"repo": "api", "pr": 215, "session": "s-2", "startedAt": at(60)})
        self.assertEqual(self.log()[-1]["event"], "start", "no found line for a pass that recorded nothing")

    def test_only_a_private_pass_s_end_counts_its_findings(self):
        for record, counted in (({"private": True}, True), ({}, False),
                                ({"private": True, "conflict": {"files": ["a.py"]}}, False)):
            sessions = {"pr-watch-api-215": dict(record, session="s-1", repo="api", pr=215, startedAt="x")}
            prwatch.write_json(background.home(self.config, "sessions.json"), sessions)
            with mock.patch.object(passfound, "record") as noted, \
                    mock.patch.object(startsoon, "freed"), mock.patch.object(jobwait, "ended"):
                background.ended(self.config, "s-1", now=T0)
            self.assertEqual(noted.called, counted, record)


class Week(Case):
    def lines(self, units):
        with mock.patch.object(modelweek.health, "transcript", side_effect=lambda session: session), \
                mock.patch.object(modelweek.sessionfile, "tally",
                                  side_effect=lambda session: {"units": units[session]} if session in units else None):
            return modelweek.lines(self.config, T0 + timedelta(days=1))

    def test_a_line_per_kind_and_model_of_the_last_7_days_in_settings_order(self):
        self.start("old", -6 * 24 * 60 - 60, "full")                # 7 days and an hour before: left out
        self.start("s-1", 0, "mine_recheck", "sonnet")
        self.start("s-2", 10, "mine_recheck", "sonnet", pr=216)
        self.start("s-3", 20, "full", effort="high", pr=217)
        self.start("s-4", 30, "mine_recheck", "opus", pr=218)
        self.start("s-1", 40, "mine_recheck", "sonnet", name="pr-watch-api-215-reopened")   # its pass's: once
        reviews.pass_found(self.config, "s-1", "1" * 40, 1, None, None, T0)
        reviews.pass_found(self.config, "s-2", "2" * 40, 2, None, None, T0)
        reviews.pass_found(self.config, "s-4", "4" * 40, 3, 1, "s-1", T0)
        lines = self.lines({"s-1": 300, "s-2": 100, "s-3": 400, "s-4": 200})
        self.assertEqual([(line["label"], line["model"], line["passes"], line["found"], line["missed"], line["units"],
                           line["share"]) for line in lines],
                         [("Full review of others' PRs", "Opus · high effort", 1, None, None, 400, 40),
                          ("Your private recheck", "Opus", 1, 3, None, 200, 20),
                          ("Your private recheck", "Sonnet", 2, 1.5, 1, 200, 40)])

    def test_no_session_kept_its_model_no_line(self):
        reviews.session_started(self.config, {"name": "pr-watch-api-1", "repo": "api", "pr": 1, "session": "s"}, T0,
                                job="review")                    # a start from before: no kind
        self.assertEqual(self.lines({}), [])

    def test_a_week_with_no_session_logs_has_no_units_or_shares(self):
        self.start("s-1", 0, "channel")
        [line] = self.lines({})
        self.assertEqual((line["passes"], line["units"], line["share"]), (1, None, None))


class Card(Case):
    def test_a_pass_s_card_says_its_model(self):
        config = prwatch.expand({"state_dir": self.state, "repos": [], "me": "octo-reviewer"})
        prwatch.write_json(background.home(config, "sessions.json"), {"pr-watch-api-215": {
            "name": "pr-watch-api-215", "repo": "api", "pr": 215, "session": "s-1", "private": True, "limit": 30,
            "stay": 30, "startedAt": T0.strftime(prwatch.STAMP), "kind": "mine_recheck", "model": "sonnet",
            "effort": "default"}})
        with mock.patch.object(prwatch, "clock", return_value=T0):
            self.assertEqual(background.listing(config)["sessions"]["api#215"]["model"], "Sonnet")


class Sheet(Case):
    def test_each_row_says_its_model(self):
        self.start("s-1", 0, "mine_recheck", "sonnet")
        self.start("s-2", 5, "full", effort="max", pr=216)
        rows = sessionsheet.rows_of(self.config, T0 + timedelta(minutes=20), None)   # tmux cannot tell: no rogue
        self.assertEqual(sorted(row["model"] for row in rows), ["Opus · max effort", "Sonnet"])


if __name__ == "__main__":
    unittest.main()
