"""Auto-rebase and the conflict check, a plugin (README.md beside it: what it takes, what it gives, the files it
owns): your PRs behind main rebased and pushed (the switch next to My PRs' title, and Rebase now), the PRs of yours
built on one it pushed moved with it, a push of yours that only rebased a PR told apart, and each open PR
trial-merged into main so that only one in conflict gets a short pass that suggests the resolution.

It hooks no point: the top calls what it gives here. The functions that need the host take it first; what they need
of the rest of PR Watch comes in as arguments (a private review after a push, the review sessions that run now, the
conflict pass's decisions); each push or skip fires the host's rebase.done point (outcome.py). Each name is typed
where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from rebase import auto, clone, conflictrecord, conflicts, conflictsteps, linemap, now, outcome  # noqa: E402
from rebase import localbranch, rangediff, samepatches, stack, words  # noqa: E402
from rebase.results import results  # noqa: E402,F401   (what it last did to each PR, by number)

# Auto-rebase: its switch, one repo's turn at the watcher's check, the PRs a private review runs on now; the turn of
# the rebases on this Mac (held, or None while one runs: a clone's tidy-up, bin/clonetidy.py, waits for none)
on, run_repo, busy, turn = auto.on, auto.run_repo, auto.busy, auto.turn
# Rebase now: its state for the page, a press (ask: what it would do), the run of a press (bin/rebasenow.py)
now_state, press, run_now = now.state, now.press, now.run
# what a card shows of a PR's last result; the push of the PR it is built on that may have left it behind
result_card, waits_on = outcome.card, stack.waits_on
session_line = words.session_line                      # a result in one line for the PR's ticket's session, or None
default_branch = clone.default_branch                  # the repo's default branch, as GitHub names it
# your own checkout (the repo's Local folder): what in it forbids a push of a PR's branch, and your branch's tip there
local_problem, local_folder, local_tip = localbranch.problem, localbranch.folder_of, localbranch.tip
clone_holding = clone.holding                          # pr-watch's clone with these commits, or ""
# a rebase compared: git range-diff on a PR's patches, a merge commit in a range, where a line moved, and whether a
# push of yours only rebased a PR (its private review moves then: bin/selfcarry.py)
range_diff, holds_merges, line_map = rangediff.compare, rangediff.merges, linemap.line_map
RANGE_PAIRED = rangediff.PAIRED                        # range-diff's flag: a rewritten commit paired with its old self
same_patches = samepatches.same_patches
# the conflict check: its look at the watcher's check, a PR's record, your card's part; the pass's two steps, its file
look_conflicts, conflict_of, conflict_card = conflicts.look, conflictrecord.of, conflictrecord.card
conflict_start, conflict_end, CONFLICT_FILE = conflictsteps.start_info, conflictsteps.end, conflictsteps.FILE_NAME
