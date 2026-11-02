"""What the Start and Build it tests share (test_start.py, test_buildit.py): a test kit with Jira's answers, the
story's rows, fake acts and clones of git's own."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, git  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import move, read, start  # noqa: E402

SITE = "https://acme.atlassian.net"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com"}, {"name": "web", "repo": "acme/web", "host": "github.com"}]
ISSUE, MOVES = move.issue("ABC-8"), move.issue("ABC-8") + "/transitions"
TO_DO = {"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}}}}
IN_REVIEW = {"fields": {"status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}}}}
TRANSITIONS = {"transitions": [{"id": "11", "to": {"name": "Blocked", "statusCategory": {"key": "indeterminate"}}},
                               {"id": "21", "to": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}},
                               {"id": "31", "to": {"name": "Done", "statusCategory": {"key": "done"}}}]}
NO_CLONE = {}.get                                      # pick()'s files: no watched repo has a clone here
COMMIT = ("-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-qm")


def row(key, status="To Do", category="new", parent="ABC-1", subtask=False):
    return {"key": key, "title": f"{key}'s title", "url": f"{SITE}/browse/{key}", "status": status, "category": category,
            "type": "Sub-task" if subtask else "Story", "subtask": subtask, "priority": "Medium",
            "parent": {"key": parent, "title": "The epic"} if parent else None, "points": 3, "sprint": None,
            "blockedBy": []}


def clone(state_dir, name, *paths):
    """PR Watch's clone of repo `name` with the empty files `paths` at origin's main: a git folder of its own."""
    where = git.clone_folder(state_dir, name)
    os.makedirs(where, exist_ok=True)
    for path in paths:
        files.write_text(os.path.join(where, path), "")
    git.must(where, "init", "-q")
    git.must(where, "add", "-A")
    git.must(where, *COMMIT, "main")
    git.must(where, "update-ref", "refs/remotes/origin/HEAD", "HEAD")
    return where


def refs(*names):
    return {"data": {"repository": {"refs": {"nodes": [{"name": name} for name in names]}}}}


class FakeActs:
    """start.Acts as said: `told` the status the messenger gives; `gone` the records whose session ended; `closed` the
    sessions ended for the story's next subtask, with why; `dialogs` the question dialog open in a session's window,
    `pressed` the keys its window got."""

    def __init__(self, told=("sent", "")):
        self.launched, self.messages, self.told, self.gone, self.closed, self.prompts = [], [], told, {}, [], set()
        self.moves, self.moved, self.marks = [], None, []   # Build it's switch: its texts, its new fields; tell's marks
        self.dialogs, self.pressed, self.takes = {}, [], True   # {session: its open dialog}; the keys pressed; taken
        self.automatic_calls = []                       # (keys, on) of each flip of Fully automatic
        self.no_process = set()                         # sessions with no live process (process() says False)

    def launch(self, config, story):
        self.launched.append((config["state_dir"], story))

    def tell(self, config, record, text, once=""):
        self.messages.append((record["session"], text))
        self.marks.append(once)
        return self.told

    def switch(self, config, record, text, story):
        self.moves.append((record["session"], text))
        return self.moved

    def automatic(self, config, keys, on):
        self.automatic_calls.append((keys, on))

    def ended(self, config, record):
        return self.gone.get(record.get("session"), "")

    def process(self, config, record):
        return record.get("session") not in self.no_process

    def close(self, config, record, why):
        self.closed.append((record.get("session"), why))

    def runs(self, record):
        return False

    def prompted(self, record):
        return record.get("session") in self.prompts

    def live(self, state_dir, record, stage=None):
        return None

    def dialog(self, record):
        return self.dialogs.get(record.get("session"))

    def press(self, record, keys):
        self.pressed.append((record.get("tmux"), keys))
        return self.takes


class Setup(unittest.TestCase):

    def kit(self, rows, answers=None, jira_answers=None, repos=REPOS):
        self.jira = fakes.Jira(jira_answers or {})
        kit = Kit(config={"jira_site": SITE, "repos": repos}, answers=answers or {("api", "graphql"): refs()},
                  jira=self.jira)
        self.addCleanup(kit.close)
        files.write_json(read.path(kit.state_dir), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": rows})
        self.acts, self.state = FakeActs(), kit.state_dir
        return kit

    def start(self, kit, key, on=None):
        return start.start(kit, self.state, lambda config: on or {}, self.acts, key)
