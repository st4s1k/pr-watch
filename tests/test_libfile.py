"""A session reads a file of a library the repo pins, from a package cache, with `prw libfile` (bin/prw, built from
rust/prw): what the version the repo pins really ships, which the reference repos (read at their latest main) cannot
say. Errors dcdc3ca0d14e (2026-10-08): a review was refused `unzip -p <jar in ~/.m2/repository> <entry>` and could not
confirm its point. Both reviews' lists run the command, no rule runs unzip, and the command reads only inside six
caches (Maven's and Gradle's jars, this checkout's node_modules and .venv, Go's, Cargo's and NuGet's). The binary is built once
for the module (no cargo: skipped); each test runs it in a temporary HOME and checkout. The lists are matched as the
other list tests match a rule (fnmatch). Its row on the lock, in fixed words: bin/reviews/tests/test_actions.py."""
import functools
import os
import pwd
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
sys.path.insert(0, TESTS)
import background  # noqa: E402
from permrules import matches  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402

@functools.lru_cache(maxsize=None)
def built():
    """The binary's path, built once with the real HOME (cargo's and rustup's folders are there); no cargo: the
    tests that need it are skipped, the lists' do not."""
    home = pwd.getpwuid(os.getuid()).pw_dir
    cargo = os.environ.get("CARGO") or shutil.which("cargo") or os.path.join(home, ".cargo", "bin", "cargo")
    if not os.path.exists(cargo):
        raise unittest.SkipTest("no cargo: dev/setup.sh rust")
    done = subprocess.run([cargo, "build", "--release", "--locked", "--manifest-path",
                           os.path.join(REPO, "rust", "Cargo.toml")], capture_output=True, text=True,
                          env={**os.environ, "HOME": home})
    assert done.returncode == 0, done.stderr
    return os.path.join(REPO, "rust", "target", "release", "prw")


APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
SESSION = "b1b2b3b4-0000-4000-8000-000000000091"
LIBRARY = os.path.join("com", "acme", "events", "1.6.0", "events-1.6.0.jar")
IMPORTS = "META-INF/spring/org.springframework.boot.autoconfigure.AutoConfiguration.imports"
REGISTERED = "com.acme.events.EventsAutoConfiguration\n"
CLASS = "com/acme/events/EventsAutoConfiguration.class"
SEEN = (f"'{APP}/prw' libfile /Users/me/.m2/repository/{LIBRARY} {IMPORTS}",   # the call the review needed
        f'"{APP}/prw" libfile /Users/me/.m2/repository/{LIBRARY}',
        f"'{APP}/prw' libfile ~/.m2/repository/{LIBRARY} META-INF/")


def make_jar(path, entries):
    """A jar at `path` holding `entries` ({name: bytes}), deflated as a build tool writes it."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as jar:
        for name, data in entries.items():
            jar.writestr(name, data)


def write(path, text="text\n"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as out:
        out.write(text)
    return path


class Base(unittest.TestCase):
    """A temporary HOME and, in it, a checkout (a folder with a .git folder) the command runs in."""

    @classmethod
    def setUpClass(cls):
        cls.prw = built()

    def setUp(self):
        self.home = os.path.realpath(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)
        self.checkout = os.path.join(self.home, "Workspace", "api")
        os.makedirs(os.path.join(self.checkout, ".git"))

    def run_it(self, *args):
        return subprocess.run([self.prw, "libfile", *args], capture_output=True, text=True, cwd=self.checkout,
                              env={**os.environ, "HOME": self.home})


class Reads(Base):
    """The command prints one file or lists a jar or a folder, and reads nothing outside the six caches."""

    def setUp(self):
        super().setUp()
        self.jar = os.path.join(self.home, ".m2", "repository", LIBRARY)
        make_jar(self.jar, {"META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\n", IMPORTS: REGISTERED.encode(),
                            CLASS: b"\xca\xfe\xba\xbe\x00\x00\x00\x3d\xff\xfe"})

    def test_each_cache_prints_a_file_in_it(self):
        gradle = os.path.join(self.home, ".gradle", "caches", "modules-2", "files-2.1", "com.acme", "events", "1.6.0",
                              "0a1b2c", "events-1.6.0.jar")
        make_jar(gradle, {IMPORTS: REGISTERED.encode()})
        files = {"Go": write(os.path.join(self.home, "go", "pkg", "mod", "example.com", "lib@v1.2.0", "lib.go"), "go\n"),
                 "npm": write(os.path.join(self.checkout, "node_modules", "left-pad", "index.js"), "js\n"),
                 "Cargo": write(os.path.join(self.home, ".cargo", "registry", "src", "index.crates.io-1", "serde-1.0.0",
                                             "src", "lib.rs"), "rs\n"),
                 "NuGet": write(os.path.join(self.home, ".nuget", "packages", "newtonsoft.json", "13.0.1", "lib",
                                             "net6.0", "Newtonsoft.Json.xml"), "xml\n"),
                 "Python": write(os.path.join(self.checkout, ".venv", "lib", "python3.12", "site-packages", "x",
                                              "__init__.py"), "py\n")}
        for cache, path in files.items():
            with self.subTest(cache=cache):
                done = self.run_it(path)
                self.assertEqual((done.returncode, done.stdout, done.stderr), (0, open(path).read(), ""))
        with self.subTest(cache="Gradle"):
            done = self.run_it(gradle, IMPORTS)
            self.assertEqual((done.returncode, done.stdout, done.stderr), (0, REGISTERED, ""))

    def test_a_folder_lists_its_files_and_a_file_in_it_prints(self):
        pad = os.path.join(self.checkout, "node_modules", "left-pad")
        write(os.path.join(pad, "index.js"), "js\n")
        write(os.path.join(pad, "lib", "b.js"))
        write(os.path.join(pad, "lib", "a.js"))
        done = self.run_it(pad)
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, ["index.js", "lib/a.js", "lib/b.js"]))
        done = self.run_it(pad, "lib/")
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, ["lib/a.js", "lib/b.js"]))
        done = self.run_it(pad, "index.js")
        self.assertEqual((done.returncode, done.stdout), (0, "js\n"))
        self.assertEqual(self.run_it(pad, "nothing.js").returncode, 1)
        self.assertEqual(self.run_it(pad, "index.js/").returncode, 1, "a file is no folder")

    def test_it_prints_the_entry_the_review_was_refused(self):
        done = self.run_it(self.jar, IMPORTS)
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, REGISTERED, ""))

    def test_an_entry_read_by_name_and_the_one_a_search_finds_by_position_are_the_same_text(self):
        by_name = self.run_it(self.jar, IMPORTS).stdout
        found = self.run_it(self.jar, "--grep", by_name.splitlines()[0]).stdout.splitlines()
        self.assertEqual((by_name, found), (REGISTERED, [IMPORTS]))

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
                self.assertIn("libfile: ", done.stderr)

    def test_a_missing_path_or_one_that_is_no_archive_says_so_in_one_line(self):
        missing = os.path.join(self.home, ".m2", "repository", "com", "acme", "events", "9.9.9", "events-9.9.9.jar")
        with open(self.jar, "w") as out:
            out.write("not a zip\n")
        for jar, said in ((missing, f"no such file: {missing}"), (self.jar, "could not be read")):
            with self.subTest(jar=jar):
                done = self.run_it(jar)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn(said, done.stderr)
                self.assertNotIn("panicked", done.stderr)


class Searches(Base):
    """`--find` and `--grep` look for a package or a text inside the caches, so a session need not guess a path."""

    def test_find_lists_a_package_and_its_version_whatever_the_case(self):
        nuget = os.path.join(self.home, ".nuget", "packages")
        write(os.path.join(nuget, "acme.platform.context", "2.1.0", "lib", "a.xml"))
        write(os.path.join(nuget, "acme.platform.context", "2.2.0", "lib", "a.xml"))
        write(os.path.join(nuget, "serilog", "3.0.0", "lib", "a.xml"))
        done = self.run_it(nuget, "--find", "Platform.CONTEXT")
        self.assertEqual((done.returncode, done.stdout.splitlines()),
                         (0, ["acme.platform.context/2.1.0", "acme.platform.context/2.2.0"]))
        self.assertEqual(self.run_it("~/.nuget/packages", "--find", "nothing-like-it").returncode, 1)

    def test_grep_lists_the_files_that_hold_the_text_and_include_narrows_them(self):
        pkg = os.path.join(self.home, ".nuget", "packages", "acme.web", "1.0.0")
        write(os.path.join(pkg, "lib", "web.xml"), "<member name='UseX'/>\n")
        write(os.path.join(pkg, "lib", "web.txt"), "UseX\n")
        write(os.path.join(pkg, "lib", "other.xml"), "nothing\n")
        root = os.path.join(self.home, ".nuget", "packages")
        done = self.run_it(root, "--grep", "UseX")
        self.assertEqual(done.stdout.splitlines(), ["acme.web/1.0.0/lib/web.txt", "acme.web/1.0.0/lib/web.xml"])
        done = self.run_it(root, "--grep", "UseX", "--include", "*.xml")
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, ["acme.web/1.0.0/lib/web.xml"]))
        self.assertEqual(self.run_it(root, "--grep", "absent").returncode, 1)

    def test_a_jar_is_searched_by_entry_name_and_by_text_and_a_jar_cache_by_its_folders(self):
        repo = os.path.join(self.home, ".m2", "repository")
        jar = os.path.join(repo, LIBRARY)
        make_jar(jar, {IMPORTS: REGISTERED.encode(), CLASS: b"\xca\xfe\xba\xbe"})
        done = self.run_it(jar, "--find", "autoconfiguration.imports")
        self.assertEqual(done.stdout.splitlines(), [IMPORTS])
        done = self.run_it(jar, "--grep", "EventsAutoConfiguration", "--include", "*.imports")
        self.assertEqual(done.stdout.splitlines(), [IMPORTS])
        found = self.run_it(repo, "--find", "acme").stdout.splitlines()
        self.assertEqual(found, ["com/acme/events", f"{LIBRARY}!{CLASS}"])
        done = self.run_it(repo, "--grep", "EventsAutoConfiguration")
        self.assertEqual(done.stdout.splitlines(), [f"{LIBRARY}!{IMPORTS}"])

    def test_find_looks_in_the_names_of_deep_folders_and_inside_every_jar_of_a_cache(self):
        """Error d48383cbe6ba: `--find RiskTierCreated.json` in ~/.m2/repository found nothing."""
        repo = os.path.join(self.home, ".m2", "repository")
        jar = os.path.join(repo, "acme", "api", "event-schemas-models", "0.1.60", "event-schemas-models-0.1.60.jar")
        make_jar(jar, {"schemas/x/Foo.json": b"{}", "other.txt": b"x"})
        shown = "acme/api/event-schemas-models/0.1.60/event-schemas-models-0.1.60.jar"
        done = self.run_it(repo, "--find", "Foo.json")
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, [f"{shown}!schemas/x/Foo.json"]))
        done = self.run_it(repo, "--find", "event-schemas-models")
        self.assertEqual(done.stdout.splitlines(), ["acme/api/event-schemas-models/0.1.60",
                                                    f"{shown}"])

    def test_find_with_no_path_uses_the_default_caches_and_a_folder_of_a_cache_is_accepted(self):
        repo = os.path.join(self.home, ".m2", "repository")
        folder = os.path.join(repo, "acme", "models", "0.1.60")
        make_jar(os.path.join(folder, "models-0.1.60.jar"), {"schemas/x/Foo.json": b"{}"})
        done = self.run_it("--find", "Foo.json")
        self.assertEqual((done.returncode, done.stdout.splitlines()),
                         (0, [f"{repo}/acme/models/0.1.60/models-0.1.60.jar!schemas/x/Foo.json"]))
        done = self.run_it(folder, "--find", "Foo.json")
        self.assertEqual(done.stdout.splitlines(), ["models-0.1.60.jar!schemas/x/Foo.json"])
        done = self.run_it(folder)
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, ["models-0.1.60.jar"]))
        self.assertEqual(self.run_it("--find", "nothing-like-it").returncode, 1)

    def test_help_shows_find(self):
        for flag in ("--help", "-h"):
            with self.subTest(flag=flag):
                done = self.run_it(flag)
                self.assertEqual(done.returncode, 0)
                self.assertIn("--find <name>", done.stdout)

    def test_the_lines_shown_are_capped(self):
        pkg = os.path.join(self.home, ".nuget", "packages")
        for number in range(105):
            write(os.path.join(pkg, "lib", f"f{number:03}.txt"), "needle\n")
        done = self.run_it(pkg, "--grep", "needle")
        self.assertEqual(len(done.stdout.splitlines()), 101)
        self.assertIn("105 found, the first 100 shown", done.stdout)

    def test_a_search_outside_the_caches_or_led_out_by_a_link_is_refused(self):
        write(os.path.join(self.home, "Workspace", "secret.txt"), "needle\n")
        os.makedirs(os.path.join(self.home, ".nuget", "packages"))
        os.symlink(os.path.join(self.home, "Workspace"), os.path.join(self.home, ".nuget", "packages", "out"))
        for path in (os.path.join(self.home, "Workspace"), os.path.join(self.home, ".nuget", "packages", "out"),
                     os.path.join(self.home, ".nuget", "packages", "..", "..", "Workspace")):
            with self.subTest(path=path):
                done = self.run_it(path, "--grep", "needle")
                self.assertEqual((done.returncode, done.stdout), (2, ""))
        done = self.run_it(os.path.join(self.home, ".nuget", "packages"), "--grep", "needle")
        self.assertEqual(done.returncode, 1, "a link in a cache is not followed")

    def test_a_search_with_no_text_or_a_wrong_flag_says_how_to_call_it(self):
        pkg = os.path.join(self.home, ".nuget", "packages")
        os.makedirs(pkg)
        for flags in (("--grep", ""), ("--find",), ("--other", "x")):
            with self.subTest(flags=flags):
                done = self.run_it(pkg, *flags)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn("usage: prw libfile", done.stderr)


class Refuses(Base):
    """Nothing outside the caches is read: a link, a `..`, a name that starts like a cache's, another checkout's."""

    def test_a_path_outside_every_cache_is_refused(self):
        secret = write(os.path.join(self.home, "Workspace", "secret.txt"), "secret\n")
        outside_jar = os.path.join(self.home, "Workspace", "lib.jar")
        make_jar(outside_jar, {IMPORTS: b"secret\n"})
        modules = os.path.join(self.checkout, "node_modules")
        write(os.path.join(modules, "left-pad", "index.js"))
        os.symlink(secret, os.path.join(modules, "linked.txt"))
        pom = write(os.path.join(self.home, ".m2", "repository", "com", "acme", "lib.pom"), "<project/>\n")
        alike = os.path.join(self.home, ".m2", "repository2", "lib.jar")                 # its name starts the same
        make_jar(alike, {IMPORTS: b"secret\n"})
        other = write(os.path.join(self.home, "Workspace", "other", "node_modules", "x", "index.js"))
        os.makedirs(os.path.join(self.home, "Workspace", "other", ".git"))
        paths = (secret, outside_jar, os.path.join(modules, "linked.txt"), os.path.join(modules, "..", "..", "secret.txt"),
                 pom, alike, write(os.path.join(self.home, "go", "pkg", "mod2", "x.go")), other)
        for path in paths:
            with self.subTest(path=path):
                done = self.run_it(path)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn("is not in a package cache", done.stderr)
        with self.subTest(path="a folder's entry"):
            done = self.run_it(os.path.join(modules, "left-pad"), "../../../secret.txt")
            self.assertEqual((done.returncode, done.stdout), (2, ""))
            self.assertIn("is not in a package cache", done.stderr)
        with self.subTest(path="a folder's linked entry"):
            os.symlink(secret, os.path.join(modules, "left-pad", "out.txt"))
            self.assertEqual(self.run_it(os.path.join(modules, "left-pad"), "out.txt").returncode, 2)

    def test_a_checkouts_cache_that_is_a_link_out_of_it_is_refused(self):
        """A pull request can commit `node_modules -> ..`: the session's folder is at the PR's head."""
        secret = write(os.path.join(self.checkout, ".ssh", "key"), "secret\n")
        os.symlink("..", os.path.join(self.checkout, "node_modules"))
        os.makedirs(os.path.join(self.checkout, ".venv"))
        os.symlink("/", os.path.join(self.checkout, ".venv", "lib"))
        for path in (os.path.join(self.checkout, "node_modules", "api", ".ssh", "key"),
                     os.path.join(self.checkout, ".venv", "lib", secret.lstrip("/"))):
            with self.subTest(path=path):
                done = self.run_it(path)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn("is not in a package cache", done.stderr)

    def test_the_refusal_names_each_cache(self):
        done = self.run_it(write(os.path.join(self.home, "Workspace", "secret.txt")))
        for name in ("Maven", "Gradle", "npm", "Python", "Go", "Cargo", "NuGet"):
            self.assertIn(name, done.stderr)


class Lists(unittest.TestCase):
    """Both reviews' lists run the command as their prompts spell it, and still no unzip (DECISIONS "A background
    session's allowed list stays tight")."""

    def setUp(self):
        self.lists = {"review": reviewtools.allowed_tools({"tickets_dir": "/Users/me/tickets"}, "/own", APP,
                                                          background.spelled),
                      "private review": selftools.allowed_tools({"state_dir": "/s"}, "api", background.spelled, APP,
                                                                 91)}

    def test_the_library_read_the_review_was_refused_runs_through_prw_libfile(self):
        for kind, rules in self.lists.items():
            for command in SEEN:
                with self.subTest(kind=kind, command=command):
                    self.assertTrue(matches(command, rules))

    def test_only_the_libfile_word_of_prw_is_allowed(self):
        for kind, rules in self.lists.items():
            with self.subTest(kind=kind):
                self.assertFalse(matches(f"'{APP}/prw' other /Users/me/x", rules))

    def test_unzip_stays_refused_inside_the_maven_folder_and_out(self):
        for kind, rules in self.lists.items():
            for command in (f"unzip -p /Users/me/.m2/repository/{LIBRARY} {IMPORTS}",
                            f"unzip /Users/me/.m2/repository/{LIBRARY} -d /Users/me", "unzip -p /Users/me/x.jar a"):
                with self.subTest(kind=kind, command=command):
                    self.assertFalse(matches(command, rules))
            self.assertFalse([rule for rule in rules if "unzip" in rule], kind)

    def test_it_needs_no_why_as_pr_watchs_other_scripts(self):
        call = {"tool_name": "Bash", "tool_input": {"command": SEEN[0], "description": "Read the imports list"}}
        self.assertEqual(reviews.why_refusal(call), "")

    def test_both_prompts_name_it_as_the_list_spells_it(self):
        prw = shlex.quote(os.path.join(APP, "prw"))
        config = {"tickets_dir": "/Users/me/tickets", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        review = " ".join(background.prompt_of(config, API, 91, SESSION, "/own", APP).split())
        private = " ".join(selfreview.prompt({"state_dir": "/s"}, API, 91, SESSION, "review-api-91", 30, 30,
                                             APP).split())
        words = "a file of a library the repo pins, in a package cache"
        self.assertIn(f"{prw} libfile <path> [<entry>] ({words}", review)
        self.assertIn(f"{prw} libfile <path> [<entry>] ({words}", private)


if __name__ == "__main__":
    unittest.main()
