"""install.sh and uninstall.sh in a sandbox HOME, with the fake gh and the fake launchctl."""
import json
import os
import plistlib
import pty
import shutil
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402


def plist(box):
    return os.path.join(box.home, "Library", "LaunchAgents", f"test.pr-watch.{box.id}.plist")


def in_a_terminal(box, command, typed):
    """Runs `command` with a terminal as its stdin (so `[ -t 0 ]` is true) and types `typed` into it."""
    master, slave = pty.openpty()
    try:
        proc = subprocess.Popen(command, cwd=REPO, env=box.env, stdin=slave, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, text=True)
        os.write(master, typed.encode())
        out, err = proc.communicate(timeout=120)
    finally:
        os.close(slave)
        os.close(master)
    return proc.returncode, out, err




class Installer(unittest.TestCase):
    def test_help_lists_every_option(self):
        with Sandbox() as box:
            out = box.run(["./install.sh", "--help"]).stdout
            for option in ("--check", "--dry-run", "--session-list", "--skills", "--jira", "--rules", "--setup"):
                self.assertIn(option, out)

    def test_check_with_the_example_config(self):
        with Sandbox() as box:
            shutil.copy(os.path.join(REPO, "config.example.json"), box.config)
            result = box.run(["./install.sh", "--check"])
            self.assertEqual(result.returncode, 1)
            self.assertIn("config still has example values: me, repos.0, repos.1, repos.2", result.stdout)
            self.assertNotIn("github.example-corp.com", result.stdout, "a made-up host is never offered as a fix")
            self.assertNotIn("read access", result.stdout)

    def test_check_all_good_but_not_loaded(self):
        with Sandbox() as box:
            result = box.run(["./install.sh", "--check"])
            out = result.stdout
            self.assertIn("OK        gh logged in to github.com, scopes repo + read:org", out)
            self.assertIn("OK        gh posts as octo-reviewer on github.com (matches \"me\")", out)
            self.assertIn("OK        write access to github.com/acme/api", out)
            self.assertIn("MISSING   watcher not loaded", out)
            self.assertEqual(result.returncode, 1)

    def test_check_lists_tmux_and_the_claude_login_for_background_reviews(self):
        with Sandbox() as box:
            out = box.run(["./install.sh", "--check"]).stdout
            self.assertIn("OK        tmux 3.5a: reviews run in the background\n", out)
            self.assertIn("OPTIONAL  skill pr-review not installed (reviews in the background need it)\n"
                          "            to enable: ./install.sh --skills (or the Extras step of the setup)\n", out)
            self.assertIn("OK        Claude Code 2.9.0 (Claude Code, fake), logged in\n", out)
            out = box.run(["./install.sh", "--check"], env={"FAKE_CLAUDE": "logged-out"}).stdout
            self.assertIn("MISSING   Claude Code 2.9.0 (Claude Code, fake) is not logged in (automatic reviews)\n"
                          "            fix: claude auth login\n", out)
            out = box.run(["./install.sh", "--check"], env={"FAKE_CLAUDE": "slow-login",   # a busy Mac: not logged out
                                                            "PR_WATCH_LOGIN_SECONDS": "0.5"}).stdout
            self.assertIn("SKIPPED   Claude Code 2.9.0 (Claude Code, fake) did not answer its login check in 0.5 s "
                          "(automatic reviews)\n", out)
            self.assertNotIn("claude auth login", out)
            out = box.run(["./install.sh", "--check"], env={"PR_WATCH_TMUX": os.path.join(box.home, "no-tmux")}).stdout
            self.assertIn("OPTIONAL  tmux (automatic reviews run in the background, in a session you can open)\n"
                          "            to enable: brew install tmux\n", out)

    def test_check_skips_repos_when_gh_is_not_logged_in(self):
        with Sandbox() as box:
            box.hosts(lambda h: h["github.com"].update(state="logged-out"))
            out = box.run(["./install.sh", "--check"]).stdout
            self.assertIn("MISSING   gh login for github.com", out)
            self.assertIn("fix: gh auth login --hostname github.com", out)
            self.assertIn("SKIPPED   github.com/acme/api: not checked, gh is not logged in to github.com", out)
            self.assertNotIn("read access", out)

    def test_check_wrong_login(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(me="someone-else"))
            out = box.run(["./install.sh", "--check"]).stdout
            self.assertIn("MISSING   gh is logged in as octo-reviewer on github.com, not someone-else", out)

    def test_dry_run_changes_nothing(self):
        with Sandbox() as box:
            hook_dir = os.path.join(box.home, "code", "api")
            os.makedirs(os.path.join(hook_dir, ".git"))
            result = box.run(["./install.sh", "--dry-run", "--session-list"])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("Dry run: nothing was changed.", result.stdout)
            self.assertIn("would run: /usr/bin/python3 " + REPO + "/bin/prwatch.py set-session-list true", result.stdout)
            self.assertIn(f"session hook: would add ({box.home}/.claude/settings.json)", result.stdout)
            self.assertFalse(os.path.exists(os.path.join(box.home, ".claude", "settings.json")))
            with open(box.config) as source:
                self.assertNotIn("session_list", json.load(source), "a dry run saves nothing")
            self.assertIn(f'would run: bin/build-app.sh --link "{box.home}/Desktop/Test PR watch.app"', result.stdout)
            self.assertFalse(os.path.exists(plist(box)))
            self.assertFalse(os.path.exists(os.path.join(hook_dir, ".claude")))
            self.assertEqual([args for args in box.launchctl() if args[0] != "print"], [])
            self.assertEqual(box.mutations(), [])

    def test_real_install_shows_it_working(self):
        with Sandbox() as box:
            hook_dir = os.path.join(box.home, "code", "api")              # a clone of a watched repo
            box.git(box.home, "init", "-q", hook_dir)
            before = sorted(os.path.relpath(os.path.join(top, name), hook_dir)
                            for top, dirs, files in os.walk(hook_dir) if "/.git" not in top + "/" for name in files)
            result = box.run(["./install.sh", "--session-list", "--skills"], timeout=180,
                             env={"CARGO": os.path.join(TESTS, "fake-gh", "fake-cargo")})   # the sandbox's HOME has no cargo
            out = result.stdout
            self.assertEqual(result.returncode, 0, out + result.stderr)
            self.assertIn("first check OK: 2 repos, 8 open PRs", out)
            self.assertIn("test notification sent (terminal-notifier)", out)
            self.assertIn(f"session hook: added ({box.home}/.claude/settings.json)", out)
            self.assertNotIn("settings.local.json", out)
            after = sorted(os.path.relpath(os.path.join(top, name), hook_dir)
                           for top, dirs, files in os.walk(hook_dir) if "/.git" not in top + "/" for name in files)
            self.assertEqual((after, os.listdir(hook_dir)), (before, [".git"]), "nothing is written in the repo")
            with open(os.path.join(box.home, ".claude", "settings.json")) as source:
                starts = json.load(source)["hooks"]["SessionStart"]
            self.assertEqual(len(starts), 1)
            self.assertIn(REPO + "/bin/session-start.sh", starts[0]["hooks"][0]["command"])
            with open(box.config) as source:
                self.assertIs(json.load(source)["session_list"], True)
            self.assertTrue(os.path.exists(plist(box)))
            self.assertIn(["bootstrap", f"gui/{os.getuid()}", plist(box)], box.launchctl())
            for skill in ("pr-review", "check-reference"):                # a copy you may edit, not the repo's
                self.assertEqual(os.path.realpath(os.path.join(box.home, ".claude", "skills", skill)),
                                 os.path.realpath(os.path.join(box.state, "skills", skill)), skill)
            self.assertIn("• skill pr-review installed", out)
            linked = box.run([os.path.join(box.home, ".claude", "skills", "check-reference", "refs.sh"), "status"])
            self.assertEqual((linked.returncode, linked.stdout), (0, "no reference repos (Settings → Reference repos, "
                                                                     "or reference_repos in config.json)\n"), linked.stderr)
            self.assertFalse(os.path.lexists(os.path.join(box.home, ".claude", "skills", "open-channel")),
                             "open-channel no longer comes with pr-watch: a fresh install has none")
            self.assertFalse(os.path.exists(os.path.join(box.state, "skills", "open-channel")))
            app = os.path.join(box.home, "Desktop", "Test PR watch.app")   # the native app, on this checkout
            with open(os.path.join(app, "Contents", "Info.plist"), "rb") as source:
                info = plistlib.load(source)
            self.assertEqual((info["CFBundleName"], info["PRWatchHome"], info["PRWatchConfig"]),
                             ("Test PR watch", REPO, box.config))
            self.assertTrue(os.access(os.path.join(app, "Contents", "MacOS", "PR Watch"), os.X_OK))
            self.assertEqual(os.listdir(box.tmp), [], "install.sh leaves no temp files")
            self.assertEqual(box.unhandled(), [])

    def test_the_watcher_starts_every_10_s_and_an_install_checks_at_once(self):
        """The LaunchAgent starts the watcher every 10 s, and a start checks only check_interval after the end of the
        last check (test_watcher.Schedule); install.sh asks for its first check as Check now does, so a second install
        a moment after the first still shows it working."""
        with Sandbox() as box:
            first = box.run(["./install.sh", "--no-app"])
            self.assertIn("first check OK: 2 repos, 8 open PRs", first.stdout, first.stdout + first.stderr)
            with open(plist(box), "rb") as source:
                job = plistlib.load(source)
            self.assertEqual((job["StartInterval"], job["RunAtLoad"], job["EnvironmentVariables"]["PR_WATCH_TICK"]),
                             (10, True, "1"))
            self.assertEqual(job["EnvironmentVariables"]["PYTHONDONTWRITEBYTECODE"], "1", "no __pycache__ in an app")
            self.assertTrue(box.wait_for(lambda: box.state_file(".pr-watchd.done")), "it ended a moment ago")
            again = box.run(["./install.sh", "--no-app"])
            self.assertIn("first check OK: 2 repos, 8 open PRs", again.stdout, again.stdout + again.stderr)
            self.assertFalse(os.path.exists(os.path.join(box.state, ".pr-watchd.check-now")), "taken by that check")

    def test_a_desktop_app_that_does_not_build_does_not_stop_the_install(self):
        with Sandbox() as box:
            result = box.run(["./install.sh", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1", "FAKE_SWIFTC_FAIL": "1"})
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("WARNING: Desktop app not built; the dashboard opens with: /usr/bin/python3 dashboard/server.py "
                          "--open", result.stdout)
            self.assertIn("error: fake compile error", result.stdout)
            self.assertFalse(os.path.exists(os.path.join(box.home, "Desktop", "Test PR watch.app")))
            self.assertTrue(os.path.exists(plist(box)), "the watcher is installed")

    def test_wrong_login_stops_before_loading(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(me="someone-else"))
            result = box.run(["./install.sh", "--no-app"])
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("gh is logged in as octo-reviewer on github.com, not someone-else", result.stderr)
            self.assertFalse(os.path.exists(plist(box)))

    def test_unreadable_repo_stops_before_loading(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"].append({"repo": "acme/nope"}))
            result = box.run(["./install.sh", "--no-app"])
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("NOT readable: github.com/acme/nope", result.stderr)
            self.assertFalse(os.path.exists(plist(box)))

    def test_a_late_hook_failure_still_runs_the_first_check(self):
        with Sandbox() as box:
            os.makedirs(os.path.join(box.home, ".claude"))
            with open(os.path.join(box.home, ".claude", "settings.json"), "w") as out:
                out.write("{not json")                                 # yours: left as it is
            result = box.run(["./install.sh", "--no-app", "--session-list"], timeout=180)
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertIn("first check OK", result.stdout)
            self.assertIn("test notification sent", result.stdout)
            self.assertIn("installed and running, but the session hook in ~/.claude/settings.json was not changed",
                          result.stderr)
            self.assertIn("session hook: failed: ", result.stdout)
            with open(os.path.join(box.home, ".claude", "settings.json")) as source:
                self.assertEqual(source.read(), "{not json")
            self.assertTrue(os.path.exists(plist(box)))

    def test_install_moves_a_pause_from_before_to_manual(self):
        """Pause is gone: a pause an older version left is Manual after Install (check_interval 0, Manual's plist, no
        first check to wait for), and the install says so once."""
        with Sandbox() as box:
            with open(os.path.join(box.state, ".pr-watchd.paused"), "w") as out:
                json.dump({"since": "2030-01-01T10:00:00Z", "until": None}, out)
            result = box.run(["./install.sh", "--no-app"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("Pause is now Manual: press Check now, or pick 1m between checks to check by itself again\n",
                          result.stdout)
            self.assertIn("manual checking: no check until you press Check now", result.stdout)
            self.assertNotIn("waiting for the first check", result.stdout)
            with open(plist(box), "rb") as source:
                self.assertFalse(plistlib.load(source)["RunAtLoad"])
            with open(box.config) as source:
                self.assertEqual(json.load(source)["check_interval"], 0)
            self.assertEqual(box.state_file(".pr-watchd.paused"), "")

    def test_manual_install_loads_the_watcher_with_no_schedule_and_no_first_check(self):
        """check_interval 0: the LaunchAgent has no RunAtLoad, and its StartInterval (5 min) starts only look for
        updates, so nothing checks PRs until Check now (pr-watch-ctl.sh run), which still starts one. The test
        notification still comes: it reads nothing from GitHub."""
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(check_interval=0))
            result = box.run(["./install.sh", "--no-app"])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("manual checking: no check until you press Check now", result.stdout)
            self.assertNotIn("waiting for the first check", result.stdout)
            self.assertIn("test notification sent (terminal-notifier)", result.stdout)
            self.assertEqual(len(box.notifications()), 1)
            with open(plist(box), "rb") as source:
                job = plistlib.load(source)
            self.assertEqual((job["StartInterval"], job["RunAtLoad"]), (300, False))
            self.assertIn(["bootstrap", f"gui/{os.getuid()}", plist(box)], box.launchctl())
            self.assertEqual(box.jobs(), [], "loaded, and no check started")
            status = box.run(["bin/pr-watch-ctl.sh", "status"]).stdout
            self.assertIn("Watcher: on, manual (checks only when you press Check now", status)
            self.assertNotIn("updates still run", status, "update_check_interval 0: no update look by itself either")
            self.assertNotEqual(box.run(["bin/pr-watch-ctl.sh", "pause"]).returncode, 0, "Pause is gone")
            self.assertEqual(box.run(["bin/pr-watch-ctl.sh", "run"]).stdout.strip(), "Check started")
            self.assertEqual(len(box.jobs()), 1, "Check now runs one check")

    def test_install_and_the_dashboard_write_the_same_plist(self):
        """install.sh and prwatch.render_plist (Settings, the presets, an update) give the same file, with a schedule
        and without one: an update does not reload the watcher for nothing."""
        render = "import sys; sys.path.insert(0, 'bin'); import prwatch; print(prwatch.render_plist(prwatch.load()), end='')"
        for every in (60, 0):
            with self.subTest(check_interval=every), Sandbox() as box:
                box.edit_config(lambda c: c.update(check_interval=every))
                box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
                with open(plist(box)) as source:
                    self.assertEqual(source.read(), box.run(["/usr/bin/python3", "-c", render]).stdout)

    def test_a_watcher_whose_scripts_are_gone_says_so_once(self):
        """Item: the app dragged to the Trash without Uninstall. The job's start finds its scripts gone and says so once
        in Errors (report()'s own key and id) instead of failing every 10 s; back in place, the watcher runs, marks it
        recovered, and a second time they go makes the same record count up."""
        with Sandbox() as box:
            box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            with open(plist(box), "rb") as source:
                job = plistlib.load(source)
            gone = os.path.join(box.home, "gone", "bin", "pr-watchd.py")
            start = job["ProgramArguments"][:-1]
            prwatch = ["/usr/bin/python3", "-c", "import sys, json, hashlib; sys.path.insert(0, 'bin'); import prwatch; " + "{}"]

            def records(then=""):
                code = (then + "; " if then else "") + f"print(json.dumps(prwatch.read_errors({box.state!r})))"
                return json.loads(box.run(prwatch[:2] + [prwatch[2].format(code)]).stdout)

            for _ in range(3):
                self.assertEqual(box.run(start + [gone]).returncode, 0)
            [record] = records()
            key = box.run(prwatch[:2] + [prwatch[2].format("k = prwatch.error_key('watcher', prwatch.SCRIPTS_GONE); "
                                                           "print(k, hashlib.sha1(k.encode()).hexdigest()[:12])")]).stdout
            self.assertEqual(f"{record['key']} {record['id']}\n", key, "report() finds it")
            self.assertEqual((record["severity"], record["count"], record["detail"]), ("critical", 1, "Not found: " + gone))
            self.assertIn("its scripts are gone", record["message"])
            self.assertIn("Uninstall PR Watch…", record["fixHint"])
            back = os.path.join(box.home, "back.py")
            with open(back, "w") as out:
                out.write("print('ran')\n")
            self.assertEqual(box.run(start + [back]).stdout, "ran\n", "back: it runs them")
            [record] = records(f"prwatch.scripts_back({box.state!r})")   # what pr-watchd.py does at each start
            self.assertTrue(record["recoveredAt"])
            self.assertFalse(os.path.exists(os.path.join(box.state, ".scripts-gone")))
            box.run(start + [gone])                           # gone a second time: said again, one record
            [record] = records(f"prwatch.scripts_back({box.state!r})")
            self.assertEqual(record["count"], 2)

    def test_uninstall(self):
        with Sandbox() as box:
            settings = os.path.join(box.home, ".claude", "settings.json")
            os.makedirs(os.path.dirname(settings))
            with open(settings, "w") as out:
                json.dump({"model": "yours"}, out)
            box.run(["./install.sh", "--no-wait", "--session-list", "--skills"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            with open(settings) as source:
                self.assertIn("hooks", json.load(source))
            links = os.path.join(box.home, ".claude", "skills")
            self.assertEqual(os.readlink(os.path.join(links, "pr-review")), os.path.join(box.state, "skills", "pr-review"))
            self.assertFalse(os.path.lexists(os.path.join(links, "open-channel")), "no longer installed")
            os.remove(os.path.join(links, "simple-message"))                # an older install's link into the repo
            os.symlink(os.path.join(REPO, "skills", "simple-message"), os.path.join(links, "simple-message"))
            os.makedirs(os.path.join(links, "mine"))                        # a skill of your own
            dry = box.run(["./uninstall.sh", "--dry-run"]).stdout
            self.assertIn("Dry run: nothing was removed.", dry)
            self.assertIn("session hook: would remove", dry)
            self.assertNotIn("Removed the LaunchAgent", dry)
            self.assertTrue(os.path.exists(plist(box)))
            real = box.run(["./uninstall.sh"]).stdout
            self.assertIn("Removed the LaunchAgent, the Desktop app, the skill links and the session hook", real)
            self.assertEqual(os.listdir(links), ["mine"], "pr-watch's skill links go, yours stays")
            self.assertTrue(os.path.isdir(os.path.join(box.state, "skills", "pr-review")), "the copies stay, with "
                            "your edits, for a reinstall (--purge takes the state folder)")
            self.assertFalse(os.path.exists(plist(box)))
            with open(settings) as source:
                self.assertEqual(json.load(source), {"model": "yours"}, "only pr-watch's hook goes")

    def test_uninstall_with_a_config_that_does_not_parse_stops_everything(self):
        """From the error audit: one typo in config.json and uninstall stopped at its first read, before it stopped
        anything. It goes on with the version before the last save (its label and state folder)."""
        with Sandbox() as box:
            box.run(["./install.sh", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            self.assertTrue(os.path.exists(plist(box)))
            good = box.read("config.json")
            with open(box.config + ".bak", "w") as out:
                out.write(good)
            with open(box.config, "w") as out:
                out.write(good.replace('"repos"', '"repos",', 1))
            done = box.run(["./uninstall.sh"])
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertNotIn("Traceback", done.stdout + done.stderr)
            self.assertNotIn("failed", done.stdout)
            self.assertIn("Removed the LaunchAgent", done.stdout)
            self.assertFalse(os.path.exists(plist(box)))

    def test_uninstall_posts_nothing_and_asks_nothing_about_holds(self):
        """The Stale-main guard left pr-watch: no holds to list or release; its old flags are refused."""
        with Sandbox() as box:
            box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            self.assertEqual(box.run(["./uninstall.sh", "--release-holds"]).returncode, 2, "an unknown option")
            code, out, err = in_a_terminal(box, ["./uninstall.sh"], "")
            self.assertEqual(code, 0, out + err)
            self.assertNotIn("Release them now?", out)
            self.assertNotIn("Stale-main guard", out)
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [])
            self.assertFalse(os.path.exists(plist(box)))

    def test_first_run_in_a_terminal_asks_three_questions(self):
        with Sandbox(config=False) as box:
            result = box.run(["/usr/bin/python3", "bin/setup.py", "init"], stdin="\n\nacme/api, acme/web\n")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            with open(box.config) as saved:
                config = json.load(saved)
            self.assertEqual((config["github_host"], config["me"]), ("github.com", "octo-reviewer"))
            self.assertEqual(config["repos"], [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}],
                             "no fourth question: no guard switch")
            self.assertNotIn("Stale-main guard", result.stdout)
            self.assertEqual(box.mutations(), [])

    def test_a_new_install_keeps_its_settings_and_state_in_the_home_folder_and_a_purge_removes_it(self):
        """No PR_WATCH_CONFIG: the setup's first save, the plist's logs and the state are all in ~/.pr-watch (core/home.py),
        the plist names no config, and no Application Support folder is made; uninstall --purge removes the folder."""
        with Sandbox(config=False) as box:
            own = {"PR_WATCH_CONFIG": "", "FAKE_LAUNCHCTL_NO_RUN": "1"}
            home = os.path.join(box.home, ".pr-watch")
            made = box.run(["/usr/bin/python3", "bin/setup.py", "init"], stdin="\n\nacme/api, acme/web\n", env=own)
            self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
            with open(os.path.join(home, "config.json")) as saved:
                config = json.load(saved)
            self.assertNotIn("state_dir", config)
            done = box.run(["./install.sh", "--no-app", "--no-wait"], env=own)
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            job = os.path.join(box.home, "Library", "LaunchAgents", config.get("label", "local.pr-watch") + ".plist")
            with open(job, "rb") as source:
                text = source.read().decode()
            self.assertNotIn("PR_WATCH_CONFIG", text)
            self.assertIn(f"<string>{home}/pr-watchd.out</string>", text)
            self.assertTrue(os.path.isdir(home))
            self.assertFalse(os.path.exists(os.path.join(box.home, "Library", "Application Support", "PR Watch")))
            gone = box.run(["./uninstall.sh", "--purge"], env=own)
            self.assertEqual(gone.returncode, 0, gone.stdout + gone.stderr)
            self.assertFalse(os.path.exists(home), "the settings and the state are removed together")

    def test_ctl_has_no_guard_left(self):
        with Sandbox() as box:
            result = box.run(["bin/pr-watch-ctl.sh", "nonsense"])
            self.assertEqual(result.returncode, 2)
            self.assertNotIn("blocker", result.stdout)
            self.assertEqual(box.run(["bin/pr-watch-ctl.sh", "blocker-off"]).returncode, 2, "not a command any more")
            self.assertFalse(os.path.exists(os.path.join(box.state, ".pr-watchd.no-block")))
            status = box.run(["bin/pr-watch-ctl.sh", "status"]).stdout
            self.assertNotIn("guard", status.lower())

    def test_ctl_has_no_push_fixes_left(self):
        """The old command wrote nothing for one release, then went: an unknown command now."""
        with Sandbox() as box:
            result = box.run(["bin/pr-watch-ctl.sh", "push-fixes", "api", "199"])
            self.assertEqual(result.returncode, 2, "not a command any more")
            self.assertIn("post-replies", result.stdout, "the usage")
            self.assertNotIn("push-fixes", result.stdout)
            self.assertFalse(os.path.exists(os.path.join(box.state, "fixpush.json")))
            self.assertEqual(box.mutations(), [])

    def test_the_fake_launchctl_refuses_a_job_that_would_run_the_real_gh(self):
        with Sandbox() as box:
            box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            with open(plist(box)) as source:
                text = source.read()
            fake_first = os.path.join(REPO, "tests", "fake-gh") + ":"
            self.assertIn("<string>" + fake_first, text)
            real = text.replace("<string>" + fake_first, "<string>/opt/homebrew/bin:/usr/local/bin:")
            other = os.path.join(box.home, "other.plist")
            with open(other, "w") as out:
                out.write(real.replace(f"test.pr-watch.{box.id}", f"test.other.{box.id}"))
            result = box.run([os.path.join(REPO, "tests", "fake-gh", "launchctl"), "bootstrap", f"gui/{os.getuid()}", other])
            self.assertEqual(result.returncode, 78, result.stderr)
            self.assertIn("not the fake gh", result.stderr)

    def test_the_skills_read_the_checks_the_approval_does_not_wait_for(self):
        with Sandbox() as box:
            helper = os.path.join(REPO, "skills", "pr-review", "config.sh")

            def said():
                result = box.run([helper, "approval_skip_checks"])
                return result.returncode, result.stdout
            self.assertEqual(said(), (0, ""), "empty: wait for every check")
            box.edit_config(lambda c: c.update(approval_skip_checks=["Deploy", "Lint"]))
            self.assertEqual(said(), (0, "Deploy\nLint\n"), "one per line")

    def test_jira_site_comes_from_the_config(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(jira_site="https://acme.atlassian.net"))
            os.makedirs(os.path.join(box.home, ".config", "jira"))
            path = os.path.join(box.home, ".config", "jira", "credentials")
            with open(path, "w") as out:
                out.write("JIRA_EMAIL=me@example.com\nJIRA_TOKEN=x\n")
            os.chmod(path, 0o600)
            out = box.run(["./install.sh", "--check"]).stdout
            self.assertIn("OK        Jira: https://acme.atlassian.net with a token", out)


if __name__ == "__main__":
    unittest.main()
