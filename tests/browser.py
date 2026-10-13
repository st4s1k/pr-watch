"""Headless Chrome for the page tests, driven over --remote-debugging-pipe: no extra packages and no port.

One Chrome per test process (a part of tests/run.sh), started at its first page and ended when the process ends;
each page is a browser context of its own (CDP Target.createBrowserContext: its own cookies, storage and cache, as a
new Chrome), so a test never sees what an earlier test left in the browser. Chrome runs with its own folder (its
profile, HOME and TMPDIR), a mock keychain and basic password storage (so macOS never asks for the keychain), no
background networking and reduced motion. Without Google Chrome the page tests are skipped (CHROME=/path/to/chrome
for another one).

    with Browser(box) as page:
        page.open(url); page.wait("document.querySelector('.card')"); page.js("document.title")
"""
import atexit
import json
import os
import select
import shutil
import signal
import subprocess
import tempfile
import time

import budget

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
SHARED = {}                                               # gpu (True / False): this process's one Chrome for it
GRANT = "Browser.grantPermissions"                       # per browser context: a page's own


class Chrome:
    """One headless Chrome with a folder of its own, attached over the pipe; started again once when it dies or stays
    mute while it starts (a busy Mac). gpu=False draws without the GPU: the same pixels every time (the README
    pictures)."""

    def __init__(self, gpu=True):
        self.gpu, self.proc, self.writer, self.reader, self.folder = gpu, None, None, None, None
        for tries_left in reversed(range(STARTS)):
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
        self.next_id, self.buffer, self.gone = 0, b"", False
        self.folder = tempfile.mkdtemp(prefix="chrome-")
        home, tmp = os.path.join(self.folder, "home"), os.path.join(self.folder, "tmp")
        os.mkdir(home)
        os.mkdir(tmp)
        to_chrome, self.writer = os.pipe()                # Chrome reads commands on its fd 3 ...
        self.reader, from_chrome = os.pipe()              # ... and answers on its fd 4
        args = [CHROME, "--headless=new", "--remote-debugging-pipe", "--use-mock-keychain", "--password-store=basic",
                f"--user-data-dir={os.path.join(self.folder, 'profile')}", "--no-first-run",
                "--no-default-browser-check", "--disable-default-apps", "--disable-extensions", "--disable-sync",
                "--disable-background-networking", "--disable-component-update", "--metrics-recording-only",
                "--force-prefers-reduced-motion", "--force-device-scale-factor=1", "--hide-scrollbars",
                *([] if self.gpu else ["--disable-gpu"]), "about:blank"]
        env = {"HOME": home, "TMPDIR": tmp, "USER": os.environ.get("USER", "tester"), "LANG": "en_US.UTF-8",
               "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}
        # the shell puts the two pipe ends on fd 3 and 4, then becomes Chrome
        self.proc = subprocess.Popen(["/bin/sh", "-c", f'exec "$@" 3<&{to_chrome} 4>&{from_chrome}', "chrome", *args],
                                     pass_fds=(to_chrome, from_chrome), env=env, stdin=subprocess.DEVNULL,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        os.close(to_chrome)
        os.close(from_chrome)
        self.call("Browser.getVersion")                   # it answers: it is up

    def call(self, method, params=None, session=None, timeout=ANSWER):
        if self.gone:
            raise BrowserError("Chrome stopped answering")
        self.next_id += 1
        message = {"id": self.next_id, "method": method, "params": params or {}}
        if session:
            message["sessionId"] = session
        try:
            os.write(self.writer, json.dumps(message).encode() + b"\0")
        except OSError as failure:                        # Chrome died before it read it
            self.gone = True
            raise BrowserError(f"Chrome closed the pipe ({failure})") from failure
        end = time.time() + timeout
        while True:
            answer = self.receive(end)
            if answer.get("id") == self.next_id:          # not an event, nor a late answer to a call that gave up
                if "error" in answer:
                    raise BrowserError(f"{method}: {answer['error']}")
                return answer.get("result", {})

    def receive(self, end):
        while b"\0" not in self.buffer:
            left = end - time.time()
            if left <= 0 or not select.select([self.reader], [], [], left)[0]:
                self.gone = True
                raise BrowserError("Chrome did not answer in time")
            chunk = os.read(self.reader, 1 << 16)
            if not chunk:
                self.gone = True
                raise BrowserError("Chrome closed the pipe")
            self.buffer += chunk
        raw, self.buffer = self.buffer.split(b"\0", 1)
        return json.loads(raw)

    def alive(self):
        return not self.gone and self.proc is not None and self.proc.poll() is None

    def close(self):
        """Chrome and its helpers killed, then its folder deleted. No Browser.close first: once a page has run, Chrome
        answers it and then takes 10 s to end (exit 2), each test process's last 10 s; nothing in a folder that is
        thrown away needs a clean exit."""
        proc = self.proc
        if proc:
            try:                                          # its helpers too: one left would write into the folder
                os.killpg(proc.pid, signal.SIGKILL)       # after it is deleted
            except (ProcessLookupError, PermissionError):
                pass
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
        for fd in (self.writer, self.reader):
            try:
                os.close(fd)
            except (OSError, TypeError):
                pass
        self.writer = self.reader = self.proc = None
        if self.folder:
            remove_whole(self.folder)
            self.folder = None


def remove_whole(folder):
    """The folder deleted, also when a process that is ending writes into it meanwhile (tests/sandbox.py too)."""
    shutil.rmtree(folder, ignore_errors=True)
    if os.path.exists(folder):                            # something wrote into it while it was being deleted
        shutil.rmtree(folder, ignore_errors=True)


def shared(gpu=True):
    """This process's Chrome for `gpu`: started at its first page, again only after one that died."""
    chrome = SHARED.get(gpu)
    if chrome is None or not chrome.alive():
        if chrome is not None:
            chrome.close()
        elif not SHARED:
            atexit.register(close_shared)
        budget.count("chrome_starts" if chrome is None else "chrome_restarts")   # a busy Mac's, not the code's
        chrome = SHARED[gpu] = Chrome(gpu)
    return chrome


def close_shared():
    for chrome in list(SHARED.values()):
        chrome.close()
    SHARED.clear()


class Browser:
    def __init__(self, box, width=1240, height=900, gpu=True, chrome=None):
        """One page at width × height in a browser context of its own, in this process's Chrome (or `chrome`); it
        closes with the sandbox `box` at the latest."""
        self.size, self.session, self.context = (width, height), None, None
        budget.count("pages")
        self.chrome = chrome or shared(gpu)
        box.on_close(self.close)
        try:
            self.start()
        except BaseException:
            self.close()
            raise

    def start(self):
        self.context = self.chrome.call("Target.createBrowserContext", {"disposeOnDetach": True})["browserContextId"]
        width, height = self.size
        target = self.chrome.call("Target.createTarget", {"url": "about:blank", "browserContextId": self.context,
                                                          "newWindow": True, "width": width, "height": height})
        self.session = self.chrome.call("Target.attachToTarget", {"targetId": target["targetId"],
                                                                  "flatten": True})["sessionId"]
        self.call("Page.enable")
        self.call("Runtime.enable")
        self.call("Emulation.setFocusEmulationEnabled", {"enabled": True})   # focused, as the one window of a Chrome
        # every page records its uncaught errors, so a test can say none happened
        self.call("Page.addScriptToEvaluateOnNewDocument", {"source": "window.__errors = [];"
                  "addEventListener('error', e => window.__errors.push(String(e.message)));"
                  "addEventListener('unhandledrejection', e => window.__errors.push(String(e.reason)));"})

    def call(self, method, params=None, timeout=ANSWER, browser=False):
        """A CDP call to this page, or with browser=True to Chrome itself (a permission only for this page's
        context)."""
        if browser:
            if method == GRANT:
                params = dict(params or {}, browserContextId=self.context)
            return self.chrome.call(method, params, timeout=timeout)
        return self.chrome.call(method, params, session=self.session, timeout=timeout)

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

    def hover(self, selector):
        """A real mouse move to the middle of what `selector` names, scrolled into view first, so the page sees :hover."""
        self.wait(f"!!document.querySelector({json.dumps(selector)})")
        x, y = self.js(f"(e => (e.scrollIntoView({{block: 'center'}}), (r => [r.left + r.width / 2, r.top + r.height / 2])"
                       f"(e.getBoundingClientRect())))(document.querySelector({json.dumps(selector)}))")
        self.move(x, y)

    def move(self, x, y):
        """A real move of the mouse to x, y in the window."""
        self.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": x, "y": y})

    def tap(self, selector):
        """A real tap of a finger on the middle of what `selector` names, scrolled into view first: touch emulation on
        (Emulation.setTouchEmulationEnabled) turns it into the phone's events and its click."""
        self.wait(f"!!document.querySelector({json.dumps(selector)})")
        x, y = self.js(f"(e => (e.scrollIntoView({{block: 'center'}}), (r => [r.left + r.width / 2, r.top + r.height / 2])"
                       f"(e.getBoundingClientRect())))(document.querySelector({json.dumps(selector)}))")
        for kind, points in (("touchStart", [{"x": x, "y": y}]), ("touchEnd", [])):
            self.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})

    def click(self, selector):
        """A click where a person can click: a hidden element (Settings' Save before a change) fails the test."""
        self.wait(f"!!document.querySelector({json.dumps(selector)})")
        if self.js(f"!!document.querySelector({json.dumps(selector)}).closest('[hidden]')"):
            raise AssertionError(f"clicked {selector} while it is hidden")
        self.js(f"document.querySelector({json.dumps(selector)}).click()")

    def errors(self):
        return self.js("window.__errors") or []

    def colour(self, token):
        """The colour the page's theme gives `token` ("--red"), as getComputedStyle says an element's colour."""
        return self.js("(name => { const probe = document.body.appendChild(document.createElement('span'));"
                       " probe.style.color = `var(${name})`; const found = getComputedStyle(probe).color; probe.remove();"
                       f" return found; }})({json.dumps(token)})")

    def close(self):
        """Ends the page with its context (its cookies, storage and cache); Chrome stays for the next page."""
        context, self.context, self.session = self.context, None, None
        if context and self.chrome.alive():
            try:
                self.chrome.call("Target.disposeBrowserContext", {"browserContextId": context})
            except BrowserError:
                pass

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
