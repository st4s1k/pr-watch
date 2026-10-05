"""A channel's sides from Claude Code's own session list (bin/presence.py, bin/channelsides.py): busy, idle or gone, from
~/.claude/sessions/<pid>.json. The maintainer, on a review session that ended without a word: "I'm not sure anyone on
the other end listens", then "if there's a more efficient way, this is what I want". No sandbox: temporary folders,
the list's files written here, the clock given."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import channel  # noqa: E402
import channeljoin  # noqa: E402
import channeltalk  # noqa: E402
import channelsides  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402

REVIEW = "5e55-review"
T0 = datetime(2026, 10, 3, 15, 40, tzinfo=timezone.utc)


def dead_pid():
    done = subprocess.Popen(["true"])
    done.wait()
    return done.pid


class Sides(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.list = os.path.join(self.tmp, "sessions")
        os.makedirs(self.list)
        self.repo_folder = os.path.join(self.tmp, "api")
        os.makedirs(os.path.join(self.repo_folder, "src"))
        kept, presence.FOLDER = presence.FOLDER, self.list
        self.addCleanup(setattr, presence, "FOLDER", kept)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com",
                                 "folder": self.repo_folder}]}
        os.makedirs(channel.folder(self.config))
        review = {"head": "1" * 40, "findings": [{"file": "a.py", "line": 2, "problem": "One.", "fix": ""}]}
        channel.open_channel(self.config, self.config["repos"][0], 199, "Retry", review, "/r", T0)
        channel.joined(self.config, "api", 199, "open session", "pr-watch-api-199", None, REVIEW)
        self.sleeper = subprocess.Popen(["sleep", "60"])
        self.addCleanup(self.sleeper.kill)

    def session(self, pid, name, status, cwd, session=None, tmux=None, **more):
        data = dict({"pid": pid, "sessionId": session or f"id-{name}", "cwd": cwd, "name": name, "status": status,
                     "kind": "interactive"}, **({"tmux": tmux} if tmux else {}), **more)
        with open(os.path.join(self.list, f"{pid}.json"), "w") as out:
            json.dump(data, out)

    def sides(self):
        return {side["alias"]: side for side in channelsides.of(self.config, "api", 199, presence.sessions())}

    def test_a_busy_an_idle_and_a_dead_session_show_their_three_states(self):
        self.session(os.getpid(), "private review api #199", "idle", "/r", REVIEW, "pr-watch-api-199:@1.%1")
        self.session(self.sleeper.pid, "API-12", "busy", os.path.join(self.repo_folder, "src"))
        self.session(dead_pid(), "API-7", "idle", self.repo_folder)                     # its pid is dead
        self.session(os.getppid(), "private review api #200", "busy", self.repo_folder, tmux="pr-watch-api-200:@2.%2")
        shown = self.sides()
        self.assertEqual((shown["review"]["state"], shown["api"]["state"]), ("idle", "busy"))
        self.assertEqual(shown["api"]["sessions"], [{"name": "API-12", "busy": True}],
                         "the dead one and pr-watch's own pass in the folder are not the repo's side")
        channelsides.observe(self.config, T0 + timedelta(minutes=1))                    # the timer sees both
        self.sleeper.kill()
        self.sleeper.wait()
        shown = self.sides()
        self.assertEqual((shown["api"]["state"], shown["api"]["since"]), ("gone", "2026-10-03T15:41:00Z"))
        os.remove(os.path.join(self.list, f"{os.getpid()}.json"))                       # the review's file gone
        self.assertEqual(self.sides()["review"]["state"], "gone")

    def test_seen_is_written_at_most_every_minute_while_a_side_runs(self):
        self.session(self.sleeper.pid, "API-12", "idle", self.repo_folder)
        seen = lambda: channel.records(self.config)["api#199"]["seen"]
        channelsides.observe(self.config, T0)
        channelsides.observe(self.config, T0 + timedelta(seconds=30))
        self.assertEqual(seen(), {"api": "2026-10-03T15:40:00Z"})
        channelsides.observe(self.config, T0 + timedelta(seconds=61))
        self.assertEqual(seen(), {"api": "2026-10-03T15:41:01Z"})
        self.assertEqual(self.sides()["api"]["state"], "idle")

    def test_a_repo_with_no_session_since_the_channel_opened_says_none(self):
        shown = self.sides()
        self.assertEqual((shown["api"]["state"], shown["review"]["state"], shown["review"]["since"]),
                         ("none", "gone", None), "the review ran when it joined: not there now is gone")

    def test_a_pid_now_another_process_is_a_session_that_ended(self):
        start = subprocess.run(["ps", "-o", "lstart=", "-p", str(self.sleeper.pid)], capture_output=True, text=True,
                               env=dict(os.environ, LC_ALL="C")).stdout.strip()
        moved = (presence.moment(start) - timedelta(hours=3)).strftime("%a %b %d %H:%M:%S %Y")   # another time zone
        self.session(self.sleeper.pid, "API-12", "busy", self.repo_folder, procStart=moved)
        self.assertEqual(self.sides()["api"]["state"], "busy", "the same start, written in UTC")
        self.session(self.sleeper.pid, "API-12", "busy", self.repo_folder, procStart="Mon Jan  1 00:00:07 2024")
        self.assertEqual(self.sides()["api"]["state"], "none")

    def test_no_session_list_shows_no_presence_and_nothing_breaks(self):
        shutil.rmtree(self.list)
        self.assertIsNone(presence.sessions())
        self.assertIsNone(channelsides.listing(self.config))
        channelsides.observe(self.config, T0 + timedelta(minutes=1))
        self.assertNotIn("seen", channel.records(self.config)["api#199"])

    def test_a_closing_channel_shows_no_sides_and_is_not_looked_at(self):
        self.session(self.sleeper.pid, "API-12", "busy", self.repo_folder)
        channel.close(self.config, "api", 199, "Close on the card", T0)
        channelsides.observe(self.config, T0 + timedelta(minutes=1))
        self.assertIsNone(channelsides.of(self.config, "api", 199, presence.sessions()))
        self.assertNotIn("seen", channel.records(self.config)["api#199"])

    def test_a_broken_file_in_the_list_is_skipped_and_a_failed_look_never_stops_the_turn(self):
        with open(os.path.join(self.list, "1.json"), "w") as out:
            out.write("{not json")
        self.session("12", "API-9", "busy", self.repo_folder)                           # a pid that is no number
        self.session(self.sleeper.pid, "API-12", "idle", self.repo_folder)
        self.assertEqual(self.sides()["api"]["sessions"], [{"name": "API-12", "busy": False}])
        data = channel.records(self.config)
        data["api#199"]["seen"] = {"api": "yesterday"}                                  # a stamp that does not read
        channel.save(self.config, data)
        channelsides.observe(self.config, T0)
        self.assertIn("A channel's sides could not be read", open(os.path.join(self.config["state_dir"], "errors.log")).read())
        self.assertEqual(background.PREFIX, presence.TMUX_PREFIX, "pr-watch's own sessions are told by that prefix")

    def test_the_review_listens_only_while_its_watch_of_the_channel_file_runs(self):
        """Seen 2026-10-05: the card said "review: idle, listening" while the review's join line sat in its window,
        never sent, and nothing watched the channel: the author's message got no answer. A channel pr-watch carries
        (bin/channelcarry.py) needs no watch: the card says nothing of one; this is a channel from before."""
        self.session(os.getpid(), "private review api #199", "idle", "/r", REVIEW, "pr-watch-api-199:@1.%1")
        self.assertNotIn("watching", self.sides()["review"], "carried: no watch to speak of")
        with channel.locked(self.config):
            data = channel.records(self.config)
            data["api#199"].pop("carried")
            channel.save(self.config, data)
        self.assertIs(self.sides()["review"]["watching"], False)
        path = channel.records(self.config)["api#199"]["file"]
        watch = lambda file: subprocess.Popen([sys.executable, os.path.join(REPO, "bin", "channel.py"), "watch", file],
                                              stdout=subprocess.DEVNULL)
        elsewhere = os.path.join(self.tmp, "CHANNEL-REVIEW-WEB-web-7.md")
        with open(elsewhere, "w") as out:                                               # a watch of a file that is gone ends
            out.write("# Chat log `web-7`\n")
        other = watch(elsewhere)
        self.addCleanup(other.kill)
        self.assertIs(self.sides()["review"]["watching"], False, "another channel's watch is not this one's")
        mine = watch(path)
        self.addCleanup(mine.kill)
        self.assertIs(self.sides()["review"]["watching"], True)
        with mock.patch.object(presence, "watched", return_value=None):              # ps cannot tell: no word on it
            self.assertIsNone(self.sides()["review"]["watching"])
        self.session(os.getpid(), "private review api #199", "busy", "/r", REVIEW, "pr-watch-api-199:@1.%1")
        self.assertNotIn("watching", self.sides()["review"], "busy says busy")
        mine.kill()
        mine.wait()
        self.assertNotIn(os.path.realpath(path), presence.watched())

    def test_a_join_never_sent_whose_window_ended_leaves_without_a_word_and_its_warning_goes(self):
        told = "the review was not told to join: Open terminal and press Enter"
        channel.joined(self.config, "api", 199, channel.NOT_SENT, "pr-watch-api-199-channel", told, REVIEW)
        channeljoin.not_sent(self.config, "api", 199, "pr-watch-api-199-channel")
        warning = lambda: [record for record in prwatch.read_errors(self.config["state_dir"]) if told in record["message"]]
        self.assertFalse(warning()[0].get("recoveredAt"))
        review = {"head": "1" * 40, "findings": [{"id": "f1", "file": "a.py", "line": 2, "problem": "One.", "mark": ""}]}
        channeltalk.turn(self.config, T0 + timedelta(minutes=1), lambda record: False, lambda *pr: review,
                         lambda *pr: False)
        self.assertEqual(channel.records(self.config)["api#199"]["joined"], channel.NOT_SENT,
                         "the channel's turn leaves a join not sent to its own settling")
        with mock.patch.object(channeljoin, "answering", return_value=False):
            said = channeljoin.settle_not_sent(self.config, T0 + timedelta(minutes=1))
        self.assertEqual(said, ["api PR 199: the review's window ended before its join of channel api-199 was sent"])
        record = channel.records(self.config)["api#199"]
        self.assertEqual((record["joined"], record["joinWhy"]), (None, "its session ended"))
        self.assertTrue(warning()[0].get("recoveredAt"))
        channel.joined(self.config, "api", 200, channel.NOT_SENT, "pr-watch-api-200-channel", told, REVIEW)
        channeljoin.not_sent(self.config, "api", 200, "pr-watch-api-200-channel")
        self.assertEqual(len(warning()), 2, "one record per PR: #199's going takes nothing of #200's")
        with open(record["file"]) as text:
            self.assertNotIn("review → all: leave", text.read(), "it never joined: no leave line in the channel")

    def test_a_side_that_cannot_be_told_is_left_out(self):
        channel.joined(self.config, "api", 199, None, None, "tmux is not installed", None)
        with mock.patch.object(prwatch, "repo_folders", return_value=[]):
            self.assertEqual(channelsides.of(self.config, "api", 199, presence.sessions()), [])


if __name__ == "__main__":
    unittest.main()
