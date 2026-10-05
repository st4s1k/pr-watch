"""Send to channel on a My PRs finding, and Send all to channel (bin/channelsend.py). The maintainer: "queue first in
line 'send to channel' in my prs, near the copy as prompt button". No sandbox: temporary folders, the clock given."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import channel  # noqa: E402
import channelfile  # noqa: E402
import channelsend  # noqa: E402
import channeltalk  # noqa: E402

T0 = datetime(2026, 10, 3, 18, 58, tzinfo=timezone.utc)


class SendToChannel(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(channel.folder(self.config))
        self.review = {"head": "1" * 40, "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""},
            {"id": "f3", "file": "a.py", "problem": "Tabs.", "fix": "", "mark": "not relevant"}]}

    def send(self, ids=None, at=T0):
        return channelsend.send(self.config, self.config["repos"][0], 199, "Retry the upload", self.review, "/r", ids, at)

    def text(self):
        with open(channel.opened(self.config, "api", 199)["file"]) as source:
            return source.read()

    def test_with_no_channel_open_it_opens_one_with_that_finding_only(self):
        ok, message, record, opened = self.send(["f2"])
        self.assertEqual((ok, opened, record["name"], record["line"]), (True, True, "api-199", "/open-channel join api-199 api"))
        self.assertEqual(message, "Sent to api-199, a new channel: copied /open-channel join api-199 api, paste it in a "
                                  "session open in api")
        text = self.text()
        self.assertIn("] review → api: finding f2 of the private review of #199\n", text)
        self.assertIn("f2 · src/db.py:9\nThe connection leaks.", text)
        self.assertNotIn("The retry never stops", text, "only what was sent")
        self.assertIn("(Sent from PR Watch's My PRs card.)", text)
        for step in ("commit", "push", "run the tests"):
            self.assertNotIn(step, text.lower(), "no step: what to do is the other session's call")
        self.assertEqual(channelsend.waiting(self.config, "api", 199), {"f2": "2026-10-03T18:58:00Z"})

    def open_with(self, *ids, at=T0):
        """A channel opened as Open channel or by itself opens it, its first message holding the findings `ids`."""
        held = [item for item in self.review["findings"] if item["id"] in ids]
        return channel.open_channel(self.config, self.config["repos"][0], 199, "Retry the upload",
                                    dict(self.review, findings=held), "/r", at)

    def test_one_finding_into_an_open_channel_is_one_message_by_id_and_a_second_press_sends_nothing(self):
        self.open_with()
        before = len(channelfile.sent(channel.opened(self.config, "api", 199)["file"]))
        ok, message, _, opened = self.send(["f1"], T0 + timedelta(minutes=2))
        self.assertEqual((ok, message, opened), (True, "Sent to api-199", False))
        messages = channelfile.sent(channel.opened(self.config, "api", 199)["file"])
        self.assertEqual(messages[before:], [("review", "api", "finding f1 of the private review of #199")])
        self.assertIn("f1 · src/retry.py:42\nThe retry never stops.\n\nSuggested fix:\n```\nfor _ in range(3):\n```",
                      self.text())
        again = self.send(["f1"], T0 + timedelta(minutes=3))
        self.assertEqual(again[:2], (True, f"Already in api-199 since {channel.local_time(T0 + timedelta(minutes=2))[11:]}"))
        self.assertEqual(len(channelfile.sent(channel.opened(self.config, "api", 199)["file"])), before + 1, "nothing sent")
        channeltalk.append(channel.opened(self.config, "api", 199)["file"], T0, "pr-watch", "api", "no answer from review")
        channeltalk.append(channel.opened(self.config, "api", 199)["file"], T0, "api", "all", "ack")
        self.assertEqual(list(channelsend.waiting(self.config, "api", 199)), ["f1"], "pr-watch's line and an ack answer nothing")
        channeltalk.append(channel.opened(self.config, "api", 199)["file"], T0, "api", "all", "looking at it",
                           "f10 and the rest later")
        self.assertEqual(list(channelsend.waiting(self.config, "api", 199)), ["f1"], "a message that does not name f1")
        channeltalk.append(channel.opened(self.config, "api", 199)["file"], T0, "api", "review", "fixed, staged",
                           "f1: the loop stops after three tries now.")
        self.assertEqual(channelsend.waiting(self.config, "api", 199), {}, "its answer names it: it may go again")
        self.assertEqual(self.send(["f1"], T0 + timedelta(minutes=9))[1], "Sent to api-199")

    def test_send_all_sends_the_open_ones_in_one_message_and_skips_the_ones_waiting(self):
        self.open_with()
        self.send(["f1"])
        ok, message, _, _ = self.send(None, T0 + timedelta(minutes=1))
        self.assertEqual((ok, message), (True, "Sent to api-199 (f1 already there)"))
        last = channelfile.sent(channel.opened(self.config, "api", 199)["file"])[-1]
        self.assertEqual(last, ("review", "api", "finding f2 of the private review of #199"))
        self.assertEqual(self.send(None, T0 + timedelta(minutes=2))[1][:len("Already in api-199")], "Already in api-199")
        self.review["findings"][1]["mark"] = "done"
        self.review["findings"][0]["mark"] = "done"
        self.assertEqual(self.send(None)[:2], (False, "api #199: no open findings to send"))
        self.assertEqual(self.send(["f3"])[:2], (False, "api #199: no open finding f3"), "marked: not open")

    def test_send_all_with_none_open_opens_the_channel_with_every_open_finding_in_one_message(self):
        ok, _, _, opened = self.send()
        self.assertEqual((ok, opened), (True, True))
        self.assertEqual(channelfile.sent(channel.opened(self.config, "api", 199)["file"]),
                         [("review", "api", "2 findings of the private review of #199: f1, f2")])
        self.assertEqual(sorted(channelsend.waiting(self.config, "api", 199)), ["f1", "f2"])

    def test_a_closing_channel_is_not_sent_to_a_new_one_opens(self):
        self.open_with("f1", "f2")
        channel.close(self.config, "api", 199, "closed on its card", T0)
        self.assertEqual(channelsend.waiting(self.config, "api", 199), {}, "its channel closed: Send is back")
        ok, _, record, opened = self.send(["f1"])
        self.assertEqual((ok, opened, record["name"]), (True, True, "api-199-2"))

    # Every finding pr-watch puts into the channel counts as sent. Seen on a PR: the channel opened by itself with f1
    # in its first message, the card still offered Send to channel, and a press sent f1 a second time.

    def test_a_channel_opened_by_itself_counts_its_findings_sent_and_a_press_sends_nothing(self):
        record = channel.open_channel(self.config, self.config["repos"][0], 199, "Retry the upload", self.review, "/r",
                                      T0, more={"auto": True})
        self.assertEqual(channelsend.waiting(self.config, "api", 199),
                         {"f1": "2026-10-03T18:58:00Z", "f2": "2026-10-03T18:58:00Z"}, "f3 is marked: not in it")
        ok, message, _, opened = self.send(None, T0 + timedelta(minutes=20))
        self.assertEqual((ok, message, opened), (True, f"Already in api-199 since {channel.local_time(T0)[11:]}", False))
        self.assertEqual(len(channelfile.sent(record["file"])), 1, "f1 and f2 are not sent a second time")
        self.assertIn("Review findings (2)\n\nf1 · src/retry.py:42\nThe retry never stops.", self.text(),
                      "by id: the other side answers one by it")
        self.assertIn("\n\nf2 · src/db.py:9\nThe connection leaks.", self.text())

    def test_an_answered_finding_may_go_again_the_others_stay_in_the_channel(self):
        record = self.open_with("f1", "f2")
        channeltalk.append(record["file"], T0, "api", "review", "not relevant", "f2: the pool closes it.")
        self.assertEqual(list(channelsend.waiting(self.config, "api", 199)), ["f1"])
        ok, message, _, _ = self.send(None, T0 + timedelta(minutes=1))
        self.assertEqual((ok, message), (True, "Sent to api-199 (f1 already there)"))
        self.assertEqual(channelfile.sent(record["file"])[-1], ("review", "api", "finding f2 of the private review of #199"))

    def test_a_later_reviews_new_finding_posted_into_the_channel_counts_as_sent(self):
        record = self.open_with("f1")
        channeltalk.append(record["file"], T0, "api", "review", "fixed", "f1: pushed.")
        later = {"head": "2" * 40, "previousHead": "1" * 40, "fixed": [], "findings": [
            dict(self.review["findings"][0], since="still"),
            {"id": "f4", "file": "src/up.py", "line": 3, "problem": "The size is read twice.", "fix": "", "since": "new"},
            {"id": "f5", "file": "src/up.py", "line": 9, "problem": "Old.", "fix": "", "since": "new", "mark": "done"}]}
        later_at = T0 + timedelta(minutes=30)
        self.assertTrue(channeltalk.result(self.config, "api", 199, later, later_at))
        self.assertEqual(channelsend.waiting(self.config, "api", 199), {"f4": "2026-10-03T19:28:00Z"},
                         "f4 went in by id; f1 is only named as still open, its answer stands; f5 is marked")
        self.assertIn("f4 · src/up.py:3\nThe size is read twice.", self.text())
        self.review = later
        self.assertEqual(self.send(["f4"], later_at)[1], f"Already in api-199 since {channel.local_time(later_at)[11:]}")
        self.assertEqual(self.send(["f1"], later_at)[1], "Sent to api-199", "answered: it may go again")
        channeltalk.append(record["file"], later_at, "api", "review", "on it", "f4 next.")
        self.assertEqual(list(channelsend.waiting(self.config, "api", 199)), ["f1"], "f4 answered after it went in")

    def test_a_review_result_with_no_channel_open_marks_nothing(self):
        later = {"head": "2" * 40, "findings": [{"id": "f4", "problem": "x", "since": "new"}], "fixed": []}
        self.assertFalse(channeltalk.result(self.config, "api", 199, later, T0))
        self.open_with("f1")
        channel.close(self.config, "api", 199, "closed on its card", T0)
        self.assertFalse(channeltalk.result(self.config, "api", 199, later, T0))
        self.assertNotIn("f4", channel.opened(self.config, "api", 199).get("sent") or {})


if __name__ == "__main__":
    unittest.main()
