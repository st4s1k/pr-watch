"""pagecss.py: the dashboard page's own styles, put together as its server does (dashboard/pages.py page()).

style(dash) is index.html's <style> with its marks filled: ui/tokens.css and the shared buttons (pages.py BUTTON_CSS)
at /*{{TOKENS_CSS}}*/, the shared look (pages.py COMMON_CSS: common.css, native.css) at /*{{COMMON_CSS}}*/,
inside the page's @layer base, and the parts' styles (pages.py UI_CSS) at /*{{UI_CSS}}*/. So a part's rules beat
common.css's `a` and `button` rules, as on the page. Each joined file, and the page's own style, comes without its comments and line indents, as
pages.py serves it (served()). The file lists are read from pages.py: a file added there comes here by itself."""
import ast
import os
import re


def read(dash, name):
    with open(os.path.join(dash, name), encoding="utf-8") as source:
        return source.read()


def lists(dash):
    """pages.py's plain values by name ({"COMMON_CSS": ("common.css", "native.css"), …}): read, never run."""
    found = {}
    for node in ast.parse(read(dash, "pages.py")).body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            try:
                found[node.targets[0].id] = ast.literal_eval(node.value)
            except ValueError:                        # not a plain value (a call, a name): not a file list
                pass
    return found


def bare(text):
    """CSS without its comments (but a {{SLOT}} mark) and its line indents (pages.py css_served())."""
    return re.sub(r"^[ \t]+", "", re.sub(r"/\*(?!\{\{).*?\*/", "", text, flags=re.S), flags=re.M)


def served(dash, name):
    """A file as the page gets it: a CSS file without its comments and line indents (pages.py served())."""
    text = read(dash, name)
    return bare(text) if name.endswith(".css") else text


def joined(dash, names):
    """The files one after the other, each under its name, as pages.py joins them."""
    return "\n".join(f"/* {name} */\n{served(dash, name)}" for name in names)


def tokens(dash, found):
    """ui/tokens.css, and right after it the shared buttons' file when pages.py has one (BUTTON_CSS), as page() serves."""
    css = read(dash, "ui/tokens.css")
    return css + "\n" + read(dash, found["BUTTON_CSS"]) if "BUTTON_CSS" in found else css


def style(dash, page="index.html"):
    """The page's <style> as served. Stops with why when pages.py has no list for a mark the page has."""
    html = read(dash, page)
    css = bare(html[html.index("<style>") + 7:html.index("</style>")])    # the page's own style, as pages.py own() serves it
    found = lists(dash)
    for mark, fill in (("TOKENS_CSS", lambda: tokens(dash, found)),
                       ("COMMON_CSS", lambda: joined(dash, found["COMMON_CSS"])),
                       ("UI_CSS", lambda: joined(dash, found["UI_CSS"]))):
        token = "/*{{%s}}*/" % mark
        if token not in css:
            continue
        if mark != "TOKENS_CSS" and mark not in found:
            raise SystemExit(f"{page} has {token} but {os.path.join(dash, 'pages.py')} has no {mark}")
        css = css.replace(token, fill())
    return css
