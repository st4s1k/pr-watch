"""What's new (whatsnew.py), on the test kit: every release since the one last shown, one release, and Earlier
releases a page at a time, for a checkout and for the app; the release last shown, the top's (ui.json) else the one
the last update came from; its address on the host's routes point. The sections are given: no git, no install.
Seconds. The same against a real checkout and the app's own top: tests/test_update.py WhatsNewSince."""
import gzip
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import api, notes, whatsnew  # noqa: E402
from updates.tests.fixtures import Top  # noqa: E402

HEADER = "# Changelog\n\nNewest first.\n\n"
OLD = ("## 2029-12-31 · 1a2b3c4 · Before releases\n- **Fixed** A change from before releases.\n\n"
       "## 2029-12-30 · The first change\n- **Added** The very first thing.\n")


def section(version, day, title):
    head = f"## {version} · {day}" if version else "## Unreleased"
    return f"{head}\n\n### {title}\n- **Added** A thing.\n\n"


ENTRIES = notes.sections(HEADER + section(None, None, "Not released yet") + section("v1.2.0", "2030-01-03", "Third")
                         + section("v1.1.0", "2030-01-02", "Second") + section("v1.0.0", "2030-01-01", "First") + OLD)
RELEASED = ENTRIES[1:]                                 # the app's own CHANGELOG.md: no "Unreleased"


def titles(found):
    return [entry["title"] for entry in found]


class Since(unittest.TestCase):
    """After an update: every release since the one last shown, newest first, up to the running one."""

    def test_a_checkout_on_a_release(self):
        since = lambda seen: titles(whatsnew.since(seen, RELEASED, "v1.2.0"))   # noqa: E731
        self.assertEqual(since("v1.0.0"), ["v1.2.0", "v1.1.0"], "an update that jumped two releases: both")
        self.assertEqual(since("v1.1.0"), ["v1.2.0"])
        self.assertEqual(since("v1.1.0+2"), ["v1.2.0"], "a checkout's version past a release")
        self.assertEqual(since("v1.2.0"), [])
        self.assertEqual(since("1a2b3c4"), ["v1.2.0"], "no release named: the running one's only")
        self.assertEqual(since(None), ["v1.2.0"])

    def test_a_checkout_past_its_release_shows_unreleased_too(self):
        self.assertEqual(titles(whatsnew.since("v1.1.0", ENTRIES, "v1.2.0+3")), ["Unreleased", "v1.2.0"])

    def test_the_app_shows_up_to_the_release_it_runs_and_never_unreleased(self):
        with mock.patch.object(whatsnew, "APP", "/Applications/PR Watch.app"):
            self.assertEqual(titles(whatsnew.since("v1.0.0", ENTRIES, "v1.1.0")), ["v1.1.0"])
            self.assertEqual(titles(whatsnew.since("1a2b3c4", ENTRIES, "v1.1.0")), ["v1.1.0"],
                             "no release named: the running one's, not the newest section")
            self.assertEqual(titles(whatsnew.since("1a2b3c4", RELEASED, "unknown")), ["v1.2.0"],
                             "a version it does not know: the newest section")


class Answer(unittest.TestCase):
    """GET /api/whatsnew's answer: {ok, entries, more}; more says Earlier releases has something after the last."""

    def ask(self, **query):
        with mock.patch.object(whatsnew, "sections_here", return_value=(ENTRIES, "v1.2.0+3")):
            answer = whatsnew.answer(query)
        return titles(answer["entries"]), answer["more"]

    def test_one_release_and_earlier_releases_a_page_at_a_time(self):
        self.assertEqual(self.ask(since="v1.1.0"), (["Unreleased", "v1.2.0"], True), "the ones before: one press away")
        self.assertEqual(self.ask(at="v1.1.0"), (["v1.1.0"], True))
        self.assertEqual(self.ask(at="v9.9.9"), ([], False), "a release this version does not know")
        self.assertEqual(self.ask(before="Unreleased"),
                         (["v1.2.0", "v1.1.0", "v1.0.0", "Before releases", "The first change"], False), "five a page")
        self.assertEqual(self.ask(before="v1.2.0"),
                         (["v1.1.0", "v1.0.0", "Before releases", "The first change"], False))
        self.assertEqual(self.ask(before="The first change"), ([], False))

    def test_no_question_or_no_changelog_says_so(self):
        self.assertEqual(whatsnew.answer({}), {"ok": False, "entries": [], "more": False,
                                               "message": "ask since, at or before"})
        with mock.patch.object(whatsnew, "sections_here", side_effect=RuntimeError("not a git checkout")):
            self.assertEqual(whatsnew.answer({"at": "v1.0.0"}), {"ok": False, "entries": [], "more": False,
                                                                 "message": "not a git checkout"})


class LastSeen(unittest.TestCase):
    """The release What's new last showed: the top's (ui.json's whatsNewSeen), else the one the last update in
    actions.log came from, else None."""

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)

    def log(self, *lines):
        with open(os.path.join(self.kit.state_dir, "actions.log"), "a") as log:
            log.write("".join(line + "\n" for line in lines))

    def test_the_top_s_wins_else_the_release_the_last_update_came_from(self):
        nothing = Top()
        self.assertIsNone(api.last_seen(nothing, self.kit.state_dir), "a new install: nothing to show")
        self.log("2026-10-01T08:00:00Z pr-watch auto-updated v1.60.0 -> v1.61.0 (app): swapped",
                 "2026-10-02T08:00:00Z pr-watch updated v1.61.0+2 -> v1.62.0 (abc1234 -> def5678): pulled",
                 "2026-10-02T09:00:00Z pr-watch auto-update of v1.63.0 not now: a review is running")
        self.assertEqual(api.last_seen(nothing, self.kit.state_dir), "v1.61.0", "kept by no page yet: the log's")
        self.log("2026-10-03T08:00:00Z pr-watch auto-updated v1.62.0 -> v1.63.0 (app): swapped")
        self.assertEqual(api.last_seen(nothing, self.kit.state_dir), "v1.62.0", "an automatic update counts as well")
        kept = Top(seen="v1.58.0")
        self.assertEqual(api.last_seen(kept, self.kit.state_dir), "v1.58.0", "the page's, whatever the port")
        self.assertEqual(kept.parts("whats_new_seen"), [(self.kit.state_dir,)])

    def test_the_update_of_yesterday_is_found(self):
        os.makedirs(os.path.join(self.kit.state_dir, "archive"))
        with gzip.open(os.path.join(self.kit.state_dir, "archive", "actions-2026-10-28.log.gz"), "wt") as out:
            out.write("2026-10-28T08:00:00Z pr-watch updated v1.61.0+2 -> v1.62.0 (abc1234 -> def5678): pulled\n")
        self.log("2026-10-29T08:00:00Z pr-watch auto-update of v1.63.0 not now: a review is running")
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-29T10:00:00Z"}):
            self.assertEqual(api.last_seen(Top(), self.kit.state_dir), "v1.61.0")

    def test_only_the_log_s_end_is_read(self):
        self.log("2026-10-01T08:00:00Z pr-watch updated v1.60.0 -> v1.61.0 (abc1234 -> def5678): pulled",
                 "x" * whatsnew.TAIL)
        self.assertIsNone(api.last_seen(Top(), self.kit.state_dir), "an update older than the log's end: not read")


class Route(unittest.TestCase):
    """Its address on the host: GET /api/whatsnew, its query as the server parses it (a list per key)."""

    def test_it_plugs_in_its_one_address(self):
        kit = Kit().plug(api)
        self.addCleanup(kit.close)
        self.assertEqual(sorted(kit.routes()), [("GET", "/api/whatsnew")])
        with mock.patch.object(whatsnew, "sections_here", return_value=(ENTRIES, "v1.2.0+3")):
            status, answer = kit.routes()["GET", "/api/whatsnew"]({"at": ["v1.0.0"]}, kit.state_dir)
        self.assertEqual((status, answer["ok"], titles(answer["entries"]), answer["more"]),
                         (200, True, ["v1.0.0"], True))


if __name__ == "__main__":
    unittest.main()
