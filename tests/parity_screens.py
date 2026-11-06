"""The screens of the parity run besides the PR lists: Settings, Activity, the panel (the header's numbers, Health,
Usage, What's new) and My tickets, as each app serves them at the same addresses. Each answer is cut to what the screen
shows and scrubbed of what differs by run alone (the sandbox's folder, its id, a clock reading, a port), so a difference
left is a difference of the apps. Used by tests/parity_run.py.
"""
import json
import re
import urllib.request

# the screens: a name in the run's view, the address it reads
SCREENS = {"settings": "config", "activity": "activity", "panel": "summary", "health": "health", "usage": "usage",
           "whatsnew": "whatsnew", "tickets": "tickets"}
TIME = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:?\d\d)?")


def scrubbed(value, box, jira=None):
    """`value` with the run's own words replaced: the sandbox's folder, its id, times, the fake Jira's port."""
    if isinstance(value, dict):
        return {key: scrubbed(one, box, jira) for key, one in value.items()}
    if isinstance(value, list):
        return [scrubbed(one, box, jira) for one in value]
    if isinstance(value, str):
        value = value.replace(box.home, "<sandbox>").replace(box.id, "<id>")
        value = TIME.sub("<time>", value)
        return value.replace(jira.url, "<jira>") if jira else value
    return value


def fetch(base, token, route, post=False):
    """The JSON a screen's address answers, or the words of its failure (a screen one app lacks is a difference)."""
    request = urllib.request.Request(f"{base}/api/{route}?t={token}", data=b"{}" if post else None,
                                     headers={"Content-Type": "application/json"} if post else {})
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return json.loads(answer.read().decode() or "null")
    except Exception as failure:                          # an address one app does not have: a difference, not a crash
        return f"(failed: {failure})"


def read_all(base, token, box, jira=None):
    """Every screen of SCREENS as one app serves it, scrubbed. The tickets are read from Jira first, as the tab does on
    opening (POST /api/tickets/read) when a fake Jira is in the scenario."""
    if jira:
        fetch(base, token, "tickets/read", post=True)
    return {name: scrubbed(fetch(base, token, route), box, jira) for name, route in SCREENS.items()}
