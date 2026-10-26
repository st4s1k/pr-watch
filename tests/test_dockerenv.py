"""The Docker config of PR Watch's sessions (bin/core/dockerenv.py): Docker Desktop's credential helper reaches into
its app data and macOS asks "tmux would like to access data from other apps". A session gets its own DOCKER_CONFIG in
the state folder, yours without `credsStore: desktop`; saved logins are read from the keychain. No Docker folder:
nothing changes. A temporary HOME and state folder; seconds."""
import hashlib
import json
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import dockerenv  # noqa: E402

SOCKET = "unix:///h/.docker/run/docker.sock"


class DockerConfig(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-dockerenv-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home, self.state = os.path.join(self.tmp, "home"), os.path.join(self.tmp, "state")
        self.source = os.path.join(self.home, ".docker")

    def install(self, config, folder=None, context=None):
        """Your Docker folder with `config` as config.json and, when `context` is given, that context's endpoint."""
        folder = folder or self.source
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "config.json"), "w") as out:
            json.dump(config, out)
        if context:
            name, host = context
            meta = os.path.join(folder, "contexts", "meta", hashlib.sha256(name.encode()).hexdigest())
            os.makedirs(meta)
            with open(os.path.join(meta, "meta.json"), "w") as out:
                json.dump({"Name": name, "Endpoints": {"docker": {"Host": host}}}, out)

    def pairs(self, environ=None):
        return dockerenv.pairs(self.state, environ or {}, self.home)

    def written(self):
        with open(os.path.join(self.state, "docker", "config.json")) as config:
            return json.load(config)

    def test_no_logins_gives_docker_config_without_creds_store_and_the_context_s_endpoint(self):
        self.install({"auths": {}, "credsStore": "desktop", "currentContext": "desktop-linux"},
                     context=("desktop-linux", SOCKET))
        self.assertEqual(self.pairs(), ["-e", f"DOCKER_CONFIG={self.state}/docker", "-e", f"DOCKER_HOST={SOCKET}",
                                        "-e", f"{dockerenv.FROM}={self.source}"])
        config = self.written()
        self.assertNotIn("credsStore", config)
        self.assertNotIn("currentContext", config)
        self.assertEqual(config["cliPluginsExtraDirs"], [os.path.join(self.source, "cli-plugins")])

    def test_saved_logins_give_creds_store_osxkeychain(self):
        self.install({"auths": {"ghcr.io": {}}, "credsStore": "desktop",
                      "credHelpers": {"x.io": "desktop", "y.io": "ecr-login"}})
        self.pairs()
        config = self.written()
        self.assertEqual(config["credsStore"], "osxkeychain")
        self.assertEqual(config["auths"], {"ghcr.io": {}})
        self.assertEqual(config["credHelpers"], {"x.io": "osxkeychain", "y.io": "ecr-login"})

    def test_no_docker_folder_gives_neither(self):
        self.assertEqual(self.pairs(), [])
        self.assertFalse(os.path.exists(self.state))

    def test_default_context_and_own_docker_host_set_no_docker_host(self):
        self.install({"credsStore": "desktop"})
        self.assertEqual(self.pairs(), ["-e", f"DOCKER_CONFIG={self.state}/docker", "-e", f"{dockerenv.FROM}={self.source}"])
        self.install({"currentContext": "desktop-linux"}, context=("desktop-linux", SOCKET))
        self.assertEqual(self.pairs({"DOCKER_HOST": "tcp://x"}),
                         ["-e", f"DOCKER_CONFIG={self.state}/docker", "-e", f"{dockerenv.FROM}={self.source}"])

    def test_own_docker_config_folder_is_the_source(self):
        own = os.path.join(self.tmp, "own")
        self.install({"auths": {"quay.io": {}}}, folder=own)
        self.pairs({"DOCKER_CONFIG": own})
        self.assertEqual(self.written()["auths"], {"quay.io": {}})
        self.assertEqual(self.written()["cliPluginsExtraDirs"], [os.path.join(own, "cli-plugins")])

    def test_a_sessions_own_folder_is_never_the_source(self):
        old = os.path.join(self.tmp, "old-state", "docker")
        self.install({"auths": {"quay.io": {}}})
        self.install({"credsStore": "desktop"}, folder=old)
        environ = {"DOCKER_CONFIG": old, dockerenv.FROM: self.source}
        self.assertEqual(self.pairs(environ)[:2], ["-e", f"DOCKER_CONFIG={self.state}/docker"])
        self.assertEqual(self.written()["auths"], {"quay.io": {}})
        self.assertNotIn("old-state", json.dumps(self.written()))

    def test_the_session_is_told_where_its_folder_came_from(self):
        self.install({"credsStore": "desktop"})
        self.assertIn(f"{dockerenv.FROM}={self.source}", self.pairs())

    def test_a_config_that_does_not_read_is_taken_as_empty(self):
        os.makedirs(self.source)
        with open(os.path.join(self.source, "config.json"), "w") as out:
            out.write("{not json")
        self.assertEqual(self.pairs()[:2], ["-e", f"DOCKER_CONFIG={self.state}/docker"])
        self.assertNotIn("credsStore", self.written())


class StandInHelper(unittest.TestCase):
    """Jib reads ~/.docker/config.json whatever DOCKER_CONFIG says and runs docker-credential-desktop from the PATH:
    a session's PATH starts with a folder holding a stand-in of that name, which forwards to osxkeychain."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-standin-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home, self.state = os.path.join(self.tmp, "home"), os.path.join(self.tmp, "state")
        self.real = os.path.join(self.tmp, "real")
        os.makedirs(self.real)

    def config(self, content):
        os.makedirs(os.path.join(self.home, ".docker"))
        with open(os.path.join(self.home, ".docker", "config.json"), "w") as out:
            json.dump(content, out)

    def keychain(self):
        """A fake docker-credential-osxkeychain that prints its args and stdin, and exits 3."""
        path = os.path.join(self.real, "docker-credential-osxkeychain")
        with open(path, "w") as out:
            out.write('#!/bin/sh\necho "args:$*"\ncat\nexit 3\n')
        os.chmod(path, 0o755)

    def run_helper(self, folder, *args, stdin=""):
        import subprocess
        env = {"PATH": f"{folder}:{self.real}:/usr/bin:/bin"}
        return subprocess.run([os.path.join(folder, "docker-credential-desktop"), *args], input=stdin, env=env,
                              capture_output=True, text=True)

    def folder(self):
        return dockerenv.stand_in_folder(self.state, {}, self.home)

    def test_the_stand_in_forwards_args_stdin_and_exit_code_to_osxkeychain(self):
        self.config({"credsStore": "desktop"})
        self.keychain()
        folder = self.folder()
        self.assertEqual(folder, os.path.join(self.state, "docker-bin"))
        done = self.run_helper(folder, "get", stdin="ghcr.io")
        self.assertEqual((done.stdout, done.returncode), ("args:get\nghcr.io", 3))

    def test_credHelpers_names_get_a_stand_in_and_osxkeychain_never(self):
        self.config({"credHelpers": {"a.io": "desktop", "b.io": "osxkeychain", "c.io": "ecr-login"}})
        folder = self.folder()
        self.assertEqual(sorted(os.listdir(folder)), ["docker-credential-desktop", "open"])

    def test_without_osxkeychain_get_finds_nothing_and_list_is_empty(self):
        self.config({"credsStore": "desktop"})
        folder = self.folder()
        got = self.run_helper(folder, "get", stdin="ghcr.io")
        self.assertEqual((got.stdout.strip(), got.returncode), ("credentials not found in native keychain", 1))
        listed = self.run_helper(folder, "list")
        self.assertEqual((listed.stdout.strip(), listed.returncode), ("{}", 0))
        self.assertEqual(self.run_helper(folder, "store", stdin="{}").returncode, 0)
        self.assertEqual(self.run_helper(folder, "erase", stdin="x").returncode, 0)

    def test_no_such_helper_gives_only_open(self):
        self.config({"credsStore": "ecr-login"})
        self.assertEqual(os.listdir(self.folder()), ["open"])

    def fake_open(self):
        """A stand-in for /usr/bin/open that prints the Docker marks of its environment and its arguments. Never the
        real open: it would show a window."""
        path = os.path.join(self.real, "fake-open")
        with open(path, "w") as out:
            out.write('#!/bin/sh\necho "config:${DOCKER_CONFIG-unset} from:${PR_WATCH_DOCKER_FROM-unset} args:$*"\n')
        os.chmod(path, 0o755)
        return path

    def run_open(self, folder, environ, *args):
        import subprocess
        env = {"PATH": "/usr/bin:/bin", "HOME": self.home, dockerenv.OPEN_FROM: self.fake_open(), **environ}
        return subprocess.run([os.path.join(folder, "open"), *args], env=env, capture_output=True, text=True).stdout.strip()

    def test_open_runs_without_the_sessions_docker_config(self):
        self.config({"auths": {}})
        folder = self.folder()
        session = {"DOCKER_CONFIG": "/old/docker", dockerenv.FROM: "/x/own"}
        self.assertEqual(self.run_open(folder, session, "-a", "Docker"), "config:/x/own from:unset args:-a Docker")
        session[dockerenv.FROM] = os.path.join(self.home, ".docker")
        self.assertEqual(self.run_open(folder, session, "-a", "Docker"), "config:unset from:unset args:-a Docker")
        self.assertEqual(self.run_open(folder, {}, "x"), "config:unset from:unset args:x")

    def test_no_docker_folder_gives_no_folder(self):
        self.assertEqual(self.folder(), "")
        self.assertFalse(os.path.exists(self.state))

    def test_the_session_path_starts_with_the_stand_in_folder(self):
        from unittest import mock
        from reviews import launch
        self.config({"credsStore": "desktop"})
        top = mock.Mock()
        top.gh_path.return_value = "/g/gh"
        with mock.patch.dict(os.environ, {"HOME": self.home, "PATH": "/w/one"}, clear=True):
            folders = launch.pane_path(top, "/c/claude", self.state).split(":")
            plain = launch.pane_path(top, "/c/claude").split(":")
        self.assertEqual(folders[0], os.path.join(self.state, "docker-bin"))
        self.assertEqual(folders[1:], plain)


if __name__ == "__main__":
    unittest.main()


class GivenBack(unittest.TestCase):
    """What a session spawns (sessionenv.outside) gets your Docker config back, not the session's own."""

    def test_outside_gives_back_your_docker_config(self):
        from core import sessionenv
        home = os.path.join(os.path.expanduser("~"), ".docker")
        given = sessionenv.outside({"DOCKER_CONFIG": "/old/docker", dockerenv.FROM: home, "TMUX": "x", "A": "1"})
        self.assertEqual(given, {"A": "1"})
        given = sessionenv.outside({"DOCKER_CONFIG": "/old/docker", dockerenv.FROM: "/x", "A": "1"})
        self.assertEqual(given, {"DOCKER_CONFIG": "/x", "A": "1"})
        self.assertEqual(sessionenv.outside({"DOCKER_CONFIG": "/mine", "A": "1"}), {"DOCKER_CONFIG": "/mine", "A": "1"})


class DockerOnThePath(unittest.TestCase):
    """A session's PATH (reviews/launch.py pane_path) puts the folder of the `docker` CLI right after claude's and
    gh's, so jib's dockerBuild finds it even where the watcher's own PATH has /usr/local/bin last."""

    def test_the_docker_folder_comes_before_the_watchers_own_path(self):
        from unittest import mock
        from reviews import launch
        tmp = tempfile.mkdtemp(prefix="pr-watch-dockerpath-")
        self.addCleanup(shutil.rmtree, tmp, True)
        fake = os.path.join(tmp, "dockerbin", "docker")
        os.makedirs(os.path.dirname(fake))
        open(fake, "w").close()
        os.chmod(fake, 0o755)
        top = mock.Mock()
        top.gh_path.return_value = "/g/gh"
        with mock.patch.dict(os.environ, {"PR_WATCH_DOCKER": fake, "PATH": "/w/one:/w/two"}):
            folders = launch.pane_path(top, "/c/claude").split(":")
        self.assertEqual(folders[:3], ["/c", "/g", os.path.dirname(fake)])
        self.assertLess(folders.index(os.path.dirname(fake)), folders.index("/w/one"))


class LoginShellPath(unittest.TestCase):
    """A session's PATH ends with the login shell's, so a tool in /usr/local/bin is found."""

    def test_the_login_shells_folders_are_on_the_session_path(self):
        from unittest import mock
        from core import loginpath
        from reviews import launch
        tmp = tempfile.mkdtemp(prefix="pr-watch-loginpath-")
        self.addCleanup(shutil.rmtree, tmp, True)
        shell = os.path.join(tmp, "shell")
        with open(shell, "w") as handle:
            handle.write('#!/bin/sh\n[ "$1" = -l ] && printf %s "/login/only:/w/one"\n')
        os.chmod(shell, 0o755)
        loginpath._asked.cache_clear()
        self.addCleanup(loginpath._asked.cache_clear)
        top = mock.Mock()
        top.gh_path.return_value = "/g/gh"
        with mock.patch.dict(os.environ, {"SHELL": shell, "PATH": "/w/one"}):
            folders = launch.pane_path(top, "/c/claude").split(":")
        self.assertIn("/login/only", folders)
        self.assertEqual(folders.count("/w/one"), 1)
