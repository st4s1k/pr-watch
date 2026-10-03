"""Push, not poll (dashboard/stream.py, watched.py): the server's event stream (GET /api/stream), the page that
listens to it in place of its polls, and the app's side (app/Stream.swift). The maintainer: "performance is
important, quick updates, callbacks, no heavy libraries and bloat"."""
import http.client
import io
import json
import os
import queue
import re
import shutil
import sys
import tempfile
import threading
import time
import unittest
import urllib.parse
import urllib.request
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import browser  # noqa: E402
import stream  # noqa: E402
from sandbox import Sandbox  # noqa: E402


def read(*path):
    with open(os.path.join(REPO, *path), encoding="utf-8") as source:
        return source.read()


class Hub(unittest.TestCase):
    """The hub alone: files in a temporary folder, no server."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-stream-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.files = {os.path.join(self.folder, name): kind for name, kind in (("events.log", "pr"), ("errors.log", "errors"))}
        self.looks = 0

    def sources(self):
        self.looks += 1
        return self.files

    def write(self, name, text):
        with open(os.path.join(self.folder, name), "a") as out:
            out.write(text)

    def test_the_apps_icon_is_no_page(self):
        hub = self.hub()
        page, icon = hub.subscribe(), hub.subscribe(page=False)
        self.assertEqual((hub.listening(), hub.pages()), (2, 1))
        hub.unsubscribe(page)
        self.assertEqual((hub.listening(), hub.pages()), (1, 0))
        hub.unsubscribe(icon)

    def hub(self, **slices):
        return stream.Hub(self.sources, slices=slices)

    def next_event(self, box):
        return box.get(timeout=browser.PATIENCE)

    def test_a_file_that_changes_is_one_event_of_its_kind_with_its_slice(self):
        self.write("events.log", "first\n")
        hub = self.hub(errors=lambda: {"errors": {"open": 1, "worst": "warning"}})
        box = hub.subscribe()
        self.addCleanup(hub.unsubscribe, box)
        self.assertTrue(box.empty(), "what is there as it connects is not news")
        self.write("events.log", "second\n")
        self.assertEqual(self.next_event(box), {"kind": "pr"})
        self.write("errors.log", "a record\n")
        self.assertEqual(self.next_event(box), {"kind": "errors", "errors": {"open": 1, "worst": "warning"}})
        self.assertLessEqual(stream.TURN, 0.25, "a change reaches the pages well within a second")

    def test_a_slice_that_fails_sends_its_kind_alone(self):
        hub = self.hub(session=lambda: 1 / 0)
        box = hub.subscribe()
        self.addCleanup(hub.unsubscribe, box)
        hub.publish("session", "session", "health")
        self.assertEqual([box.get_nowait(), box.get_nowait()], [{"kind": "session"}, {"kind": "health"}], "once per kind")

    def test_nobody_listening_looks_at_nothing_and_listening_costs_next_to_nothing(self):
        hub = self.hub()
        hub.publish("health")                             # nobody listens: nothing kept for later
        box = hub.subscribe()
        for number in range(40):                          # about as many files as an install watches
            self.files[os.path.join(self.folder, f"file-{number}")] = "pr"
        started, cpu = time.monotonic(), time.process_time()
        Sandbox.within(lambda: False, 2)
        spent = time.process_time() - cpu
        self.assertGreater(self.looks, 2, "it looks while someone listens")
        self.assertLess(spent, 0.25 * (time.monotonic() - started), "no busy wait: the loop sleeps between its looks")
        self.assertTrue(box.empty())
        hub.unsubscribe(box)
        Sandbox.within(lambda: False, 2 * stream.TURN)     # a turn under way ends
        looked = self.looks
        Sandbox.within(lambda: False, 1)
        self.assertEqual(self.looks, looked, "nobody listens: no stat at all")

    def test_a_listener_that_may_listen_no_more_is_ended(self):
        """A phone's stream ends once phone access goes off (or another network stops its listener)."""
        hub, allowed = self.hub(), [True]
        handler = type("Handler", (), {"wfile": io.BytesIO(), "send_response": lambda self, code: None,
                                       "send_header": lambda self, key, value: None, "end_headers": lambda self: None})()
        threading.Timer(0.5, lambda: (allowed.clear(), hub.publish("health"))).start()
        hub.serve(handler, alive=lambda: bool(allowed))
        self.assertEqual(hub.listening(), 0)

    def test_the_answer_is_server_sent_events_until_the_page_goes_away(self):
        class Gone(io.BytesIO):
            def flush(self):
                if b"data:" in self.getvalue():
                    raise BrokenPipeError                 # the page closed after its first event
        hub = self.hub()
        handler = type("Handler", (), {"wfile": Gone(), "headers": [],
                                       "send_response": lambda self, code: self.headers.append(("status", code)),
                                       "send_header": lambda self, key, value: self.headers.append((key, value)),
                                       "end_headers": lambda self: None})()
        threading.Timer(0.5, hub.publish, ("health",)).start()
        hub.serve(handler)
        self.assertEqual(handler.headers[:2], [("status", 200), ("Content-Type", "text/event-stream")])
        self.assertEqual(handler.wfile.getvalue().decode(), 'retry: 3000\n: open\n\ndata: {"kind": "health"}\n\n')
        self.assertEqual(hub.listening(), 0, "a page that went away no longer listens")


class Listener:
    """GET /api/stream of a running server, read in a thread: its events in a queue."""

    def __init__(self, base, token):
        address = urllib.parse.urlparse(base)
        self.connection = http.client.HTTPConnection(address.hostname, address.port, timeout=browser.PATIENCE)
        self.connection.request("GET", f"/api/stream?t={token}")
        self.answer = self.connection.getresponse()
        self.events = queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        try:
            for line in self.answer:
                if line.startswith(b"data: "):
                    self.events.put(json.loads(line[6:]))
        except (OSError, ValueError):
            pass

    def kinds_until(self, wanted):
        """The events up to the first of kind `wanted` (which is last)."""
        seen = []
        while not seen or seen[-1]["kind"] != wanted:
            seen.append(self.events.get(timeout=browser.PATIENCE))
        return seen

    def close(self):
        self.connection.close()


class Server(unittest.TestCase):
    """The dashboard's own stream: the token as every API call, a press, a review's status file, an Errors record."""

    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        cls.box.background_on()
        _, cls.base, cls.token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    def listen(self):
        """A listener once the server's own start is done."""
        Sandbox.settled(self.base, self.token)
        listener = Listener(self.base, self.token)
        self.addCleanup(listener.close)
        return listener

    def test_the_stream_needs_the_token(self):
        listener = Listener(self.base, "wrong")
        self.addCleanup(listener.close)
        self.assertEqual(listener.answer.status, 403)

    def test_a_press_a_status_file_and_an_error_reach_a_listener_as_they_happen(self):
        listener = self.listen()
        self.assertEqual((listener.answer.status, listener.answer.getheader("Content-Type")), (200, "text/event-stream"))
        request = urllib.request.Request(f"{self.base}/api/action?t={self.token}", data=b'{"action": "notify-off"}',
                                         headers={"Content-Type": "application/json"})
        urllib.request.urlopen(request, timeout=browser.PATIENCE).read()
        listener.kinds_until("health")                    # the press, and its file
        name = "pr-watch-api-209"                         # a pass starts: a read; its status file: the cards alone
        os.makedirs(os.path.join(self.box.state, "background", name), exist_ok=True)
        at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:
            json.dump({name: {"name": name, "repo": "api", "pr": 209, "session": "s-209", "limit": 30, "stay": 30,
                              "startedAt": at}}, out)
        listener.kinds_until("pr")
        with open(os.path.join(self.box.state, "background", name, "status"), "w") as out:
            out.write("3 reading the code, 9 of 19 files\n")
        session = listener.kinds_until("session")[-1]
        self.assertEqual(session["running"], ["api#209"])
        self.assertEqual(session["cards"]["api#209"]["lock"]["detail"], "reading the code, 9 of 19 files")
        with open(os.path.join(self.box.state, "errors.log"), "a") as out:
            out.write("\n")
        errors = listener.kinds_until("errors")[-1]
        self.assertEqual(set(errors), {"kind", "errors", "notices"})

    def test_a_read_of_the_page_announces_nothing_and_a_read_of_github_with_the_same_cards_only_its_times(self):
        """A file a read of /api/status writes would make every listening page read again, and again. A read of
        GitHub that brings the same cards (a lock's age moves by itself) sends only its times, which the page patches."""
        listener = self.listen()
        for fresh in ("", "&fresh=1", ""):
            urllib.request.urlopen(f"{self.base}/api/status?t={self.token}{fresh}", timeout=browser.PATIENCE).read()
        read = listener.kinds_until("read")[-1]
        self.assertEqual(set(read), {"kind", "fetchedAt", "readAt", "reading"})
        Sandbox.within(lambda: False, 2)
        found = [listener.events.get_nowait() for _ in range(listener.events.qsize())]
        self.assertEqual([event["kind"] for event in found if event["kind"] != "read"], [])

    def test_the_apps_icon_listening_alone_reads_nothing_on_github(self):
        """The app listens all day, also with no window open, shut down or in Manual: only a page that listens makes the
        server read GitHub every 20 s, as a page's own reads did before."""
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        urllib.request.urlopen(f"{base}/api/status?t={token}&fresh=1", timeout=browser.PATIENCE).read()
        icon = Listener(base, f"{token}&app=1")
        self.addCleanup(icon.close)
        def quiet():                                      # the server's own start (its first reads) is over
            before = len(box.calls())
            return Sandbox.within(lambda: len(box.calls()) != before, 3) is None and [before]
        calls = box.wait_for(quiet)[0]
        Sandbox.within(lambda: False, 25)                 # past the 20 s a page's read waits for
        self.assertEqual(len(box.calls()), calls, "no read of GitHub for the icon")


class Sources(unittest.TestCase):
    """The page and the app listen; their polls are gone."""

    def test_no_poll_of_the_page_is_left_but_the_safety_read(self):
        page = read("dashboard", "index.html")
        timers = [line for line in page.splitlines() if re.search(r"(setInterval|whileShown)\(", line) and "load()" in line]
        self.assertEqual(len(timers), 1, timers)
        self.assertIn("}, 60000);", timers[0])
        for gone in ("loadLive", "refreshDue", "/api/live"):
            self.assertNotIn(gone, page)
        self.assertIn('new EventSource(api.url("/api/stream"))', read("dashboard", "ui", "api.js"))

    def test_the_app_listens_and_reads_every_30_s_only_while_the_stream_is_down(self):
        app, events = read("app", "PRWatch.swift"), read("app", "Stream.swift")
        self.assertIn("if self?.events.connected == false { self?.poll() }", app)
        self.assertNotIn("poke", app)
        self.assertIn('if kind == "session" || kind == "read" { return }', app)
        self.assertIn("self.events.start()", app)
        for line in ('heard("open")', 'if was { heard("drop") }', "retry()", "Self.kinds(in:"):
            self.assertIn(line, events)
        self.assertIn('"$REPO_DIR"/app/*.swift', read("bin", "build-app.sh"))


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Page(unittest.TestCase):
    def test_a_dropped_stream_connects_again_and_reads_once(self):
        box = Sandbox()
        self.addCleanup(box.close)
        box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        proc, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = browser.Browser(box)
        self.addCleanup(page.close)
        page.open(f"{base}/?t={token}")
        page.wait("document.querySelectorAll('.card').length > 0")
        page.js("window.loads = 0; (real => { load = () => { loads += /streamOpened/.test(new Error().stack); return real(); }; })(load); 1")
        box.stop(proc)                                    # an update's restart: the same port and token
        _, again, _ = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(again, base)
        page.wait("loads > 0")
        Sandbox.within(lambda: False, 4)
        self.assertEqual(page.js("loads"), 1, "connected again: one read of what it missed")
        self.assertEqual(page.errors(), [])


if __name__ == "__main__":
    unittest.main()
