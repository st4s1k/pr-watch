"""Headless Chrome for the page tests, driven over --remote-debugging-pipe: no extra packages and no port.

Chrome runs with its own profile folder inside the sandbox, a mock keychain and basic password storage (so macOS
never asks for the keychain), no background networking and reduced motion. Without Google Chrome the page tests
are skipped (CHROME=/path/to/chrome for another one).

    with Browser(box) as page:
        page.open(url); page.wait("document.querySelector('.card')"); page.js("document.title")
"""
import json
import os
import select
import signal
import subprocess
import tempfile
import time

CHROME = os.environ.get("CHROME") or "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"


def available():
    return os.access(CHROME, os.X_OK)


class BrowserError(RuntimeError):
    pass


# A busy Mac (the suite at TEST_JOBS=6 and a build beside it) answers slower: Chrome gets this long for one answer
# and a page this long for what a test waits for. Both return as soon as they have it; only a failure waits it out.
ANSWER = 90
PATIENCE = 60
STARTS = 2


class Browser:
    def __init__(self, box, width=1240, height=900, gpu=True):
        """gpu=False draws without the GPU: the same pixels every time (the README pictures)."""
        self.box, self.size, self.gpu = box, (width, height), gpu
        self.proc = self.writer = self.reader = None
        for tries_left in reversed(range(STARTS)):        # a busy Mac: Chrome may die or stay mute while it starts
            try:
                self.start()
                return
            except BrowserError:
                self.close()
                if not tries_left:
                    raise
            except BaseException:
                self.close()
                raise

    def start(self):
        """One Chrome with one page, attached; BrowserError when it does not come up."""
        self.next_id, self.buffer, self.session = 0, b"", None
        width, height = self.size
        to_chrome, self.writer = os.pipe()                # Chrome reads commands on its fd 3 ...
        self.reader, from_chrome = os.pipe()              # ... and answers on its fd 4
        args = [CHROME, "--headless=new", "--remote-debugging-pipe", "--use-mock-keychain", "--password-store=basic",
                f"--user-data-dir={tempfile.mkdtemp(prefix='chrome-', dir=self.box.home)}", "--no-first-run",
                "--no-default-browser-check", "--disable-default-apps", "--disable-extensions", "--disable-sync",
                "--disable-background-networking", "--disable-component-update", "--metrics-recording-only",
                "--force-prefers-reduced-motion", "--force-device-scale-factor=1", "--hide-scrollbars",
                f"--window-size={width},{height}", *([] if self.gpu else ["--disable-gpu"]),
                "about:blank"]
        # the shell puts the two pipe ends on fd 3 and 4, then becomes Chrome
        self.proc = subprocess.Popen(["/bin/sh", "-c", f'exec "$@" 3<&{to_chrome} 4>&{from_chrome}', "chrome", *args],
                                     pass_fds=(to_chrome, from_chrome), env=self.box.env, stdin=subprocess.DEVNULL,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        self.box.processes.append(self.proc)              # the sandbox stops it too, also after a Ctrl-C
        os.close(to_chrome)
        os.close(from_chrome)
        target = self.call("Target.createTarget", {"url": "about:blank"})["targetId"]
        self.session = self.call("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
        self.call("Page.enable")
        self.call("Runtime.enable")
        # every page records its uncaught errors, so a test can say none happened
        self.call("Page.addScriptToEvaluateOnNewDocument", {"source": "window.__errors = [];"
                  "addEventListener('error', e => window.__errors.push(String(e.message)));"
                  "addEventListener('unhandledrejection', e => window.__errors.push(String(e.reason)));"})

    # ---------- the pipe ----------
    def call(self, method, params=None, timeout=ANSWER, browser=False):
        self.next_id += 1
        message = {"id": self.next_id, "method": method, "params": params or {}}
        if self.session and not browser:
            message["sessionId"] = self.session
        try:
            os.write(self.writer, json.dumps(message).encode() + b"\0")
        except OSError as failure:                        # Chrome died before it read it
            raise BrowserError(f"Chrome closed the pipe ({failure})") from failure
        end = time.time() + timeout
        while True:
            answer = self.receive(end)
            if answer.get("id") == self.next_id:
                if "error" in answer:
                    raise BrowserError(f"{method}: {answer['error']}")
                return answer.get("result", {})

    def receive(self, end):
        while b"\0" not in self.buffer:
            left = end - time.time()
            if left <= 0 or not select.select([self.reader], [], [], left)[0]:
                raise BrowserError("Chrome did not answer in time")
            chunk = os.read(self.reader, 1 << 16)
            if not chunk:
                raise BrowserError("Chrome closed the pipe")
            self.buffer += chunk
        raw, self.buffer = self.buffer.split(b"\0", 1)
        return json.loads(raw)

    # ---------- what the tests use ----------
    def js(self, expression, timeout=ANSWER):
        """The value of a JavaScript expression in the page (promises are awaited)."""
        result = self.call("Runtime.evaluate", {"expression": expression, "returnByValue": True, "awaitPromise": True},
                           timeout=timeout)
        if "exceptionDetails" in result:
            details = result["exceptionDetails"]
            raise BrowserError((details.get("exception") or {}).get("description") or details.get("text"))
        return result["result"].get("value")

    def wait(self, expression, timeout=PATIENCE):
        """Waits until the expression is truthy; returns its value."""
        end = time.time() + timeout
        while True:
            value = self.js(expression)
            if value:
                return value
            if time.time() > end:
                raise AssertionError(f"never true: {expression}")
            time.sleep(0.1)

    def open(self, url, before=None):
        """Opens the page; `before` is a script that runs before the page's own (e.g. storage that throws)."""
        if before:
            self.call("Page.addScriptToEvaluateOnNewDocument", {"source": before})
        self.call("Page.navigate", {"url": url})
        self.wait("document.readyState === 'complete'")

    def dark(self, on):
        """macOS in dark (True) or light (False) mode, as the page's prefers-color-scheme sees it."""
        self.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-color-scheme",
                                                               "value": "dark" if on else "light"}]})

    def local(self, zone, locale="en-GB"):
        """The time zone and the language the page runs in, as if macOS were set so."""
        self.call("Emulation.setTimezoneOverride", {"timezoneId": zone})
        self.call("Emulation.setLocaleOverride", {"locale": locale})

    def key(self, name, code, shift=False):
        """A real key press (Tab: key "Tab", code 9), so the page sees keyboard focus (:focus-visible)."""
        for kind in ("keyDown", "keyUp"):
            event = {"type": kind, "key": name, "code": name, "windowsVirtualKeyCode": code, "modifiers": 8 if shift else 0}
            if kind == "keyDown" and name == "Enter":
                event["text"] = "\r"                     # what makes Enter press a button
            self.call("Input.dispatchKeyEvent", event)

    def click(self, selector):
        """A click where a person can click: a hidden element (Settings' Save before a change) fails the test."""
        self.wait(f"!!document.querySelector({json.dumps(selector)})")
        if self.js(f"!!document.querySelector({json.dumps(selector)}).closest('[hidden]')"):
            raise AssertionError(f"clicked {selector} while it is hidden")
        self.js(f"document.querySelector({json.dumps(selector)}).click()")

    def errors(self):
        return self.js("window.__errors") or []

    def close(self):
        proc = self.proc
        if proc and proc.poll() is None:
            try:
                self.call("Browser.close", timeout=5, browser=True)
            except (BrowserError, OSError):
                pass
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=10)
        if proc:
            try:                                          # a helper that outlived the browser would write into
                os.killpg(proc.pid, signal.SIGKILL)       # the sandbox after it is deleted
            except (ProcessLookupError, PermissionError):
                pass
        for fd in (self.writer, self.reader):
            try:
                os.close(fd)
            except (OSError, TypeError):
                pass
        self.writer = self.reader = None

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
