"""Links into the dashboard's page from outside it, as a notification's click: the route to a PR's card the page reads
(index.html parseHash: "api/209") and the page's address on this Mac at a route, from the run file the running server
writes (<state_dir>/.dashboard.json: its pid, address with its token, port, folder and code)."""
import json
import os
import urllib.parse

RUN_FILE = ".dashboard.json"                           # <state_dir>/.dashboard.json: the dashboard that runs, its code


def run_file(path):
    """The run file's {pid, url, port, token, repo, code}; {} when there is none or it does not read."""
    try:
        with open(path) as run:
            return json.load(run)
    except (OSError, ValueError):
        return {}


def card(repo_name, number, mine=False):
    """The page's route to a PR's card: "api/209"; "my-prs/api/199" for one of yours on My PRs (one of yours named
    the first way the page finds there by itself)."""
    return f"{'my-prs/' if mine else ''}{repo_name}/{int(number)}"


def address(state_dir, route, running):
    """The running dashboard's address at `route` (http://127.0.0.1:<port>/?t=<token>#api/209), or None when none
    runs: no run file, or its server stopped (idle 15 min: the file stays). running(state_dir): the pids of this
    install's dashboard servers that run (prwatch.dashboard_pids)."""
    info = run_file(os.path.join(state_dir, RUN_FILE))
    if not isinstance(info, dict) or not info.get("url") or info.get("pid") not in running(state_dir):
        return None
    return f"{info['url']}#{urllib.parse.quote(route, safe='/')}"
