"""The two optional Extras (ticket-workflow and the ticket board) and "How it works" on every skill: the shipped
skill is neutral and its steps open with a gist; an install and an update treat ticket-workflow as optional and keep
the team's TEAM.md; the board is a plugin the Extras install only when asked, never twice, never over a developer's
link."""
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402


class Shipped(unittest.TestCase):
    def test_the_shipped_ticket_workflow_has_no_company_string(self):
        done = subprocess.run([os.path.join(TESTS, "strings.sh")], capture_output=True, text=True)
        hits = [line for line in done.stdout.splitlines() if "/ticket-workflow/" in line]
        self.assertEqual(hits, [])
        self.assertTrue(os.path.isfile(os.path.join(REPO, "skills", "ticket-workflow", "SKILL.md")))
        self.assertFalse(os.path.exists(os.path.join(REPO, "skills", "ticket-workflow", "TEAM.md")), "yours: never shipped")
        self.assertFalse(os.path.exists(os.path.join(REPO, "skills", "ticket-workflow", "DEV-ENVIRONMENT.md")))

    def test_the_skill_reads_team_md_and_keeps_the_boards_table(self):
        with open(os.path.join(REPO, "skills", "ticket-workflow", "SKILL.md")) as source:
            text = source.read()
        self.assertIn("## Your team (TEAM.md)", text)
        self.assertIn("### What the ticket board reads", text)
        with open(os.path.join(REPO, "skills", "ticket-workflow", "TEAM.example.md")) as source:
            example = source.read()
        for heading in ("Jira site and projects", "Teams", "Repos and services", "People and roles", "Dev environment"):
            self.assertIn(f"## {heading}\n", example)

    def test_every_shipped_skill_step_opens_with_a_gist(self):
        files = glob.glob(os.path.join(REPO, "skills", "*", "SKILL.md")) \
            + glob.glob(os.path.join(REPO, "plugins", "ticketboard", "ticketboard", "README.md"))
        self.assertGreater(len(files), 8)
        self.assertTrue(any(path.endswith("README.md") for path in files), "the board's README has numbered steps too")
        bare = []
        for path in files:
            with open(path) as source:
                lines, fenced = source.read().splitlines(), False
            for at, line in enumerate(lines):
                fenced ^= line.startswith("```")
                if fenced or not re.match(r"## \d+\. ", line):
                    continue
                gist = next((l for l in lines[at + 1:] if l.strip()), "")
                if not gist or gist.startswith(("#", "|", "-", "```", ">")):
                    bare.append(f"{os.path.relpath(path, REPO)}: {line}")
        self.assertEqual(bare, [])


class SkillSync(unittest.TestCase):
    """bin/skillsync.py with a stand-in release and a temporary HOME: ticket-workflow is optional."""

    def setUp(self):
        import skillsync
        self.sync = skillsync
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        self.home, self.release = os.path.join(self.root, "home"), os.path.join(self.root, "release")
        self.config = {"state_dir": os.path.join(self.root, "state")}
        for patch in (mock.patch.dict(os.environ, HOME=self.home), mock.patch.object(prwatch, "REPO_DIR", self.release),
                      mock.patch.object(prwatch, "report", lambda *a, **k: None)):
            patch.start()
            self.addCleanup(patch.stop)
        self.put(self.release, "skills/a/SKILL.md", "a\n")
        self.put(self.release, "skills/ticket-workflow/SKILL.md", "one\ntwo\nthree\nfour\nfive\nsix\nseven\n")
        self.put(self.release, "skills/ticket-workflow/TEAM.example.md", "# Your team\n")
        self.link = os.path.join(self.home, ".claude", "skills", "ticket-workflow")
        self.copy = os.path.join(self.config["state_dir"], "skills", "ticket-workflow")

    def put(self, folder, rel, text):
        path = os.path.join(folder, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text)

    def read(self, folder, rel):
        with open(os.path.join(folder, rel)) as source:
            return source.read()

    def test_an_install_skips_ticket_workflow_unless_asked(self):
        steps = self.sync.install(self.config)
        self.assertFalse(os.path.lexists(self.link), steps)
        self.assertFalse(any("ticket-workflow" in step for step in steps), steps)
        steps = self.sync.install(self.config, extras=("ticket-workflow",))
        self.assertTrue(os.path.islink(self.link))
        self.assertIn("skill ticket-workflow installed", steps)

    def test_an_update_never_adopts_your_own_ticket_workflow_folder(self):
        self.sync.install(self.config)
        self.put(self.home, ".claude/skills/ticket-workflow/SKILL.md", "mine\n")
        steps = self.sync.update(self.config, added={"ticket-workflow"})
        self.assertFalse(os.path.islink(self.link), steps)
        self.assertEqual(self.read(self.link, "SKILL.md"), "mine\n")
        self.assertFalse(os.path.exists(os.path.join(self.home, ".claude", "skill-backups")), "nothing moved aside")

    def test_an_update_does_not_install_ticket_workflow_you_never_asked_for(self):
        self.sync.install(self.config)
        self.sync.update(self.config, added={"ticket-workflow"})
        self.assertFalse(os.path.lexists(self.link))

    def test_an_installed_ticket_workflow_is_synced_by_an_update(self):
        self.sync.install(self.config, extras=("ticket-workflow",))
        self.put(self.release, "skills/ticket-workflow/SKILL.md", "ONE\ntwo\nthree\nfour\nfive\nsix\nseven\n")
        self.sync.update(self.config)
        self.assertTrue(self.read(self.copy, "SKILL.md").startswith("ONE\n"))

    def test_install_over_your_own_folder_carries_team_md_and_it_survives_an_update(self):
        self.put(self.home, ".claude/skills/ticket-workflow/SKILL.md", "mine\n")
        self.put(self.home, ".claude/skills/ticket-workflow/TEAM.md", "# my team\n")
        self.put(self.home, ".claude/skills/ticket-workflow/DEV-ENVIRONMENT.md", "dev\n")
        steps = self.sync.install(self.config, extras=("ticket-workflow",))
        self.assertTrue(os.path.islink(self.link), steps)
        self.assertEqual(self.read(self.copy, "SKILL.md").splitlines()[0], "one", "the release's text is the skill")
        self.assertEqual(self.read(self.copy, "TEAM.md"), "# my team\n")
        self.assertEqual(self.read(self.copy, "DEV-ENVIRONMENT.md"), "dev\n")
        backup = glob.glob(os.path.join(self.home, ".claude", "skill-backups", "ticket-workflow-*"))
        self.assertEqual(len(backup), 1, "the folder is kept whole next to it")
        self.assertEqual(self.read(backup[0], "SKILL.md"), "mine\n")
        self.put(self.release, "skills/ticket-workflow/SKILL.md", "ONE\ntwo\nthree\nfour\nfive\nsix\nseven\n")
        self.sync.update(self.config)
        self.assertEqual(self.read(self.copy, "TEAM.md"), "# my team\n")
        self.assertTrue(self.read(self.copy, "SKILL.md").startswith("ONE\n"))


class Board(unittest.TestCase):
    """bin/skills/ticketboard.py: the ticket board is a Claude Code plugin from the marketplace in the repo's root. A fake
    `claude` records its arguments; the real one is never run."""

    def setUp(self):
        from skills import ticketboard
        self.board = ticketboard
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        self.home = os.path.join(self.root, "home")
        os.makedirs(os.path.join(self.home, ".claude", "skills"))
        self.log = os.path.join(self.root, "claude.log")
        fake = os.path.join(self.root, "claude")
        with open(fake, "w") as out:
            out.write(f'#!/bin/sh\necho "$@" >> {self.log}\n')
        os.chmod(fake, 0o755)
        for patch in (mock.patch.dict(os.environ, HOME=self.home, PR_WATCH_CLAUDE=fake),):
            patch.start()
            self.addCleanup(patch.stop)

    def calls(self):
        try:
            with open(self.log) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def installed(self, plugins):
        os.makedirs(os.path.join(self.home, ".claude", "plugins"), exist_ok=True)
        with open(os.path.join(self.home, ".claude", "plugins", "installed_plugins.json"), "w") as out:
            json.dump({"version": 2, "plugins": plugins}, out)

    def test_the_marketplace_lists_the_board_at_its_path(self):
        with open(os.path.join(REPO, ".claude-plugin", "marketplace.json")) as source:
            market = json.load(source)
        self.assertEqual(market["name"], "pr-watch")
        [plugin] = market["plugins"]
        self.assertEqual((plugin["name"], plugin["source"]), ("ticketboard", "./plugins/ticketboard/ticketboard"))
        self.assertTrue(os.path.isfile(os.path.join(REPO, plugin["source"], ".claude-plugin", "plugin.json")))

    def test_the_state_is_off_on_or_linked(self):
        self.assertEqual(self.board.state(self.home), "off")
        self.installed({"ticketboard@pr-watch": [{"scope": "user"}]})
        self.assertEqual(self.board.state(self.home), "on")
        os.symlink(self.root, os.path.join(self.home, ".claude", "skills", "ticketboard"))
        self.assertEqual(self.board.state(self.home), "linked")

    def test_install_adds_the_marketplace_then_the_plugin_for_the_user(self):
        steps = self.board.install(REPO)
        self.assertEqual(self.calls(), [f"plugin marketplace add {REPO}",
                                        "plugin install ticketboard@pr-watch --scope user"])
        self.assertEqual(steps, ["ticket board: installed as a Claude Code plugin"])

    def test_off_uninstalls_it(self):
        self.installed({"ticketboard@pr-watch": [{"scope": "user"}]})
        steps = self.board.remove()
        self.assertEqual(self.calls(), ["plugin uninstall ticketboard@pr-watch --scope user"])
        self.assertEqual(steps, ["ticket board: removed"])

    def test_a_linked_board_installs_nothing(self):
        os.symlink(self.root, os.path.join(self.home, ".claude", "skills", "ticketboard"))
        self.assertEqual(self.board.install(REPO), ["ticket board: linked from your copy"])
        self.assertEqual(self.board.remove(), ["ticket board: linked from your copy"])
        self.assertEqual(self.calls(), [])

    def test_an_installed_board_is_not_installed_again(self):
        self.installed({"ticketboard@pr-watch": [{"scope": "user"}]})
        self.assertEqual(self.board.install(REPO), ["ticket board: already installed"])
        self.assertEqual(self.calls(), [])

    def test_no_claude_says_so(self):
        with mock.patch.dict(os.environ, PR_WATCH_CLAUDE="/nowhere/claude"):
            self.assertEqual(self.board.install(REPO), ["ticket board: not installed, Claude Code was not found"])


class SetupState(unittest.TestCase):
    """bin/setup.py: what the Extras step shows and what ./install.sh --check lists."""

    def setUp(self):
        import extras
        import setup
        self.extras, self.setup = extras, setup
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        self.home = os.path.join(self.root, "home")
        os.makedirs(os.path.join(self.home, ".claude", "skills"))
        config = {"state_dir": os.path.join(self.root, "state"), "label": "x", "me": "me"}
        for patch in (mock.patch.dict(os.environ, HOME=self.home),
                      mock.patch.object(prwatch, "settings_or_defaults", lambda: config)):
            patch.start()
            self.addCleanup(patch.stop)

    def test_the_review_skills_list_leaves_ticket_workflow_out(self):
        self.assertNotIn("ticket-workflow", self.setup.skills_state())
        self.assertIn("pr-review", self.setup.skills_state())

    def test_extras_state_says_what_is_installed(self):
        self.assertEqual(self.extras.state(), {"ticketWorkflow": False, "ticketBoard": "off"})
        os.symlink(self.root, os.path.join(self.home, ".claude", "skills", "ticket-workflow"))
        os.symlink(self.root, os.path.join(self.home, ".claude", "skills", "ticketboard"))
        import skillsync
        with mock.patch.object(skillsync, "state", lambda config, name, sources=(): "copy"):
            self.assertEqual(self.extras.state(), {"ticketWorkflow": True, "ticketBoard": "linked"})

    def test_the_checks_list_both_extras_as_optional_never_missing(self):
        items = {i["key"]: i for i in self.setup.optional_checks({}, False)}
        for key in ("skill:ticket-workflow", "ticketboard"):
            self.assertEqual(items[key]["group"], "optional", key)
            self.assertEqual(items[key]["state"], "optional", key)
            self.assertIn("not installed (optional)", items[key]["text"], key)


class InstallSh(unittest.TestCase):
    def test_help_lists_the_extras_flags(self):
        done = subprocess.run([os.path.join(REPO, "install.sh"), "--help"], capture_output=True, text=True)
        for flag in ("--ticket-workflow", "--ticket-board", "--no-ticket-board"):
            self.assertIn(flag, done.stdout)

    def test_the_app_ships_the_marketplace_and_the_board_but_not_its_notes(self):
        with open(os.path.join(REPO, "bin", "build-app.sh")) as source:
            text = source.read()
        self.assertIn(".claude-plugin", text)
        self.assertIn("plugins/ticketboard/ticketboard", text)
        self.assertNotIn("plugins/ticketboard/WORK.md", text)


class BuildAppZip(unittest.TestCase):
    """bin/build-app.sh: the release zip the updater unpacks must hold no AppleDouble `._` entries."""

    @unittest.skipUnless(shutil.which("ditto") and shutil.which("xattr"), "needs macOS ditto and xattr")
    def test_the_zip_has_no_dot_underscore_entries(self):
        with open(os.path.join(REPO, "bin", "build-app.sh")) as source:
            line = next(l for l in source if l.lstrip().startswith("ditto -c -k"))
        with tempfile.TemporaryDirectory() as tmp:
            app = os.path.join(tmp, "PR Watch.app", "Contents", "MacOS")
            os.makedirs(app)
            binary = os.path.join(app, "PR Watch")
            with open(binary, "w") as out:
                out.write("x")
            subprocess.run(["xattr", "-w", "com.apple.test", "1", binary], check=True)
            zip_path = os.path.join(tmp, "out.zip")
            command = line.strip().replace('"$OUT/$NAME.app"', '"$APP"').replace('"$ZIP"', '"$ZIP_PATH"')
            subprocess.run(["bash", "-c", command], check=True,
                           env={**os.environ, "APP": os.path.join(tmp, "PR Watch.app"), "ZIP_PATH": zip_path})
            with zipfile.ZipFile(zip_path) as archive:
                names = archive.namelist()
            self.assertIn("PR Watch.app/Contents/MacOS/PR Watch", names)
            self.assertEqual([n for n in names if "/._" in n or n.startswith("._")], [])


class InstallFlags(unittest.TestCase):
    """bin/extras.py flags(): what the setup page's answers become on install.sh's command line."""

    def flags(self, options, board="off"):
        import extras
        return extras.flags(options, board)

    def test_the_review_skills_alone(self):
        self.assertEqual(self.flags({"skills": True}), ["--skills"])
        self.assertEqual(self.flags({}), [])

    def test_the_skill_alone(self):
        self.assertEqual(self.flags({"ticketWorkflow": True}), ["--ticket-workflow"])

    def test_the_board_switch_installs_the_skill_too(self):
        self.assertEqual(self.flags({"ticketBoard": True}), ["--ticket-board"])
        self.assertEqual(self.flags({"skills": True, "ticketWorkflow": True, "ticketBoard": True}),
                         ["--skills", "--ticket-board"])

    def test_a_board_that_is_there_already_is_left_alone_and_brings_no_skill(self):
        """Re-run setup with the board installed or linked and your own ticket-workflow folder (its switch off):
        Install must not install the skill over your folder."""
        for before in ("on", "linked"):
            self.assertEqual(self.flags({"ticketBoard": True, "ticketWorkflow": False}, before), [], before)
        self.assertEqual(self.flags({"ticketBoard": True, "ticketWorkflow": True}, "linked"), ["--ticket-workflow"])

    def test_off_removes_the_board_only_when_it_was_on(self):
        self.assertEqual(self.flags({"ticketBoard": False}, board="on"), ["--no-ticket-board"])
        self.assertEqual(self.flags({"ticketBoard": False}, board="off"), [])
        self.assertEqual(self.flags({"ticketBoard": False}, board="linked"), [])


class Sandboxed(unittest.TestCase):
    """install.sh's extras in a sandbox with the fake claude (it logs `claude plugin ...`: the real one never runs)."""

    def test_the_boards_install_adds_the_marketplace_and_the_plugin_and_off_removes_it(self):
        from sandbox import Sandbox
        with Sandbox() as box:
            def board(*arguments):
                done = box.run(["/usr/bin/python3", "bin/setup.py", "ticket-board", *arguments])
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                return done.stdout.strip()

            def log():
                with open(os.path.join(box.home, ".fake-gh", "claude-plugin.log")) as source:
                    return source.read().splitlines()
            self.assertEqual(board(), "ticket board: installed as a Claude Code plugin")
            self.assertEqual(log(), [f"marketplace add {REPO}", "install ticketboard@pr-watch --scope user"])
            self.assertEqual(board(), "ticket board: already installed")
            self.assertEqual(board("--off"), "ticket board: removed")
            self.assertEqual(log()[-1], "uninstall ticketboard@pr-watch --scope user")

    def test_a_linked_ticket_workflow_of_your_own_keeps_its_team_md_through_an_install(self):
        from sandbox import Sandbox
        with Sandbox() as box:
            mine = os.path.join(box.home, "dotfiles", "ticket-workflow")
            os.makedirs(mine)
            for name, text in (("SKILL.md", "mine\n"), ("TEAM.md", "# my team\n")):
                with open(os.path.join(mine, name), "w") as out:
                    out.write(text)
            os.makedirs(os.path.join(box.home, ".claude", "skills"))
            os.symlink(mine, os.path.join(box.home, ".claude", "skills", "ticket-workflow"))
            done = box.run(["/usr/bin/python3", "bin/setup.py", "skills", "--ticket-workflow", "--only-extras"])
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            with open(os.path.join(box.state, "skills", "ticket-workflow", "TEAM.md")) as source:
                self.assertEqual(source.read(), "# my team\n")
            with open(os.path.join(mine, "SKILL.md")) as source:
                self.assertEqual(source.read(), "mine\n", "the folder it linked to is not touched")

    def test_the_skill_alone_installs_only_it_and_a_check_lists_both_as_optional(self):
        from sandbox import Sandbox
        with Sandbox() as box:
            checked = box.run(["./install.sh", "--check"]).stdout
            self.assertIn("OPTIONAL  skill ticket-workflow not installed (optional)\n"
                          "            to enable: ./install.sh --ticket-workflow (or the Extras step of the setup)\n", checked)
            self.assertIn("OPTIONAL  ticket board not installed (optional)\n"
                          "            to enable: ./install.sh --ticket-board (or the Extras step of the setup)\n", checked)
            done = box.run(["/usr/bin/python3", "bin/setup.py", "skills", "--ticket-workflow", "--only-extras"])
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertIn("skill ticket-workflow installed", done.stdout)
            links = sorted(os.listdir(os.path.join(box.home, ".claude", "skills")))
            self.assertEqual(links, ["ticket-workflow"], "none of the review skills came with it")
            self.assertNotIn("ticket-workflow not installed", box.run(["./install.sh", "--check"]).stdout)
