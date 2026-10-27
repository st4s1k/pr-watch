"""The skill edits PR Watch took in, and a clash settled with the session that made it (bin/skilltaken.py,
bin/skillclash.py, bin/skilltalk.py, bin/skills/skillauthor.py, through bin/skillsync.py). A folder stands in for the release
(prwatch.REPO_DIR), another for HOME (~/.claude: the skills' links and Claude Code's logs of its sessions). The Errors
panel, the notifications and the messenger are recorded here: nothing is shown or sent."""
import glob
import io
import json
import os
import shutil
import sys
import tempfile
import types
import unittest
from contextlib import redirect_stdout
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402
from skills import skillauthor  # noqa: E402
import skillclash  # noqa: E402
import skillsync  # noqa: E402
import skilltaken  # noqa: E402
import skilltalk  # noqa: E402

NOW = prwatch.parse_stamp("2030-01-02T10:00:00Z")
SKILL = "one\ntwo\nthree\nfour\nfive\nsix\nseven\n"
BOTH = "Skill a: kept both versions of SKILL.md"
NEEDS_YOU = "Skill a: an edit clashes with the update: needs you"


class Skills(unittest.TestCase):
    """The release has the skill a (SKILL.md, x.sh, y.py), installed as a copy in the state folder."""

    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root)
        self.home, self.release = os.path.join(self.root, "home"), os.path.join(self.root, "release")
        self.config = {"state_dir": os.path.join(self.root, "state")}
        self.reports, self.recovered, self.notes, self.sent = [], [], [], []
        self.answer = ("sent", "")
        for patch in (mock.patch.dict(os.environ, {"HOME": self.home,
                                                   "CLAUDE_CONFIG_DIR": os.path.join(self.home, ".claude")}),
                      mock.patch.object(prwatch, "REPO_DIR", self.release),
                      mock.patch.object(prwatch, "report",
                                        lambda *a, **k: self.reports.append((a[2], k.get("detail") or ""))),
                      mock.patch.object(prwatch, "recovered", lambda *a, **k: self.recovered.append(a[1])),
                      mock.patch.object(prwatch, "notify_by_rule", lambda config, text, **k: self.notes.append(text)
                                        or "log")):
            patch.start()
            self.addCleanup(patch.stop)
        self.put(self.release, "skills/a/SKILL.md", SKILL)
        self.put(self.release, "skills/a/x.sh", "echo one\necho two\n", mode=0o755)
        self.put(self.release, "skills/a/y.py", "print(1)\n")
        self.copy = os.path.join(self.config["state_dir"], "skills", "a")
        skillsync.install(self.config)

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

    def change_release(self, rel, old, new):
        self.edit(os.path.join("skills", "a", rel), old, new, where=self.release)

    def said(self):
        return [message for message, _ in self.reports]

    def actions(self):
        try:
            with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
                return source.read()
        except OSError:
            return ""


    def edited_by(self, session, rel="SKILL.md", at="2030-01-02T09:00:00.000Z", skill="a", tool="Edit"):
        """One Edit (or `tool`) of an installed skill's file in the log of the session `session`."""
        log = os.path.join(self.home, ".claude", "projects", f"-work-{session}", f"{session}.jsonl")
        os.makedirs(os.path.dirname(log), exist_ok=True)
        target = os.path.join(self.home, ".claude", "skills", skill, rel)
        entry = {"type": "assistant", "sessionId": session, "cwd": f"/work/{session}", "timestamp": at,
                 "message": {"role": "assistant", "content": [
                     {"type": "tool_use", "name": tool, "input": {"file_path": target}}]}}
        with open(log, "a") as out:
            out.write(json.dumps(entry) + "\n")

    def folders(self):
        return (os.path.join(self.home, ".claude", "skills", "a"), self.copy)

    def send(self, config, target, text):
        self.sent.append((target, text))
        return self.answer

    def live(self, session="notes", messaging=True):
        return [{"pid": 1, "session": session, "name": session, "cwd": f"/work/{session}", "busy": False, "tmux": "",
                 "pr_watch": False, "headless": False, "messaging": messaging, "since": None}]

    def follow(self, at=NOW, sessions=None):
        skilltalk.follow(self.config, at, sessions=self.live() if sessions is None else sessions, send=self.send)
        [clash] = skillclash.read(self.config).values()
        return clash

    def answer_in_channel(self, *lines):
        with open(self.follow()["channel"], "a") as out:
            out.write("\n### [2030-01-02 11:05] notes → pr-watch: answer\n\n" + "\n".join(lines) + "\n")


class Record(Skills):
    """`skilltaken.py record`: the hashes of the installed files the repo took in."""

    def test_it_writes_the_installed_files_hash_and_keeps_older_ones(self):
        self.edit("SKILL.md", "four\n", "four, as I wrote it\n")
        first = skillsync.digest(os.path.join(self.copy, "SKILL.md"))
        self.change_release("SKILL.md", "four\n", "four, made neutral\n")       # the edit, brought into the repo
        self.assertEqual(skilltaken.record(self.config["state_dir"], ["a"]), ["a/SKILL.md"])
        self.assertEqual(skilltaken.read(self.release), {"a/SKILL.md": {first}})
        self.edit("SKILL.md", "four, as I wrote it\n", "four, as I wrote it again\n")
        second = skillsync.digest(os.path.join(self.copy, "SKILL.md"))
        self.assertEqual(skilltaken.record(self.config["state_dir"]), ["a/SKILL.md"], "every skill when none is named")
        self.assertEqual(skilltaken.read(self.release), {"a/SKILL.md": {first, second}}, "the older hash stays")
        with open(skilltaken.path(self.release)) as source:
            self.assertEqual(json.load(source), {"a/SKILL.md": sorted([first, second])})
        self.assertEqual(skilltaken.record(self.config["state_dir"], ["a"]), [], "recorded once")

    def test_a_file_as_the_repos_one_the_repo_lacks_or_a_new_is_not_recorded(self):
        self.put(self.copy, "notes.md", "mine only\n")
        self.put(self.copy, "SKILL.md.new", "the release's\n")
        self.assertEqual(skilltaken.record(self.config["state_dir"], ["a"]), [])
        self.assertFalse(os.path.exists(skilltaken.path(self.release)), "nothing to record: no file written")

    def test_a_file_as_the_release_installed_it_is_no_edit(self):
        self.change_release("SKILL.md", "four\n", "four, changed in the repo since\n")
        self.assertEqual(skilltaken.record(self.config["state_dir"], ["a"]), [], "the installed file is not yours")

    def test_the_command_says_what_it_recorded(self):
        self.edit("SKILL.md", "four\n", "four, mine\n")
        printed = io.StringIO()
        with redirect_stdout(printed):
            self.assertEqual(skilltaken.main(["record", self.config["state_dir"], "a"]), 0)
        self.assertEqual(printed.getvalue(), "taken in: a/SKILL.md\n")
        with redirect_stdout(io.StringIO()), mock.patch("sys.stderr", io.StringIO()) as usage:
            self.assertEqual(skilltaken.main([]), 2)
        self.assertIn("skilltaken.py record <state_dir>", usage.getvalue())


class TakenIn(Skills):
    """At an update, an installed file the new release lists as taken in takes the release's copy quietly."""

    def test_a_taken_in_edit_takes_the_releases_copy_quietly_and_is_kept_in_skill_edits(self):
        self.edit("SKILL.md", "four\n", "four, as I wrote it\n")
        yours = self.mine()
        self.change_release("SKILL.md", "four\n", "four, made neutral\n")
        skilltaken.record(self.config["state_dir"], ["a"])
        skillsync.update(self.config)
        self.assertEqual(self.mine(), SKILL.replace("four\n", "four, made neutral\n"))
        self.assertFalse(os.path.exists(os.path.join(self.copy, "SKILL.md.new")))
        self.assertEqual(self.reports, [], "no Errors line")
        [kept] = glob.glob(os.path.join(self.config["state_dir"], "skill-edits", "*-taken", "a", "SKILL.md"))
        with open(kept) as source:
            self.assertEqual(source.read(), yours, "yours kept, nothing deleted")
        self.assertIn("skill a: SKILL.md now as the release has them (it took your edit in already)", self.actions())
        self.assertEqual(skillsync.edited(self.config), ({}, []), "as the release has it now")

    def test_a_new_left_by_an_earlier_update_goes_and_its_errors_line_is_resolved(self):
        self.edit("SKILL.md", "four\n", "four, as I wrote it\n")
        self.change_release("SKILL.md", "four\n", "four, the release's\n")
        skillsync.update(self.config)                                       # not taken in yet: both kept
        self.assertEqual(self.said(), [BOTH])
        self.change_release("SKILL.md", "four, the release's\n", "four, made neutral\n")
        skilltaken.record(self.config["state_dir"], ["a"])                  # the next release takes it in
        skillsync.update(self.config)
        self.assertFalse(os.path.exists(os.path.join(self.copy, "SKILL.md.new")))
        self.assertIn("four, made neutral\n", self.mine())
        self.assertIn(BOTH, self.recovered)
        self.assertEqual(self.said(), [BOTH], "nothing new said")
        skilltalk.follow(self.config, NOW, sessions=[], send=self.send)
        self.assertEqual([clash["status"] for clash in skillclash.read(self.config).values()], ["settled"])
        self.assertEqual((self.sent, self.notes), ([], []), "nobody asked, nobody told")

    def test_a_taken_in_file_the_release_dropped_goes_and_is_kept(self):
        self.edit("y.py", "print(1)\n", "print(2)\n")
        self.change_release("y.py", "print(1)\n", "print(3)\n")
        skilltaken.record(self.config["state_dir"], ["a"])
        os.remove(os.path.join(self.release, "skills", "a", "y.py"))           # then the release drops it
        skillsync.update(self.config)
        self.assertFalse(os.path.exists(os.path.join(self.copy, "y.py")))
        [kept] = glob.glob(os.path.join(self.config["state_dir"], "skill-edits", "*-taken", "a", "y.py"))
        with open(kept) as source:
            self.assertEqual(source.read(), "print(2)\n")
        self.assertEqual(self.reports, [])

    def test_an_edit_not_taken_in_merges_as_before(self):
        self.put(self.release, "skills/.taken.json", json.dumps({"a/SKILL.md": ["0" * 64]}))   # another Mac's
        self.edit("SKILL.md", "four\n", "four, mine\n")
        self.change_release("SKILL.md", "four\n", "four, the release's\n")
        skillsync.update(self.config)
        self.assertIn("four, mine\n", self.mine())
        self.assertIn("four, the release's\n", self.mine("SKILL.md.new"))
        self.assertEqual(self.said(), [BOTH])

    def test_the_record_is_never_installed_as_a_skill(self):
        self.put(self.release, "skills/.taken.json", "{}\n")
        skillsync.install(self.config)
        skillsync.update(self.config)
        self.assertEqual(sorted(skillsync.installed(self.config)), ["a"])
        self.assertFalse(os.path.exists(os.path.join(self.config["state_dir"], "skills", ".taken.json")))
        self.assertFalse(os.path.lexists(os.path.join(self.home, ".claude", "skills", ".taken.json")))


class BrokenLink(Skills):
    """A link in ~/.claude/skills to a missing .../skills/<name> (the old state folder) is re-pointed to the copy."""

    def link(self):
        return os.path.join(self.home, ".claude", "skills", "a")

    def test_a_link_into_a_missing_old_state_folder_is_re_pointed_to_the_copy(self):
        os.remove(self.link())
        os.symlink(os.path.join(self.root, "old-state", "skills", "a"), self.link())
        skillsync.update(self.config)
        self.assertEqual(os.path.realpath(self.link()), os.path.realpath(self.copy))
        self.assertTrue(os.path.exists(os.path.join(self.link(), "SKILL.md")))

    def test_a_link_of_yours_to_a_folder_elsewhere_stays(self):
        elsewhere = os.path.join(self.root, "mine", "a")
        self.put(elsewhere, "SKILL.md", "mine\n")
        os.remove(self.link())
        os.symlink(elsewhere, self.link())
        skillsync.update(self.config)
        self.assertEqual(os.path.realpath(self.link()), os.path.realpath(elsewhere))


class Author(Skills):
    """Which session made the edit: Claude Code's logs."""

    def test_the_latest_edit_of_the_very_file_wins(self):
        self.edited_by("notes", at="2030-01-02T09:00:00.000Z")
        self.edited_by("scripts", rel="x.sh", at="2030-01-02T09:30:00.000Z")     # later, another file
        self.edited_by("other", skill="b", at="2030-01-02T09:45:00.000Z")        # later, another skill
        self.edited_by("reader", tool="Read", at="2030-01-02T09:50:00.000Z")     # no edit
        self.assertEqual(skillauthor.who("a", self.folders(), "SKILL.md"),
                         {"session": "notes", "cwd": "/work/notes", "at": "2030-01-02T09:00:00.000Z"})
        self.edited_by("later", at="2030-01-02T09:55:00.000Z")
        self.assertEqual(skillauthor.who("a", self.folders(), "SKILL.md")["session"], "later")
        self.assertEqual(skillauthor.who("a", self.folders(), "y.py")["session"], "later",
                         "else the latest of the skill")

    def test_an_edit_through_the_copy_counts_and_an_older_log_is_not_read(self):
        log = os.path.join(self.home, ".claude", "projects", "-work-s", "s.jsonl")
        os.makedirs(os.path.dirname(log))
        with open(log, "w") as out:
            out.write(json.dumps({"sessionId": "s", "cwd": "/work/s", "timestamp": "2030-01-02T09:00:00.000Z",
                                  "message": {"content": [{"type": "tool_use", "name": "Write", "input": {
                                      "file_path": os.path.join(self.copy, "SKILL.md")}}]}}) + "\n")
        self.assertEqual(skillauthor.who("a", self.folders(), "SKILL.md")["session"], "s")
        os.utime(log, (1000, 1000))
        self.assertIsNone(skillauthor.who("a", self.folders(), "SKILL.md", since=10 ** 9))


    def test_a_subagents_edit_counts_for_its_session(self):
        log = os.path.join(self.home, ".claude", "projects", "-work-p", "parent", "subagents", "agent-1.jsonl")
        os.makedirs(os.path.dirname(log))
        entry = {"isSidechain": True, "cwd": "/work/p", "timestamp": "2030-01-02T09:00:00.000Z",
                 "message": {"content": [{"type": "tool_use", "name": "Edit", "input": {
                     "file_path": os.path.join(self.copy, "SKILL.md")}}]}}
        with open(log, "w") as out:
            out.write(json.dumps(entry) + "\n")
        self.assertEqual(skillauthor.who("a", self.folders(), "SKILL.md")["session"], "parent", "by its folder")
        with open(log, "w") as out:
            out.write(json.dumps(dict(entry, sessionId="parent-id")) + "\n")
        self.assertEqual(skillauthor.who("a", self.folders(), "SKILL.md")["session"], "parent-id", "as its log says")


class Clash(Skills):
    """A clash the release did not take in: one channel to the session that made the edit, else it waits for you."""

    def setUp(self):
        super().setUp()
        self.edit("SKILL.md", "four\n", "four, mine\n")
        self.change_release("SKILL.md", "four\n", "four, the release's\n")
        skillsync.update(self.config)

    def test_the_clash_leaves_the_new_as_before_and_is_said_once(self):
        self.assertIn("four, mine\n", self.mine())
        self.assertIn("four, the release's\n", self.mine("SKILL.md.new"))
        self.assertEqual(self.said(), [BOTH])
        [clash] = skillclash.read(self.config).values()
        self.assertEqual((clash["kind"], clash["status"]), ("both", "found"))
        skillsync.update(self.config)
        skillsync.install(self.config)
        self.assertEqual(self.said(), [BOTH], "said once, not at every sync")
        self.assertEqual(len(skillclash.read(self.config)), 1)

    def test_it_opens_one_channel_to_the_session_that_made_the_edit(self):
        self.edited_by("notes")
        clash = self.follow()
        [(target, text)] = self.sent
        self.assertEqual(target, {"name": "notes", "session": "notes", "cwd": "/work/notes"})
        for words in ("-four, the release's", "+four, mine", "Which should stay, or how should they be combined?",
                      os.path.join(self.copy, "SKILL.md.new"), "no people's names, ticket keys or service names",
                      clash["channel"], "SETTLED, or ASK-MAINTAINER"):
            self.assertIn(words, text)
        self.assertEqual(clash["status"], "asked")
        with open(clash["channel"]) as source:
            self.assertIn(text.split("\n\n", 1)[1], source.read(), "the channel holds the same message")
        self.follow(NOW + timedelta(minutes=5))
        skillsync.update(self.config)
        self.follow(NOW + timedelta(minutes=10))
        self.assertEqual(len(self.sent), 1, "never a second channel for the same clash")
        self.assertEqual(self.notes, [])

    def test_the_clash_message_goes_through_the_door(self):
        self.edited_by("notes")
        clash = self.follow()
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            lines = [line for line in source.read().splitlines() if "by messenger" in line]
        self.assertEqual(len(lines), 1)
        self.assertIn(f"skill a: the clash in SKILL.md to notes {os.path.basename(clash['channel'])}: by messenger, "
                      "sent", lines[0])

    def test_no_live_session_waits_for_you_with_one_notification(self):
        self.edited_by("notes")
        clash = self.follow(sessions=self.live(messaging=False))
        self.assertEqual((clash["status"], self.sent, self.notes), ("waits", [], [NEEDS_YOU]))
        message, detail = self.reports[-1]
        self.assertEqual(message, BOTH, "the same Errors line, now saying what waits")
        self.assertIn("waits for you: the session that made the edit (notes) is closed", detail)
        self.assertIn(os.path.join(self.copy, "SKILL.md.new"), detail)
        self.follow(NOW + timedelta(minutes=5), sessions=[])
        self.assertEqual(self.notes, [NEEDS_YOU], "one notification")
        self.assertIn("four, mine\n", self.mine(), "yours stays active")

    def test_no_log_with_the_edit_waits_for_you(self):
        clash = self.follow()
        self.assertEqual((clash["status"], clash["why"]), ("waits", "no Claude session's log has the edit"))

    def test_ask_maintainer_waits_for_you_with_why(self):
        self.edited_by("notes")
        self.answer_in_channel("Both read right to me.", "ASK-MAINTAINER which wording the team uses")
        clash = self.follow(NOW + timedelta(minutes=2))
        self.assertEqual((clash["status"], clash["why"]), ("waits", "notes asks you: which wording the team uses"))
        self.assertIn(f"the talk: {clash['channel']}", self.reports[-1][1])
        self.assertEqual(self.notes, [NEEDS_YOU])

    def test_no_answer_in_30_min_waits_for_you(self):
        self.edited_by("notes")
        self.follow()
        self.assertEqual(self.follow(NOW + timedelta(minutes=29))["status"], "asked")
        clash = self.follow(NOW + timedelta(minutes=30))
        self.assertEqual((clash["status"], clash["why"]), ("waits", "no answer from notes in 30 min"))
        self.assertEqual(self.notes, [NEEDS_YOU])

    def test_settled_once_the_new_is_gone_resolves_the_errors_line(self):
        self.edited_by("notes")
        self.answer_in_channel("Kept the release's wording with mine after it.", "SETTLED")
        self.edit("SKILL.md", "four, mine\n", "four, the release's, and mine\n")
        os.remove(os.path.join(self.copy, "SKILL.md.new"))
        clash = self.follow(NOW + timedelta(minutes=3))
        self.assertEqual(clash["status"], "settled")
        self.assertIn(BOTH, self.recovered)
        self.assertEqual(self.notes, [])
        self.assertIn("skill a: the clash in SKILL.md is settled", self.actions())

    def test_settled_with_the_clash_still_there_waits_for_you(self):
        self.edited_by("notes")
        self.answer_in_channel("SETTLED")
        clash = self.follow(NOW + timedelta(minutes=3))
        self.assertEqual((clash["status"], clash["why"]), ("waits", "notes said SETTLED, but the clash is still there"))

    def test_a_message_that_fails_waits_for_you(self):
        self.edited_by("notes")
        self.answer = ("failed", "no session named notes")
        clash = self.follow()
        self.assertEqual((clash["status"], clash["why"]), ("waits", "the message to notes failed: no session named "
                                                                    "notes"))
        self.assertTrue(os.path.isfile(clash["channel"]), "the talk's file stays, for you to read")

    def test_an_answer_written_while_the_message_goes_is_read(self):
        self.edited_by("notes")

        def answering(config, target, text):
            [channel] = glob.glob(os.path.join(self.config["state_dir"], "channels", "SKILL-*.md"))
            with open(channel, "a") as out:
                out.write("\nASK-MAINTAINER mine is the newer rule\n")
            return "sent", ""
        skilltalk.follow(self.config, NOW, sessions=self.live(), send=answering)
        clash = self.follow(NOW + timedelta(minutes=1))
        self.assertEqual((clash["status"], clash["why"]), ("waits", "notes asks you: mine is the newer rule"))

    def test_a_step_that_fails_after_the_message_went_never_sends_it_again(self):
        """The new skilltalk met the messenger loaded before an update: no messenger.MISSED, after the send."""
        self.edited_by("notes")
        with mock.patch.object(skilltalk, "messenger", types.SimpleNamespace()):
            skilltalk.follow(self.config, NOW, sessions=self.live(), send=self.send)
        self.assertIn("not followed", self.actions())
        clash = self.follow(NOW + timedelta(minutes=5))
        self.assertEqual((len(self.sent), clash["status"]), (1, "asked"), "one message, asked")
        self.assertTrue(os.path.isfile(clash["channel"]))

    def test_a_clash_that_fails_does_not_stop_the_others(self):
        self.edit("x.sh", "echo one\n", "echo mine\n")
        self.change_release("x.sh", "echo one\n", "echo the release\n")
        skillsync.update(self.config)

        def who(name, folders, rel, since=0.0):
            if rel == "SKILL.md":
                raise OSError("the logs cannot be read")
            return None
        with mock.patch.object(skillauthor, "who", who):
            skilltalk.follow(self.config, NOW, sessions=self.live(), send=self.send)
        statuses = {clash["file"]: clash["status"] for clash in skillclash.read(self.config).values()}
        self.assertEqual(statuses, {"SKILL.md": "found", "x.sh": "waits"})
        self.assertIn("not followed: the logs cannot be read", self.actions())

    def test_a_new_left_by_an_older_version_is_a_clash_too(self):
        self.edit("x.sh", "echo one\n", "echo mine\n")
        self.put(self.copy, "x.sh.new", "echo the older release\n")       # left before PR Watch kept clashes
        skillsync.update(self.config)
        self.assertEqual(self.said(), [BOTH, "Skill a: kept both versions of x.sh"])
        skillsync.update(self.config)
        self.assertEqual(len(self.said()), 2, "said once")

    def test_the_watcher_carries_the_clashes_after_the_update_step(self):
        """On the code it started on: after an update swapped the code, skilltalk is loaded at the next start, never
        new next to the old modules this start loaded (codeswap.change() guards the import)."""
        import ast
        with open(os.path.join(REPO, "bin", "pr-watchd.py")) as source:
            tree = ast.parse(source.read())
        [main] = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "main"]
        found = sorted((node for node in ast.walk(main) if isinstance(node, ast.Call)), key=lambda node: node.lineno)
        calls = [ast.unparse(node.func) for node in found]
        self.assertIn("skilltalk.follow", calls)
        [step] = [node for node in ast.walk(main) if isinstance(node, ast.If) and any(
            isinstance(line, ast.Import) and [alias.name for alias in line.names] == ["skilltalk"] for line in node.body)]
        self.assertIn("codeswap.change()", ast.unparse(step.test))
        self.assertLess(calls.index("check_for_update"), calls.index("codeswap.change"))

    def test_a_notification_outside_the_hours_waits_for_a_later_start(self):
        self.edited_by("notes")
        with mock.patch.object(prwatch, "notify_by_rule", lambda *a, **k: None):
            clash = self.follow(sessions=[])
        self.assertNotIn("notified", clash)
        self.follow(NOW + timedelta(minutes=5), sessions=[])
        self.assertEqual(self.notes, [NEEDS_YOU])


class Breaks(Skills):
    """An edited script of a skill that no longer parses is a clash too."""

    def test_a_python_edit_that_no_longer_parses_is_said_and_settles_once_fixed(self):
        self.edit("y.py", "print(1)\n", "print(1\n")
        skillsync.update(self.config)
        self.assertEqual(self.said(), ["Skill a: your edit of y.py does not parse"])
        [clash] = skillclash.read(self.config).values()
        self.assertEqual((clash["kind"], clash["file"]), ("breaks", "y.py"))
        self.assertTrue(clash["error"].startswith("line "), clash["error"])
        skillsync.update(self.config)
        self.assertEqual(len(self.said()), 1, "said once")
        self.edit("y.py", "print(1\n", "print(2)\n")
        self.assertEqual(self.follow()["status"], "settled")
        self.assertIn("Skill a: your edit of y.py does not parse", self.recovered)

    def test_a_shell_edit_that_no_longer_parses_is_a_clash(self):
        self.edit("x.sh", "echo two\n", "if then\n")
        skillsync.update(self.config)
        self.assertEqual(self.said(), ["Skill a: your edit of x.sh does not parse"])

    def test_a_script_the_release_ships_broken_is_not_blamed_on_your_edit(self):
        self.change_release("y.py", "print(1)\n", "print(1\n")
        skillsync.update(self.config)
        self.edit("y.py", "print(1\n", "print(1\n# mine\n")
        skillsync.update(self.config)
        self.assertEqual((self.reports, skillclash.read(self.config)), ([], {}))

    def test_a_file_kept_in_two_versions_is_one_clash_even_when_it_does_not_parse(self):
        self.edit("y.py", "print(1)\n", "print(1\n")
        self.change_release("y.py", "print(1)\n", "print(3)\n")
        skillsync.update(self.config)
        self.assertEqual(self.said(), ["Skill a: kept both versions of y.py"])

    def test_an_edit_that_parses_is_no_clash(self):
        self.edit("x.sh", "echo two\n", "echo two, mine\n")
        self.edit("y.py", "print(1)\n", "print(2)\n")
        skillsync.update(self.config)
        self.assertEqual((self.reports, skillclash.read(self.config)), ([], {}))


if __name__ == "__main__":
    unittest.main()
