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
        self.assertEqual(self.pairs(), ["-e", f"DOCKER_CONFIG={self.state}/docker", "-e", f"DOCKER_HOST={SOCKET}"])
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
        self.assertEqual(self.pairs(), ["-e", f"DOCKER_CONFIG={self.state}/docker"])
        self.install({"currentContext": "desktop-linux"}, context=("desktop-linux", SOCKET))
        self.assertEqual(self.pairs({"DOCKER_HOST": "tcp://x"}), ["-e", f"DOCKER_CONFIG={self.state}/docker"])

    def test_own_docker_config_folder_is_the_source(self):
        own = os.path.join(self.tmp, "own")
        self.install({"auths": {"quay.io": {}}}, folder=own)
        self.pairs({"DOCKER_CONFIG": own})
        self.assertEqual(self.written()["auths"], {"quay.io": {}})
        self.assertEqual(self.written()["cliPluginsExtraDirs"], [os.path.join(own, "cli-plugins")])

    def test_a_config_that_does_not_read_is_taken_as_empty(self):
        os.makedirs(self.source)
        with open(os.path.join(self.source, "config.json"), "w") as out:
            out.write("{not json")
        self.assertEqual(self.pairs(), ["-e", f"DOCKER_CONFIG={self.state}/docker"])
        self.assertNotIn("credsStore", self.written())


if __name__ == "__main__":
    unittest.main()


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
