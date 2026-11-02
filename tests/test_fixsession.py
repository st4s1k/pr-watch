"""In My tickets' automatic flow each PR gets a fix session of its own (bin/fixsession.py): while a story builds by
itself, each PR's findings start a fix session of that PR alone, named "fix-<subtask>-<repo>-<PR>"; the story's
implementing session gets none of them, only one line on each push; a merged PR ends its fix session; with Build by
itself off, the ticket's session gets the findings as before; a messenger's name says the key it carries to. The
maintainer, 2026-10-16: "right now they all send prfix to the implementation session, not each own's sessions". No
sandbox: tests/test_devstart.py's setup (temporary folders, a fake session list, fake windows, the clock given)."""
import json
import os
import sys
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import test_devstart as devstart_tests  # noqa: E402  (the module, not its classes: their tests run there only)
from checksession.api import checktell  # noqa: E402
from devsession import claimwait  # noqa: E402
import devend  # noqa: E402
import devstart  # noqa: E402
import fixsession  # noqa: E402
import selfreview  # noqa: E402
import threadcarry  # noqa: E402
import ticketsession  # noqa: E402
from core import messenger  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from thread import api as thread  # noqa: E402

T0, FakeHands, session = devstart_tests.T0, devstart_tests.FakeHands, devstart_tests.session
UPLOAD = "feature/ABC-122-upload"                      # a second subtask of the story ABC-120
IMPLEMENTING = "ABC-120 · Implementing"                # PR Watch's session on the story


class FixSession(devstart_tests.Setup):
    """The story ABC-120 builds by itself: its subtasks' PRs #199 (ABC-121) and #200 (ABC-122), two findings each,
    Auto-fix on; its implementing session runs on #199's branch."""

    def setUp(self):
        super().setUp()
        story = os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-120")
        open(os.path.join(story, "ABC-122.xml"), "w").close()
        self.save(200, UPLOAD)
        self.config["tickets"] = {"auto_build": True}
        os.makedirs(os.path.join(self.config["state_dir"], "tickets"))
        with open(os.path.join(self.config["state_dir"], "tickets", "starts.json"), "w") as out:
            json.dump({"ABC-120": {"key": "ABC-121", "state": "started", "session": "id-impl", "name": IMPLEMENTING,
                                   "where": "/work/impl"}}, out)
        self.found = [session(IMPLEMENTING, "/work/impl", sid="id-impl")]
        spawned = mock.patch.object(fixsession.devhands, "spawn")   # a start's line to the story's session: no process
        spawned.start()
        self.addCleanup(spawned.stop)

    def look(self, folder):
        return {"/work/impl": ("api", devstart_tests.RETRY), "/work/f199": ("api", devstart_tests.RETRY),
                "/work/f200": ("api", UPLOAD)}.get(folder) or super().look(folder)

    def start_both(self):
        """The turn and both starts: {PR: what was launched for it}."""
        self.due()
        launched = {}
        for number in (199, 200):
            hands = FakeHands(alive=self.alive)
            self.assertTrue(devstart.run(self.config, "api", number, T0, hands)[0])
            launched[number] = hands.launched[0]
        return launched

    def test_each_prs_finding_starts_a_fix_session_of_its_own_at_once_named_by_its_subtask(self):
        with mock.patch.object(claimwait, "WAIT", timedelta(minutes=10)):   # nobody else is to claim a PR's own
            self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-121's session (nobody was on it)",
                                          "api #200: Auto-fix starts ABC-122's session (nobody was on it)"])
        self.assertEqual(self.started, [("api", 199), ("api", 200)], "one start per PR, not one per story")
        launched = {}
        for number in (199, 200):
            hands = FakeHands(alive=self.alive)
            self.assertTrue(devstart.run(self.config, "api", number, T0, hands)[0])
            launched[number] = hands.launched[0]
        self.assertEqual([(one["name"], one["window"], one["where"]) for one in launched.values()],
                         [("fix-ABC-121-api-199", "fix-ABC-121-api-199", devstart_tests.devhands.worktree_path(
                             self.config, "api", 199)),
                          ("fix-ABC-122-api-200", "fix-ABC-122-api-200", devstart_tests.devhands.worktree_path(
                              self.config, "api", 200))], "each in the PR's own worktree")
        self.assertIn("From now on you are the fix session of api #199 alone", launched[199]["text"])
        self.assertNotIn("every PR of it", launched[199]["text"])
        kept = ticketsession.read(self.config)
        self.assertEqual({key: one["session"] for key, one in kept.items()},
                         {"api#199": launched[199]["session"], "api#200": launched[200]["session"]})
        records = devstart.read(self.config)
        self.assertEqual((records["api#199"]["fix"], records["api#199"]["story"]), (True, "ABC-120"))

    def test_a_fully_automatic_story_gets_fix_sessions_with_build_by_itself_off(self):
        self.config["tickets"] = {"auto_build": False}
        path = os.path.join(self.config["state_dir"], "tickets", "starts.json")
        with open(path) as source:
            kept = json.load(source)
        kept["ABC-120"]["full"] = True               # Start's dialog: Fully automatic
        with open(path, "w") as out:
            json.dump(kept, out)
        with mock.patch.object(claimwait, "WAIT", timedelta(minutes=10)):
            self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-121's session (nobody was on it)",
                                          "api #200: Auto-fix starts ABC-122's session (nobody was on it)"])

    def test_a_fix_sessions_first_prompt_names_its_story_session(self):
        text = self.start_both()[199]["text"]
        self.assertIn(f"You answer to {IMPLEMENTING}, your story's session", text)
        self.assertNotIn("instructions.md", text, "your instructions do not reach a fix session")

    def test_the_story_session_hears_a_fix_session_start(self):
        with mock.patch.object(fixsession.devhands, "spawn") as spawned:
            self.due()
            self.assertTrue(devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))[0])
        self.assertEqual(spawned.call_args.args[1:], (self.config["state_dir"], "api", "199", "ABC-120",
                                                       "fix-ABC-121-api-199", fixsession.BEGUN))
        sent = mock.Mock(return_value=("sent", ""))
        fixsession.tell(self.config, "api", 199, "ABC-120", "fix-ABC-121-api-199", fixsession.BEGUN, send=sent)
        record, text = sent.call_args.args[1:]
        self.assertEqual(record["session"], "id-impl")
        self.assertEqual(text, "fix-ABC-121-api-199 started for api #199. Hand it that PR's rebase, test run and "
                               "push with change; do none of them yourself.")

    def test_the_implementing_session_is_never_the_prs_session(self):
        review = selfreview.read(self.config, "api", 199)
        chosen = ticketsession.chosen(self.config, "api", 199, review, self.found, self.look, T0)
        self.assertEqual((chosen["sessions"], chosen.get("fix")), ([], True),
                         "on the PR's branch, named for the story: still not the PR's")
        self.assertFalse(ticketsession.hears(self.config, "api", 199, review, "id-impl", T0),
                         "its prompt on the PR's branch claims nothing")
        self.start_both()
        self.assertNotIn("ABC-120 in api", ticketsession.read(self.config), "the story's session keeps no PR")

    def test_the_implementing_session_hears_one_line_on_each_push_of_a_fix_session(self):
        launched = self.start_both()
        own = launched[199]["session"]
        self.found += [session("fix-ABC-121-api-199", self.where, sid=own, busy=True)]
        fixpush.change(self.config["state_dir"], "api", 199, {"pushed": {"sha": "2" * 40, "ids": ["f1", "f2"],
                                                                         "own": own}})
        with mock.patch.object(fixsession.devhands, "spawn") as spawned:
            devend.finished(self.config, T0, lambda: self.found)
            devend.finished(self.config, T0 + timedelta(minutes=1), lambda: self.found)   # the same push: told once
        self.assertEqual(len(spawned.call_args_list), 1, "a send of its own, never in the turn")
        args = spawned.call_args.args[1:]
        self.assertEqual(args, (self.config["state_dir"], "api", "199", "ABC-120", "fix-ABC-121-api-199", "2" * 40))
        sent = mock.Mock(return_value=("sent", ""))
        fixsession.tell(self.config, "api", 199, *args[3:], send=sent)
        record, text = sent.call_args.args[1:]
        self.assertEqual(record["session"], "id-impl")
        self.assertEqual(text, "fix-ABC-121-api-199 pushed 2222222 to api #199 (fixes f1, f2). Nothing for you to "
                               "do: it fixes that PR on its own, and you go on building.")

    def test_a_failing_check_alone_starts_the_prs_fix_session(self):
        self.settle(199)
        self.assertEqual(self.due(), ["api #200: Auto-fix starts ABC-122's session (nobody was on it)"],
                         "#199 has nothing open")
        checktell.tell(self.config, "api", 199, "test", {"name": "test", "required": True}, {}, "1" * 40, T0)
        self.assertEqual(self.due(), ["api #199: Auto-fix starts ABC-121's session (nobody was on it)"])
        self.assertTrue(devstart.run(self.config, "api", 199, T0, FakeHands(alive=self.alive))[0])

    def test_a_fix_session_runs_until_its_pr_merges_then_it_ends(self):
        launched = self.start_both()
        self.found += [session("ABC-121 · Fixing #199", self.where, sid=launched[199]["session"])]
        self.settle(199)
        self.assertEqual(devend.finished(self.config, T0, lambda: self.found), [], "nothing left: it stays, idle")
        self.assertIn("fix-ABC-121-api-199", self.alive)
        devstart.drop(self.config, ["api#199"])
        said = devend.finished(self.config, T0, lambda: self.found)
        self.assertEqual(said, ["api#199: the session Auto-fix started for ABC-121 ended: its PR is merged or closed"])
        self.assertNotIn("fix-ABC-121-api-199", self.alive, "its window closed")
        self.assertIn("fix-ABC-122-api-200", self.alive, "the other PR's runs on")
        self.assertNotIn("api#199", devstart.read(self.config))

    def settle(self, number):
        """The PR's findings all settled: nothing left for a session."""
        review = selfreview.read(self.config, "api", number)
        for item in review["findings"]:
            item["mark"] = "not relevant"
        with open(selfreview.record_path(self.config, "api", number), "w") as out:
            json.dump(review, out)

    def end_fix_session(self, number=199):
        """The PR's fix session started, then its window is gone: the turn records it as ended."""
        launched = self.start_both()
        listed = self.found
        self.found = listed + [session("ABC-121 · Fixing #199", self.where, sid=launched[199]["session"])]
        self.due(T0 + timedelta(minutes=1))                        # seen running
        self.found = listed
        self.alive.discard(f"fix-ABC-{120 + (number - 198)}-api-{number}")
        self.settle(number)
        self.due(T0 + timedelta(minutes=5))
        self.assertEqual(devstart.read(self.config)["api#%d" % number]["state"], "ended")
        return launched

    def hand(self, at):
        from handed import api as handed
        return handed.add(self.config["state_dir"], "api", 199, "Rename it.", "Lena asked.", "ABC-120 · Implementing",
                          at.strftime("%Y-%m-%dT%H:%M:%SZ"))

    def test_a_fully_automatic_prs_ended_fix_session_starts_again_when_new_work_comes(self):
        self.end_fix_session()
        self.assertEqual(self.due(T0 + timedelta(minutes=6)), [], "no work since it ended: nothing starts")
        self.hand(T0 + timedelta(minutes=7))
        self.started.clear()
        said = self.due(T0 + timedelta(minutes=8))
        self.assertEqual(said, ["api #199: Auto-fix starts ABC-121's session (started again · 1 open item)"])
        self.assertEqual(self.started, [("api", 199)])
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, T0 + timedelta(minutes=8), hands),
                         (True, "started ABC-121's session"))
        self.assertEqual(hands.launched[0]["name"], "fix-ABC-121-api-199-2", "started again: round 2")

    def test_an_ended_fix_session_does_not_start_again_for_work_it_was_started_with(self):
        self.end_fix_session()
        self.started.clear()
        self.assertEqual(self.due(T0 + timedelta(minutes=9)), [])
        self.assertEqual(self.started, [])

    def test_with_build_by_itself_off_the_tickets_session_gets_the_findings_as_before(self):
        self.config["tickets"] = {"auto_build": False}
        review = selfreview.read(self.config, "api", 199)
        chosen = ticketsession.chosen(self.config, "api", 199, review, self.found, self.look, T0)
        self.assertEqual([one["name"] for one in chosen["sessions"]], [IMPLEMENTING])
        self.assertEqual(self.due(), [], "it is on the ticket: nothing starts")
        self.assertEqual(ticketsession.read(self.config)["ABC-120 in api"]["session"], "id-impl")

    def test_a_change_handed_before_the_fix_session_starts_reaches_it_and_the_story_session_gets_nothing(self):
        """2026-10-19: Auto-rebase handed #199's conflicting move with no fix session there; it was dropped, and the
        fix session started after it never heard."""
        thread.say(self.config["state_dir"], "api", 199, thread.PR_WATCH, thread.YOU, ["h1"],
                   "h1 · PR Watch hands you a change: move this branch.", T0, kind=thread.CHANGE, who="PR Watch")
        sent = []

        def carry(found):
            threadcarry.run(self.config, "api", 199, T0, found=found, look=self.look, review=False,
                            send=lambda config, target, text: sent.append((target["name"], text)) or ("sent", ""))
        carry(self.found)
        self.assertEqual(sent, [], "nobody is the PR's session yet, the story's is never")
        launched = self.start_both()
        self.found += [session("ABC-121 · Fixing #199", self.where, sid=launched[199]["session"])]
        carry(self.found)
        self.assertEqual([name for name, _ in sent], ["ABC-121 · Fixing #199"])
        self.assertIn("h1 · PR Watch hands you a change", sent[0][1])

    def test_a_message_for_a_pr_goes_to_the_session_the_table_names_for_it(self):
        """2026-10-27: messages for #121 went to #120's session: the record of one PR held the other's."""
        self.found += [session("fix-ABC-121-api-199", "/work/f199", tmux="fix-ABC-121-api-199", by_pr_watch=True),
                       session("fix-ABC-122-api-200", "/work/f200", tmux="fix-ABC-122-api-200", by_pr_watch=True)]
        ticketsession.change(self.config, "api#200", {"session": "id-fix-ABC-121-api-199", "name": "fix-ABC-121-api-199",
                                                      "pid": 1, "at": "2026-10-07T09:00:00Z", "claimed": "started"})
        shown = ticketsession.chosen(self.config, "api", 200, selfreview.read(self.config, "api", 200), self.found,
                                     self.look, T0)
        self.assertEqual([one["name"] for one in shown["sessions"]], ["fix-ABC-122-api-200"])
        self.assertEqual(ticketsession.read(self.config)["api#200"]["session"], "id-fix-ABC-122-api-200")
        self.assertIn("named for another PR", self.actions())

    def test_a_session_you_gave_the_pr_on_the_card_is_kept_whatever_its_window_is_named(self):
        self.found += [session("fix-ABC-121-api-199", "/work/f199", tmux="fix-ABC-121-api-199", by_pr_watch=True)]
        ticketsession.change(self.config, "api#200", {"session": "id-fix-ABC-121-api-199", "name": "x", "pid": 1,
                                                      "at": "2026-10-07T09:00:00Z", "claimed": "card"})
        shown = ticketsession.chosen(self.config, "api", 200, selfreview.read(self.config, "api", 200), self.found,
                                     self.look, T0)
        self.assertEqual([one["session"] for one in shown["sessions"]], ["id-fix-ABC-121-api-199"])

    def test_an_old_named_fix_window_is_still_found_for_its_pr(self):
        self.found += [session("ABC-121 · Fixing #199", "/work/f199", tmux="pr-watch+dev-api-199", by_pr_watch=True)]
        shown = ticketsession.chosen(self.config, "api", 199, selfreview.read(self.config, "api", 199), self.found,
                                     self.look, T0)
        self.assertEqual([one["name"] for one in shown["sessions"]], ["ABC-121 · Fixing #199"])


class MessengerName(unittest.TestCase):

    def test_a_messengers_name_says_the_key_it_carries_to(self):
        self.assertEqual(messenger.name_of({"name": IMPLEMENTING}), "PR Watch · to ABC-120")
        self.assertEqual(messenger.name_of({"name": "ABC-121 · Fixing #199"}), "PR Watch · to ABC-121")
        self.assertEqual(messenger.name_of({"name": "notes"}), "PR Watch · to notes")
        self.assertEqual(messenger.name_of({"name": None}), "PR Watch · to a session")


if __name__ == "__main__":
    unittest.main()

