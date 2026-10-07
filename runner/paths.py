"""paths.py: where the tools keep their files, for every Python part (run-queue.sh has the same at its top: T, S).

  run-queue.sh   the one entry the hooks and skills call
  runner/        its helpers, this file, the build prompts (prompt.md, prompt-tools.md) and the tools runner
  board/         progress.py: the progress skill's /progress, handed to the board's own read (devboard/progress.mjs)
  usage/         usage.py and its data
  hooks/         the dev session's Claude Code hooks
  state/         what the runners and readers write as they run (not in git)
  sessions/ inbox/ parked/   each session's answer, new queue items, parked items

A part finds this file from its own folder: sys.path gets <tools>/runner, then `import paths`."""
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # the tools root
USAGE = os.path.join(ROOT, "usage")
STATE = os.path.join(ROOT, "state")
os.makedirs(STATE, exist_ok=True)                   # a fresh folder has none: git keeps no state

# What more than one part reads or writes, in state/
QUEUE_LOG = os.path.join(STATE, "queue.log")        # one line per step of the runners and the tests job
LIVE_LOG = os.path.join(STATE, "live.log")          # each step of the running sessions (runner/live.py)
GATE = os.path.join(STATE, "gate.json")             # the usage gate's numbers (the dev board's Gate box writes it)
HEALTH = os.path.join(STATE, "health.json")         # the health check (runner/health.py)
TESTS_JOB = os.path.join(STATE, "tests-job.json")   # the tests job's state, for the dev board
FLAKY = os.path.join(STATE, "flaky.log")            # tests that failed in a full run and passed alone
ERRORS = os.path.join(STATE, "errors.json")         # PR Watch's error records the runner triaged, and what became of each
PAUSED = os.path.join(STATE, "PAUSED")              # the dev board's Pause
STOPPED = os.path.join(STATE, "STOPPED")            # the dev board's Stop: everything ends (runner/ts/stop.ts)
STOP = os.path.join(STATE, "STOP")                  # the feature runner stops after its item
STOP_BUGS = os.path.join(STATE, "STOP-bugs")        # the bug runner stops after its item
STOP_TOOLS = os.path.join(STATE, "STOP-tools")      # the tools runner stops after its item


def state(name):
    """A file of one part's own in state/."""
    return os.path.join(STATE, name)
