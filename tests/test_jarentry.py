"""A review reads a file inside a dependency jar in the local Maven folder with jarentry.py (bin/jarentry.py): what the
version the service pins really ships, which the reference repos (read at their latest main) cannot say. Errors
dcdc3ca0d14e (2026-10-08): a review was refused `unzip -p <jar in ~/.m2/repository> <entry>` and could not confirm
its point. Both reviews' lists run the command, no rule runs unzip, and the command reads only a jar under
~/.m2/repository. No sandbox: a temporary HOME with a jar built here, and the lists matched as the other list tests
match a rule (fnmatch)."""
import fnmatch
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
import background  # noqa: E402
import reviewactions  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402

APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
SESSION = "b1b2b3b4-0000-4000-8000-000000000091"
LIBRARY = os.path.join("com", "acme", "events", "1.6.0", "events-1.6.0.jar")
IMPORTS = "META-INF/spring/org.springframework.boot.autoconfigure.AutoConfiguration.imports"
REGISTERED = "com.acme.events.EventsAutoConfiguration\n"
CLASS = "com/acme/events/EventsAutoConfiguration.class"
SEEN = (f"'{APP}/jarentry.py' /Users/me/.m2/repository/{LIBRARY} {IMPORTS}",   # the call the review needed
        f'"{APP}/jarentry.py" /Users/me/.m2/repository/{LIBRARY}',
        f"'{APP}/jarentry.py' ~/.m2/repository/{LIBRARY} META-INF/")


def matches(command, rules):
    """True when `command` matches one of the Bash(...) rules."""
    return any(fnmatch.fnmatchcase(command, rule[5:-1]) for rule in rules if rule.startswith("Bash("))


def make_jar(path, entries):
    """A jar at `path` holding `entries` ({name: bytes})."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with zipfile.ZipFile(path, "w") as jar:
        for name, data in entries.items():
            jar.writestr(name, data)


class Reads(unittest.TestCase):
    """The command prints one entry or lists the jar, and reads nothing outside ~/.m2/repository."""

    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.home, True)
        self.jar = os.path.join(self.home, ".m2", "repository", LIBRARY)
        make_jar(self.jar, {"META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\n", IMPORTS: REGISTERED.encode(),
                            CLASS: b"\xca\xfe\xba\xbe\x00\x00\x00\x3d\xff\xfe"})

    def run_it(self, *args):
        return subprocess.run([sys.executable, os.path.join(BIN, "jarentry.py"), *args], capture_output=True,
                              text=True, env={**os.environ, "HOME": self.home})

    def test_it_prints_the_entry_the_review_was_refused(self):
        done = self.run_it(self.jar, IMPORTS)
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, REGISTERED, ""))

    def test_with_no_entry_it_lists_the_jar_and_with_a_folder_what_is_under_it(self):
        done = self.run_it(self.jar)
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, ["META-INF/MANIFEST.MF", IMPORTS, CLASS]))
        done = self.run_it(self.jar, "META-INF/")
        self.assertEqual(done.stdout.splitlines(), ["META-INF/MANIFEST.MF", IMPORTS])
        self.assertEqual(self.run_it(self.jar, "org/").returncode, 1, "no entries under it")

    def test_a_path_written_with_a_tilde_is_read_in_the_home(self):
        done = self.run_it("~/.m2/repository/" + LIBRARY, IMPORTS)
        self.assertEqual((done.returncode, done.stdout), (0, REGISTERED))

    def test_a_missing_entry_or_one_that_is_not_text_prints_nothing_and_says_why(self):
        for entry, said in (("META-INF/nothing.txt", "no META-INF/nothing.txt in"), (CLASS, "is not text (10 bytes)")):
            with self.subTest(entry=entry):
                done = self.run_it(self.jar, entry)
                self.assertEqual((done.returncode, done.stdout), (1, ""))
                self.assertIn(said, done.stderr)

    def test_a_jar_outside_the_local_maven_folder_is_refused(self):
        outside = os.path.join(self.home, "Workspace", "lib.jar")
        make_jar(outside, {IMPORTS: b"secret\n"})
        linked = os.path.join(self.home, ".m2", "repository", "com", "acme", "linked.jar")
        os.symlink(outside, linked)
        pom = os.path.join(self.home, ".m2", "repository", "com", "acme", "lib.pom")
        with open(pom, "w") as out:
            out.write("<project/>\n")
        escaped = os.path.join(self.home, ".m2", "repository", "..", "..", "Workspace", "lib.jar")
        alike = os.path.join(self.home, ".m2", "repository2", "lib.jar")          # its name starts the same
        make_jar(alike, {IMPORTS: b"secret\n"})
        for jar in (outside, linked, escaped, pom, alike):
            with self.subTest(jar=jar):
                done = self.run_it(jar, IMPORTS)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn("only the local Maven folder's jars", done.stderr)

    def test_a_missing_jar_or_one_that_is_no_archive_says_so_in_one_line(self):
        missing = os.path.join(self.home, ".m2", "repository", "com", "acme", "events", "9.9.9", "events-9.9.9.jar")
        with open(self.jar, "w") as out:
            out.write("not a zip\n")
        for jar, said in ((missing, f"no such jar: {missing}"), (self.jar, "could not be read")):
            with self.subTest(jar=jar):
                done = self.run_it(jar)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn(said, done.stderr)
                self.assertNotIn("Traceback", done.stderr)


class Lists(unittest.TestCase):
    """Both reviews' lists run the command as their prompts spell it, and still no unzip (DECISIONS "A background
    session's allowed list stays tight")."""

    def setUp(self):
        self.lists = {"review": reviewtools.allowed_tools({"tickets_dir": "/Users/me/tickets"}, "/own", APP,
                                                          background.spelled),
                      "private review": selfreview.allowed_tools({"state_dir": "/s"}, "api", background.spelled, APP,
                                                                 91)}

    def test_the_jar_read_the_review_was_refused_runs_through_jarentry(self):
        for kind, rules in self.lists.items():
            for command in SEEN:
                with self.subTest(kind=kind, command=command):
                    self.assertTrue(matches(command, rules))

    def test_unzip_stays_refused_inside_the_maven_folder_and_out(self):
        for kind, rules in self.lists.items():
            for command in (f"unzip -p /Users/me/.m2/repository/{LIBRARY} {IMPORTS}",
                            f"unzip /Users/me/.m2/repository/{LIBRARY} -d /Users/me", "unzip -p /Users/me/x.jar a"):
                with self.subTest(kind=kind, command=command):
                    self.assertFalse(matches(command, rules))
            self.assertFalse([rule for rule in rules if "unzip" in rule], kind)

    def test_it_needs_no_why_as_pr_watchs_other_scripts(self):
        call = {"tool_name": "Bash", "tool_input": {"command": SEEN[0], "description": "Read the imports list"}}
        self.assertEqual(background.why_refusal(call), "")

    def test_both_prompts_name_it_as_the_list_spells_it(self):
        jar = shlex.quote(os.path.join(APP, "jarentry.py"))
        config = {"tickets_dir": "/Users/me/tickets", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        review = " ".join(background.prompt_of(config, API, 91, SESSION, "/own", APP).split())
        private = " ".join(selfreview.prompt({"state_dir": "/s"}, API, 91, SESSION, "pr-watch-api-91", 30, 30,
                                             APP).split())
        self.assertIn(f"{jar} <jar> [<entry>] (a file inside a dependency jar in ~/.m2/repository", review)
        self.assertIn(f"a file inside a dependency jar in ~/.m2/repository through {jar} <jar> [<entry>]", private)

    def test_a_jar_read_with_no_description_is_a_row_in_fixed_words(self):
        self.assertEqual(reviewactions.act("Bash", {"command": SEEN[0]}, set()),
                         ("read", "read a file inside a dependency jar"))


if __name__ == "__main__":
    unittest.main()
