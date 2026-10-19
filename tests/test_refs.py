"""bin/refs.py, the reference repos at their latest main, in a sandbox HOME: a local bare "remote" and a clone of it
with the person's own work in it (another branch checked out, a local commit and tag, staged, unstaged and untracked
edits, a branch and a PR ref its own fetch config updates). sync fetches only origin's default branch and leaves all
of that alone, one sync at a time; show, ls and grep read origin's default branch, never the folder's files; status,
the note on an old or failed fetch, two folders with the same name, permalink; the dashboard's /api/refs and Fetch
now."""
import fcntl
import json
import os
import shutil
import subprocess
import sys
import time
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import git  # noqa: E402
import prwatch  # noqa: E402
from sandbox import REPO, Sandbox  # noqa: E402
from test_server import Client  # noqa: E402

NOW, LATER = "2026-09-26T10:00:00Z", "2026-09-26T12:05:00Z"
ADR = "docs/adr/0001-use-events.md"


def write(folder, path, content):
    with open(os.path.join(folder, path), "w") as out:
        out.write(content)


class Refs(unittest.TestCase):
    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        self.arch = box.reference_repo("architecture", {ADR: "# Use events\nStatus: proposed\n",
                                                        "api/accounts.yaml": "openapi: 3.0.3\n"})
        self.remote = os.path.join(box.home, "remotes", "architecture.git")
        self.first = box.git(self.arch, "rev-parse", "origin/main")
        # the person's own work in that folder
        box.git(self.arch, "checkout", "-q", "-b", "my-work")
        write(self.arch, "notes.md", "my notes\n")
        box.git(self.arch, "add", "notes.md")
        box.git(self.arch, "commit", "-q", "-m", "my notes")
        box.git(self.arch, "tag", "mine")
        write(self.arch, ADR, "# Use events\nStatus: my local edit\n")              # not staged
        write(self.arch, "draft.md", "a staged draft\n")
        box.git(self.arch, "add", "draft.md")                                       # staged
        write(self.arch, "scratch.txt", "untracked scratch\n")
        # upstream moves on (a new commit and a new tag): the folder has not fetched them yet
        self.latest = box.push_to("architecture", {ADR: "# Use events\nStatus: accepted\n",
                                                   "docs/adr/0002-one-schema-repo.md": "# One schema repo\n"}, "accept")
        pusher = os.path.join(box.home, "pushers", "architecture")
        box.git(pusher, "tag", "release-2")
        box.git(pusher, "push", "-q", self.remote, "release-2")
        box.edit_config(lambda c: c.update(reference_repos=[self.arch]))

    def refs(self, *args, now=NOW, env=None):
        return self.box.run(["/usr/bin/python3", "bin/refs.py", *args], env=dict(env or {}, PR_WATCH_NOW=now))

    def remote_with(self, name, branches, head):
        """A bare remote <name>.git with `branches` ({branch: text of README.md}) whose HEAD names `head` (a branch
        it may not have), and a folder made with git init + remote add, so without an origin/HEAD. Returns it."""
        box = self.box
        remote, work = os.path.join(box.home, "remotes", name + ".git"), os.path.join(box.home, "pushers", name)
        box.git(box.home, "init", "-q", "--bare", "-b", head, remote)
        box.git(box.home, "init", "-q", work)
        for branch, content in branches.items():
            box.git(work, "checkout", "-q", "--orphan", branch)
            write(work, "README.md", content)
            box.git(work, "add", "README.md")
            box.git(work, "commit", "-q", "-m", branch)
            box.git(work, "push", "-q", remote, branch)
        folder = os.path.join(box.home, "code", name)
        box.git(box.home, "init", "-q", folder)
        box.git(folder, "remote", "add", "origin", remote)
        return folder

    def snapshot(self):
        """What a fetch must leave alone: HEAD, the local branches and tags, the index, every file and FETCH_HEAD."""
        files = {}
        for folder, dirs, names in os.walk(self.arch):
            dirs[:] = [name for name in dirs if name != ".git"]
            for name in names:
                with open(os.path.join(folder, name)) as source:
                    files[os.path.relpath(os.path.join(folder, name), self.arch)] = source.read()
        fetch_head = os.path.join(self.arch, ".git", "FETCH_HEAD")   # what the person's `git merge FETCH_HEAD` takes
        if os.path.exists(fetch_head):
            with open(fetch_head) as source:
                files[".git/FETCH_HEAD"] = source.read()
        git = lambda *args: self.box.git(self.arch, *args)   # noqa: E731
        return {"HEAD": git("symbolic-ref", "HEAD"), "commit": git("rev-parse", "HEAD"),
                "refs": git("for-each-ref", "--format=%(refname) %(objectname)", "refs/heads", "refs/tags"),
                "index": git("ls-files", "--stage"), "status": git("status", "--porcelain", "--untracked-files=all"),
                "files": files}

    def saved(self):
        return json.loads(self.box.state_file("refs.json"))

    def lose_the_commit_read(self, folder):
        """refs.json names a commit the folder no longer has (cloned again, or main rewritten)."""
        saved = self.saved()
        saved[folder]["sha"] = "0123456789abcdef0123456789abcdef01234567"
        with open(os.path.join(self.box.state, "refs.json"), "w") as out:
            json.dump(saved, out)

    def test_sync_fetches_and_leaves_the_persons_work_alone(self):
        box = self.box
        box.git(self.arch, "branch", "main-mirror", "origin/main")   # a fetch by the folder's own config moves it
        box.git(self.arch, "config", "--add", "remote.origin.fetch", "+refs/heads/main:refs/heads/main-mirror")
        box.git(self.arch, "config", "--add", "remote.origin.fetch", "+refs/pull/*/head:refs/remotes/origin/pr/*")
        box.git(self.arch, "update-ref", "refs/remotes/origin/pr/7", self.first)   # a PR the person fetched
        box.git(os.path.join(box.home, "pushers", "architecture"), "push", "-q", self.remote, "main:release-1")
        before = self.snapshot()
        self.assertEqual(before["HEAD"], "refs/heads/my-work")
        self.assertEqual(before["status"].splitlines(), ["M docs/adr/0001-use-events.md", "A  draft.md", "?? scratch.txt"])
        self.assertEqual(box.git(self.arch, "rev-parse", "origin/main"), self.first)
        synced = self.refs("sync")
        self.assertEqual((synced.returncode, synced.stdout), (0, f"architecture: main at {self.latest[:7]}\n"),
                         synced.stderr)
        self.assertEqual(self.snapshot(), before)
        # only the default branch moves: no other branch comes in, and nothing the folder fetched itself goes
        self.assertEqual(box.git(self.arch, "for-each-ref", "--format=%(refname) %(objectname)", "refs/remotes"),
                         f"refs/remotes/origin/HEAD {self.latest}\nrefs/remotes/origin/main {self.latest}\n"
                         f"refs/remotes/origin/pr/7 {self.first}")
        self.assertEqual(self.saved(), {self.arch: {"name": "architecture", "path": self.arch, "branch": "main",
                                                    "sha": self.latest, "fetchedAt": NOW, "error": None,
                                                    "failedAt": None}})

    def test_reads_come_from_origin_main_never_from_the_folder(self):
        self.refs("sync")
        shown = self.refs("show", "architecture", ADR)
        self.assertEqual((shown.stdout, shown.stderr), ("# Use events\nStatus: accepted\n", ""))
        self.assertEqual(self.refs("show", self.arch, ADR).stdout, shown.stdout, "by its path too")
        self.assertEqual(self.refs("ls", "architecture").stdout.split(), ["api/", "docs/"])
        self.assertEqual(self.refs("ls", "architecture", "docs/adr/").stdout.split(),
                         ["0001-use-events.md", "0002-one-schema-repo.md"])
        found = self.refs("grep", "-i", "STATUS")
        self.assertEqual((found.returncode, found.stdout), (0, f"architecture:{ADR}:2:Status: accepted\n"))
        self.assertEqual(self.refs("grep", "-l", "schema", "architecture", "--", "docs").stdout,
                         "architecture:docs/adr/0002-one-schema-repo.md\n")
        self.assertEqual(self.refs("grep", "-A", "1", "Use events", "architecture").stdout,   # a value after -A
                         f"architecture:{ADR}:1:# Use events\narchitecture:{ADR}-2-Status: accepted\n")
        self.assertEqual(self.refs("grep", "-e", "accepted", "-e", "One schema", "architecture").stdout.splitlines(),
                         [f"architecture:{ADR}:2:Status: accepted",
                          "architecture:docs/adr/0002-one-schema-repo.md:1:# One schema repo"])
        for pattern in ("my local edit", "my notes", "a staged draft", "untracked scratch"):
            with self.subTest(pattern=pattern):
                missed = self.refs("grep", pattern, "architecture")
                self.assertEqual((missed.returncode, missed.stdout), (1, ""))
        missing = self.refs("show", "architecture", "notes.md")
        self.assertEqual(missing.returncode, 1)
        self.assertIn("notes.md", missing.stderr)
        self.assertIn("no reference repo platform; known: architecture", self.refs("show", "platform", ADR).stderr)

    def reads_of(self, session="review-api-5"):
        path = os.path.join(self.box.state, "refs-reads", session + ".json")
        if not os.path.exists(path):
            return None
        with open(path) as source:
            return json.load(source)

    def test_a_sessions_reads_are_noted(self):
        self.refs("sync")
        self.refs("show", "architecture", ADR)
        self.assertIsNone(self.reads_of(), "no session: nothing noted")
        session = {"PR_WATCH_BACKGROUND": "review-api-5"}
        self.refs("show", "architecture", ADR, env=session)
        self.refs("grep", "One schema", "architecture", env=session)
        self.refs("grep", "-l", "events", "architecture", "--", "api", env=session)    # no match: no file
        self.refs("grep", "-c", "Status", "architecture", env=session)
        self.refs("ls", "architecture", "api", env=session)
        self.refs("permalink", "architecture", "api/accounts.yaml", env=session)
        self.assertEqual(self.reads_of(), {"architecture": {ADR: self.latest,
                                                            "docs/adr/0002-one-schema-repo.md": self.latest}})
        self.refs("grep", "-l", "openapi", "architecture", env=session)
        self.assertEqual(self.reads_of()["architecture"]["api/accounts.yaml"], self.latest, "a -l's names too")
        self.box.push_to("architecture", {ADR: "# Use events\nStatus: superseded\n"}, "supersede")
        self.refs("sync")
        self.refs("show", "architecture", ADR, env=session)
        self.assertEqual(self.reads_of()["architecture"][ADR], self.latest, "the first commit a path was read at")

    def test_a_line_of_context_that_looks_like_a_match_notes_no_path(self):
        self.box.push_to("architecture", {"cfg.yaml": "key: a\nat:10:30:00\n"})
        self.refs("sync")
        session = {"PR_WATCH_BACKGROUND": "review-api-5"}
        self.refs("grep", "-A", "1", "key", "architecture", env=session)
        self.assertEqual(list(self.reads_of()["architecture"]), ["cfg.yaml"], "the file, never 'cfg.yaml-2-at'")

    def test_diff_from_a_commit_the_folder_lacks_shows_the_files_whole(self):
        self.refs("sync")
        shown = self.refs("diff", "architecture", "0123456789abcdef0123456789abcdef01234567", "--", ADR)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        self.assertIn("Status: accepted", shown.stdout)
        self.assertIn("rewritten", shown.stderr)

    def test_diff_shows_the_change_since_a_commit(self):
        self.refs("sync")
        changed = self.box.push_to("architecture", {ADR: "# Use events\nStatus: superseded\n",
                                                    "api/accounts.yaml": "openapi: 3.1.0\n"}, "supersede")
        self.refs("sync")
        shown = self.refs("diff", "architecture", self.latest, "--", ADR, "docs/adr/0002-one-schema-repo.md")
        self.assertEqual(shown.returncode, 0, shown.stderr)
        self.assertIn("-Status: accepted", shown.stdout)
        self.assertIn("+Status: superseded", shown.stdout)
        self.assertNotIn("openapi", shown.stdout, "only the paths asked")
        self.assertEqual(self.refs("diff", "architecture", self.latest, "--", "docs/adr/0002-one-schema-repo.md").stdout,
                         "", "an unchanged file shows nothing")
        self.assertEqual(changed, self.saved()[self.arch]["sha"])

    def test_reads_stay_on_the_commit_read_until_the_next_sync(self):
        self.refs("sync")
        self.box.push_to("architecture", {ADR: "# Use events\nStatus: superseded\n"}, "supersede")
        self.box.git(self.arch, "fetch", "-q")            # the person fetches by hand in between
        self.assertIn("accepted", self.refs("show", "architecture", ADR).stdout)
        self.refs("sync")
        self.assertIn("superseded", self.refs("show", "architecture", ADR).stdout)
        self.lose_the_commit_read(self.arch)                 # origin/main as it is here
        self.assertIn("superseded", self.refs("show", "architecture", ADR).stdout)

    def test_status_and_the_note_on_a_read_that_may_be_old(self):
        self.assertEqual(self.refs("status").stdout, f"architecture: not fetched yet  ({self.arch})\n")
        unfetched = self.refs("show", "architecture", ADR)
        self.assertEqual(unfetched.stdout, "# Use events\nStatus: proposed\n", "what origin/main has in the folder")
        self.assertEqual(unfetched.stderr, f"note: architecture: never fetched here; reading main at {self.first[:7]} "
                                           "as the folder has it (refs.py sync fetches it)\n")
        self.refs("sync")
        self.assertEqual(self.refs("status", now="2026-09-26T10:05:00Z").stdout,
                         f"architecture: fetched 5 min ago · main at {self.latest[:7]}  ({self.arch})\n")
        self.assertEqual(self.refs("show", "architecture", ADR, now="2026-09-26T10:59:00Z").stderr, "")
        self.assertEqual(self.refs("show", "architecture", ADR, now=LATER).stderr,
                         "note: architecture: fetched 2 h ago; refs.py sync reads the latest main\n")
        listed = json.loads(self.refs("status", "--json").stdout)["repos"]
        self.assertEqual([(r["name"], r["branch"], r["sha"], r["fetchedAt"]) for r in listed],
                         [("architecture", "main", self.latest, NOW)])

    def test_a_failed_fetch_is_recorded_and_the_last_good_one_is_read(self):
        self.refs("sync")
        plain, sandboxed = os.path.join(self.box.home, "code", "plain"), os.path.join(self.box.home, "code", "online")
        os.makedirs(plain)
        shutil.copytree(self.arch, sandboxed)
        self.box.git(sandboxed, "remote", "set-url", "origin", "https://github.com/acme/online.git")
        inside, gone = os.path.join(self.arch, "docs"), os.path.join(self.box.home, "code", "gone")
        self.box.edit_config(lambda c: c.update(reference_repos=[self.arch, plain, sandboxed, inside, gone,
                                                                 self.arch + "/"]))   # the same folder twice: once
        os.rename(self.remote, self.remote + ".moved")   # origin is gone: moved, or no network
        failed = self.refs("sync", now=LATER)
        self.assertEqual(failed.returncode, 1)
        lines = failed.stdout.splitlines()
        self.assertRegex(lines[0], r"^architecture: fetch failed: .*does not appear to be a git repository"
                                   rf" · reading main at {self.latest[:7]} as of 2026-09-26 10:00 UTC$")
        self.assertEqual(lines[1:], ["plain: not a git repository",
                                     "online: fetch skipped: origin is not a local folder (test sandbox)"
                                     f" · reading main at {self.latest[:7]} as the folder has it (never fetched here)",
                                     "docs: not the top of a git repository (it is docs inside one)",
                                     "gone: folder not found"])
        saved = self.saved()[self.arch]
        self.assertEqual((saved["sha"], saved["fetchedAt"], saved["failedAt"]), (self.latest, NOW, LATER))
        errors = {record["message"].split(":")[0]: record for record in prwatch.read_errors(self.box.state)}
        self.assertEqual({name: (record["source"], record["severity"]) for name, record in errors.items()},
                         {"architecture": ("reference repos", "warning"), "online": ("reference repos", "warning"),
                          "plain": ("reference repos", "error"), "docs": ("reference repos", "error"),
                          "gone": ("reference repos", "error")}, "no commit to read at all is an error")
        self.assertRegex(errors["architecture"]["message"],
                         r"^architecture: fetch failed: .*does not appear to be a git repository$")
        self.assertTrue(errors["architecture"]["fixHint"].startswith("Reviews read its last good fetch."))
        self.assertEqual((errors["gone"]["message"], errors["gone"]["fixHint"][:23]),
                         ("gone: folder not found", "Reviews cannot read it."))
        read = self.refs("show", "architecture", ADR, now=LATER)
        self.assertEqual(read.stdout, "# Use events\nStatus: accepted\n")
        self.assertRegex(read.stderr, r"^note: architecture: fetch failed: .*does not appear to be a git repository; "
                                      rf"reading main at {self.latest[:7]} as of 2026-09-26 10:00 UTC\n$")
        inside_read = self.refs("show", "docs", "adr/0001-use-events.md", now=LATER)   # never the repo around it
        self.assertEqual((inside_read.returncode, inside_read.stdout, inside_read.stderr),
                         (1, "", "refs.py: docs: not the top of a git repository (it is docs inside one)\n"))
        self.box.edit_config(lambda c: c.update(reference_repos=[gone, self.arch, inside]))
        found = self.refs("grep", "Status: accepted", now=LATER)   # one repo cannot be read: the others still are
        self.assertEqual((found.returncode, found.stdout), (0, f"architecture:{ADR}:2:Status: accepted\n"))
        self.assertIn("refs.py: gone: folder not found\n", found.stderr)
        self.assertIn("refs.py: docs: not the top of a git repository", found.stderr)
        self.box.edit_config(lambda c: c.update(reference_repos=[self.arch]))
        os.rename(self.remote + ".moved", self.remote)
        self.refs("sync", now=LATER)
        self.assertEqual({key: self.saved()[self.arch][key] for key in ("error", "failedAt", "fetchedAt")},
                         {"error": None, "failedAt": None, "fetchedAt": LATER})
        self.assertEqual({record["message"].split(":")[0]: record["recoveredAt"]
                          for record in prwatch.read_errors(self.box.state)},
                         {"architecture": LATER, "online": None, "plain": None, "docs": None, "gone": None},
                         "the Errors panel says it works again")
        # an origin that never answers: the fetch is stopped, and the last good one stays the one read
        self.box.push_to("architecture", {ADR: "# Use events\nStatus: superseded\n"}, "supersede")
        self.box.git(self.arch, "config", "remote.origin.uploadpack", "sleep 20; git-upload-pack")
        started = time.monotonic()
        hung = self.refs("sync", now="2026-09-26T12:10:00Z", env={"PR_WATCH_FETCH_TIMEOUT": "1"})
        self.assertLess(time.monotonic() - started, 10, "stopped with what it started, not after the 20 s sleep")
        self.assertEqual((hung.returncode, hung.stdout), (1, "architecture: fetch failed: no answer in 1 s · reading "
                                                             f"main at {self.latest[:7]} as of 2026-09-26 12:05 UTC\n"))
        self.assertIn("accepted", self.refs("show", "architecture", ADR).stdout)

    def test_the_default_branch_is_origins_head_else_main_else_master(self):
        box = self.box
        platform = box.reference_repo("platform", {"README.md": "main, left behind\n"})   # cloned: origin/HEAD is main
        pusher = os.path.join(box.home, "pushers", "platform")
        remote = os.path.join(box.home, "remotes", "platform.git")
        box.git(pusher, "checkout", "-q", "-b", "develop")
        write(pusher, "README.md", "develop, the default now\n")
        box.git(pusher, "commit", "-q", "-am", "develop")
        box.git(pusher, "push", "-q", remote, "develop")
        box.git(remote, "symbolic-ref", "HEAD", "refs/heads/develop")   # upstream switched its default branch
        library = self.remote_with("library", {"trunk": "trunk\n"}, head="trunk")
        legacy = self.remote_with("legacy", {"master": "master\n", "feature": "a feature\n"}, head="main")
        odd = self.remote_with("odd", {"trunk": "odd trunk\n"}, head="main")   # its HEAD names no branch it has
        box.edit_config(lambda c: c.update(reference_repos=[platform, library, legacy, odd]))
        synced = self.refs("sync")
        tips = {name: box.git(folder, "rev-parse", "--short=7", f"origin/{branch}")
                for name, folder, branch in (("platform", platform, "develop"), ("library", library, "trunk"),
                                             ("legacy", legacy, "master"))}
        self.assertEqual((synced.returncode, synced.stdout.splitlines()),
                         (1, [f"platform: develop at {tips['platform']}", f"library: trunk at {tips['library']}",
                              f"legacy: master at {tips['legacy']}",
                              "odd: default branch unknown: origin has no HEAD, main or master"]))
        for name, content in (("platform", "develop, the default now\n"), ("library", "trunk\n"),
                              ("legacy", "master\n")):
            with self.subTest(name=name):
                self.assertEqual(self.refs("show", name, "README.md").stdout, content)
        # the folder's own origin/HEAD stays as it was cloned (main); without the commit read, the recorded branch
        self.assertEqual(box.git(platform, "symbolic-ref", "refs/remotes/origin/HEAD"), "refs/remotes/origin/main")
        self.lose_the_commit_read(platform)
        self.assertEqual(self.refs("show", "platform", "README.md").stdout, "develop, the default now\n")

    def test_permalink_is_at_the_commit_read(self):
        github = "https://github.com/acme/architecture.git"
        self.box.git(self.arch, "config", f"url.{self.remote}.insteadOf", github)   # fetched from the local remote
        self.box.git(self.arch, "remote", "set-url", "origin", github)
        self.assertEqual(self.refs("sync").returncode, 0)
        link = f"https://github.com/acme/architecture/blob/{self.latest}/{ADR}"
        self.assertEqual(self.refs("permalink", "architecture", ADR).stdout, link + "\n")
        self.assertEqual(self.refs("permalink", "architecture", ADR, "2").stdout, link + "#L2\n")
        self.assertEqual(self.refs("permalink", "architecture", ADR, "1-2").stdout, link + "#L1-L2\n")
        self.assertEqual(self.refs("permalink", "architecture", "docs/adr/").stdout,
                         f"https://github.com/acme/architecture/tree/{self.latest}/docs/adr\n")
        self.assertIn("notes.md", self.refs("permalink", "architecture", "notes.md").stderr, "not on main")
        self.box.git(self.arch, "remote", "set-url", "origin", "git@ghe.example.com:acme/architecture.git")
        self.assertEqual(self.refs("permalink", "architecture", ADR).stdout,
                         f"https://ghe.example.com/acme/architecture/blob/{self.latest}/{ADR}\n")
        self.box.git(self.arch, "remote", "set-url", "origin", self.remote)
        self.assertIn("is not a GitHub URL", self.refs("permalink", "architecture", ADR).stderr)

    def test_two_folders_with_the_same_name_are_told_apart(self):
        box = self.box
        team1, team2 = (os.path.join(box.home, team, "platform") for team in ("team1", "team2"))
        for label, folder in (("A", team1), ("B", team2)):
            os.makedirs(os.path.dirname(folder))
            os.rename(box.reference_repo("platform-" + label, {"README.md": f"from repo {label}\n"}), folder)
        box.edit_config(lambda c: c.update(reference_repos=[self.arch, team1, team2]))
        synced = self.refs("sync")
        tips = [box.git(folder, "rev-parse", "--short=7", "origin/main") for folder in (team1, team2)]
        self.assertEqual(synced.stdout.splitlines()[1:], [f"team1/platform: main at {tips[0]}",
                                                          f"team2/platform: main at {tips[1]}"])
        self.assertEqual(self.refs("grep", "from repo").stdout.splitlines(),
                         ["team1/platform:README.md:1:from repo A", "team2/platform:README.md:1:from repo B"])
        self.assertEqual(self.refs("show", "team2/platform", "README.md").stdout, "from repo B\n")
        self.assertIn("no reference repo platform; known: architecture, team1/platform, team2/platform",
                      self.refs("show", "platform", "README.md").stderr)
        self.assertEqual([r["name"] for r in json.loads(self.refs("status", "--json").stdout)["repos"]],
                         ["architecture", "team1/platform", "team2/platform"])

    def test_one_sync_at_a_time(self):
        os.makedirs(self.box.state, exist_ok=True)
        with open(os.path.join(self.box.state, "refs.json.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)                # another sync (a review pass, Fetch now) is running
            waiting = subprocess.Popen(["/usr/bin/python3", "bin/refs.py", "sync"], cwd=REPO, text=True,
                                       env=dict(self.box.env, PR_WATCH_NOW=NOW), stdout=subprocess.PIPE,
                                       stderr=subprocess.PIPE)
            self.addCleanup(waiting.kill)
            with self.assertRaises(subprocess.TimeoutExpired):
                waiting.communicate(timeout=1)
        out, err = waiting.communicate(timeout=60)
        self.assertEqual((waiting.returncode, out), (0, f"architecture: main at {self.latest[:7]}\n"), err)

    def test_no_command_or_an_unknown_one_prints_its_help(self):
        """The skills' refs.sh promises the help with no arguments: the plugin's words (bin/refs/ctl.py)."""
        for args in ((), ("-h",), ("fetch",)):
            with self.subTest(args=args):
                said = self.refs(*args)
                self.assertEqual((said.returncode, said.stdout), (1, ""))
                self.assertTrue(said.stderr.startswith("The reference repos"), said.stderr)
                self.assertIn("refs.py sync [--json]", said.stderr)
                self.assertIn("refs.py permalink <repo> <path>", said.stderr)

    def test_git_messages_keep_the_reason_after_a_long_path(self):
        path = "/private/var/folders/" + "x" * 150 + "/remotes/architecture.git"
        self.assertEqual(git.said(f"fatal: '{path}' does not appear to be a git repository\n"
                                  "fatal: Could not read from remote repository.\n"),
                         f"'{path[:16]}…{path[-40:]}' does not appear to be a git repository")

    def test_the_dashboard_lists_them_and_fetches_now(self):
        proc, base, token = self.box.start_server()
        api = Client(base, token)
        self.assertEqual(api.call("/api/refs", token=False)[0], 403)
        self.assertEqual(api.call("/api/refs/fetch", {}, token=False)[0], 403)
        code, data = api.call("/api/refs")
        self.assertEqual((code, [(r["name"], r["sha"], r["fetchedAt"]) for r in data["repos"]]),
                         (200, [("architecture", None, None)]))
        before = self.snapshot()
        code, data = api.call("/api/refs/fetch", {})
        self.assertEqual((code, data["ok"], data["message"]), (200, True, "fetched 1 reference repo"))
        self.assertEqual(data["repos"][0]["sha"], self.latest)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(api.call("/api/refs")[1]["repos"][0]["sha"], self.latest)
        os.rename(self.remote, self.remote + ".moved")
        code, data = api.call("/api/refs/fetch", {})
        self.assertEqual((code, data["ok"]), (500, False))
        self.assertRegex(data["message"], r"^architecture: fetch failed: .*does not appear to be a git repository")
        self.assertEqual(data["repos"][0]["sha"], self.latest, "the last good fetch stays the one read")
        twice = dict(api.call("/api/config")[1]["config"], reference_repos=[self.arch, self.arch + "/"])
        code, data = api.call("/api/config", {"config": twice, "check": True})
        self.assertEqual((code, data["errors"].get("reference_repos")), (400, f"listed twice: {self.arch}/"))


if __name__ == "__main__":
    unittest.main()
