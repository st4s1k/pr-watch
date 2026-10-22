"""A dashboard runs the code on disk, never an older one nor a mix (dashboard/newcode.py): when it restarts on new code,
that a restart begun while an update runs waits for its end, and that one stopped meanwhile starts no server. The code
on disk, the update, the hand-over and the clock are given; no server started (tests/test_update.py starts real ones)."""
import os
import sys
import threading
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import newcode  # noqa: E402


class Clock:
    def __init__(self):
        self.now = 0.0

    def __call__(self):
        return self.now


class OnNewCode(unittest.TestCase):

    def setUp(self):
        self.on_disk, self.allowed, self.restarts = "v1.0.0", True, []

    def how(self, started="v1.0.0"):
        return started, lambda: self.on_disk, lambda: self.allowed, lambda: self.restarts.append(self.on_disk)

    def test_the_code_it_started_on_is_no_restart(self):
        self.assertFalse(newcode.restart_if_moved(*self.how()))
        self.assertEqual(self.restarts, [])

    def test_new_code_restarts_it_when_it_may(self):
        self.on_disk = "v1.1.0"
        self.allowed = False                               # asked already
        self.assertFalse(newcode.restart_if_moved(*self.how()))
        self.allowed = True
        self.assertTrue(newcode.restart_if_moved(*self.how()))
        self.assertEqual(self.restarts, ["v1.1.0"])

    def test_code_that_cannot_be_told_is_no_restart(self):
        def broken():
            raise RuntimeError("git rev-parse: not a git repository")
        started, _, may, restart = self.how()
        self.assertFalse(newcode.restart_if_moved(started, broken, may, restart))
        self.assertFalse(newcode.restart_if_moved(None, lambda: "v1.1.0", may, restart))
        self.assertEqual(self.restarts, [])

    def test_a_request_to_a_server_on_older_code_restarts_it(self):
        clock = Clock()
        request = newcode.Requests(*self.how(), every=1, clock=clock)
        request()
        self.assertEqual(self.restarts, [])
        self.on_disk = "v1.1.0"                            # swapped right after that look
        clock.now = 0.5
        request()                                          # the last look still holds
        self.assertEqual(self.restarts, [])
        clock.now = 1.0
        request()
        self.assertEqual(self.restarts, ["v1.1.0"])

    def test_a_server_that_cannot_restart_does_nothing_at_a_request(self):
        self.on_disk = "v1.1.0"
        newcode.follow(None, *self.how()[1:])()
        self.assertEqual(self.restarts, [])


class PageDuringUpdate(unittest.TestCase):
    """A server whose code on disk moved builds no page: its lists are the old ones, the files the new ones."""

    def test_a_page_is_built_while_the_code_is_the_one_it_started_on(self):
        code, body, headers = newcode.page_or_wait("v1", lambda: "v1", lambda: b"<html>page</html>")
        self.assertEqual((code, body, headers), (200, b"<html>page</html>", {}))

    def test_no_page_is_built_once_the_code_on_disk_moved(self):
        built = []
        code, body, headers = newcode.page_or_wait("v1", lambda: "v2", lambda: built.append(1))
        self.assertEqual((code, built, headers["Retry-After"]), (503, [], "1"))
        self.assertIn(b"PR Watch is updating", body)
        self.assertIn(b'http-equiv="refresh"', body)

    def test_code_that_cannot_be_told_still_builds_the_page(self):
        def broken():
            raise OSError("no")
        self.assertEqual(newcode.page_or_wait("v1", broken, lambda: b"x")[0], 200)
        self.assertEqual(newcode.page_or_wait(None, lambda: "v2", lambda: b"x")[0], 200)


class Restart(unittest.TestCase):
    """A restart begun before the update's swap (or after it) starts the new server only once the update is done; one
    stopped meanwhile (a start took this server's place, or Quit) starts none."""

    def setUp(self):
        self.updating, self.handed = threading.Event(), threading.Event()
        self.updating.set()
        self.hand_overs = []
        self.restart = newcode.Restart(self.updating.is_set, lambda: (self.hand_overs.append(1), self.handed.set()),
                                       turn=0.01)

    def test_a_restart_begun_while_an_update_runs_waits_for_its_end(self):
        self.restart.begin()
        self.assertFalse(self.handed.wait(0.3), "it waits while the update runs")
        self.updating.clear()                              # the swap and the re-apply are done
        self.assertTrue(self.handed.wait(5), "then it hands over")
        self.restart.before_exit()                         # the new server started: the old one may end
        self.assertTrue(self.restart.handed_over.is_set())

    def test_it_is_begun_once(self):
        self.updating.clear()
        self.assertTrue(self.restart.may())
        for _ in range(3):                                 # its loop, the update's signal and a request at one moment
            self.restart.begin()
        self.assertFalse(self.restart.may())
        self.assertTrue(self.handed.wait(5))
        self.restart.before_exit()
        self.assertEqual(self.hand_overs, [1])

    def test_one_stopped_while_it_waits_starts_no_server_and_lets_the_old_one_end(self):
        self.restart.begin()
        self.restart.stop()                                # SIGTERM: a start took its place
        self.restart.before_exit(wait=3600)                # returns at once: no hand-over comes
        self.updating.clear()
        self.assertFalse(self.handed.wait(0.3))
        self.assertEqual(self.hand_overs, [])

    def test_no_update_running_lets_it_go_at_once(self):
        newcode.wait_for_update_end(lambda: False, turn=3600)

    def test_an_update_that_cannot_be_told_counts_as_none(self):
        def broken():
            raise OSError("state folder gone")
        newcode.wait_for_update_end(broken, turn=3600)


if __name__ == "__main__":
    unittest.main()
