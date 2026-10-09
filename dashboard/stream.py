"""Push, not poll: GET /api/stream, one Server-Sent Events stream per page, panel, phone or app (stdlib only).

The hub looks at the files the pages show (watched.py says which, and what kind of change each is) every TURN while
someone listens, and sends one small event per change: {"kind": "pr" | "session" | "health" | "errors" | "update" |
"config" | "ui" | "pulse", ...}, with that kind's slice when the server gives one (the reviewing cards for "session",
the Errors badge for "errors"), never the whole state. The cards come from the watcher's check, which writes them
whole: a "pr" event. A press in the server publishes its own. With nobody listening the loop waits: no stat at all.

    hub = Hub(sources, slices)          sources() -> {path: kind}; slices {kind: () -> dict}
    hub.serve(handler, alive)           answers one GET /api/stream until the other end goes away (or alive() fails)
    hub.publish("health")               a change the files do not show (a press)
"""
import json
import os
import queue
import threading
import time

TURN = 0.25             # seconds between two looks at the files
BEAT = 15               # a comment line this often while nothing changes: a connection gone is seen on both ends
RETRY_MS = 3000         # how soon a page's EventSource connects again after a drop
HEADERS = (("Content-Type", "text/event-stream"), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff"))


def stamp_of(path):
    """What tells a change: the time and size of a file, of a folder its entries (files written whole are renamed in
    place, which moves the folder's time); None while it is missing."""
    try:
        found = os.stat(path)
    except OSError:
        return None
    return found.st_mtime_ns, found.st_size


class Hub:
    def __init__(self, sources, slices=None, beat=None):
        self.sources, self.slices = sources, slices or {}
        self.beat = beat                                  # a listener is still there (the server's idle timer)
        self.listeners = set()                            # a page, the panel, a phone or the app's icon each
        self.seen = {}
        self.lock = threading.Condition()
        self.thread = None

    def look(self):
        """{path: (kind, stamp)} for what the server watches now."""
        try:
            return {path: (kind, stamp_of(path)) for path, kind in self.sources().items()}
        except Exception:                                 # a half-written list of sessions: the next turn
            return self.seen

    def subscribe(self):
        box = queue.Queue(maxsize=64)
        with self.lock:
            if not self.listeners:
                self.seen = self.look()                   # what is there as the first one connects is not news
            self.listeners.add(box)
            if self.thread is None:
                self.thread = threading.Thread(target=self.run, daemon=True)
                self.thread.start()
            self.lock.notify_all()
        return box

    def unsubscribe(self, box):
        with self.lock:
            self.listeners.discard(box)

    def listening(self):
        with self.lock:
            return len(self.listeners)

    def publish(self, *kinds):
        """One event per kind, to everyone listening; a kind with a slice carries it."""
        with self.lock:
            boxes = list(self.listeners)
        if not boxes:
            return
        for kind in dict.fromkeys(kinds):
            event = {"kind": kind}
            if kind in self.slices:
                try:
                    event.update(self.slices[kind]())
                except Exception:                         # no slice: the kind alone, and the page reads
                    pass
            for box in boxes:
                try:
                    box.put_nowait(event)
                except queue.Full:                        # a listener that reads nothing: it reads all once back
                    pass

    def changes(self):
        """The kinds whose files changed since the last turn (in the order the table names them)."""
        now = self.look()
        kinds = [kind for path, (kind, stamp) in now.items() if stamp != self.seen.get(path, (kind, None))[1]]
        self.seen = now
        return list(dict.fromkeys(kinds))

    def run(self):
        while True:
            with self.lock:
                while not self.listeners:
                    self.lock.wait()
            time.sleep(TURN)
            with self.lock:
                changed = self.changes()
            if changed:
                self.publish(*changed)

    def serve(self, handler, alive=None):
        """GET /api/stream: the events as they come, a comment line every BEAT, until the other end goes away or
        alive() says this listener may listen no more (a phone after phone access went off)."""
        handler.send_response(200)
        for key, value in HEADERS:
            handler.send_header(key, value)
        handler.end_headers()
        handler.close_connection = True
        box = self.subscribe()
        try:
            handler.wfile.write(f"retry: {RETRY_MS}\n: open\n\n".encode())
            while alive is None or alive():
                try:
                    event = box.get(timeout=BEAT)
                except queue.Empty:
                    event = None
                handler.wfile.write(f"data: {json.dumps(event)}\n\n".encode() if event else b": beat\n\n")
                handler.wfile.flush()
                if self.beat:
                    self.beat()
        except (OSError, ValueError):                     # the page closed, or the server stops
            pass
        finally:
            self.unsubscribe(box)
