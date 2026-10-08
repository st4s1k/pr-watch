"""GET /fonts/<file>: the page's two fonts, Ubuntu Sans for titles and Noto Sans for the rest (dashboard/fonts/, each
under the licence beside it). The app works offline, so it ships them. The only addresses served without the token:
the files are public and the page's @font-face (dashboard/fonts.css) cannot add it. The host and phone checks still
run first. Its addresses are on the host's routes point, hooked when the dashboard imports this module."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fonts")
FILES = ("ubuntu-sans-latin-variable.woff2", "ubuntu-sans-cyrillic-variable.woff2",
         "noto-sans-latin-variable.woff2", "noto-sans-cyrillic-variable.woff2")
PATHS = {"/fonts/" + name: name for name in FILES}


def public(method, path):
    """True for a GET of one of the font files: served without the token."""
    return method == "GET" and path in PATHS


def font(name):
    """The route for one file: (status, its bytes, its type)."""
    def answer(query=None, state_dir=None):
        with open(os.path.join(FOLDER, name), "rb") as source:
            return 200, source.read(), "font/woff2"
    return answer


ROUTES = {("GET", path): font(name) for path, name in PATHS.items()}
prwatch.HOST.on("routes", lambda: ROUTES)
