"""Updates and releases in a sandbox: a copy of this repo is "installed" from a local bare remote that has releases
(tags vX.Y.Z); the remote gets a newer release and a commit after it, and the installed copy's watcher cycle and
dashboard decide. bin/release.sh cuts a release into such a remote, and the fake gh records `gh release create` and
`gh release upload` (the DMG and bin/prw, built with the fake swiftc and the fake cargo).
No network: only local folders are fetched."""
import fcntl
import json
import os
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import unittest
from datetime import date, datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import clone  # noqa: E402
import prwatch  # noqa: E402
import repocopies  # noqa: E402
from core import runlocks  # noqa: E402
from sandbox import FAKE_BIN, GIT, Sandbox, alive  # noqa: E402
from test_server import Client  # noqa: E402

HEADER = "# Changelog\n\nNewest first.\n\n"
OLD = ("## 2029-12-31 · 1a2b3c4 · Before releases\n- **Fixed** A change from before releases.\n\n"
       "## 2029-12-30 · The first change\n- **Added** The very first thing.\n")


def section(version, day, *changes):
    """A CHANGELOG.md section: "## <version> · <day>" ("## Unreleased" without a version), then each change as
    "### <title>" with one bullet."""
    head = f"## {version} · {day}" if version else "## Unreleased"
    return head + "\n" + "".join(f"\n### {title}\n- **Added** {text}\n" for title, text in changes) + "\n"


V100 = section("v1.0.0", "2030-01-01", ("The first release", "The start."))
V110 = section("v1.1.0", "2030-01-02", ("A test change", "A thing for the test."))
BY_HAND = "it changes the review machinery while a review run by hand runs"   # a release that changes job files
V120 = section("v1.2.0", "2030-01-03", ("Another change", "One more thing."), ("A third change", "And another."))
NEXT = section(None, None, ("Not released yet", "Something on main only."))


class Copies(unittest.TestCase):
    """src: the maintainer's copy, which pushes to remote.git and has released v1.0.0; installed: a clone of the
    remote at v1.0.0, as the setup makes one. The run's first test makes the three, every later one gets a copy
    (tests/repocopies.py)."""
    REPOS = ("src", "remote.git", "installed")

    def setUp(self):
        self.box = Sandbox()
        self.src, self.remote, self.installed = (os.path.join(self.box.home, name) for name in self.REPOS)
        self.v1 = repocopies.made(self.box.home, "update-copies", self.REPOS, self.make_repos)

    def make_repos(self):
        """src, remote.git and installed made for real; returns v1.0.0's commit."""
        home = self.box.home
        clone.tree(REPO, self.src, ignore=shutil.ignore_patterns(".git", "__pycache__", "config.json", "*.png",
                                                                 "dist", "target"))   # target: cargo's, 28 GB
        self.git(self.src, "init", "-q")
        v1 = self.commit("v1", V100, tag="v1.0.0")
        self.git(home, "clone", "-q", "--bare", self.src, self.remote)
        self.git(self.src, "remote", "add", "origin", self.remote)
        self.git(self.src, "fetch", "-q", "origin")
        self.git(self.src, "branch", "-q", "-u", "origin/main")
        self.git(home, "clone", "-q", self.remote, self.installed)
        return v1

    def tearDown(self):
        self.box.close()

    def git(self, where, *args):
        return subprocess.run(GIT + ["-C", where, *args], check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, message, *sections, tag=None, push=False, jobs=False):
        """A commit in src whose CHANGELOG.md has these sections on top of the ones from before releases; `jobs`: it
        changes a job file too (bin/, bin/updates/releasefiles.py), not only the app's."""
        with open(os.path.join(self.src, "CHANGELOG.md"), "w") as out:
            out.write(HEADER + "".join(sections) + OLD)
        if jobs:
            with open(os.path.join(self.src, "bin", "jobs-marker.txt"), "w") as out:
                out.write(message + "\n")
        self.git(self.src, "add", "-A")
        self.git(self.src, "commit", "-q", "-m", message)
        if tag:
            self.git(self.src, "tag", "-a", tag, "-m", f"Release {tag}")
        if push:
            self.git(self.src, "push", "-q", "--follow-tags", "origin", "main")
        return self.git(self.src, "rev-parse", "HEAD")

    def update_py(self, *args):
        out = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), *args],
                           env={"PR_WATCH_APPLY_DRY": "1"}, cwd=self.installed).stdout
        return json.loads(out)

    def cycle(self, **env):
        return self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "pr-watchd.py")],
                            env=dict({"PR_WATCH_APPLY_DRY": "1"}, **env), cwd=self.installed, timeout=180)

    def looked(self, ago=None):
        """Moves the last look back in time, `ago` seconds (None: long ago), so the next one may be due."""
        moment = datetime.now(timezone.utc) - timedelta(seconds=ago) if ago else datetime(2020, 1, 1)
        info = dict(self.saved(), checkedAt=moment.strftime("%Y-%m-%dT%H:%M:%SZ"))
        with open(os.path.join(self.box.state, "update.json"), "w") as out:
            json.dump(info, out)

    def saved(self):
        """update.json as the last look wrote it."""
        try:
            with open(os.path.join(self.box.state, "update.json")) as saved:
                return json.load(saved)
        except (OSError, ValueError):
            return {}

    def texts(self):
        """The update notifications, oldest first."""
        return [n[n.index("-message") + 1] for n in self.box.notifications() if "-message" in n and "pr-watch-update" in n]

    def records(self, source):
        """The records of `source` in errors.log (the dashboard's Errors panel)."""
        return [record for record in map(json.loads, self.box.state_file("errors.log").splitlines())
                if record["source"] == source]


class ReviewLoops(unittest.TestCase):
    """What counts as a review running, for the automatic update: only a status loop, never a process that names it."""

    def test_only_python_running_the_status_script_counts(self):
        from reviews import jobfiles
        app = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
        prompt = f"Review PR 7 ... keep the lock current with {app}/review-status.py ... --name review web #7"
        listing = "\n".join([
            f"/opt/homebrew/bin/tmux new-session -d -s review-web-7 -c /x claude {prompt}",   # the tmux server
            f"/Users/me/.local/bin/claude {prompt}",
            "/opt/homebrew/bin/tmux new-session -d -s pr-watch-timer sleep 60",
            f"/Library/Developer/CommandLineTools/Library/Frameworks/Python3.framework/Versions/3.9/Resources/Python.app"
            f"/Contents/MacOS/Python {app}/review-status.py acme/web 7 9001 /tmp/status",
            "/usr/bin/python3 /Users/me/pr-watch/bin/review-status.py acme/api 3 9002 /tmp/s2",
            "/usr/bin/python3 /Users/me/pr-watch/bin/watch-prs.py check",
        ])
        loops = jobfiles.review_loops(listing)
        self.assertEqual([line.split()[-3] for line in loops], ["7", "3"])
        self.assertEqual(jobfiles.review_loops(listing.replace("review-status.py acme", "watch-prs.py acme")), [])

    def test_only_loops_of_this_install_count(self):
        from reviews import jobfiles
        mine, jobs = "/Users/me/pr-watch/bin", "/state/jobs"
        listing = "\n".join([
            f"/usr/bin/python3 {mine}/review-status.py acme/api 3 9002 /tmp/s",
            f"/usr/bin/python3 {jobs}/s1/pr-watch/bin/review-status.py acme/api 4 9003 /tmp/s",
            f"/usr/bin/python3 /var/folders/x/pr-watch-sandbox-1/state/jobs/u/test/bin/review-status.py acme/api 5 9 /tmp/s",
        ])
        self.assertEqual([line.split()[-3] for line in jobfiles.review_loops(listing, roots=[mine, jobs])], ["3", "4"])

    def test_a_pattern_matches_the_start_of_a_command(self):
        from reviews import jobfiles
        listing = "/bin/sleep 97531\n/bin/zsh -c sleep 97531\n/usr/bin/sleep 1"
        self.assertEqual(jobfiles.review_loops(listing, "sleep 97531"), ["/bin/sleep 97531"])


def untagged(text):
    """The lines of a CHANGELOG.md text under "## Unreleased" or a "## vX.Y.Z" heading that are neither a "### "
    title, a bullet that starts with **Added**, **Changed** or **Fixed**, nor a bullet's indented wrapped line: What's
    new shows no tag for them, and bin/release.sh bumps a minor on **Added**."""
    found, release = [], False
    for line in text.splitlines():
        if line.startswith("## "):
            release = bool(re.match(r"## (Unreleased|v\d+\.\d+\.\d+)\b", line))
        elif release and line.strip() and not line[:1].isspace() and not line.startswith("### ") \
                and not re.match(r"[-*] \*\*(Added|Changed|Fixed)\*\* ", line):
            found.append(line)
    return found


class ReleaseNotes(unittest.TestCase):
    """What's new and the update dialog: a tag on every bullet (a wrapped bullet read as one paragraph:
    bin/updates/tests/test_notes.py)."""

    def test_every_bullet_of_a_release_or_unreleased_starts_with_its_tag(self):
        with open(os.path.join(REPO, "CHANGELOG.md")) as file:
            text = file.read()
        self.assertEqual(untagged(text), [])
        self.assertIn("## v1.24.3 · 2026-09-30", text, "the section the maintainer found without tags is checked")
        unreleased = "## Unreleased\n\n### A change\n- **Added** A thing.\n- Another thing, with no tag.\n"
        self.assertEqual(untagged(HEADER + unreleased + OLD), ["- Another thing, with no tag."])
        self.assertEqual(untagged(HEADER + "## v1.0.0 · 2030-01-01\n- **Changed:** a colon hides the tag.\n"),
                         ["- **Changed:** a colon hides the tag."])
        self.assertEqual(untagged(HEADER + "## v1.0.0 · 2030-01-01\n### A change\nA paragraph with no bullet.\n"),
                         ["A paragraph with no bullet."])
        self.assertEqual(untagged(HEADER + "## 2029-12-30 · Before releases\n- An old line stays as it is.\n"), [])


class WhatsNewSince(Copies):
    """What's new (bin/updates/whatsnew.py) in a real checkout: every release since the one last shown, one release,
    and Earlier releases, at its address on the app's host; the release last shown is kept in ui.json (the app's top),
    else the one the last update came from. The same on given sections: bin/updates/tests/test_whatsnew.py."""

    def ask(self, **query):
        code = ("import json, sys; sys.path.insert(0, 'bin'); import prwatch; asked = json.loads(sys.argv[1]);"
                " print(json.dumps(prwatch.HOST.routes()['GET', '/api/whatsnew']("
                "{key: [value] for key, value in asked.items()}, sys.argv[2])[1]))")
        out = self.box.run(["/usr/bin/python3", "-c", code, json.dumps(query), self.box.state], cwd=self.installed)
        self.assertEqual(out.returncode, 0, out.stderr)
        answer = json.loads(out.stdout)
        return [entry["title"] for entry in answer["entries"]], answer["more"]

    def since(self, version):
        return self.ask(since=version)[0]

    def test_every_release_since_the_one_last_shown_newest_first(self):
        self.commit("v1.1", V110, V100, tag="v1.1.0")
        self.commit("v1.2", V120, V110, V100, tag="v1.2.0")
        self.commit("next", NEXT, V120, V110, V100, push=True)
        self.git(self.installed, "pull", "-q", "--ff-only")
        self.git(self.installed, "fetch", "-q", "--tags")
        self.git(self.installed, "checkout", "-q", "v1.2.0")
        self.assertEqual(self.since("v1.0.0"), ["v1.2.0", "v1.1.0"], "an update that jumped two releases: both")
        self.assertEqual(self.since("v1.1.0"), ["v1.2.0"])
        self.assertEqual(self.since("v1.1.0+2"), ["v1.2.0"], "a checkout's version past a release")
        self.assertEqual(self.since("v1.2.0"), [])
        self.assertEqual(self.since("1a2b3c4"), ["v1.2.0"], "no release named: the running one's only")
        self.git(self.installed, "checkout", "-q", "main")
        self.assertEqual(self.since("v1.1.0"), ["Unreleased", "v1.2.0"], "a checkout past its release: Unreleased too")

    def test_one_release_and_earlier_releases_a_page_at_a_time(self):
        """A Recent row of an update opens its release; Earlier releases goes on after the last one shown, never to
        Unreleased, down to the sections from before releases; more says whether a press would find any."""
        self.commit("v1.1", V110, V100, tag="v1.1.0")
        self.commit("v1.2", V120, V110, V100, tag="v1.2.0")
        self.commit("next", NEXT, V120, V110, V100, push=True)
        self.git(self.installed, "pull", "-q", "--ff-only")
        self.assertEqual(self.ask(since="v1.1.0"), (["Unreleased", "v1.2.0"], True), "the ones before: one press away")
        self.assertEqual(self.ask(at="v1.1.0"), (["v1.1.0"], True))
        self.assertEqual(self.ask(at="v9.9.9"), ([], False), "a release this version does not know")
        self.assertEqual(self.ask(before="Unreleased"),
                         (["v1.2.0", "v1.1.0", "v1.0.0", "Before releases", "The first change"], False), "five a page")
        self.assertEqual(self.ask(before="v1.2.0"), (["v1.1.0", "v1.0.0", "Before releases", "The first change"], False))
        self.assertEqual(self.ask(before="The first change"), ([], False))
        self.assertEqual(self.ask(), ([], False), "no question: nothing")

    def test_the_release_last_shown_is_kept_in_ui_json_else_the_last_update_came_from_it(self):
        code = ("import json, sys; sys.path.insert(0, 'bin'); import updatetop; from updates import api;"
                " print(json.dumps(api.last_seen(updatetop, sys.argv[1])))")

        def last_seen():
            out = self.box.run(["/usr/bin/python3", "-c", code, self.box.state], cwd=self.installed)
            self.assertEqual(out.returncode, 0, out.stderr)
            return json.loads(out.stdout)
        os.makedirs(self.box.state, exist_ok=True)
        self.assertIsNone(last_seen(), "a new install: nothing to show")
        with open(os.path.join(self.box.state, "actions.log"), "w") as log:
            log.write("2026-10-01T08:00:00Z pr-watch auto-updated v1.60.0 -> v1.61.0 (app): swapped\n"
                      "2026-10-02T08:00:00Z pr-watch updated v1.61.0+2 -> v1.62.0 (abc1234 -> def5678): pulled\n"
                      "2026-10-02T09:00:00Z pr-watch auto-update of v1.63.0 not now: a review is running\n")
        self.assertEqual(last_seen(), "v1.61.0", "kept by no page yet: the release the last update came from")
        with open(os.path.join(self.box.state, "actions.log"), "a") as log:
            log.write("2026-10-03T08:00:00Z pr-watch auto-updated v1.62.0 -> v1.63.0 (app): swapped\n")
        self.assertEqual(last_seen(), "v1.62.0", "an automatic update counts as well")
        with open(os.path.join(self.box.state, "ui.json"), "w") as out:
            json.dump({"theme": "dark", "whatsNewSeen": "v1.58.0"}, out)
        self.assertEqual(last_seen(), "v1.58.0", "ui.json's, whatever the port")


class AutoUpdate(Copies):
    """The remote has v1.1.0 and one commit after it on main; the installed copy runs v1.0.0."""

    def setUp(self):
        super().setUp()
        self.v11 = self.commit("v2", V110, V100, tag="v1.1.0", jobs=True)
        self.head = self.commit("after v2", NEXT, V110, V100, push=True)
        self.box.edit_config(lambda c: c.update(update_check_interval=300))

    def errors(self):
        """The updates' records in errors.log (the dashboard's Errors panel)."""
        return self.records("updates")

    def test_off_only_offers_the_button(self):
        self.cycle()
        self.cycle()                                       # no look due: nothing said twice
        self.looked()
        self.cycle()                                       # a new look finds the same release: nothing said again
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        self.assertEqual(self.box.state_file("events.log").count("pr-watch update available: v1.1.0"), 1)
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])

    def test_on_installs_the_release_not_the_branch_head(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        result = self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11, result.stdout + result.stderr)
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        self.assertIn("pr-watch auto-updated v1.0.0 -> v1.1.0", self.box.state_file("actions.log"))
        self.assertEqual(self.update_py("status")["version"], "v1.1.0")

    def test_local_changes_are_refused_once(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        [refused] = self.texts()
        self.assertTrue(refused.startswith("Update not installed: local changes"), refused)
        again = self.update_py("auto")
        self.assertEqual(again, {"action": "none", "message": "already tried v1.1.0"})
        self.cycle()
        self.assertEqual(self.texts(), [refused], "no loop, and no \"Update available\" on top")
        [record] = self.errors()
        self.assertEqual((record["severity"], record["count"]), ("warning", 1))
        self.assertRegex(record["message"], r"^Automatic update not installed: .*local changes")

    def test_a_failed_check_is_in_the_errors_panel(self):
        os.rename(self.remote, self.remote + ".moved")     # offline, or the remote is gone
        self.cycle()
        [record] = self.errors()
        self.assertEqual((record["severity"], record["count"]), ("warning", 1))
        # git's error as checkout.git() keeps it (240 chars); the message cuts it again: a long temp path cuts it short
        said = "fetch failed: git fetch: " + f"fatal: '{self.remote}' does not appear to be a git repository"[:240]
        self.assertTrue(record["message"].startswith("Update check failed: " + said[:240]), record["message"])
        self.assertTrue(record["detail"].startswith(said), record["detail"])
        self.assertIsNone(record["recoveredAt"])
        os.rename(self.remote + ".moved", self.remote)
        self.looked()
        self.cycle()                                       # the next look works: recovered, nothing new
        [record] = self.errors()
        self.assertEqual(record["count"], 1)
        self.assertIsNotNone(record["recoveredAt"])
        with open(os.path.join(self.box.state, "update.json"), "w") as out:
            json.dump({"checkedAt": "not a time"}, out)    # the watcher's own update step breaks
        result = self.cycle()
        self.assertEqual(result.returncode, 0, "the PR checks go on")
        self.assertEqual([(r["severity"], r["message"]) for r in self.errors()][1:],
                         [("error", "Update check failed: time data 'not a time' does not match format "
                                    "'%Y-%m-%dT%H:%M:%SZ'")])

    def test_no_release_upstream_is_in_the_errors_panel_until_one_is_out(self):
        """An upstream branch with no release yet: this copy never updates, and the Errors panel says so (info)
        until a look finds one."""
        self.git(self.remote, "tag", "-d", "v1.0.0", "v1.1.0")
        self.git(self.installed, "tag", "-d", "v1.0.0")
        self.cycle()
        [record] = self.errors()
        self.assertEqual((record["severity"], record["message"], record["recoveredAt"]),
                         ("info", "No release to update to yet", None))
        self.assertEqual(self.texts(), [])
        self.git(self.src, "push", "-q", "origin", "v1.1.0")
        self.looked()
        self.cycle()
        [record] = self.errors()
        self.assertEqual(record["count"], 1)
        self.assertIsNotNone(record["recoveredAt"])
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])

    def break_code(self, where, line, instead):
        """Replaces one line of bin/update.py in `where` (the source or the installed copy)."""
        path = os.path.join(where, "bin", "update.py")
        with open(path) as source:
            code = source.read()
        self.assertEqual(code.count(line), 1, line)
        with open(path, "w") as out:
            out.write(code.replace(line, instead))

    def test_a_failed_reapply_is_in_the_errors_panel(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.break_code(self.src, 'reapplied(reapply.reapply(config, updates.skill_names(old), updates.skill_names(new), '
                                  'commits=(old, new)))',
                        'sys.exit("re-apply broke")')      # the new release's re-apply fails
        v12 = self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), v12, "the code did move")
        [record] = [r for r in self.errors() if r["severity"] == "error"]
        self.assertEqual(record["message"], "Updated v1.0.0 -> v1.2.0, but re-applying it failed")
        self.assertEqual(record["detail"].splitlines()[-1], "re-apply broke")

    def test_update_json_says_installing_while_it_runs_and_nothing_after(self):
        """Item: while an update installs, update.py status (which the page reads) says which release, and that it
        is no app swap here; once it is done, nothing says installing: a mark an update left that stopped half-way
        neither (only an update that holds the lock installs)."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        line = ('reapplied(reapply.reapply(config, updates.skill_names(old), updates.skill_names(new), '
                'commits=(old, new)))')
        during = os.path.join(self.box.home, "status.during")   # not the state folder: no rule lists it
        self.break_code(self.src, line,
                        f"json.dump(updates.status(host, updatetop, config), open({during!r}, 'w')); " + line)
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.cycle()
        with open(during) as seen:
            busy = json.load(seen)["installing"]
        self.assertEqual((busy["version"], busy["app"]), ("v1.2.0", False))
        self.assertNotIn("installing", self.saved())
        self.assertIsNone(self.update_py("status")["installing"])
        with open(os.path.join(self.box.state, "update.json"), "w") as out:   # a mark left by an update that died
            json.dump(dict(self.saved(), installing=busy), out)
        self.assertIsNone(self.update_py("status")["installing"])
        with open(os.path.join(self.box.state, ".update.lock"), "w") as lock:   # one that runs now
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.assertEqual(self.update_py("status")["installing"]["version"], "v1.2.0")

    def test_an_automatic_update_that_breaks_is_in_the_errors_panel(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.break_code(self.installed, "print(json.dumps(updates.auto(host, updatetop, config)))",
                        'sys.exit("auto broke")')
        self.assertEqual(self.cycle().returncode, 0, "the PR checks go on")
        [record] = self.errors()
        self.assertEqual((record["severity"], record["detail"]), ("error", "auto broke"))
        self.assertRegex(record["message"], r"^Automatic update failed: ")
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)

    def test_a_refusal_is_not_retried_by_later_checks(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        for _ in range(3):
            self.cycle()
            self.looked()                                  # the next cycle's look is due again
        [refused] = self.texts()
        self.assertTrue(refused.startswith("Update not installed"), refused)
        refused = [line for line in self.box.state_file("actions.log").splitlines() if "auto-update refused" in line]
        self.assertEqual(len(refused), 1, refused)

    def test_a_review_holds_it_back_and_it_installs_after(self):
        """While a review runs here the automatic update waits, tried again each cycle; it is not announced (it will
        install by itself), its reason is written once and on the Update button; then it installs."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        review = subprocess.Popen(["/bin/sleep", "97531"])
        try:
            for _ in range(3):
                self.cycle(PR_WATCH_REVIEW_PATTERN="sleep 97531")
        finally:
            review.kill()
            review.wait()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        self.assertEqual(self.texts(), [], "no \"Update available\"")
        self.assertNotIn("update available", self.box.state_file("events.log"))
        waits = [line for line in self.box.state_file("actions.log").splitlines() if "not now" in line]
        self.assertEqual([line.split(" ", 1)[1] for line in waits],
                         [f"pr-watch auto-update of v1.1.0 not now: {BY_HAND}"], "written once")
        wait = self.saved()["autoWait"]
        self.assertEqual((wait["release"], wait["why"], wait["jobs"]), ("v1.1.0", BY_HAND, ["a review run by hand"]))
        shown = self.update_py("status")["autoWait"]
        self.assertEqual((shown["why"], shown["jobs"]), ("nothing it waited for runs now", []), "the review ended")
        with open(self.box.config) as source:
            every = json.load(source)["check_interval"]
        self.assertEqual((datetime.strptime(wait["next"], "%Y-%m-%dT%H:%M:%SZ")
                          - datetime.strptime(wait["at"], "%Y-%m-%dT%H:%M:%SZ")).total_seconds(), min(every, 300),
                         "the next PR check, or the next look on its own")
        with open(prwatch.off_path({"state_dir": self.box.state}), "w") as out:
            json.dump({"since": "2030-01-01T10:00:00Z", "by": "shut down"}, out)
        self.assertIsNone(self.update_py("status")["autoWait"], "shut down: nothing tries, nothing said")
        os.remove(prwatch.off_path({"state_dir": self.box.state}))
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11, self.texts())
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        self.assertIsNone(self.saved()["autoWait"])

    def test_a_pass_ended_since_is_not_named_and_the_end_of_the_last_installs_at_once(self):
        """The wait names the jobs that run now, never the list it kept; each pass's end tries again at once
        (bin/jobwait.py, in its own process): the last one's installs the release, with no look."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(self.box.config) as source:                  # the watcher is loaded: an uninstall's end tries nothing
            loaded = os.path.join(self.box.home, ".fake-gh", "launchd", json.load(source)["label"] + ".loaded")
        os.makedirs(os.path.dirname(loaded), exist_ok=True)
        open(loaded, "w").close()
        records = {f"review-api-{number}": {"name": f"review-api-{number}", "repo": "api", "pr": number,
                                              "session": f"s{number}", "startedAt": "2030-01-01T10:00:00Z"}
                   for number in (9, 10)}
        sessions = os.path.join(self.box.state, "background", "sessions.json")
        os.makedirs(os.path.dirname(sessions), exist_ok=True)
        open(sessions + ".lock", "w").close()
        with open(sessions, "w") as out:
            json.dump(records, out)
        self.update_py("check")
        self.assertEqual(self.update_py("auto")["action"], "deferred")
        both = ["the review of api #9", "the review of api #10"]
        self.assertEqual(self.update_py("status")["autoWait"]["jobs"], both)

        def end(number):
            self.box.run(["/usr/bin/python3", "-c", "import sys; sys.path.insert(0, 'bin'); import background, prwatch; "
                          f"background.ended(prwatch.load(), 's{number}')"],
                         env={"PR_WATCH_APPLY_DRY": "1"}, cwd=self.installed)
        end(10)
        self.assertEqual(self.update_py("status")["autoWait"]["jobs"], ["the review of api #9"], "at once, not kept")
        self.assertTrue(self.box.wait_for(lambda: "not now: it changes the review machinery while the review of api #9 "
                                                  "runs" in self.box.state_file("actions.log")), "its try waits for #9")
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        end(9)
        self.assertEqual(self.box.wait_for(self.texts), ["PR watch updated to v1.1.0: A thing for the test."],
                         self.box.state_file("actions.log"))
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11)

    def test_a_waiting_update_is_announced_once_auto_update_is_off(self):
        """A release the automatic update waits with is not announced; turned off, the next start announces it, once."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        review = subprocess.Popen(["/bin/sleep", "97534"])
        try:
            self.cycle(PR_WATCH_REVIEW_PATTERN="sleep 97534")
            self.assertEqual(self.texts(), [])
            self.box.edit_config(lambda c: c.update(auto_update=False))
            self.cycle(PR_WATCH_REVIEW_PATTERN="sleep 97534")
            self.cycle(PR_WATCH_REVIEW_PATTERN="sleep 97534")
        finally:
            review.kill()
            review.wait()
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])
        self.assertIsNone(self.update_py("status")["autoWait"], "auto-update off: no reason shown")

    def test_it_names_the_release_it_installs(self):
        """A release that came out after the look (e.g. while a review ran): the update installs the newest, and
        the notification names that one."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.assertEqual(self.update_py("check")["newVersion"], "v1.1.0")
        v12 = self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.assertEqual(self.update_py("auto")["action"], "updated")
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), v12)
        self.assertEqual(self.texts(), ["PR watch updated to v1.2.0: One more thing."])
        self.assertEqual((self.saved()["autoTried"], self.saved()["notified"]), ("v1.2.0", "v1.2.0"))

    def test_a_failed_look_is_tried_again_after_30_min(self):
        """Offline at the look (e.g. at login): the next look comes after 30 min, not after the 6 h interval, and
        What's new says why the last one failed. A look that worked waits the whole interval."""
        self.box.edit_config(lambda c: c.update(update_check_interval=21600))
        os.rename(self.remote, self.remote + ".away")
        self.cycle()
        self.assertTrue(self.update_py("status")["error"].startswith("fetch failed"), self.saved())
        os.rename(self.remote + ".away", self.remote)
        self.looked(29 * 60)
        before = self.saved()["checkedAt"]
        self.cycle()
        self.assertEqual((self.saved()["checkedAt"], self.texts()), (before, []), "no look due yet")
        self.looked(30 * 60)
        self.cycle()
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])
        self.assertIsNone(self.update_py("status")["error"])
        self.looked(30 * 60)
        before = self.saved()["checkedAt"]
        self.cycle()
        self.assertEqual(self.saved()["checkedAt"], before, "no look due")

    def test_diverged_is_refused(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "NOTES.txt"), "w") as out:
            out.write("local\n")
        self.git(self.installed, "add", "NOTES.txt")
        self.git(self.installed, "commit", "-q", "-m", "local")
        local = self.git(self.installed, "rev-parse", "HEAD")
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), local)
        self.assertTrue(any("diverged" in t and "not in v1.1.0" in t for t in self.texts()), self.texts())

    def test_the_desktop_app_is_rebuilt_as_the_native_app(self):
        """An update replaces the AppleScript Desktop app of before with the native one (bin/build-app.sh --link, run
        by bin/reapply.py); after that it is rebuilt only when its code changed."""
        app = os.path.join(self.box.home, "Desktop", "Test PR watch.app")
        os.makedirs(os.path.join(app, "Contents", "MacOS"))
        open(os.path.join(app, "Contents", "MacOS", "applet"), "w").close()
        self.git(self.installed, "fetch", "-q", "--tags", "origin")

        def reapply():
            done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "reapply",
                                 self.v1, self.v11], cwd=self.installed, env={"CARGO": FAKE_CARGO})
            return json.loads(done.stdout)["steps"]
        self.assertIn("Desktop app rebuilt", reapply())
        with open(os.path.join(app, "Contents", "Info.plist"), "rb") as source:
            info = plistlib.load(source)
        self.assertEqual((info["PRWatchHome"], info["PRWatchConfig"]), (self.installed, self.box.config))
        self.assertFalse(os.path.exists(os.path.join(app, "Contents", "MacOS", "applet")))
        self.assertEqual(os.listdir(os.path.dirname(app)), ["Test PR watch.app"], "no half-built app left")
        self.assertIn("Desktop app unchanged", reapply())

    def test_an_update_takes_the_old_session_hooks_out_of_the_repos(self):
        """Older versions wrote a SessionStart hook and its backups into each repo's .claude/: an update takes out only
        those, and puts the one hook in ~/.claude/settings.json instead (the switch was on)."""
        clone = os.path.join(self.box.home, "code", "api")
        os.makedirs(os.path.join(clone, ".git"))
        claude = os.path.join(clone, ".claude")
        os.makedirs(claude)
        old = {"type": "command", "command": f"PR_WATCH_CONFIG={self.box.config} '/somewhere/pr-watch/bin/session-start.sh'"}
        with open(os.path.join(claude, "settings.local.json"), "w") as out:
            json.dump({"permissions": {"allow": ["Bash(ls:*)"]}, "hooks": {"SessionStart": [{"hooks": [old]}]}}, out)
        with open(os.path.join(claude, "settings.local.json.bak-20260901101010"), "w") as out:
            out.write("{}")
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.box.edit_config(lambda c: c["repos"][0].update(auto_review=False))   # the user's switch
        done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "reapply",
                             self.v1, self.v11], cwd=self.installed)
        steps = json.loads(done.stdout)["steps"]
        with open(self.box.config) as source:
            repo = json.load(source)["repos"][0]
            self.assertEqual(repo.get("auto_review"), False, "an update never changes a switch you set")
        lines = self.box.state_file("settings.log").splitlines()   # the switches' move has its own line
        self.assertTrue(any(line.endswith(" config changed: session_list: false → true (update: the old hook adopted)")
                            for line in lines), lines)
        self.assertIn(f"{os.path.realpath(clone)}: pr-watch's hook taken out of settings.local.json; 1 backup removed", steps)
        self.assertEqual(os.listdir(claude), ["settings.local.json"])
        with open(os.path.join(claude, "settings.local.json")) as source:
            self.assertEqual(json.load(source), {"permissions": {"allow": ["Bash(ls:*)"]}}, "yours stays")
        with open(self.box.config) as source:
            self.assertIs(json.load(source)["session_list"], True)
        with open(os.path.join(self.box.home, ".claude", "settings.json")) as source:
            [group] = json.load(source)["hooks"]["SessionStart"]
        self.assertIn(os.path.join(self.installed, "bin", "session-start.sh"), group["hooks"][0]["command"])
        self.assertIn("pr-watch cleaned ", self.box.state_file("actions.log"))

    def test_commits_after_the_newest_release_are_no_update(self):
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.v11)
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.cycle()                                       # main is one commit further, with no release
        info = self.update_py("status")
        self.assertEqual((info["version"], info["newVersion"], info["behind"], info["changes"]),
                         ("v1.1.0", "v1.1.0", 0, []))
        self.assertEqual(self.texts(), [])
        self.assertNotIn("update available", self.box.state_file("events.log"))
        self.assertEqual(self.update_py("apply")["message"], "already up to date at v1.1.0")
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11)

    def test_the_version_is_the_release_or_how_far_past_it(self):
        self.assertEqual(self.update_py("status")["version"], "v1.0.0")
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.head)
        info = self.update_py("status")
        self.assertEqual((info["version"], info["release"], info["localShort"]), ("v1.1.0+1", "v1.1.0", self.head[:7]))
        self.assertEqual(info["current"]["title"], "Unreleased", "What's new on main: the changes not released yet")
        self.git(self.installed, "tag", "-d", "v1.0.0", "v1.1.0")
        self.assertEqual(self.update_py("status")["version"], self.head[:7], "no release: the commit")

    def test_an_update_shows_every_release_after_the_one_installed(self):
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        info = self.update_py("check")
        self.assertEqual((info["version"], info["newVersion"], info["behind"]), ("v1.0.0", "v1.2.0", 3))
        self.assertEqual([(entry["title"], entry["date"], [part["title"] for part in entry["parts"]])
                          for entry in info["changes"]],
                         [("v1.2.0", "2030-01-03", ["Another change", "A third change"]),
                          ("v1.1.0", "2030-01-02", ["A test change"])], "both releases, not the one installed")
        self.assertEqual(info["changes"][1]["parts"][0]["lines"], ["- **Added** A thing for the test."])
        entries = self.update_py("changelog")             # the sections from before releases still read
        self.assertEqual([(e["title"], e["version"], e["date"], e["sha"]) for e in entries],
                         [("v1.0.0", "v1.0.0", "2030-01-01", None),
                          ("Before releases", None, "2029-12-31", "1a2b3c4"),
                          ("The first change", None, "2029-12-30", None)])
        self.assertEqual((entries[1]["lines"], entries[1]["parts"]), (["- **Fixed** A change from before releases."], []))
        unreleased = self.update_py("changelog", self.head)[0]
        self.assertEqual((unreleased["title"], unreleased["version"], unreleased["date"]), ("Unreleased", None, None))
        self.assertEqual(unreleased["parts"], [{"title": "Not released yet",
                                                "lines": ["- **Added** Something on main only."]}])

    def test_the_dashboard_looks_when_it_starts_and_the_watcher_tells(self):
        self.box.edit_config(lambda c: c.update(update_check_interval=21600))
        proc, _, _ = self.box.start_server(repo=self.installed)
        state = os.path.join(self.box.state, "update.json")

        def found():
            try:
                with open(state) as saved:
                    return json.load(saved).get("newVersion")
            except (OSError, ValueError):
                return None
        self.assertEqual(self.box.wait_for(found), "v1.1.0")
        self.box.stop(proc)
        self.cycle()                                       # no look due for 6 h: it tells what the dashboard found
        self.cycle()
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])
        self.assertEqual(self.box.state_file("events.log").count("pr-watch update available: v1.1.0"), 1)

    def test_check_for_updates_is_seen_so_no_notification_follows(self):
        self.box.edit_config(lambda c: c.update(update_check_interval=0))      # no look at the start: only this one
        _, base, token = self.box.start_server(repo=self.installed)
        code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((code, answer["message"], answer["update"]["newVersion"]), (200, "v1.1.0 is available", "v1.1.0"))
        self.assertEqual((answer["install"], answer["notNow"]), (False, None), "auto-update off: the Update button")
        self.cycle()
        self.assertEqual(self.texts(), [])

    def test_check_for_updates_with_auto_update_on_installs_at_once(self):
        """Auto-update on: a check that finds a release tells the page to install it now (Update now's path); a
        review running here, or local changes, say why not and leave the Update button."""
        self.box.edit_config(lambda c: c.update(auto_update=True, update_check_interval=0))
        review = subprocess.Popen(["/bin/sleep", "97532"])
        try:
            _, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_REVIEW_PATTERN": "sleep 97532"})
            code, answer = Client(base, token).call("/api/update/check", {})
        finally:
            review.kill()
            review.wait()
        self.assertEqual((code, answer["install"], answer["notNow"], answer["message"]),
                         (200, False, BY_HAND, f"v1.1.0 found · not installed now: {BY_HAND} · it installs when that ends, "
                                               "or press Update"))
        self.assertEqual(answer["update"]["autoWait"]["jobs"], ["a review run by hand"], "the Update button's hover")
        self.assertEqual(answer["update"]["behind"], 1, "the Update button stays")
        code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((code, answer["install"], answer["notNow"], answer["message"]),
                         (200, True, None, "v1.1.0 is available; installing it now"))
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1, "the page installs it, not the look")
        with open(os.path.join(self.box.state, ".update.lock"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)              # the watcher's automatic update installs it
            code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((answer["install"], answer["notNow"]), (False, "an update is already running"))
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((answer["install"], answer["notNow"]), (False, "this copy has local changes"))
        self.assertEqual(self.texts(), [])

    def test_check_for_updates_at_once_after_the_start(self):
        """A click on Check for updates while the dashboard's own look at its start runs: both fetch, one after
        the other."""
        self.box.edit_config(lambda c: c.update(update_check_interval=21600))
        _, base, token = self.box.start_server(repo=self.installed)
        code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((code, answer["message"]), (200, "v1.1.0 is available"))

    def test_one_fetch_at_a_time(self):
        """Two fetches at once fail to lock git's ref: a look waits while another one fetches."""
        os.makedirs(self.box.state, exist_ok=True)
        with open(os.path.join(self.box.state, ".fetch.lock"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)              # another look is fetching
            look = subprocess.Popen(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "check"],
                                    env=self.box.env, cwd=self.installed, stdout=subprocess.PIPE, text=True)
            try:
                with self.assertRaises(subprocess.TimeoutExpired, msg="it waits"):
                    look.wait(timeout=2)
            except BaseException:
                look.kill()
                raise
        out, _ = look.communicate(timeout=60)
        self.assertEqual(json.loads(out)["newVersion"], "v1.1.0")

    def test_no_look_at_the_start_when_the_interval_is_0(self):
        """What the dashboard runs when it starts, run on its own: update_check_interval 0 turns it off; Manual
        (check_interval 0) does not."""
        start = "import sys; sys.path.insert(0, 'dashboard'); import server; server.look_for_update()"
        for checks, every, found in ((60, 0, None), (0, 21600, "v1.1.0")):
            self.box.edit_config(lambda c: c.update(check_interval=checks, update_check_interval=every))
            result = self.box.run(["/usr/bin/python3", "-c", start], cwd=self.installed)
            self.assertEqual(self.saved().get("newVersion"), found, result.stdout + result.stderr)

    def test_auto_installs_what_check_for_updates_found_and_the_dashboard_restarts_on_it(self):
        """The update (the watcher's, in a process of its own) tells the dashboard once it swapped the code: the server
        restarts on the new code at once, with no request and no turn of its own loop."""
        self.box.edit_config(lambda c: c.update(auto_update=True, update_check_interval=0))
        proc, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_CODE_TURN": "3600"})
        self.assertEqual(Client(base, token).call("/api/update/check", {})[0], 200)
        self.cycle()                                       # no look of its own: it installs what the click found
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11, self.texts())
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        proc.wait(timeout=30)
        self.assertEqual(self.stop_restarted(proc)["code"], self.v11)

    def test_update_now_installs_the_release_and_the_dashboard_comes_back(self):
        """Update now: POST /api/update fast-forwards to the release and answers with both versions (the dialog
        shows them), then the updated dashboard takes over the same address and token."""
        self.box.edit_config(lambda c: c.update(update_check_interval=0))
        proc, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_APPLY_DRY": "1"})
        client = Client(base, token)
        code, answer = client.call("/api/update", {})
        self.assertEqual((code, answer["from"], answer["to"], answer["updated"], answer["restarting"]),
                         (200, "v1.0.0", "v1.1.0", True, True), answer)
        self.assertEqual((answer["old"], answer["new"]), (self.v1, self.v11))
        proc.wait(timeout=30)                              # the old one stops once it started the new one
        pid = self.box.wait_for(lambda: self.run_file().get("pid") not in (None, proc.pid) and self.run_file()["pid"])
        self.assertTrue(pid, "the updated dashboard started")
        try:
            def answered():
                try:
                    code, data = client.call("/api/status")
                except OSError:                            # still starting
                    return None
                return data.get("update") if code == 200 else None
            now = self.box.wait_for(answered)
            self.assertEqual((now["local"], now["version"]), (self.v11, "v1.1.0"))
        finally:
            os.killpg(pid, signal.SIGTERM)
            self.box.wait_for(lambda: not alive(pid))


    def test_any_request_restarts_the_dashboard_on_new_code_once_the_running_update_ends(self):
        """New code on disk restarts the dashboard at its next request, any request (the page itself here), but not
        while the update still runs: its re-apply may run in this very server (Update now), and a restart in the middle
        would cut it off and leave its mark. The restart begun meanwhile waits, and goes once the update let go of its
        lock, with no other request (2026-10-07: never a server on files still being replaced). Its page says PR Watch is
        updating, 503, until then."""
        self.box.edit_config(lambda c: c.update(update_check_interval=0))
        env = {"PR_WATCH_APPLY_DRY": "1", "PR_WATCH_CODE_TURN": "3600", "PR_WATCH_CODE_LOOK": "0"}   # not its loop
        proc, base, token = self.box.start_server(repo=self.installed, env=env)
        client = Client(base, token)
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.v11)   # new code, as an update's swap leaves it
        with open(os.path.join(self.box.state, ".update.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.assertEqual(client.call("/")[0], 503)     # begins the restart; the page waits: the code moved
            with self.assertRaises(subprocess.TimeoutExpired):
                proc.wait(timeout=2)                       # still this server
            code, data = client.call("/api/status")        # it still answers while it waits
            self.assertEqual((code, data["update"]["local"]), (200, self.v11))
        proc.wait(timeout=30)                              # the update is done: the restart goes by itself
        self.assertEqual(self.stop_restarted(proc)["code"], self.v11)

    def run_file(self):
        try:
            with open(os.path.join(self.box.state, ".dashboard.json")) as run:
                return json.load(run)
        except (OSError, ValueError):
            return {}

    def stop_restarted(self, proc):
        """Waits for the server that took over from `proc` (its pid in .dashboard.json), stops it, and returns what its
        run file said."""
        info = self.box.wait_for(lambda: self.run_file().get("pid") not in (None, proc.pid) and self.run_file())
        self.assertTrue(info, "the dashboard on the new code started")
        os.killpg(info["pid"], signal.SIGTERM)
        self.box.wait_for(lambda: not alive(info["pid"]))
        return info

    def test_new_code_on_disk_restarts_the_dashboard_with_no_page_open_also_with_phone_access_on(self):
        """Its own loop looks at the code on disk every turn: an update's swap restarts it though no page reads it, and
        phone access (which keeps it from stopping when idle) does not keep it on the old code."""
        self.box.edit_config(lambda c: c.update(update_check_interval=0, phone_access=True))
        proc, _, _ = self.box.start_server(repo=self.installed, env={"PR_WATCH_CODE_TURN": "0.3"})
        self.assertEqual(self.box.wait_for(lambda: self.run_file().get("code")), self.v1)
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.v11)   # new code, as an update's swap leaves it
        proc.wait(timeout=30)                              # no request: the loop alone
        self.assertEqual(self.stop_restarted(proc)["code"], self.v11)

    def test_a_start_never_reuses_a_dashboard_on_older_code(self):
        """The app's start (or relaunch) runs server.py, which used to hand back any running dashboard of this copy:
        one on older code is stopped and the new one takes its port; one on the same code is still reused."""
        self.box.edit_config(lambda c: c.update(update_check_interval=0))
        env = {"PR_WATCH_CODE_TURN": "3600"}               # its own loop would restart it: here the start must do it
        proc, base, _ = self.box.start_server(repo=self.installed, env=env)
        again, base_again, _ = self.box.start_server(repo=self.installed, env=env)
        self.assertEqual((again.wait(timeout=30), base_again, self.run_file()["pid"]), (0, base, proc.pid))   # reused
        self.git(self.installed, "fetch", "-q", "--tags", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.v11)
        new, base_new, _ = self.box.start_server(repo=self.installed, env=env)
        proc.wait(timeout=30)                              # the old one stopped
        self.assertEqual(base_new, base, "the new one took the old one's port")
        pids = os.path.join(self.box.state, prwatch.DASHBOARDS)
        others = lambda: [n for n in os.listdir(pids) if int(n) not in (new.pid, proc.pid) and alive(int(n))]   # noqa: E731
        self.assertIsNone(self.box.within(others, 3), "no second new server (the old one was asked nothing)")
        info = self.stop_restarted(proc)
        self.assertEqual((info["pid"], info["code"]), (new.pid, self.v11))


class BetweenChecks(Copies):
    """An update never swaps the code under a running watcher check (2026-10-06: one that removed a module made the
    running check fail, "background failed: No module named 'channeljoin'"). A check holds the watcher's lock
    (.pr-watchd.lock, bin/core/runlocks.py) and the swap takes it too. The remote has v1.1.0; the installed copy runs
    v1.0.0."""

    def setUp(self):
        super().setUp()
        self.v11 = self.commit("v2", V110, V100, tag="v1.1.0", jobs=True, push=True)
        self.lock = os.path.join(self.box.state, ".pr-watchd.lock")
        self.update = ["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "apply"]

    def head(self):
        return self.git(self.installed, "rev-parse", "HEAD")

    def test_the_swap_waits_for_the_check_that_runs(self):
        check = open(self.lock, "w")
        self.addCleanup(check.close)
        fcntl.flock(check, fcntl.LOCK_EX)                  # a check runs
        update = subprocess.Popen(self.update, cwd=self.installed, env=dict(self.box.env, PR_WATCH_APPLY_DRY="1"),
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(update.kill)
        self.assertTrue(self.box.wait_for(lambda: runlocks.taken(self.box.state, runlocks.UPDATE)), "the update runs")
        self.assertIsNone(self.box.within(lambda: self.head() != self.v1, 1), "nothing swapped while the check runs")
        self.assertNotIn("installing", self.saved(), "no cover on the page before the swap")
        check.close()                                      # the check ends
        out, err = update.communicate(timeout=180)
        self.assertEqual(json.loads(out)["to"], "v1.1.0", err)
        self.assertEqual(self.head(), self.v11)

    def test_a_check_that_runs_on_leaves_the_code_as_it_was(self):
        with open(self.lock, "w") as check:
            fcntl.flock(check, fcntl.LOCK_EX)              # a check runs, past the swap's wait
            done = self.box.run(self.update, cwd=self.installed, env={"PR_WATCH_APPLY_DRY": "1",
                                                                      "PR_WATCH_SWAP_WAIT": "1"})
        answer = json.loads(done.stdout)
        self.assertEqual((answer["ok"], answer.get("retry")), (False, True), done.stderr)
        self.assertIn("a PR check still ran after", answer["message"])
        self.assertEqual(self.head(), self.v1, "nothing was changed")
        self.assertNotIn("installing", self.saved())

    def test_a_check_that_meets_new_code_under_it_reports_nothing(self):
        """An older release's update (or a pull by hand) swaps the code while a check runs: a step that fails then
        fails on the swap, not on its own. The check ends (bin/codeswap.py) with one line in actions.log and no error
        record; the next check, on the new code, reports the same failure."""
        gate, calls = os.path.join(self.box.home, "gate"), len(self.box.calls())
        open(gate, "w").close()                            # the check waits at its first gh call
        check = subprocess.Popen(["/usr/bin/python3", os.path.join(self.installed, "bin", "pr-watchd.py")],
                                 cwd=self.installed, env=dict(self.box.env, PR_WATCH_APPLY_DRY="1", FAKE_GH_GATE=gate),
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(check.kill)
        self.assertTrue(self.box.wait_for(lambda: len(self.box.calls()) > calls), "the check runs")
        self.git(self.installed, "fetch", "-q", "origin")
        self.git(self.installed, "merge", "-q", "--ff-only", self.v11)     # swapped under it, with no lock taken
        self.box.flaky({"match": "pr list -R acme/api", "times": 99, "error": "HTTP 404: Not Found"})
        os.remove(gate)
        _, err = check.communicate(timeout=180)
        self.assertEqual(check.returncode, 0, err)
        self.assertEqual(self.records("watcher"), [], "no error record")
        self.assertIn(f"watcher run ended early: the code was updated under it ({self.v1} -> {self.v11})",
                      self.box.state_file("actions.log"))
        self.cycle()                                       # the next check runs on the new code
        self.assertTrue([record for record in self.records("watcher") if "api watch failed" in record["message"]],
                        self.box.state_file("errors.log"))


class JobsUpdate(Copies):
    """An update waits only when it changes what a running job uses (bin/updates/). The remote has v1.1.0, the
    installed copy runs v1.0.0, and a review runs here by hand (its status loop: PR_WATCH_REVIEW_PATTERN)."""
    PATTERN = "sleep 97541"

    def setUp(self):
        super().setUp()
        self.box.edit_config(lambda c: c.update(update_check_interval=300, auto_update=True))
        review = subprocess.Popen(["/bin/sleep", "97541"])
        self.addCleanup(lambda: (review.kill(), review.wait()))

    def release(self, jobs):
        self.v11 = self.commit("v2", V110, V100, tag="v1.1.0", push=True, jobs=jobs)

    def head(self):
        return self.git(self.installed, "rev-parse", "HEAD")

    def test_a_release_of_app_files_only_installs_while_a_review_runs(self):
        """The maintainer: "if it is desktop app improvement only ... then it's ok to restart"."""
        self.release(jobs=False)
        self.cycle(PR_WATCH_REVIEW_PATTERN=self.PATTERN)
        self.assertEqual(self.head(), self.v11, self.box.state_file("actions.log"))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "app-old")), "nothing kept: nothing it uses changed")
        _, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_REVIEW_PATTERN": self.PATTERN})
        self.assertIsNone(Client(base, token).call("/api/status")[1]["update"].get("autoWait"))

    def test_check_for_updates_installs_a_release_of_app_files_only_while_a_review_runs(self):
        self.release(jobs=False)
        _, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_REVIEW_PATTERN": self.PATTERN})
        code, answer = Client(base, token).call("/api/update/check", {})
        self.assertEqual((code, answer["install"], answer["notNow"]), (200, True, None), answer)

    def test_update_asks_first_then_installs_and_the_review_ends_on_the_old_files(self):
        """Update while a review runs and the release changes the review machinery: the answer is what the page asks;
        "finish" installs, keeps v1.0.0 in the state folder and points the running sessions' links at it; once their
        sessions are gone, the links and the kept copy go."""
        self.release(jobs=True)
        link = os.path.join(self.box.state, "jobs", "s1", "installed")      # a session's, as jobfiles.link() makes it
        os.makedirs(os.path.dirname(link))
        os.symlink(self.installed, link)
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:   # its pass runs
            json.dump({"review-api-212": {"name": "review-api-212", "repo": "api", "pr": 212, "session": "s1"}}, out)
        proc, base, token = self.box.start_server(repo=self.installed, env={"PR_WATCH_REVIEW_PATTERN": self.PATTERN,
                                                                            "PR_WATCH_APPLY_DRY": "1"})
        client = Client(base, token)
        code, answer = client.call("/api/update", {})
        self.assertEqual((code, answer["ask"]), (409, {"release": "v1.1.0", "from": "v1.0.0",
                                                       "changes": ["review machinery (bin/, skills/)", "app"],
                                                       "running": ["api #212 · review", "by hand · review run by hand"
                                                                   " · goes on with the new files"]}), answer)
        self.assertEqual(self.head(), self.v1, "asked, nothing installed")
        code, answer = client.call("/api/update", {"jobs": "finish"})
        self.assertEqual((code, answer["to"], answer["restarting"]), (200, "v1.1.0", True), answer)
        proc.wait(timeout=30)
        kept = os.path.join(self.box.state, "app-old", "v1.0.0", "installed")
        self.assertEqual((self.head(), os.readlink(link)), (self.v11, kept), "the running session: the old version")
        self.assertTrue(os.path.isfile(os.path.join(self.installed, "bin", "jobs-marker.txt")))
        self.assertFalse(os.path.exists(os.path.join(link, "bin", "jobs-marker.txt")), "its scripts: v1.0.0's")
        through = self.box.run(["/usr/bin/python3", "-c", f"import sys; sys.path.insert(0, {os.path.join(link, 'bin')!r});"
                                " import prwatch; print(prwatch.REPO_DIR, prwatch.APP)"]).stdout.split()
        self.assertEqual(through, [link, "None"], "a script run through the link is that copy")
        sys.path.insert(0, os.path.join(REPO, "bin"))
        from reviews import jobfiles
        later = datetime.now(timezone.utc) + timedelta(seconds=jobfiles.SETTLE + 60)
        jobfiles.prune({"state_dir": self.box.state}, [{"session": "s1"}], later)
        self.assertEqual(os.readlink(link), kept, "its session runs: kept")
        jobfiles.prune({"state_dir": self.box.state}, [], later)
        self.assertEqual([os.path.exists(path) for path in (os.path.dirname(link), kept)], [False, False])
        self.box.wait_for(lambda: self.restarted(proc))
        os.killpg(self.restarted(proc), signal.SIGTERM)

    def restarted(self, proc):
        """The pid of the dashboard the update started, once it runs."""
        try:
            with open(os.path.join(self.box.state, ".dashboard.json")) as run:
                pid = json.load(run)["pid"]
        except (OSError, ValueError, KeyError):
            return None
        return pid if pid != proc.pid else None


class SkillSync(unittest.TestCase):
    """The installed skills (bin/skillsync.py): a copy of each in the state folder, linked from ~/.claude/skills, and
    at each update a three-way merge of your edits with the new release. Here "the release" is a folder standing in
    for this copy of pr-watch; it is never written."""

    SKILL = "one\ntwo\nthree\nfour\nfive\nsix\nseven\n"

    def setUp(self):
        import tempfile
        from unittest import mock
        import skillsync
        self.sync = skillsync
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        self.home, self.release = os.path.join(self.root, "home"), os.path.join(self.root, "release")
        self.config = {"state_dir": os.path.join(self.root, "state")}
        self.reports = []
        for patch in (mock.patch.dict(os.environ, HOME=self.home), mock.patch.object(prwatch, "REPO_DIR", self.release),
                      mock.patch.object(prwatch, "report", lambda *a, **k: self.reports.append(a[2]))):
            patch.start()
            self.addCleanup(patch.stop)
        self.put(self.release, "skills/a/SKILL.md", self.SKILL)
        self.put(self.release, "skills/a/x.sh", "echo\n", mode=0o755)
        self.copy = os.path.join(self.config["state_dir"], "skills", "a")

    def put(self, folder, rel, text, mode=None):
        path = os.path.join(folder, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text)
        if mode:
            os.chmod(path, mode)

    def mine(self, rel="SKILL.md"):
        with open(os.path.join(self.copy, rel)) as source:
            return source.read()

    def edit(self, rel, old, new, where=None):
        path = os.path.join(where or self.copy, rel)
        with open(path) as source:
            text = source.read()
        with open(path, "w") as out:
            out.write(text.replace(old, new))

    def release_files(self):
        found = {}
        for where, _, names in os.walk(self.release):
            for name in names:
                path = os.path.join(where, name)
                found[path] = (self.sync.digest(path), os.stat(path).st_mtime)
        return found

    def health(self):
        """The Errors panel's Health line of the skills: (level, text)."""
        import setup
        [line] = setup.skills_lines(self.config)
        return line["level"], line["text"]

    def install(self):
        self.assertEqual(__import__("setup").skills_lines(self.config), [], "no skills installed: no line")
        steps = self.sync.install(self.config)
        self.snapshot = self.release_files()
        return steps

    def update(self, **options):
        steps = self.sync.update(self.config, **options)
        self.assertEqual(self.release_files(), self.snapshot, "the release's own files are never written")
        return steps

    def change_release(self, rel, old, new):
        self.edit(os.path.join("skills", rel), old, new, where=self.release)
        self.snapshot = self.release_files()

    def test_an_install_is_a_copy_linked_from_claudes_skills(self):
        self.assertEqual(self.install(), ["skill a installed"])
        link = os.path.join(self.home, ".claude", "skills", "a")
        self.assertEqual(os.readlink(link), self.copy)
        self.assertEqual(self.mine(), self.SKILL)
        self.assertTrue(os.access(os.path.join(self.copy, "x.sh"), os.X_OK), "a helper stays runnable")
        with open(os.path.join(self.config["state_dir"], "skills", ".pr-watch")) as source:
            self.assertEqual(source.read(), self.release + "\n", "the helpers find pr-watch through it")
        self.assertEqual(self.sync.edited(self.config), ({}, []))
        self.assertEqual(self.health(), ("green", "as the release has them; edits made in them are kept on updates"))
        self.assertEqual(self.update(), ["skills unchanged"])

    def test_an_edit_survives_an_update_that_changes_the_file_elsewhere(self):
        self.install()
        self.edit("SKILL.md", "one\n", "one, mine\n")
        self.assertEqual(self.sync.edited(self.config), ({"a": ["SKILL.md"]}, []))
        self.change_release("a/SKILL.md", "seven\n", "seven, the release's\n")
        self.assertEqual(self.update(), ["skill a updated, your edits kept (1 file)"])
        self.assertEqual(self.mine(), self.SKILL.replace("one\n", "one, mine\n").replace("seven\n", "seven, the release's\n"))
        self.assertFalse(os.path.exists(os.path.join(self.copy, "SKILL.md.new")))
        self.assertEqual(self.reports, [])
        self.assertEqual(self.sync.edited(self.config), ({"a": ["SKILL.md"]}, []), "still yours after the merge")
        self.assertEqual(self.health(), ("green", "1 file edited by you (kept on updates): a/SKILL.md"))

    def test_a_conflicting_edit_keeps_yours_active_and_puts_the_release_next_to_it(self):
        self.install()
        self.edit("SKILL.md", "four\n", "four, mine\n")
        self.change_release("a/SKILL.md", "four\n", "four, the release's\n")
        self.assertEqual(self.update(), ["skill a: your edits kept; the release's version next to them as SKILL.md.new"])
        self.assertIn("four, mine\n", self.mine())
        self.assertIn("four, the release's\n", self.mine("SKILL.md.new"))
        self.assertEqual(self.reports, ["Skill a: kept both versions of SKILL.md"])
        self.assertEqual(self.sync.edited(self.config)[1], [("a", "SKILL.md")])
        self.assertEqual(self.health(), ("amber", "kept in two versions: a/SKILL.md (yours active, the release's next "
                                                  "to it as .new)"))
        self.update()
        self.sync.install(self.config)                                       # Install again: the same
        self.assertEqual(len(self.reports), 1, "said once, not at every sync")
        self.assertIn("four, the release's\n", self.mine("SKILL.md.new"), "it stays until you delete it")
        self.assertEqual(self.health()[0], "amber")
        self.edit("SKILL.md", "four, mine\n", "four, the release's\n")        # you take the release's
        self.update()
        self.assertFalse(os.path.exists(os.path.join(self.copy, "SKILL.md.new")), "no conflict left: .new goes")
        self.assertEqual(self.sync.edited(self.config), ({}, []))

    def test_a_new_file_you_delete_stays_deleted(self):
        self.install()
        self.edit("SKILL.md", "four\n", "four, mine\n")
        self.change_release("a/SKILL.md", "four\n", "four, the release's\n")
        self.update()
        os.remove(os.path.join(self.copy, "SKILL.md.new"))                   # you keep yours
        self.assertEqual(self.update(), ["skills unchanged"])
        self.assertFalse(os.path.exists(os.path.join(self.copy, "SKILL.md.new")))
        self.assertIn("four, mine\n", self.mine())
        self.assertEqual(self.health(), ("green", "1 file edited by you (kept on updates): a/SKILL.md"))

    def test_a_merged_helper_stays_runnable(self):
        self.put(self.release, "skills/a/x.sh", "echo one\necho two\necho three\necho four\n", mode=0o755)
        self.install()
        self.edit("x.sh", "echo one\n", "echo mine\n")
        self.change_release("a/x.sh", "echo four\n", "echo the release's\n")
        self.update()
        self.assertEqual(self.mine("x.sh"), "echo mine\necho two\necho three\necho the release's\n")
        self.assertTrue(os.access(os.path.join(self.copy, "x.sh"), os.X_OK))

    def test_an_unedited_file_takes_the_release_and_new_and_removed_files_follow(self):
        self.install()
        self.put(self.copy, "notes.md", "my notes\n")
        self.edit("x.sh", "echo\n", "echo mine\n")
        self.change_release("a/SKILL.md", "two\n", "two, the release's\n")
        os.remove(os.path.join(self.release, "skills", "a", "x.sh"))
        self.put(self.release, "skills/a/new.md", "new\n")
        self.snapshot = self.release_files()
        self.update()
        self.assertEqual(self.mine(), self.SKILL.replace("two\n", "two, the release's\n"))
        self.assertEqual(self.mine("new.md"), "new\n")
        self.assertEqual(self.mine("notes.md"), "my notes\n", "a file of yours stays")
        self.assertEqual(self.mine("x.sh"), "echo mine\n", "one the release removed stays, as you edited it")
        os.remove(os.path.join(self.release, "skills", "a", "new.md"))
        self.snapshot = self.release_files()
        self.update()
        self.assertFalse(os.path.exists(os.path.join(self.copy, "new.md")), "unedited and removed: it goes")

    def test_a_skill_the_release_adds_is_installed_one_it_removes_goes(self):
        self.install()
        self.put(self.release, "skills/b/SKILL.md", "b\n")
        self.snapshot = self.release_files()
        self.assertEqual(self.update(added={"b"}), ["skill b installed"])
        self.assertTrue(os.path.islink(os.path.join(self.home, ".claude", "skills", "b")))
        shutil.rmtree(os.path.join(self.release, "skills", "b"))
        self.snapshot = self.release_files()
        self.assertEqual(self.update(), ["skill b removed (pr-watch no longer has it)"])
        self.assertFalse(os.path.lexists(os.path.join(self.home, ".claude", "skills", "b")))

    def test_a_skill_the_release_adds_over_a_folder_of_your_own_takes_its_place(self):
        """open-channel was a folder of its own in ~/.claude/skills before pr-watch shipped it: an update that adds it
        moves that folder aside (nothing lost) and installs the release's copy, linked; Install alone leaves it."""
        self.install()
        self.put(self.release, "skills/b/SKILL.md", "b, the release's\n")
        self.snapshot = self.release_files()
        folder = os.path.join(self.home, ".claude", "skills", "b")
        self.put(folder, "SKILL.md", "b, yours\n")
        self.assertEqual(self.update(), ["skills unchanged"], "not new in this release: a skill of yours")
        self.assertFalse(os.path.islink(folder))
        [step] = self.update(added={"b"})
        moved = step.split("your folder moved to ")[1]
        self.assertEqual(step, f"skill b: now pr-watch's, your folder moved to {moved}")
        self.assertTrue(moved.startswith(os.path.join(self.home, ".claude", "skill-backups", "b-")))
        with open(os.path.join(moved, "SKILL.md")) as source:
            self.assertEqual(source.read(), "b, yours\n", "nothing of it lost")
        copy = os.path.join(self.config["state_dir"], "skills", "b")
        self.assertEqual(os.readlink(folder), copy)
        with open(os.path.join(copy, "SKILL.md")) as source:
            self.assertEqual(source.read(), "b, the release's\n")
        self.assertEqual(self.reports, ["Skill b now comes with pr-watch"])
        self.assertEqual(self.sync.edited(self.config), ({}, []), "your copy, as the release has it")

    def own_write_ticket(self):
        """The release adds skills/write-ticket; ~/.claude/skills/write-ticket is a real folder of your own."""
        self.install()
        self.put(self.release, "skills/write-ticket/SKILL.md", "write-ticket, the release's\n")
        self.snapshot = self.release_files()
        folder = os.path.join(self.home, ".claude", "skills", "write-ticket")
        self.put(folder, "SKILL.md", "write-ticket, yours\n")
        return folder

    def test_a_write_ticket_of_your_own_stays_yours_and_is_used(self):
        folder = self.own_write_ticket()
        kept = ["skill write-ticket: yours, kept and used in place of pr-watch's"]
        self.assertEqual(self.update(added={"write-ticket"}), kept)
        self.assertEqual(self.sync.install(self.config, force=True), ["skill a: up to date"] + kept)
        self.assertFalse(os.path.islink(folder))
        with open(os.path.join(folder, "SKILL.md")) as source:
            self.assertEqual(source.read(), "write-ticket, yours\n")
        self.assertEqual(self.reports, [])
        self.assertFalse(os.path.exists(os.path.join(self.home, ".claude", "skill-backups")))

    def test_a_write_ticket_linked_to_a_folder_of_your_own_is_kept_too(self):
        self.install()
        self.put(self.release, "skills/write-ticket/SKILL.md", "write-ticket, the release's\n")
        self.snapshot = self.release_files()
        mine = os.path.join(self.root, "dotfiles", "write-ticket")
        self.put(mine, "SKILL.md", "write-ticket, yours\n")
        link = os.path.join(self.home, ".claude", "skills", "write-ticket")
        os.symlink(mine, link)
        kept = ["skill write-ticket: yours, kept and used in place of pr-watch's"]
        self.assertEqual(self.sync.install(self.config), ["skill a: up to date"] + kept)
        self.assertEqual(self.update(added={"write-ticket"}), kept)
        self.assertEqual(os.readlink(link), mine)

    def test_setup_counts_a_kept_write_ticket_as_installed(self):
        from unittest import mock
        import setup
        self.own_write_ticket()
        with mock.patch.object(prwatch, "settings_or_defaults", lambda: self.config), \
                mock.patch.object(setup, "REPO_DIR", self.release):
            self.assertTrue(setup.skills_state()["write-ticket"])
            lines = [item["text"] for item in setup.checks(None) if item.get("key") == "skill:write-ticket"]
        self.assertEqual(lines, ["skill write-ticket: yours, used in place of PR Watch's"])

    def test_open_channel_is_never_installed_and_a_copy_of_it_is_left_alone(self):
        """open-channel no longer comes with pr-watch (it carries each finding's thread itself): a release that still
        had it installs none, and the copy an older version installed stays, linked, as yours, through every update."""
        self.put(self.release, "skills/open-channel/SKILL.md", "channels\n")
        self.assertEqual(self.install(), ["skill a installed"])
        self.assertFalse(os.path.lexists(os.path.join(self.home, ".claude", "skills", "open-channel")))
        shutil.rmtree(os.path.join(self.release, "skills", "open-channel"))
        copy = os.path.join(self.config["state_dir"], "skills", "open-channel")
        self.put(copy, "SKILL.md", "channels, as an older version installed it\n")
        link = os.path.join(self.home, ".claude", "skills", "open-channel")
        os.symlink(copy, link)
        self.snapshot = self.release_files()
        self.assertNotIn("open-channel", " ".join(self.update()))
        self.assertEqual(os.readlink(link), copy, "still installed: it goes when you delete it")
        with open(os.path.join(copy, "SKILL.md")) as source:
            self.assertEqual(source.read(), "channels, as an older version installed it\n", "never merged")
        self.assertNotIn("open-channel", self.sync.installed(self.config))

    def test_an_update_closes_the_channels_an_older_version_opened_with_a_last_message(self):
        self.install()                                    # then an older version's channels: the update closes them
        channels = os.path.join(self.config["state_dir"], "channels")
        chat = os.path.join(channels, "CHANNEL-REVIEW-API-api-199.md")
        self.put(channels, "CHANNEL-REVIEW-API-api-199.md", "# Chat log `api-199`\n")
        self.put(channels, "REGISTRY.md", f"| name | file |\n|---|---|\n| api-199 | {chat} |\n"
                                          f"| ci-cache | {channels}/CHANNEL-API-WEB-ci-cache.md |\n")
        self.put(channels, "pr-channels.json", json.dumps({
            "api#199": {"name": "api-199", "repo": "api", "pr": 199, "file": chat},
            "web#7": {"name": "web-7", "repo": "web", "pr": 7, "closed": "2026-10-05T10:00:00Z"}}))
        self.put(channels, "tell.json", json.dumps({"api#199": {"pick": "id-API-12"}}))
        steps = self.update()
        self.assertEqual([step for step in steps if "channel" in step],
                         ["channel api-199 closed: PR Watch carries each finding's thread itself"])
        with open(chat) as source:
            text = source.read()
        self.assertIn("] pr-watch → all: close\n\nThe channel is closed: PR Watch no longer has channels.", text)
        self.assertIn("pr-watch-ctl.sh reply <repo> <pr> <id>", text, "it says what to do instead")
        with open(os.path.join(channels, "REGISTRY.md")) as source:
            self.assertEqual(source.read(), f"| name | file |\n|---|---|\n| ci-cache | {channels}/CHANNEL-API-WEB-ci-cache.md |\n",
                             "another session's channel stays")
        self.assertFalse(os.path.exists(os.path.join(channels, "pr-channels.json")))
        with open(os.path.join(self.config["state_dir"], "tell.json")) as source:
            self.assertEqual(json.load(source), {"api#199": {"pick": "id-API-12"}}, "the telling kept, moved")
        self.assertEqual([step for step in self.update() if "channel" in step], [], "once")

    def test_the_folders_a_repo_maps_to(self):
        """prwatch.py folders (the skills' helpers): a watched repo's folder, else ~/Workspace/<repo> when it is there, then
        the reference repos by their folder's name."""
        os.makedirs(os.path.join(self.home, "Workspace", "acme-web"))
        config = {"repos": [{"name": "api", "repo": "acme/acme-api", "folder": "/code/api"},
                            {"name": "web", "repo": "acme/acme-web", "folder": None},
                            {"name": "jobs", "repo": "acme/acme-jobs", "folder": None}],
                  "reference_repos": ["/code/acme-docs/", "/code/handbook"]}
        self.assertEqual(prwatch.repo_folders(config),
                         [("api", "/code/api"), ("web", os.path.join(self.home, "Workspace", "acme-web")),
                          ("docs", "/code/acme-docs/"), ("handbook", "/code/handbook")],
                         "a reference repo less the prefix the watched ones share")
        config["repos"] = config["repos"][:1]
        self.assertEqual(prwatch.repo_folders(config)[1], ("acme-docs", "/code/acme-docs/"), "one repo: no prefix")

    def test_the_old_link_into_the_app_is_copied_out_with_its_edits(self):
        """An older install linked the skill into the app; the update swapped the app, so the link's path shows the
        new release, and the edits are in the app it replaced (its skills.sha256 says what it shipped)."""
        old = os.path.join(self.root, "old", "app")
        self.put(old, "skills/a/SKILL.md", self.SKILL)
        self.put(old, "skills/a/x.sh", "echo\n")
        with open(os.path.join(old, "skills.sha256"), "w") as out:
            for rel in ("skills/a/SKILL.md", "skills/a/x.sh"):
                out.write(f"{self.sync.digest(os.path.join(old, rel))}  {rel}\n")
        self.edit("skills/a/SKILL.md", "one\n", "one, mine\n", where=old)
        self.put(old, "skills/a/notes.md", "my notes\n")
        self.change_release("a/x.sh", "echo\n", "echo new\n")
        link = os.path.join(self.home, ".claude", "skills", "a")
        os.makedirs(os.path.dirname(link))
        os.symlink(os.path.join(self.release, "skills", "a"), link)
        self.assertEqual(self.sync.state(self.config, "a"), "old")
        self.assertEqual(self.update(sources=(old,)), ["skill a: copied out of pr-watch, your edits kept (2 files)"])
        self.assertEqual(os.readlink(link), self.copy)
        self.assertEqual((self.mine(), self.mine("notes.md"), self.mine("x.sh")),
                         (self.SKILL.replace("one\n", "one, mine\n"), "my notes\n", "echo new\n"))
        self.assertEqual(self.sync.edited(self.config), ({"a": ["SKILL.md", "notes.md"]}, []))

    def test_an_app_from_before_its_manifest_tells_edits_by_their_time(self):
        old = os.path.join(self.root, "old", "app")
        self.put(old, "skills/a/SKILL.md", self.SKILL)
        self.put(old, "skills/a/x.sh", "echo\n")
        self.put(old, "VERSION", "v1.0.0\n")
        for rel in ("skills/a/SKILL.md", "skills/a/x.sh", "VERSION"):
            os.utime(os.path.join(old, rel), (1_000_000, 1_000_000))
        self.edit("skills/a/SKILL.md", "one\n", "one, mine\n", where=old)   # now: after the app was built
        self.change_release("a/SKILL.md", "seven\n", "seven, the release's\n")
        link = os.path.join(self.home, ".claude", "skills", "a")
        os.makedirs(os.path.dirname(link))
        os.symlink(os.path.join(self.release, "skills", "a"), link)
        self.update(sources=(old,))
        self.assertIn("one, mine\n", self.mine(), "the edit is not lost")
        self.assertIn("seven, the release's\n", self.mine("SKILL.md.new"), "its base unknown: both kept")

    def test_a_skill_the_release_dropped_on_an_old_link_goes_unless_edited(self):
        old = os.path.join(self.root, "old", "app")
        for name in ("b", "c"):
            self.put(old, f"skills/{name}/SKILL.md", f"{name}\n")
        with open(os.path.join(old, "skills.sha256"), "w") as out:
            for rel in ("skills/b/SKILL.md", "skills/c/SKILL.md"):
                out.write(f"{self.sync.digest(os.path.join(old, rel))}  {rel}\n")
        self.put(old, "skills/c/SKILL.md", "c, mine\n")
        links = os.path.join(self.home, ".claude", "skills")
        os.makedirs(links)
        for name in ("b", "c"):                          # into the app's path: the new app has no such skill
            os.symlink(os.path.join(self.release, "skills", name), os.path.join(links, name))
        self.snapshot = self.release_files()
        self.update(sources=(old,))
        self.assertFalse(os.path.lexists(os.path.join(links, "b")), "unedited: gone with the release")
        self.assertEqual(os.readlink(os.path.join(links, "c")), os.path.join(self.config["state_dir"], "skills", "c"))
        with open(os.path.join(links, "c", "SKILL.md")) as source:
            self.assertEqual(source.read(), "c, mine\n", "edited: kept as yours")

    def test_a_checkout_linked_by_an_older_install_is_copied_out_and_left_as_committed(self):
        """A checkout's working tree holds the edits made through the old link: the release is its HEAD."""
        subprocess.run(GIT + ["init", "-q", self.release], check=True)
        subprocess.run(GIT + ["-C", self.release, "add", "-A"], check=True)
        subprocess.run(GIT + ["-C", self.release, "commit", "-qm", "release"], check=True)
        link = os.path.join(self.home, ".claude", "skills", "a")
        os.makedirs(os.path.dirname(link))
        os.symlink(os.path.join(self.release, "skills", "a"), link)
        with open(os.path.join(link, "SKILL.md"), "a") as out:
            out.write("mine\n")
        self.assertEqual(self.sync.update(self.config), ["skill a: copied out of pr-watch, your edits kept (1 file)"])
        self.assertEqual(self.mine(), self.SKILL + "mine\n")
        self.assertTrue(os.access(os.path.join(self.copy, "x.sh"), os.X_OK))
        self.assertEqual(self.sync.edited(self.config), ({"a": ["SKILL.md"]}, []), "the base is the committed file")
        status = subprocess.run(["git", "-C", self.release, "status", "--porcelain"], capture_output=True, text=True)
        self.assertEqual(status.stdout, "", "the checkout's skill is as committed again")

    def test_a_folder_of_your_own_is_left_alone(self):
        own = os.path.join(self.home, ".claude", "skills", "a")
        os.makedirs(own)
        self.assertIn("is a real folder, left alone", self.install()[0])
        self.assertFalse(os.path.islink(own))
        self.assertEqual(self.update(), ["skills unchanged"])


class SkillEdits(Copies):
    """The installed copy runs v1.0.0 and has edits to two skills; v1.1.0 changes one of them (pr-review)."""

    def setUp(self):
        super().setUp()
        with open(os.path.join(self.src, "skills", "pr-review", "SKILL.md"), "a") as out:
            out.write("\nA line from v1.1.0.\n")
        self.v11 = self.commit("v2", V110, V100, tag="v1.1.0", push=True)
        self.review, self.message = (os.path.join(self.installed, "skills", name, "SKILL.md")
                                     for name in ("pr-review", "simple-message"))
        for path in (self.review, self.message):
            with open(path, "a") as out:
                out.write("\nmy edit\n")

    def test_an_edit_the_update_replaces_is_kept_and_named(self):
        self.box.edit_config(lambda c: c.update(auto_update=True, update_check_interval=300))
        self.assertEqual(self.update_py("status")["dirty"], [], "an edited skill does not hold the update back")
        result = self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11, result.stdout + result.stderr)
        with open(self.review) as source:
            now = source.read()
        self.assertIn("A line from v1.1.0.", now)
        self.assertNotIn("my edit", now)
        with open(self.message) as source:
            self.assertTrue(source.read().endswith("\nmy edit\n"), "an edit the update does not touch stays")
        edits = os.path.join(self.box.state, "skill-edits")
        [stamp] = os.listdir(edits)
        self.assertEqual(os.listdir(os.path.join(edits, stamp)), ["pr-review"])
        with open(os.path.join(edits, stamp, "pr-review", "SKILL.md")) as source:
            self.assertTrue(source.read().endswith("\nmy edit\n"))
        where = os.path.join(edits, stamp)
        records = [json.loads(line) for line in self.box.state_file("errors.log").splitlines()]
        [record] = [record for record in records if "skill" in record["message"]]
        self.assertEqual((record["source"], record["severity"], record["message"], record["detail"]),
                         ("updates", "warning", f"The update replaced your edits to the skill pr-review; kept in {where}",
                          "skills/pr-review/SKILL.md"))
        notes = [n[n.index("-message") + 1] for n in self.box.notifications() if "pr-watch-skill-edits" in n]
        self.assertEqual(notes, [f"The update replaced your edits to the skill pr-review; kept in {where}."])
        self.assertIn(f"your edits to the skill pr-review kept in {where}", self.box.state_file("actions.log"))

    def test_with_notifications_off_it_says_so_only_in_the_errors_panel(self):
        self.box.edit_config(lambda c: c.update(notifications=False))
        applied = self.update_py("apply")
        self.assertTrue(applied["ok"], applied)
        self.assertEqual([n for n in self.box.notifications() if "pr-watch-skill-edits" in n], [])
        self.assertIn("The update replaced your edits to the skill pr-review", self.box.state_file("errors.log"))

    def test_a_deleted_or_renamed_skill_file_comes_back(self):
        self.git(self.installed, "checkout", "-q", "--", "skills")
        self.git(self.installed, "mv", "skills/pr-review/SKILL.md", "skills/pr-review/MINE.md")
        applied = self.update_py("apply")
        self.assertTrue(applied["ok"], applied)
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v11)
        with open(self.review) as source:
            self.assertIn("A line from v1.1.0.", source.read())
        self.assertIn("The update replaced your edits to the skill pr-review; nothing to keep: you had deleted the "
                      "files", self.box.state_file("errors.log"))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "skill-edits")))

    def test_another_local_change_still_refuses_and_keeps_nothing(self):
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        applied = self.update_py("apply")
        self.assertIn("local changes to tracked files (README.md)", applied["message"])
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "skill-edits")))
        with open(self.review) as source:
            self.assertTrue(source.read().endswith("\nmy edit\n"))


class InManual(Copies):
    """Manual stops the PR checks, never updates: the watcher's starts then run the update step alone, on its
    schedule (update_check_interval 6 h, on the clock the test moves: PR_WATCH_NOW), and read or post nothing on
    GitHub. The remote has v1.1.0; the installed copy runs v1.0.0."""

    def setUp(self):
        super().setUp()
        self.v11 = self.commit("v2", V110, V100, tag="v1.1.0", push=True, jobs=True)
        self.box.edit_config(lambda c: c.update(update_check_interval=21600))
        self.label = f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"
        self.launchctl = self.box.env["PR_WATCH_LAUNCHCTL"]         # the fake one

    def manual(self):
        """Manual: only Check now checks PRs."""
        self.box.edit_config(lambda c: c.update(check_interval=0))

    def every(self):
        with open(self.box.config) as source:
            return json.load(source)["check_interval"]

    def at(self, hours):
        """The clock `hours` from now (PR_WATCH_NOW)."""
        return (datetime.now(timezone.utc) + timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")

    def head(self):
        return self.git(self.installed, "rev-parse", "HEAD")

    def no_pr_check(self, since=0):
        """Nothing read from GitHub or posted there (since that many gh calls), and no PR check recorded."""
        self.assertEqual((self.box.calls()[since:], self.box.mutations()), ([], []))
        self.assertEqual((self.box.state_file(".pr-watchd.last"), self.box.state_file("health.json")), ("", ""))

    def install(self):
        """install.sh of the installed copy, with the fake launchctl, which starts no job here."""
        done = self.box.run([os.path.join(self.installed, "install.sh"), "--no-app", "--no-wait"],
                            env={"FAKE_LAUNCHCTL_NO_RUN": "1"}, cwd=self.installed)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)

    def loaded(self):
        return self.box.run([self.launchctl, "print", self.label]).returncode == 0

    def jobs_done(self):
        """Waits until the jobs the fake launchctl started have ended."""
        self.assertTrue(self.box.wait_for(lambda: not any(alive(pid) for pid in self.box.jobs()), timeout=150))

    def test_in_manual_it_installs_posts_nothing_and_stays_manual(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.manual()
        result = self.cycle()
        self.assertEqual(self.head(), self.v11, result.stdout + result.stderr)
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        self.no_pr_check()
        self.assertEqual(self.every(), 0, "still Manual")
        done = [prwatch.activity(line.split(" ", 1)[1]) for line in self.box.state_file("actions.log").splitlines()]
        self.assertEqual([said["short"] for said in done if said and said["kind"] == "update"],
                         ["Updated by itself v1.0.0 → v1.1.0"], "in the Activity panel")

    def test_in_manual_a_waiting_update_installs_at_the_next_start(self):
        """Item: in Manual, a release the automatic update could not install at once (a review ran) was announced
        and then sat there. Now the 5-min start that runs the update step alone tries it again and installs it,
        with no "Update available" before."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.manual()
        review = subprocess.Popen(["/bin/sleep", "97533"])
        try:
            self.cycle(PR_WATCH_REVIEW_PATTERN="sleep 97533")
        finally:
            review.kill()
            review.wait()
        self.assertEqual((self.head(), self.texts(), self.saved()["autoWait"]["why"]),
                         (self.v1, [], BY_HAND))
        self.cycle(PR_WATCH_NOW=self.at(0.1))             # the next start, 5 min later: no full look due
        self.assertEqual(self.head(), self.v11)
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        self.no_pr_check()

    def test_in_manual_without_auto_update_it_only_looks(self):
        """auto_update off: a look and one notification, nothing installed; the next look after 6 h."""
        self.manual()
        self.cycle()
        self.assertEqual((self.head(), self.texts()), (self.v1, ["Update available: v1.1.0"]))
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.cycle(PR_WATCH_NOW=self.at(5))
        self.assertEqual(self.saved()["newVersion"], "v1.1.0", "no look due yet")
        self.cycle(PR_WATCH_NOW=self.at(6.1))
        self.assertEqual(self.saved()["newVersion"], "v1.2.0")
        self.assertEqual((self.head(), self.texts()), (self.v1, ["Update available: v1.1.0", "Update available: v1.2.0"]))
        self.no_pr_check()

    def test_manual_updates_on_their_schedule_without_a_pr_check(self):
        """Manual: the LaunchAgent starts the watcher every 5 min (here: a kickstart that Check now did not ask for,
        as launchd does), with no check at load; such a start runs the update step alone. Check now checks PRs."""
        self.box.edit_config(lambda c: c.update(check_interval=0, auto_update=True))
        self.install()
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"),
                  "rb") as source:
            job = plistlib.load(source)
        self.assertEqual((job["StartInterval"], job["RunAtLoad"]), (300, False))
        installed = len(self.box.calls())                  # install.sh's own checks
        self.box.run([self.launchctl, "kickstart", "-k", self.label])
        self.jobs_done()
        self.assertEqual(self.head(), self.v11, self.box.state_file("pr-watchd.out"))
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])
        self.no_pr_check(installed)
        started = self.box.run([os.path.join(self.installed, "bin", "pr-watch-ctl.sh"), "run"], cwd=self.installed)
        self.assertEqual(started.stdout.strip(), "Check started", started.stderr)
        self.jobs_done()
        self.assertTrue(self.box.calls(), "Check now checks the PRs")
        self.assertNotEqual(self.box.state_file("health.json"), "")
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")), "its flag is taken")

    def test_the_lock_keeps_the_dashboard_and_the_watcher_from_installing_twice(self):
        """While Update on the dashboard installs (it holds the update lock), the watcher's automatic update leaves it
        to that one: no second install, no notification, nothing recorded. The next start installs what is left."""
        self.box.edit_config(lambda c: c.update(auto_update=True))
        self.manual()
        with open(os.path.join(self.box.state, ".update.lock"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)
            self.cycle()
        self.assertEqual((self.head(), self.texts()), (self.v1, []))
        self.assertNotIn("auto-update", self.box.state_file("actions.log"))
        self.assertEqual([key for key in ("autoTried", "autoRetry", "autoResult") if key in self.saved()], [])
        self.cycle()
        self.assertEqual(self.head(), self.v11)
        self.assertEqual(self.texts(), ["PR watch updated to v1.1.0: A thing for the test."])

    def test_an_update_moves_a_pause_from_before_to_manual_and_loads_it(self):
        """Pause is gone. A pause an older version left (which took the watcher out of launchd and disabled it) is
        Manual after the next update: check_interval 0, the Manual plist (every 5 min, no check at load), loaded
        again, the page's one note kept. A watcher stopped with no pause stays stopped."""
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        self.install()
        with open(os.path.join(self.box.state, ".pr-watchd.paused"), "w") as out:
            json.dump({"since": "2030-01-01T10:00:00Z", "until": None}, out)
        self.box.run([self.launchctl, "bootout", self.label])   # a pause from before
        self.box.run([self.launchctl, "disable", self.label])

        def apply():
            done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "apply"], env=quiet,
                                cwd=self.installed)
            return json.loads(done.stdout)["steps"]
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.assertIn("watcher reloaded", apply())
        self.assertEqual((self.loaded(), self.box.state_file(".pr-watchd.paused"), self.every()), (True, "", 0))
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"),
                  "rb") as source:
            job = plistlib.load(source)
        self.assertEqual((job["StartInterval"], job["RunAtLoad"]), (300, False), "Manual's own plist")
        self.assertIn('"interval": 60', self.box.state_file(".pr-watchd.pause-note"))
        self.box.run([self.launchctl, "bootout", self.label])   # stopped by hand, no pause
        v130 = section("v1.3.0", "2030-01-04", ("A fourth change", "Even more."))
        self.commit("v4", v130, V120, V110, V100, tag="v1.3.0", push=True)
        self.assertIn("watcher unchanged", apply())
        self.assertFalse(self.loaded(), "an update does not start a watcher someone stopped")

    def test_an_update_keeps_a_watcher_you_shut_down_off(self):
        """Shut down stops updates too, but an update by hand (Update, or the app's own) must not power it on: the new
        plist is written and nothing is loaded; the off marker stays."""
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        self.install()
        off = self.box.run([os.path.join(self.installed, "bin", "pr-watch-ctl.sh"), "shutdown"], env=quiet)
        self.assertEqual(off.stdout.strip(), "Watcher off: no PR checks, no reviews, no updates until you power it on")
        self.assertFalse(self.loaded())
        since = self.box.state_file(".pr-watchd.off")
        with open(os.path.join(self.src, "launchd", "pr-watch.plist.template"), "a") as out:
            out.write("<!-- v1.2.0 -->\n")                # the release changes the LaunchAgent
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        before = len(self.box.launchctl())
        done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "apply"], env=quiet,
                            cwd=self.installed)
        self.assertIn("watcher plist rewritten; it stays off until you power it on", json.loads(done.stdout)["steps"])
        self.assertEqual([call[0] for call in self.box.launchctl()[before:] if call[0] != "print"], [])
        self.assertEqual((self.loaded(), self.box.state_file(".pr-watchd.off")), (False, since))
        on = self.box.run([os.path.join(self.installed, "bin", "pr-watch-ctl.sh"), "power-on"], env=quiet)
        self.assertEqual((on.returncode, self.loaded()), (0, True), on.stdout + on.stderr)

    def test_a_watcher_the_update_cannot_load_again_is_critical_and_the_update_did_not_finish(self):
        """Item: a refused reload after an update only added a step; "updated" was said, nothing recorded, and 5 min
        later Health said "Watcher: not loaded" without why. Now: one critical record with launchctl's own error, and
        the update says it did not finish."""
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        self.install()
        with open(os.path.join(self.src, "launchd", "pr-watch.plist.template"), "a") as out:
            out.write("<!-- v1.2.0 -->\n")                # the release changes the LaunchAgent
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        open(os.path.join(self.box.fake, "launchd", f"test.pr-watch.{self.box.id}.refused"), "w").close()
        done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "apply"], env=quiet,
                            cwd=self.installed)
        result = json.loads(done.stdout)
        failure = "launchctl bootstrap failed: Bootstrap failed: 5: Input/output error"
        self.assertEqual((done.returncode, result["ok"], result["updated"], self.head() != self.v11), (1, False, True, True))
        self.assertIn(f"watcher reload FAILED: {failure}", result["steps"])
        self.assertEqual(result["message"], f"updated v1.0.0 -> v1.2.0, but it did not finish: the watcher could not be "
                                            f"loaded again ({failure}). Press Power on; if it fails again: ⚙ Settings → "
                                            "Re-run setup → Install")
        self.assertEqual([(r["source"], r["severity"], r["message"]) for r in prwatch.read_errors(self.box.state)],
                         [("background job", "critical", f"The watcher is not loaded: {failure}")],
                         "one record: no second one for the same failure")

    def test_an_automatic_update_that_did_not_finish_says_so_once(self):
        """The automatic update whose watcher launchd refuses: no "updated" notification (the critical record sends
        its own), the release counted as tried, and the dashboard's line says it did not finish."""
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        self.install()
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.src, "launchd", "pr-watch.plist.template"), "a") as out:
            out.write("<!-- v1.2.0 -->\n")
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        open(os.path.join(self.box.fake, "launchd", f"test.pr-watch.{self.box.id}.refused"), "w").close()
        self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "check"], env=quiet,
                     cwd=self.installed)                 # the look that finds v1.2.0
        done = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "auto"], env=quiet,
                            cwd=self.installed)
        message = "Updated to v1.2.0, but it did not finish: see Errors"
        self.assertEqual(json.loads(done.stdout), {"action": "unfinished", "message": message}, done.stderr)
        self.assertEqual(self.texts(), [])
        self.assertEqual((self.saved()["autoTried"], self.saved()["autoResult"]["ok"], self.saved()["autoResult"]["message"]),
                         ("v1.2.0", False, message))
        self.assertEqual([r["severity"] for r in prwatch.read_errors(self.box.state)], ["critical"])

class QuickLook(Copies):
    """A new release arrives within 5 minutes: between two full looks (6 h), the watcher asks GitHub for the release
    list every 5 min with the last answer's ETag (If-None-Match). Unchanged is a 304 and nothing more; a changed list
    runs the full look at once, and a new release is announced as any. The installed copy's remote reads as
    github.com/acme/pr-watch (git reaches it as the local remote.git, through url.insteadOf); in Manual, so no
    start checks PRs. On the clock the test moves (PR_WATCH_NOW)."""

    def setUp(self):
        super().setUp()
        address = "https://github.com/acme/pr-watch.git"
        self.git(self.installed, "remote", "set-url", "origin", address)
        self.git(self.installed, "config", f"url.{self.remote}.insteadOf", address)
        self.box.edit_config(lambda c: c.update(update_check_interval=21600, check_interval=0,
                                                working_hours={"from": "00:00", "to": "00:00"}))
        self.listed("v1.0.0")

    def listed(self, *tags):
        """The fake gh's release list of acme/pr-watch."""
        self.box.releases("acme/pr-watch", [{"tag_name": tag, "draft": False, "prerelease": False, "assets": []}
                                            for tag in tags])

    def start(self, minutes):
        """One start of the watcher `minutes` from now. Returns the quick looks it made: its conditional requests
        for the release list (a full look also reads the list, for the tags GitHub marks as pre-releases)."""
        calls = len(self.box.calls())
        moment = (datetime.now(timezone.utc) + timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")
        started = self.cycle(PR_WATCH_NOW=moment)
        self.assertEqual(started.returncode, 0, started.stderr)
        return [call["args"] for call in self.box.calls()[calls:]
                if "repos/acme/pr-watch/releases?per_page=30" in call["args"] and call["args"][:2] == ["api", "-i"]]

    def entries(self, *releases):
        """The fake gh's release list of acme/pr-watch: (tag, kind) each, kind "full", "beta" or "draft"."""
        self.box.releases("acme/pr-watch", [{"tag_name": tag, "draft": kind == "draft", "prerelease": kind != "full",
                                             "assets": []} for tag, kind in releases])

    def test_a_beta_tag_is_taken_only_with_beta_updates_on(self):
        """Beta updates (update_beta, off by default): off, a checkout takes only a tag the release list shows as a
        published full release; one whose release is not made yet (bin/release.sh pushes the tag first), a draft or
        a pre-release waits. Turned on, it is taken at once, from the marks the last look read; promoted, it is
        taken with it off too."""
        self.commit("v2", V110, V100, tag="v1.1.0", push=True)
        for kinds, why in (((), "its release not made yet"), ((("v1.1.0", "draft"),), "a draft"),
                           ((("v1.1.0", "beta"),), "a pre-release")):
            with self.subTest(why=why):
                self.entries(*kinds, ("v1.0.0", "full"))
                info = self.update_py("check")
                self.assertEqual((info["newVersion"], info["behind"], info["fullReleases"]), ("v1.0.0", 0, ["v1.0.0"]))
        self.assertEqual(info["betas"], ["v1.1.0"])
        read = [call for call in self.box.calls() if call["args"][:2] == ["api", "repos/acme/pr-watch/releases?per_page=30"]]
        self.assertEqual(len(read), 3, "each look read the list once")
        self.entries(("v1.1.0", "beta"))                     # betas only: v1.0.0 off the page, and no Latest here
        info = self.update_py("check")
        self.assertEqual((info["newVersion"], info["behind"], info["betasOnly"]), (None, 0, True))
        self.assertNotIn("No release to update to yet", self.box.state_file("errors.log"), "betas are releases too")
        self.assertIn("up to date", self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"),
                                                  "summary"], cwd=self.installed).stdout)
        self.box.edit_config(lambda c: c.update(update_beta=True))
        info = self.update_py("status")                      # no network: the marks the last look kept
        self.assertEqual((info["newVersion"], info["behind"]), ("v1.1.0", 1))
        self.box.edit_config(lambda c: c.update(update_beta=False))
        self.entries(("v1.1.0", "full"), ("v1.0.0", "full"))  # promoted: a full release now
        info = self.update_py("check")
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.1.0", 1, []))
        self.assertEqual(self.box.mutations(), [])

    def test_update_takes_the_newest_full_release_and_keeps_the_marks_it_read(self):
        """A beta out since the last look: Update installs the full release before it, and after it nothing is
        offered (the marks its own look read, not the last look's)."""
        self.commit("v2", V110, V100, tag="v1.1.0", push=True)
        self.entries(("v1.1.0", "full"), ("v1.0.0", "full"))
        self.assertEqual(self.update_py("check")["newVersion"], "v1.1.0")
        self.commit("v3", V120, V110, V100, tag="v1.2.0", push=True)
        self.entries(("v1.2.0", "beta"), ("v1.1.0", "full"), ("v1.0.0", "full"))
        result = self.update_py("apply")
        self.assertEqual((result["ok"], result["to"]), (True, "v1.1.0"), result)
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.git(self.installed, "rev-parse", "v1.1.0^{commit}"))
        self.assertEqual((self.saved()["newVersion"], self.saved()["behind"], self.saved()["betas"]), ("v1.1.0", 0, ["v1.2.0"]))
        self.assertEqual(self.update_py("status")["behind"], 0, "no beta offered after it")

    def test_a_new_release_is_seen_within_5_minutes(self):
        self.assertEqual(self.start(0), [], "the first start: the full look (git), no quick look")
        self.assertEqual(self.saved().get("behind"), 0)
        self.assertEqual(self.start(2), [], "2 min later: none")
        asked = self.start(5)
        self.assertEqual(asked, [["api", "-i", "repos/acme/pr-watch/releases?per_page=30"]], "no ETag yet")
        self.commit("v2", V110, V100, tag="v1.1.0", push=True)      # the tag is out, its release not yet
        asked = self.start(10)
        self.assertEqual([args[:3] + [args[4][:len("If-None-Match: W/")]] for args in asked],
                         [["api", "-i", "repos/acme/pr-watch/releases?per_page=30", "If-None-Match: W/"]])
        self.assertEqual((self.saved().get("behind"), self.texts()), (0, []), "a 304: no full look, no fetch")
        self.listed("v1.1.0", "v1.0.0")                              # the release is published
        self.assertEqual(len(self.start(15)), 1)
        self.assertEqual((self.saved()["newVersion"], self.saved()["behind"]), ("v1.1.0", 1), "the full look ran")
        self.assertEqual(self.texts(), ["Update available: v1.1.0"])
        self.assertEqual(self.start(16), [])
        self.assertEqual(len(self.start(90)), 1, "a Mac that slept: its first start after the wake looks")
        self.assertEqual(self.texts(), ["Update available: v1.1.0"], "once")
        self.assertEqual(self.box.mutations(), [])
        self.box.edit_config(lambda c: c.update(update_check_interval=0))
        self.assertEqual(self.start(200), [], "updates off: no quick look either")

    def test_a_start_between_two_checks_looks_when_the_look_is_due(self):
        """Not in Manual, a check every hour: the 10 s tick starts the update step alone when the quick look is due."""
        self.box.edit_config(lambda c: c.update(check_interval=3600))

        def tick(minutes):
            calls = len(self.box.calls())
            moment = (datetime.now(timezone.utc) + timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")
            started = self.cycle(PR_WATCH_TICK="1", PR_WATCH_NOW=moment)
            self.assertEqual(started.returncode, 0, started.stderr)
            return [call["args"][:2] for call in self.box.calls()[calls:]]

        self.assertTrue(tick(0), "the first check")
        checked = self.box.state_file(".pr-watchd.last")
        self.assertEqual(tick(2), [], "nothing due: nothing")
        self.assertEqual(tick(5), [["api", "-i"], ["api", "repos/acme/pr-watch/releases?per_page=30"]],
                         "the quick look, and the full look it starts (the list's pre-releases): no PR check")
        self.assertEqual(self.box.state_file(".pr-watchd.last"), checked)


FAKE_CARGO = os.path.join(FAKE_BIN, "fake-cargo")   # bin/build-app.sh builds bin/prw with it


class Release(Copies):
    """bin/release.sh in src, with two changes under "## Unreleased": its checks, a dry run, a release. The README
    pictures come from a stub (RELEASE_PICTURES, or stubs of the picture scripts): themes.png with the version in it,
    and dashboard-all.png. Each goes to the folder of the doc that has it, a part's to docs/using/<part>/, another new
    one to docs/using/."""

    CHANGES = section(None, None, ("Two things", "The first of them."), ("And more", "The second of them."))
    PICTURES = 'printf "themes $VERSION" > "$PICTURES/themes.png" && printf all > "$PICTURES/dashboard-all.png"'

    def setUp(self):
        super().setUp()
        for key, value in (("user.name", "Test"), ("user.email", "test@example.invalid"), ("commit.gpgsign", "false"),
                           ("tag.gpgsign", "false")):
            self.git(self.src, "config", key, value)      # release.sh commits and tags with the sandbox's HOME
        self.head = self.commit("two changes", self.CHANGES, V100, push=True)
        self.ran = os.path.join(self.box.home, "tests-ran")

    def release(self, *args, tests=None, **env):
        env = dict({"RELEASE_PICTURES": self.PICTURES, "CHROME": "/usr/bin/true", "CARGO": FAKE_CARGO}, **env)   # any Chrome will do
        return self.box.run([os.path.join(self.src, "bin", "release.sh"), *args], cwd=self.src,
                            env=dict(env, RELEASE_TESTS=tests or f"touch {self.ran}"), timeout=300)

    def pictures(self):
        """The pictures in src's docs/ and its doc folders (the copy of this repo has none)."""
        docs = os.path.join(self.src, "docs")
        return sorted(os.path.relpath(os.path.join(folder, name), docs) for folder, _, names in os.walk(docs)
                      for name in names if name.endswith(".png"))

    def released_files(self):
        """The files the release commit on the remote's main changed."""
        return self.git(self.remote, "show", "--name-only", "--format=", "main").split()

    def created(self):
        return [entry for entry in self.box.mutations() if entry["path"].startswith("release create")]

    def uploaded(self):
        return [entry for entry in self.box.mutations() if entry["path"].startswith("release upload")]

    def tags(self, where):
        return self.git(where, "tag", "--list").split()

    def test_a_release(self):
        result = self.release("v1.1.0")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue(os.path.exists(self.ran), "the tests ran")
        self.assertEqual(self.tags(self.remote), ["v1.0.0", "v1.1.0"])
        main = self.git(self.remote, "rev-parse", "main")
        self.assertEqual(self.git(self.remote, "rev-parse", "v1.1.0^{commit}"), main, "the tag is on the pushed commit")
        self.assertEqual(self.git(self.remote, "log", "-2", "--format=%s", "main").splitlines(),
                         ["Release v1.1.0", "two changes"])
        self.assertEqual(self.released_files(),
                         ["CHANGELOG.md", "docs/using/dashboard-all.png", "docs/using/themes/themes.png"])
        text = self.git(self.remote, "show", "main:CHANGELOG.md")
        self.assertEqual(text, (HEADER + self.CHANGES + V100 + OLD).replace(
            "## Unreleased", f"## v1.1.0 · {date.today().isoformat()}").rstrip("\n"), "only the heading changed")
        self.assertEqual(self.git(self.src, "status", "--porcelain"), "")
        [created] = self.created()
        self.assertEqual(created["args"][:5], ["release", "create", "v1.1.0", "--title", "v1.1.0"])
        self.assertIn("--draft", created["args"], "no app sees it before its DMG is attached")
        self.assertEqual(created["notes"], "### Two things\n- **Added** The first of them.\n\n"
                                           "### And more\n- **Added** The second of them.\n")
        [uploaded] = self.uploaded()                      # the desktop app, built from the release commit
        self.assertEqual(uploaded["args"][:3], ["release", "upload", "v1.1.0"])
        self.assertEqual(sorted(uploaded["files"]), ["PR-Watch-v1.1.0.dmg", "PR-Watch-v1.1.0.dmg.sha256",
                                                     "PR-Watch-v1.1.0.zip", "PR-Watch-v1.1.0.zip.sha256", "prw-v1.1.0",
                                                     "prw-v1.1.0.sha256"])
        self.assertIn("attached PR-Watch-v1.1.0.dmg, PR-Watch-v1.1.0.zip, prw-v1.1.0 and their .sha256", result.stdout)
        self.assertEqual([(entry["path"], entry["args"][3:]) for entry in self.box.mutations()
                          if entry["path"].startswith("release ")],
                         [("release create v1.1.0", created["args"][3:]), ("release upload v1.1.0", uploaded["args"][3:]),
                          ("release edit v1.1.0", ["--draft=false"])], "published once the DMG is attached")
        info = self.update_py("check")                    # an install at v1.0.0 is offered it, with those changes
        self.assertEqual((info["version"], info["newVersion"]), ("v1.0.0", "v1.1.0"))
        self.assertEqual([part["title"] for part in info["changes"][0]["parts"]], ["Two things", "And more"])

    def test_a_dry_run_changes_nothing(self):
        result = self.release("v1.1.0", "--dry-run")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue(os.path.exists(self.ran), "the tests ran")
        self.assertIn("run gh release create v1.1.0 as a draft with these notes:\n    ### Two things\n", result.stdout)
        self.assertIn("the desktop app builds: PR-Watch-v1.1.0.dmg", result.stdout)
        self.assertIn("  put in the README pictures that changed: docs/using/dashboard-all.png docs/using/themes/themes.png\n",
                      result.stdout)
        self.assertEqual((self.git(self.src, "rev-parse", "HEAD"), self.git(self.src, "status", "--porcelain")),
                         (self.head, ""))
        self.assertEqual(self.pictures(), [], "taken into a temp folder")
        self.assertEqual((self.tags(self.src), self.tags(self.remote)), (["v1.0.0"], ["v1.0.0"]))
        self.assertEqual((self.created(), self.uploaded()), ([], []))

    def test_the_release_commit_carries_the_readme_pictures_that_changed(self):
        """Each in the folder of the doc that shows it: where it is already, a new one in docs/using/."""
        for picture, text in (("using/dashboard-all.png", "all"), ("install/setup-wizard.png", "old setup")):
            with open(os.path.join(self.src, "docs", picture), "w") as out:
                out.write(text)                           # dashboard-all: the same picture as the one the stub takes
        self.commit("pictures", self.CHANGES, V100, push=True)
        taken = self.PICTURES + ' && printf setup > "$PICTURES/setup-wizard.png"'
        result = self.release("v1.1.0", RELEASE_PICTURES=taken)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("README pictures: 2 changed (docs/install/setup-wizard.png docs/using/themes/themes.png)", result.stdout)
        self.assertEqual(self.released_files(),
                         ["CHANGELOG.md", "docs/install/setup-wizard.png", "docs/using/themes/themes.png"])
        self.assertEqual(self.git(self.remote, "show", "main:docs/install/setup-wizard.png"), "setup")
        self.assertEqual(self.git(self.remote, "show", "main:docs/using/themes/themes.png"), "themes v1.1.0",
                         "taken with the version it releases")
        self.assertEqual(self.git(self.src, "status", "--porcelain"), "")

    def test_a_settings_picture_goes_to_its_section_folder(self):
        """One already in docs/<doc>/<part>/ stays there; a new settings-<section>.png goes to
        docs/configuration/<section>/ when that folder is there, else to docs/using/."""
        for page, text in (("configuration/reviews/settings-reviews.png", "old reviews"),
                           ("configuration/phone/README.md", "# Phone\n")):
            os.makedirs(os.path.dirname(os.path.join(self.src, "docs", page)), exist_ok=True)
            with open(os.path.join(self.src, "docs", page), "w") as out:
                out.write(text)
        self.commit("pictures", self.CHANGES, V100, push=True)
        taken = (self.PICTURES + ' && printf reviews > "$PICTURES/settings-reviews.png"'
                 ' && printf phone > "$PICTURES/settings-phone.png" && printf odd > "$PICTURES/settings-odd.png"')
        result = self.release("v1.1.0", RELEASE_PICTURES=taken)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(sorted(self.released_files()),
                         ["CHANGELOG.md", "docs/configuration/phone/settings-phone.png",
                          "docs/configuration/reviews/settings-reviews.png", "docs/using/dashboard-all.png",
                          "docs/using/settings-odd.png", "docs/using/themes/themes.png"])
        self.assertEqual(self.git(self.remote, "show", "main:docs/configuration/reviews/settings-reviews.png"), "reviews")

    def test_a_part_picture_goes_to_its_part_folder(self):
        """A new <part>.png or <part>-<what>.png goes to docs/using/<part>/ (the longest part that fits); a name that
        only starts like a part goes to docs/using/."""
        taken = (self.PICTURES + ' && printf menu > "$PICTURES/header-new-menu.png"'
                 ' && printf states > "$PICTURES/menu-bar-panel-states.png" && printf odd > "$PICTURES/tourist.png"')
        result = self.release("v1.1.0", RELEASE_PICTURES=taken)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(sorted(self.released_files()),
                         ["CHANGELOG.md", "docs/using/dashboard-all.png", "docs/using/header/header-new-menu.png",
                          "docs/using/menu-bar-panel/menu-bar-panel-states.png", "docs/using/themes/themes.png",
                          "docs/using/tourist.png"])

    def test_the_picture_scripts_get_the_version_and_a_temp_folder(self):
        """The command a release runs with no RELEASE_PICTURES: both picture scripts (stubs here, that say how they
        were called), with the version it releases, into a temp folder, never into docs/."""
        called = os.path.join(self.box.home, "pictures-called")
        for name, takes in (("make-theme-preview.sh", 'printf "themes $2" > "$3"'),
                            ("make-screenshots.sh", 'printf "all $2" > "$3/dashboard-all.png"')):
            with open(os.path.join(self.src, "docs", "development", name), "w") as stub:
                stub.write(f'#!/bin/bash\necho "{name} $*" >> {called}\n{takes}\n')
        head = self.commit("picture stubs", self.CHANGES, V100, push=True)
        result = self.release("v1.1.0", "--dry-run", "--no-dmg", RELEASE_PICTURES="")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        with open(called) as log:
            theme, shots = log.read().splitlines()
        folder = theme.rpartition(" ")[2].removesuffix("/themes.png")
        self.assertEqual((theme, shots), (f"make-theme-preview.sh --version v1.1.0 {folder}/themes.png",
                                          f"make-screenshots.sh --version v1.1.0 {folder}"))
        self.assertTrue(folder.startswith(self.box.tmp + "/"), folder)
        self.assertIn("  put in the README pictures that changed: docs/using/dashboard-all.png docs/using/themes/themes.png\n",
                      result.stdout)
        self.assertEqual((self.git(self.src, "rev-parse", "HEAD"), self.git(self.src, "status", "--porcelain")),
                         (head, ""))
        self.assertEqual(self.pictures(), [], "docs/ as it was")
        result = self.release("v1.1.0", "--no-dmg", RELEASE_PICTURES="")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.released_files(),
                         ["CHANGELOG.md", "docs/using/dashboard-all.png", "docs/using/themes/themes.png"])
        self.assertEqual(self.git(self.remote, "show", "main:docs/using/themes/themes.png"), "themes v1.1.0")
        self.assertEqual(self.git(self.src, "status", "--porcelain"), "")

    def test_the_pictures_stay_with_no_pictures_or_without_chrome(self):
        taken = os.path.join(self.box.home, "pictures-taken")
        pictures = f"touch {taken} && {self.PICTURES}"
        result = self.release("v1.1.0", "--no-pictures", "--no-dmg", RELEASE_PICTURES=pictures)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("the README pictures stay as they are (--no-pictures)", result.stdout)
        self.assertEqual(self.released_files(), ["CHANGELOG.md"])
        self.commit("more changes", self.CHANGES, section("v1.1.0", "2030-01-02", ("Two things", "The first.")),
                    V100, push=True)
        result = self.release("v1.2.0", "--no-dmg", RELEASE_PICTURES=pictures, CHROME="/no/chrome")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("no Chrome at /no/chrome, so the README pictures stay as they are", result.stdout)
        self.assertEqual(self.released_files(), ["CHANGELOG.md"])
        self.assertEqual(self.tags(self.remote), ["v1.0.0", "v1.1.0", "v1.2.0"])
        self.assertFalse(os.path.exists(taken), "no picture script ran")

    def test_a_picture_script_that_fails_is_logged_and_the_release_goes_on(self):
        broken = f'{self.PICTURES} && echo "Chrome did not start" >&2 && exit 3'
        result = self.release("v1.1.0", "--no-dmg", RELEASE_PICTURES=broken)
        self.released(result)
        self.assertIn("Chrome did not start", result.stderr, "the end of the log")
        self.assertEqual(self.pictures(), [], "no picture taken lands in docs/")

    def test_a_failed_picture_command_keeps_its_whole_log_in_the_output(self):
        noisy = (f'{self.PICTURES} && echo "cannot import name planread" >&2 && for i in $(seq 50); do echo "line $i" >&2; done'
                 f' && exit 3')
        result = self.release("v1.1.0", "--no-dmg", RELEASE_PICTURES=noisy)
        self.released(result)
        self.assertIn("cannot import name planread", result.stderr, "the first error, not only the last lines")
        self.assertIn("line 50", result.stderr)
        self.assertNotIn("pr-watch-pictures.", result.stderr, "no temp file that may vanish")

    def timing_out(self, times, message="Chrome did not answer in time"):
        """A picture command that prints `message` and fails the first `times` runs, then takes the pictures."""
        runs = os.path.join(self.box.home, "pictures-runs")
        return runs, (f'echo run >> {runs} && [ "$(wc -l < {runs})" -gt {times} ] || '
                      f'{{ echo "{message}" >&2; exit 3; }}; {self.PICTURES}')

    def test_a_picture_command_that_times_out_once_runs_again(self):
        for message in ("Chrome did not answer in time", "Chrome stopped answering"):
            with self.subTest(message=message):
                runs, command = self.timing_out(1, message)
                result = self.release("v1.1.0", "--dry-run", "--no-dmg", RELEASE_PICTURES=command)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("Chrome did not answer: taking the pictures again", result.stdout)
                with open(runs) as log:
                    self.assertEqual(len(log.read().splitlines()), 2)
                os.remove(runs)

    def test_a_picture_command_that_times_out_twice_does_not_stop_the_release(self):
        runs, command = self.timing_out(2)
        result = self.release("v1.1.0", "--no-dmg", RELEASE_PICTURES=command)
        self.released(result)
        with open(runs) as log:
            self.assertEqual(len(log.read().splitlines()), 2)

    def test_a_picture_command_that_fails_another_way_is_not_run_again(self):
        runs, command = self.timing_out(5, "Chrome did not start")
        result = self.release("v1.1.0", "--no-dmg", RELEASE_PICTURES=command)
        self.released(result)
        with open(runs) as log:
            self.assertEqual(len(log.read().splitlines()), 1)

    def test_the_app_takes_its_updates_from_the_github_remote(self):
        """The app's UPSTREAM file (bin/build-app.sh reads the origin; bin/release.sh passes its own remote the same
        way): host/owner/repo of an scp, https or ssh:// remote, none for a local folder."""
        for url, place in (("git@github.example.com:acme/pr-watch.git", "github.example.com/acme/pr-watch"),
                           ("https://github.com/acme/pr-watch.git", "github.com/acme/pr-watch"),
                           ("ssh://git@github.example.com:2222/acme/pr-watch.git", "github.example.com/acme/pr-watch"),
                           (self.remote, None)):
            found = self.box.run(["/usr/bin/python3", os.path.join(self.src, "bin", "update.py"), "place", url])
            self.assertEqual((found.returncode, found.stdout.strip() or None), (0 if place else 1, place), url)
        self.git(self.src, "remote", "set-url", "origin", "git@github.example.com:acme/pr-watch.git")
        out = os.path.join(self.box.home, "dist")
        built = self.box.run([os.path.join(self.src, "bin", "build-app.sh"), "--version", "v1.1.0", "--out", out,
                              "--no-dmg"], cwd=self.src, env={"CARGO": FAKE_CARGO})
        self.assertEqual(built.returncode, 0, built.stdout + built.stderr)
        with open(os.path.join(out, "PR Watch.app", "Contents", "Resources", "pr-watch", "UPSTREAM")) as source:
            self.assertEqual(source.read(), "github.example.com/acme/pr-watch\n")

    def test_a_desktop_app_that_does_not_build_takes_the_release_back(self):
        self.nothing_released(self.release("v1.1.0", FAKE_SWIFTC_FAIL="1"), "the desktop app did not build")
        [record] = map(json.loads, self.box.state_file("errors.log").splitlines())   # and the Errors panel has it
        self.assertEqual((record["source"], record["severity"], record["message"]),
                         ("release", "error", "Release v1.1.0: the desktop app did not build"))
        self.assertIn("or release with --no-dmg", record["fixHint"])
        self.assertIn("fake compile error", record["detail"])
        released = self.release("v1.1.0", "--no-dmg", FAKE_SWIFTC_FAIL="1")
        self.assertEqual(released.returncode, 0, released.stdout + released.stderr)
        self.assertEqual((len(self.created()), self.uploaded()), (1, []))
        self.assertNotIn("--draft", self.created()[0]["args"], "published at once: the workflow attaches the DMG")

    def test_a_dmg_that_does_not_open_is_never_released(self):
        """bin/build-app.sh checks the DMG it made, after its last change (hdiutil verify, failing here as
        v1.152.2's would have): it stops with no DMG and no .sha256, so release.sh (and the workflow, which runs
        it too) has nothing to attach."""
        broken = {"FAKE_HDIUTIL_FAIL": "verify: corrupt image", "CARGO": FAKE_CARGO}
        out = os.path.join(self.box.home, "dist")
        built = self.box.run([os.path.join(self.src, "bin", "build-app.sh"), "--version", "v1.1.0", "--out", out],
                             cwd=self.src, env=broken)
        self.assertNotEqual(built.returncode, 0, built.stdout)
        self.assertIn("hdiutil: verify failed - corrupt image", built.stderr)
        self.assertIn("✗ the DMG is broken (hdiutil verify, the lines above): no app could open it", built.stderr)
        self.assertEqual(sorted(os.listdir(out)), ["PR Watch.app", "PR-Watch-v1.1.0.zip", "PR-Watch-v1.1.0.zip.sha256",
                                                   "prw-v1.1.0", "prw-v1.1.0.sha256"], "no DMG and no .sha256 to upload")
        self.nothing_released(self.release("v1.1.0", **broken), "the desktop app did not build")
        [record] = map(json.loads, self.box.state_file("errors.log").splitlines())
        self.assertIn("the DMG is broken", record["detail"])
        self.assertEqual(self.uploaded(), [])

    def test_a_beta_is_published_as_a_pre_release_and_promoted_once_its_tests_passed(self):
        """--prerelease: only installs with Beta updates on take it; --promote vX.Y.Z: a full release, and GitHub's
        latest, in one call, with no other check (the tests job ran the tests at that tag)."""
        result = self.release("v1.1.0", "--prerelease")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        [created] = self.created()
        self.assertIn("--prerelease", created["args"])
        self.assertIn("--draft", created["args"], "a draft until its DMG is attached, as any")
        self.assertIn("released v1.1.0 as a pre-release (beta): bin/release.sh --promote v1.1.0 once its tests pass",
                      result.stdout)
        os.remove(self.ran)
        result = self.release("--promote", "v1.1.0", "--dry-run")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("dry run: would make v1.1.0 a full release: gh release edit v1.1.0 --prerelease=false --latest",
                      result.stdout)
        before = len(self.box.mutations())
        result = self.release("--promote", "v1.1.0")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("v1.1.0 is a full release now: every install takes it", result.stdout)
        self.assertEqual([(entry["path"], entry["args"][3:]) for entry in self.box.mutations()[before:]],
                         [("release edit v1.1.0", ["--prerelease=false", "--latest"])])
        self.assertFalse(os.path.exists(self.ran), "no tests run to promote")
        self.assertEqual(self.tags(self.remote), ["v1.0.0", "v1.1.0"], "nothing pushed")

    def test_a_promote_that_fails_is_reported_and_not_tried_again(self):
        self.box.flaky({"match": "release edit", "times": 1, "error": "HTTP 502: Bad Gateway"})
        result = self.release("--promote", "v1.1.0")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("v1.1.0 is still a pre-release; make it a full release by hand: gh release edit v1.1.0 "
                      "--prerelease=false --latest", result.stderr)
        edits = [call for call in self.box.calls() if call["args"][:2] == ["release", "edit"] and "flaky" not in call]
        self.assertEqual(len(edits), 1, "sent once, never again")
        [record] = map(json.loads, self.box.state_file("errors.log").splitlines())
        self.assertEqual((record["source"], record["severity"], record["message"]),
                         ("release", "error", "Release v1.1.0: it is still a pre-release"))
        for args in (("--promote", "1.1"), ("v1.1.0", "--prerelease", "--promote")):
            with self.subTest(args=args):
                self.assertNotEqual(self.release(*args).returncode, 0)

    def test_a_release_gh_does_not_create_is_reported(self):
        """The tag is pushed, the release not made: it says so, with the command, and the Errors panel has it."""
        self.box.flaky({"match": "release create", "times": 1, "error": "HTTP 422: Validation Failed"})
        result = self.release("v1.1.0", "--no-dmg")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("gh release create failed", result.stderr)
        self.assertEqual((self.tags(self.remote), self.created()), (["v1.0.0", "v1.1.0"], []))
        [record] = map(json.loads, self.box.state_file("errors.log").splitlines())
        self.assertEqual((record["source"], record["severity"], record["message"]),
                         ("release", "error", "Release v1.1.0: gh release create failed"))
        self.assertIn("app installs wait for the release", record["fixHint"])

    def test_it_refuses_and_says_why(self):
        def refused(why, version="v1.1.0", *args):
            result = self.release(version, *args)
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertIn(why, result.stderr)
            self.assertFalse(os.path.exists(self.ran), "stopped before the tests")
        for version, why in (("1.1.0", "1.1.0: a release is named like v1.2.0"), ("v1.0.0", "v1.0.0 exists already"),
                             ("v0.9.0", "v0.9.0 is not newer than v1.0.0, the newest release")):
            with self.subTest(version=version):
                refused(why, version)
        with self.subTest("gh not logged in"):              # it could not publish the notes: no tag either
            self.box.hosts(lambda hosts: hosts["github.com"].update(state="logged-out"))
            refused("gh is not logged in to github.com")
            refused("gh is not logged in to github.com", "v1.1.0", "--dry-run")
            self.box.hosts(lambda hosts: hosts["github.com"].update(state="ok"))
        with self.subTest("local changes"):
            with open(os.path.join(self.src, "README.md"), "a") as out:
                out.write("\nlocal edit\n")
            refused("the working tree has changes")
            self.git(self.src, "checkout", "-q", "README.md")
        with self.subTest("not pushed"):
            self.commit("not pushed", self.CHANGES, V100.replace("The start.", "Changed here only."))
            refused("not level with origin/main")
            self.git(self.src, "reset", "-q", "--hard", self.head)
        with self.subTest("no Unreleased section"):
            self.commit("no section", V100, push=True)
            refused('CHANGELOG.md does not start with a "## Unreleased" section')
        with self.subTest("an empty one"):
            self.commit("empty section", "## Unreleased\n\n", V100, push=True)
            refused('the "## Unreleased" section of CHANGELOG.md is empty')
        with self.subTest("the tests fail"):
            self.commit("back", self.CHANGES, V100, push=True)
            result = self.release("v1.1.0", tests="false")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("the tests failed: no release", result.stderr)
        self.assertEqual((self.tags(self.src), self.tags(self.remote), self.created()), (["v1.0.0"], ["v1.0.0"], []))

    def released(self, result):
        """A release that went on, whatever its pictures did: the pictures failed, said so, and left docs/ alone."""
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("the README pictures failed (their log above): the release goes on", result.stdout)
        self.assertIn("v1.1.0", self.tags(self.remote))

    def nothing_released(self, result, why):
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(why, result.stderr)
        self.assertEqual((self.git(self.src, "rev-parse", "HEAD"), self.git(self.src, "status", "--porcelain")),
                         (self.head, ""), "nothing to take back by hand")
        self.assertEqual((self.tags(self.src), self.tags(self.remote), self.created()), (["v1.0.0"], ["v1.0.0"], []))

    def test_main_moved_while_the_tests_ran(self):
        """Another copy pushes to main while the tests run (parallel builds do): no release."""
        self.git(self.installed, "pull", "-q", "--ff-only")
        push = (f"touch {self.ran} && git -C {self.installed} -c user.name=Test -c user.email=test@example.invalid"
                f" -c commit.gpgsign=false commit -q --allow-empty -m 'another build'"
                f" && git -C {self.installed} push -q origin main")
        self.nothing_released(self.release("v1.1.0", tests=push), "origin/main moved while the tests ran")

    def test_main_moved_by_notes_only_the_release_goes_on(self):
        """A DECISIONS.md commit lands while the tests run: the release goes on, its tag on top of that commit."""
        self.git(self.installed, "pull", "-q", "--ff-only")
        push = (f"touch {self.ran} && echo rule >> {self.installed}/DECISIONS.md"
                f" && git -C {self.installed} add DECISIONS.md"
                f" && git -C {self.installed} -c user.name=Test -c user.email=test@example.invalid"
                f" -c commit.gpgsign=false commit -q -m 'a decision'"
                f" && git -C {self.installed} push -q origin main")
        result = self.release("v1.1.0", "--no-dmg", tests=push)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("moved by notes only", result.stdout)
        self.assertEqual(self.git(self.src, "rev-parse", "v1.1.0^"), self.git(self.remote, "rev-parse", "v1.1.0^"))
        self.assertIn("DECISIONS.md", self.git(self.src, "show", "--name-only", "--format=", "v1.1.0^"))

    def test_a_failed_push_takes_the_release_back(self):
        hook = os.path.join(self.remote, "hooks", "pre-receive")
        with open(hook, "w") as out:
            out.write("#!/bin/sh\necho 'no pushes now' >&2\nexit 1\n")
        os.chmod(hook, 0o755)
        self.nothing_released(self.release("v1.1.0"), "the push failed, so nothing is released")


if __name__ == "__main__":
    unittest.main()
