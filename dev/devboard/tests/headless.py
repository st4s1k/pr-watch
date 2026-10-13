"""The picture tests' shared parts: the tools' pictures/ folder, the pr-watch clone and its headless browser
(tests/browser.py), None when it or a Chrome is missing, so a test that needs it is skipped."""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PICTURES = os.path.join(os.path.dirname(os.path.dirname(HERE)), "pictures")
PRWATCH = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))   # the clone these tools are in


def load(name, folder):
    spec = importlib.util.spec_from_file_location(name, os.path.join(folder, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Box:                                            # browser.py closes its page with the box it is given
    def on_close(self, close):
        pass


def browser(owner):
    """PR Watch's headless browser (tests/browser.py), or None when it or a Chrome is missing. Its Chrome is closed once
    the test class <owner> is done: not left running till the whole run ends."""
    tests = os.path.join(PRWATCH, "tests")
    if not os.path.exists(os.path.join(tests, "browser.py")) or not os.access(load("chrome", PICTURES).CHROME, os.X_OK):
        return None
    sys.path.insert(0, tests)                         # its budget.py beside it
    try:
        module = load("browser", tests)
    finally:
        sys.path.remove(tests)
    if not module.available():
        return None
    owner.addClassCleanup(module.close_shared)
    return module
