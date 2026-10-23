"""Fully automatic on My tickets (automode.py): the switch is every ticket's default and a ticket's own choice wins;
a flip of the switch reaches only the tickets that follow it; Start's last choice from before the switch becomes the
switch once. On the test kit; seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import automode, starts  # noqa: E402

KEY = "tickets.auto_full"


def config(kit, on=None):
    return dict(kit.config(), tickets={} if on is None else {"auto_full": on})


class Automode(unittest.TestCase):

    def kit(self):
        kit = Kit()
        self.addCleanup(kit.close)
        automode.register(kit)
        return kit

    def test_a_ticket_follows_the_switch_until_it_has_its_own(self):
        kit = self.kit()
        files.write_json(starts.path(kit.state_dir), {"A-1": {"key": "A-1", "session": "s"},
                                                      "A-2": {"key": "A-2", "session": "s", "full": False},
                                                      "A-3": {"key": "A-3", "session": "s", "full": True}})
        self.assertEqual([automode.chosen(one, True) for one in ({}, {"full": False}, {"full": "yes"})],
                         [True, False, True])
        self.assertEqual([automode.follows(one) for one in ({}, {"full": False}, {"full": None})], [True, False, True])
        for on, wanted in ((True, [True, False, True]), (False, [False, False, True])):
            now = config(kit, on)
            self.assertEqual([automode.full(now, story) for story in ("A-1", "A-2", "A-3")], wanted)
            self.assertEqual([automode.fully_automatic(now, story) for story in ("A-1", "A-2", "A-3")], wanted)
        self.assertFalse(automode.fully_automatic(config(kit, True), "A-9"), "no record: no session")

    def test_a_start_keeps_a_pick_only_unlike_the_switch(self):
        self.assertEqual(automode.kept_choice(True, {}, False), {"full": True})
        self.assertEqual(automode.kept_choice(True, {"full": False}, True), {}, "like the switch: it follows")
        self.assertEqual(automode.kept_choice(None, {"full": False}, True), {"full": False}, "no pick keeps its own")
        self.assertEqual(automode.kept_choice(None, {}, True), {}, "and with none, it follows")

    def test_a_flip_of_the_switch_reaches_only_the_followers(self):
        kit = self.kit()
        files.write_json(starts.path(kit.state_dir), {
            "A-1": {"key": "A-1", "prs": ["api#1", "api#2"]}, "A-2": {"key": "A-2", "prs": ["api#3"], "full": False},
            "A-3": {"key": "A-3", "prs": ["api#4"]}})
        with mock.patch("tickets.ticketauto.switch") as switch:
            automode.saved(config(kit, True), [(KEY, False, True)])
            switch.assert_called_once()
            self.assertEqual(sorted(switch.call_args.args[1]), ["api#1", "api#2", "api#4"])
            self.assertIs(switch.call_args.args[2], True)
            switch.reset_mock()
            automode.saved(config(kit, True), [("tickets.auto_plan", False, True)])
            switch.assert_not_called()

    def test_the_last_start_choice_becomes_the_switch_once(self):
        kit = self.kit()
        mode = automode.path(kit.state_dir)
        with mock.patch("settings.api.read_raw") as read, mock.patch("settings.api.save_config") as save:
            kit.fire("check", kit.config(), kit.state_dir, None)
            save.assert_not_called()                   # no file
            files.write_json(mode, {"full": True})
            read.return_value = {"tickets": {}}
            kit.fire("check", kit.config(), kit.state_dir, None)
            self.assertEqual(save.call_args.args[1], {"tickets": {"auto_full": True}})
            self.assertFalse(os.path.exists(mode))
            save.reset_mock()
            files.write_json(mode, {"full": True})
            read.return_value = {"tickets": {"auto_full": False}}
            kit.fire("check", kit.config(), kit.state_dir, None)
            save.assert_not_called()                   # a set switch stays
            self.assertFalse(os.path.exists(mode))
            files.write_json(mode, {"full": True})
            read.side_effect = ValueError("not json")
            kit.fire("check", kit.config(), kit.state_dir, None)   # a config that does not parse stops nothing
            self.assertTrue(os.path.exists(mode), "the next check tries again")


if __name__ == "__main__":
    unittest.main()
