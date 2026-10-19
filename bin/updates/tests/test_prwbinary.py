"""bin/prw, the Rust binary of PR Watch's own commands, put in a checkout (prwbinary.py): built with cargo when there is
one, else the release's prebuilt, its SHA-256 checked; nothing built or downloaded when it is current. Temporary
folders, gh and cargo replaced. Seconds."""
import hashlib
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import prwbinary  # noqa: E402

BINARY = b"\xcf\xfa\xed\xfe the binary"


class Case(unittest.TestCase):

    def setUp(self):
        self.repo = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.repo, True)
        os.makedirs(os.path.join(self.repo, "bin"))
        os.makedirs(os.path.join(self.repo, "rust", "prw", "src"))
        self.source = os.path.join(self.repo, "rust", "prw", "src", "main.rs")
        with open(self.source, "w") as out:
            out.write("fn main() {}\n")
        self.prw = os.path.join(self.repo, "bin", "prw")
        self.wanted = hashlib.sha256(BINARY).hexdigest()
        self.asked = []                                  # the gh calls
        self.checksum = self.wanted                      # what the release's .sha256 says
        for patch in (mock.patch.object(prwbinary, "cargo", return_value=None),
                      mock.patch.object(prwbinary, "tag_of", return_value="v1.2.3"),
                      mock.patch.object(prwbinary, "upstream", return_value=("github.com", "acme/pr-watch")),
                      mock.patch.object(prwbinary.github, "gh_run", side_effect=self.gh)):
            patch.start()
            self.addCleanup(patch.stop)

    def gh(self, host, args, **kwargs):
        """`gh release download <tag> -R … -p <name> -D <folder>`: writes the binary or its checksum there."""
        self.asked.append(args)
        name, folder = args[args.index("-p") + 1], args[args.index("-D") + 1]
        with open(os.path.join(folder, name), "wb" if name == "prw-v1.2.3" else "w") as out:
            out.write(BINARY if name == "prw-v1.2.3" else f"{self.checksum}  {name}\n")

    def installed(self):
        with open(self.prw, "rb") as source:
            return source.read()


class Downloads(Case):

    def test_with_no_cargo_the_releases_binary_is_installed_executable(self):
        said = prwbinary.get(self.repo)
        self.assertEqual((self.installed(), os.stat(self.prw).st_mode & 0o777), (BINARY, 0o755))
        self.assertIn("v1.2.3", said)
        self.assertEqual([call[:2] for call in self.asked], [["release", "download"]] * 2)
        self.assertEqual([call[2] for call in self.asked], ["v1.2.3"] * 2)

    def test_a_binary_that_does_not_match_its_sha256_is_not_installed(self):
        self.checksum = "0" * 64
        with self.assertRaises(RuntimeError) as why:
            prwbinary.get(self.repo)
        self.assertIn("SHA-256", str(why.exception))
        self.assertFalse(os.path.exists(self.prw))

    def test_a_failed_download_raises_with_why(self):
        with mock.patch.object(prwbinary.github, "gh_run", side_effect=RuntimeError("no network")):
            with self.assertRaises(RuntimeError) as why:
                prwbinary.get(self.repo)
        self.assertIn("no network", str(why.exception))
        self.assertFalse(os.path.exists(self.prw))


class Current(Case):

    def test_a_binary_newer_than_every_source_asks_for_nothing(self):
        with open(self.prw, "wb") as out:
            out.write(BINARY)
        os.utime(self.source, (1, 1))
        said = prwbinary.get(self.repo)
        self.assertEqual((self.asked, self.installed()), ([], BINARY))
        self.assertIn("up to date", said)

    def test_a_source_newer_than_the_binary_gets_it_again(self):
        with open(self.prw, "wb") as out:
            out.write(b"old")
        os.utime(self.prw, (1, 1))
        prwbinary.get(self.repo)
        self.assertEqual(self.installed(), BINARY)

    def test_what_cargo_builds_in_target_is_no_source(self):
        with open(self.prw, "wb") as out:
            out.write(BINARY)
        os.utime(self.prw, (1, 1))
        os.makedirs(os.path.join(self.repo, "rust", "target", "release"))
        os.utime(self.source, (0, 0))
        with open(os.path.join(self.repo, "rust", "target", "release", "prw"), "wb") as out:
            out.write(b"built")
        self.assertIn("up to date", prwbinary.get(self.repo))


class Builds(Case):

    def test_with_cargo_it_builds_and_copies_the_binary(self):
        def build(command, **kwargs):
            target = os.path.join(kwargs["env"]["CARGO_TARGET_DIR"], "release")
            os.makedirs(target, exist_ok=True)
            with open(os.path.join(target, "prw"), "wb") as out:
                out.write(BINARY)
            return mock.Mock(returncode=0, stderr="")
        with mock.patch.object(prwbinary, "cargo", return_value="/x/cargo"), \
                mock.patch.object(prwbinary.subprocess, "run", side_effect=build) as run:
            said = prwbinary.get(self.repo)
        self.assertEqual(run.call_args.args[0][:4], ["/x/cargo", "build", "--release", "--locked"])
        self.assertFalse(os.path.exists(os.path.join(self.repo, "rust", "target")), "built outside the checkout")
        self.assertEqual((self.installed(), self.asked), (BINARY, []))
        self.assertIn("built", said)

    def test_a_failed_build_raises_with_cargos_words(self):
        with mock.patch.object(prwbinary, "cargo", return_value="/x/cargo"), \
                mock.patch.object(prwbinary.subprocess, "run",
                                  return_value=mock.Mock(returncode=101, stderr="error: boom")):
            with self.assertRaises(RuntimeError) as why:
                prwbinary.get(self.repo)
        self.assertIn("boom", str(why.exception))


if __name__ == "__main__":
    unittest.main()
