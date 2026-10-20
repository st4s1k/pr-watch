"""paths.py: where the tools keep their files, for every Python part (run-queue.sh has the same at its top: T, S).

  run-queue.sh   the one entry the hooks and skills call
  runner/        its helpers, this file, the build prompts (prompt.md, prompt-tools.md) and the tools runner
  board/         progress.py: the progress skill's /progress, handed to the board's own read (devboard/progress.mjs)
  usage/         usage.py and its data
  hooks/         the dev session's Claude Code hooks
  state/         what the runners and readers write as they run (not in git)
  sessions/ inbox/ parked/   each session's answer, new queue items, parked items

A part finds this file from its own folder: sys.path gets <tools>/runner, then `import paths`.

Where things are comes from where this clone is, never from one Mac's folders (the maintainer, 2026-10-13: "I want to
be able to continue development from any github host or machine"): the tools root is the clone's dev/, the clone is
its parent, and every work folder (dev, bugs, test, ...) is work(name), together in pr-watch-work beside the clone
(the maintainer, 2026-10-13: "yes group them").
PR_WATCH_REPO names another clone (a test's own), PR_WATCH_WORK another place for the work folders."""
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # the tools root: <clone>/dev
REPO = os.environ.get("PR_WATCH_REPO") or os.path.dirname(ROOT)       # the pr-watch clone
# the work folders; setup.sh keeps them in pr-watch-work.noindex (Spotlight skips it) with pr-watch-work a link to it, so
# the real path is taken: the same answer through the link and through the folder
WORK = os.path.realpath(os.environ.get("PR_WATCH_WORK") or os.path.join(os.path.dirname(REPO), "pr-watch-work"))
USAGE = os.path.join(ROOT, "usage")
STATE = os.path.join(ROOT, "state")
os.makedirs(STATE, exist_ok=True)                   # a fresh folder has none: git keeps no state

# What more than one part reads or writes, in state/
QUEUE_LOG = os.path.join(STATE, "queue.log")        # one line per step of the runners and the tests job
LIVE_LOG = os.path.join(STATE, "live.log")          # each step of the running sessions (runner/live.py)
GATE = os.path.join(STATE, "gate.json")             # the usage gate's numbers (the dev board's Gate box writes it)
GATE_HELD = os.path.join(STATE, "gate-held.json")   # builds wait for the resume line (usage.py --gate)
GATE_PIECES = os.path.join(STATE, "gate-pieces.json")   # auto (daily)'s line in pieces, one per recalculation (usage/pieces.py)
HEALTH = os.path.join(STATE, "health.json")         # the health check (runner/health.py)
TESTS_JOB = os.path.join(STATE, "tests-job.json")   # the tests job's state, for the dev board
FLAKY = os.path.join(STATE, "flaky.log")            # tests that failed in a run and passed in its rerun
ERRORS = os.path.join(STATE, "errors.json")         # PR Watch's error records the runner triaged, and what became of each
PAUSED = os.path.join(STATE, "PAUSED")              # the dev board's Pause
STOPPED = os.path.join(STATE, "STOPPED")            # the dev board's Stop: everything ends (runner/ts/stop.ts)
STOP = os.path.join(STATE, "STOP")                  # the feature runner stops after its item
STOP_BUGS = os.path.join(STATE, "STOP-bugs")        # the bug runner stops after its item
STOP_TOOLS = os.path.join(STATE, "STOP-tools")      # the tools runner stops after its item
SESSIONS = os.path.join(ROOT, "sessions")           # each runner session's answer, its id in <answer>.sid (runner/live.py)


def work(name):
    """A work folder: dev, bugs, test, ... (runner/ts/world.mjs's work() the same)."""
    return os.path.join(WORK, name)


def claude_project(folder=REPO):
    """Claude Code's folder of the sessions opened in <folder>: ~/.claude/projects/<its path, every sign but a letter or
    a digit a ->."""
    return os.path.join(os.path.expanduser("~/.claude/projects"), re.sub(r"[^A-Za-z0-9]", "-", folder))


def state(name):
    """A file of one part's own in state/."""
    return os.path.join(STATE, name)
