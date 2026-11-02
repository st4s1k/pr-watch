"""Conditional GitHub reads (bin/core/ghreads.py): a plain REST read through prwatch.gh goes with the ETag of its last
answer, and GitHub's 304 for an unchanged one gives the kept answer (tiny, and not counted against the API limit).
Through the fake gh in a sandbox: it answers -i with the head and an ETag, and an If-None-Match of that ETag with a
304 and gh's exit 1 (tests/fake-gh/fakegh.py). Real gh's head (CRLF lines) as plain functions."""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-ghreads-")
atexit.register(shutil.rmtree, UNIT_HOME, True)
os.environ["HOME"] = UNIT_HOME                         # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
from core import ghreads  # noqa: E402
import prwatch  # noqa: E402
from core import github  # noqa: E402

REVIEWS = "repos/acme/api/pulls/214/reviews?per_page=100"
BRANCH = ("repos/acme/api", "--jq", "{b: .default_branch}")


class ConditionalReads(unittest.TestCase):
    """Item "Conditional GitHub reads: an unchanged answer is a 304" (the maintainer: "performance is important,
    quick updates"): the watcher's and the dashboard's REST reads (a PR's reviews, the repo, main's head) asked GitHub
    for the whole answer at every check, though most found nothing new."""

    def setUp(self):
        from sandbox import Sandbox                     # noqa: E402 (its fake gh answers; nothing reaches GitHub)
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        env = {name: self.box.env[name] for name in ("HOME", "PATH", "PR_WATCH_CONFIG")}
        self.slept = []                                 # a wait before another try: recorded, not slept
        for patch in (mock.patch.dict(os.environ, env), mock.patch.dict(prwatch.UNREACHED, clear=True),
                      mock.patch.object(github, "sleep", self.slept.append),
                      mock.patch.object(ghreads, "PRUNED", set())):
            patch.start()
            self.addCleanup(patch.stop)

    def asked(self, *args):
        """The calls.log arguments of each call made for `args` (what was added after them included)."""
        return [call["args"] for call in self.box.calls()
                if call["args"][1:1 + len(args)] == list(args) and "flaky" not in call]

    def kept(self):
        """The kept answers' files: <state_dir>/gh-etags/*.json."""
        where = os.path.join(self.box.state, ghreads.FOLDER)
        return sorted(os.path.join(where, name) for name in os.listdir(where)) if os.path.isdir(where) else []

    def test_an_unchanged_answer_is_a_304_that_gives_the_kept_answer(self):
        first = prwatch.gh("github.com", "api", REVIEWS)
        self.assertTrue(first, "the PR's reviews")
        self.assertEqual(prwatch.gh("github.com", "api", REVIEWS), first)
        plain, conditional = self.asked(REVIEWS)
        self.assertEqual(plain[2:], ["-i"], "the first: no ETag yet; -i shows GitHub's")
        self.assertEqual(conditional[2:4], ["-i", "-H"])
        self.assertTrue(conditional[4].startswith('If-None-Match: W/"'), conditional)
        self.assertEqual(self.slept, [], "a 304 (gh exits 1 on it) is no failure to try again")
        [path] = self.kept()
        with open(path) as source:
            kept = json.load(source)
        self.assertEqual((kept["call"], conditional[4]),
                         (["github.com", "api", REVIEWS], f"If-None-Match: {kept['etag']}"))
        kept["out"] = '[{"id": 1, "state": "KEPT"}]'
        with open(path, "w") as out:
            json.dump(kept, out)
        self.assertEqual(prwatch.gh("github.com", "api", REVIEWS), [{"id": 1, "state": "KEPT"}],
                         "unchanged on GitHub: the kept answer, not a new one")

    def test_a_changed_answer_is_github_s_new_one_and_kept_for_the_next(self):
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"})
        self.box.repo("acme/api", lambda data: data.update(default_branch="trunk"))
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "trunk"}, "changed: a 200, the new answer")
        [path] = self.kept()
        with open(path) as source:
            etag = json.load(source)["etag"]
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "trunk"})
        sent = [args[args.index("-H") + 1] if "-H" in args else None for args in self.asked(*BRANCH)]
        self.assertEqual(sent[0], None)
        self.assertNotEqual(sent[1], sent[2], "the next asks with the changed answer's ETag")
        self.assertEqual(sent[2], f"If-None-Match: {etag}")

    def test_a_read_asked_with_its_etag_that_meets_the_network_is_tried_again_with_it(self):
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"})
        self.box.flaky({"match": "If-None-Match", "times": 1,
                        "error": 'Get "https://api.github.com/repos/acme/api": dial tcp 10.0.0.1:443: i/o timeout'})
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"}, "the retry's 304: the kept answer")
        first, again = self.asked(*BRANCH)[1:]
        self.assertEqual((first[4:6], first[4:]), (["-i", "-H"], again[4:]), "the same If-None-Match")
        self.assertEqual(len(self.slept), 1, "one wait, for the network; none for the 304 (--jq's JSON error)")

    def test_each_call_keeps_its_own_answer(self):
        whole = prwatch.gh("github.com", "api", "repos/acme/api")
        self.assertEqual((whole["default_branch"], prwatch.gh("github.com", "api", *BRANCH)), ("main", {"b": "main"}))
        self.assertEqual(prwatch.gh("github.com", "api", "repos/acme/api"), whole, "the whole repo, not the --jq's")
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"})
        login = prwatch.gh_login("github.com")
        self.assertEqual(prwatch.gh_login("github.com"), login, "gh_text's reads too")
        self.assertEqual(len(self.kept()), 3)
        self.assertEqual(len([args for args in self.asked("user", "--jq", ".login") if "-H" in args]), 1)

    def test_graphql_writes_and_calls_with_flags_of_their_own_go_as_they_are(self):
        for args in (["api", "graphql", "-f", "query=query { viewer { login } }"],
                     ["api", "repos/acme/api/issues/215/comments", "-f", "body=hi"],
                     ["api", "-X", "PUT", "repos/acme/api/pulls/214/reviews/1/dismissals"],
                     ["api", "repos/acme/api/pulls/214/commits", "--paginate"], ["api", "-i", "repos/acme/api"],
                     ["api", "repos/acme/api", "-H", "Accept: application/vnd.github.diff"],
                     ["pr", "list", "-R", "acme/api"]):
            self.assertIsNone(ghreads.conditional("github.com", args, self.box.state), args)
        for args in (["api", "repos/acme/api"], ["api", "user", "--jq", ".login"], ["api", REVIEWS, "-q", ".[].id"]):
            self.assertIsNotNone(ghreads.conditional("github.com", args, self.box.state), args)
        write = ["api", "repos/acme/api/issues/215/comments", "-f", "body=hello"]
        prwatch.gh("github.com", *write)
        self.assertEqual(self.asked("repos/acme/api/issues/215/comments"), [write], "sent as it is")
        self.assertEqual(self.kept(), [])

    def test_a_failed_read_keeps_nothing_and_says_gh_s_error(self):
        for _ in range(2):
            with self.assertRaises(RuntimeError) as failed:
                prwatch.gh("github.com", "api", "repos/acme/nope")
            self.assertEqual(str(failed.exception), "gh api repos/acme/nope: gh: Not Found (HTTP 404)")
        self.assertEqual(self.kept(), [])
        self.assertEqual([args[2:] for args in self.asked("repos/acme/nope")], [["-i"], ["-i"]], "nothing to ask with")

    def test_a_kept_answer_that_cannot_be_written_takes_nothing_down(self):
        os.makedirs(self.box.state, exist_ok=True)
        planted = os.path.join(self.box.state, ghreads.FOLDER)
        open(planted, "w").close()                     # a file where the folder goes
        self.addCleanup(os.remove, planted)            # the test's own file: gone before the sandbox checks the table
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"})
        self.assertEqual(prwatch.gh("github.com", "api", *BRANCH), {"b": "main"}, "a full read again")
        self.assertEqual([args[4:] for args in self.asked(*BRANCH)], [["-i"], ["-i"]])

    def test_a_read_marks_its_answer_read_and_one_unread_for_a_week_goes(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-01T10:00:00Z"}):
            now = prwatch.clock().timestamp()
            prwatch.gh("github.com", "api", "repos/acme/api")
            [old] = self.kept()
            os.utime(old, (now - 3600, now - 3600))
            prwatch.gh("github.com", "api", "repos/acme/api")
            self.assertEqual(os.path.getmtime(old), now, "a 304 marks it read now")
            os.utime(old, (now - ghreads.KEEP_FOR - 60, now - ghreads.KEEP_FOR - 60))
            ghreads.PRUNED.clear()                       # a new process: its first read prunes the folder
            prwatch.gh("github.com", "api", *BRANCH)
            self.assertEqual(len(self.kept()), 1)
            self.assertNotIn(old, self.kept(), "not read for a week: gone")
            os.utime(self.kept()[0], (now - ghreads.KEEP_FOR - 60,) * 2)
            prwatch.gh("github.com", "api", REVIEWS)
            self.assertEqual(len(self.kept()), 2, "pruned once per process")


class Answers(unittest.TestCase):
    """Real gh's answer to -i: its status line, the headers on CRLF lines, a blank line, then the body (or nothing on a
    304, with exit 1 and, with --jq, a JSON error)."""

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)    # a state folder of its own: the top gives it
        self.addCleanup(shutil.rmtree, self.state, True)
        patch = mock.patch.object(ghreads, "PRUNED", set())
        patch.start()
        self.addCleanup(patch.stop)

    def done(self, read, code, out, err=""):
        return read.answer(subprocess.CompletedProcess(["gh", *read.args], code, out, err))

    def test_a_200_s_head_is_taken_off_and_its_answer_kept(self):
        read = ghreads.conditional("github.com", ["api", "user", "--jq", ".login"], self.state)
        got = self.done(read, 0, 'HTTP/2.0 200 OK\r\nContent-Type: application/json\r\nEtag: W/"abc"\r\n\r\nlena\n')
        self.assertEqual((got.returncode, got.stdout), (0, "lena\n"))
        again = ghreads.conditional("github.com", ["api", "user", "--jq", ".login"], self.state)
        self.assertEqual(again.args, ["api", "user", "--jq", ".login", "-i", "-H", 'If-None-Match: W/"abc"'])
        got = self.done(again, 1, 'HTTP/2.0 304 Not Modified\r\nEtag: W/"abc"\r\n\r\n', "unexpected end of JSON input")
        self.assertEqual((got.returncode, got.stdout, got.stderr), (0, "lena\n", ""))

    def test_no_head_is_left_as_it_is_and_a_failure_keeps_its_error(self):
        read = ghreads.conditional("github.com", ["api", "repos/acme/api"], self.state)
        offline = subprocess.CompletedProcess(["gh"], 1, "", "dial tcp 10.0.0.1:443: i/o timeout")
        self.assertIs(read.answer(offline), offline, "the network failed before GitHub answered")
        got = self.done(read, 1, 'HTTP/2.0 404 Not Found\r\nEtag: W/"x"\r\n\r\n{"message": "Not Found"}',
                        "gh: Not Found (HTTP 404)")
        self.assertEqual((got.returncode, got.stdout, got.stderr),
                         (1, '{"message": "Not Found"}', "gh: Not Found (HTTP 404)"))
        self.assertEqual(os.listdir(self.state), [], "only a 200 is kept")
        self.assertIsNone(ghreads.conditional("github.com", ["api", "repos/acme/api"], self.state).kept)

    def test_a_200_without_an_etag_is_not_kept(self):
        read = ghreads.conditional("github.com", ["api", "repos/acme/api"], self.state)
        self.assertEqual(self.done(read, 0, "HTTP/2.0 200 OK\r\nContent-Type: application/json\r\n\r\n{}").stdout, "{}")
        self.assertEqual(os.listdir(self.state), [])

    def test_what_is_a_write(self):
        self.assertFalse(github.is_write(["api", "repos/a/b/pulls/1/reviews"]))
        self.assertTrue(github.is_write(["api", "repos/a/b/pulls/1/reviews", "-f", "event=COMMENT"]))
        self.assertTrue(github.is_write(["api", "-X", "PUT", "repos/a/b/pulls/1/reviews/2/dismissals"]))
        self.assertFalse(github.is_write(["api", "-X", "GET", "search/issues", "-f", "q=x"]))
        self.assertFalse(github.is_write(["api", "graphql", "-f", "query=query { viewer { login } }"]))
        self.assertTrue(github.is_write(["api", "graphql", "-f", "query=mutation { minimizeComment }"]))
        self.assertTrue(github.is_write(["api", "repos/a/b/issues/1/comments", "--field=body=hi"]))
        self.assertTrue(github.is_write(["api", "repos/a/b/issues/1/comments", "-fbody=hi"]))
        self.assertTrue(github.is_write(["api", "-XPOST", "repos/a/b/issues/1/comments"]))
        self.assertTrue(github.is_write(["api", "graphql", "--input", "query.json"]), "its body unknown: a write")
        self.assertFalse(github.is_write(["pr", "list", "-R", "a/b"]))
        self.assertTrue(github.is_write(["pr", "review", "1", "--approve"]))


class OneTry(unittest.TestCase):
    """github.once: a hint the page can do without (the My PRs red line, bin/myprs/behind.py): one try, no kept
    answer, no out-of-reach mark on the host, 10 s at most."""

    def test_one_try_only_and_a_short_wait(self):
        seen = []

        def run(args, **kw):
            seen.append((args, kw["timeout"]))
            return subprocess.CompletedProcess(args, 1, "", "HTTP 502: Bad Gateway")
        with mock.patch.object(github.subprocess, "run", run), mock.patch.dict(github.UNREACHED, clear=True), \
                mock.patch.object(github, "KEPT", lambda host, args: self.fail("a hint keeps no answer")):
            with self.assertRaises(RuntimeError):
                github.once("github.com", "api", "repos/acme/web/compare/a...b")
            self.assertNotIn("github.com", github.UNREACHED)
        self.assertEqual(seen, [(["gh", "api", "repos/acme/web/compare/a...b"], 10)])

    def test_its_answer_is_parsed(self):
        done = subprocess.CompletedProcess([], 0, '{"behind": 2}', "")
        with mock.patch.object(github.subprocess, "run", lambda args, **kw: done):
            self.assertEqual(github.once("github.com", "api", "repos/acme/web/compare/a...b"), {"behind": 2})


if __name__ == "__main__":
    unittest.main()
