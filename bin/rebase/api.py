"""Auto-rebase and the conflict check, a plugin (README.md beside it: what it takes, what it gives, the files it
owns): your PRs behind main rebased and pushed (the switch next to My PRs' title, and Rebase now), the PRs of yours
built on one it pushed moved with it, a push of yours that only rebased a PR told apart, and each open PR
trial-merged into main so that only one in conflict gets a short pass that suggests the resolution.

It hooks no point: the top calls what it gives here. The functions that need the host take it first; what they need
of the rest of PR Watch comes in as arguments (a private review after a push, the review sessions that run now, the
short passes' Top for the conflict pass); each push or skip fires its own rebase.done point (POINTS, outcome.py). Each
name is typed where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
POINTS = {"rebase.done": "pr-watch pushed a rebase of a PR of yours, skipped it, or only set its base after the PR "
                         "below merged: hook(config, repo, number, result), result as results.py keeps it; gives "
                         "nothing"}
from rebase import auto, clone, conflictpass, conflictrebase, conflictrecord, linemap, now, outcome  # noqa: E402
from rebase import held, localbranch, rangediff, samepatches, stack, stackstates, steps, words  # noqa: E402
from rebase.results import results  # noqa: E402,F401   (what it last did to each PR, by number)
# a push PR Watch's own fix session made on Auto-push's word, kept so the PRs built on it follow (bin/pushseen.py)
from rebase.results import fix_pushed  # noqa: E402,F401
from rebase.results import FOLDER as RESULTS_FOLDER  # noqa: E402,F401   (the folder of those results in the state folder)

# Auto-rebase: its switch, one repo's turn at the watcher's check, the PRs a private review runs on now; the turn of
# the rebases on this Mac (held, or None while one runs: a clone's tidy-up, bin/clonetidy.py, waits for none)
on, run_repo, busy, turn = auto.on, auto.run_repo, auto.busy, auto.turn
# Rebase now: its state for the page, a press (ask: what it would do), the run of a press (bin/rebasenow.py)
now_state, press, run_now = now.state, now.press, now.run
# what a card shows of a PR's last result; the push of the PR it is built on that may have left it behind
result_card, waits_on = outcome.card, stack.waits_on
STACK_STATES, stack_moved = stackstates.STACK, stackstates.log   # the stacked PRs' state table, and a move of one in it
STACKED = words.STACKED                                # a result's parent kinds of a PR built on another of yours
session_line = words.session_line                      # a result in one line for the PR's ticket's session, or None
default_branch = clone.default_branch                  # the repo's default branch, as GitHub names it
# your own checkout (the repo's Local folder): what in it forbids a push of a PR's branch, and your branch's tip there
local_problem, local_folder, local_tip = localbranch.problem, localbranch.folder_of, localbranch.tip
clone_holding = clone.holding                          # pr-watch's clone with these commits, or ""
# a rebase compared: git range-diff on a PR's patches, a merge commit in a range, where a line moved, and whether a
# push of yours only rebased a PR (its private review moves then: bin/myprs/selfcarry.py)
range_diff, holds_merges, line_map = rangediff.compare, rangediff.merges, linemap.line_map
RANGE_PAIRED = rangediff.PAIRED                        # range-diff's flag: a rewritten commit paired with its old self
same_patches = samepatches.same_patches
committer = steps.committer                            # (where, repo) -> who commits in a worktree
# the conflict check: your card's part of a PR's record; the conflict pass, a kind of short pass (bin/shortpasses/)
# built with the host and the top's Top: its look at the watcher's check, its two commands, its prompt
conflict_card, conflict_pass = conflictrecord.card, conflictpass.kind
# a conflict with main, rebased for its conflict session (bin/conflictsession/): start (rerere replays what it has seen,
# else it stops with the files), solved (the session staged them: continue and push with a lease), drop (give it up)
conflict_start, conflict_solved, conflict_drop = conflictrebase.start, conflictrebase.solved, conflictrebase.drop
conflict_folder = conflictrebase.folder                # the worktree it keeps for the session
