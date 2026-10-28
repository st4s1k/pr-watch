"""The handed changes feature: a change the ticket's session hands the PR's fix session through PR Watch
(`pr-watch-ctl.sh change`), an open item on the PR's My PRs card owned by that session, settled like a teammate's
comment fixed once the fix session says it is done (`pr-watch-ctl.sh change-done`), then pushed by Auto-push's word
with the findings' fixes (README.md beside it). It hooks nothing: its commands, Auto-push (bin/pushready.py), the push
seen (bin/pushseen.py), the carry (bin/threadcarry.py) and the card (dashboard/mine.py) call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from handed import rebased as unpushed, settled, store  # noqa: E402

FOLDER, PREFIX = store.FOLDER, store.PREFIX
of, add, done, mark = store.of, store.add, store.done, store.mark   # the PR's changes; one handed, done, its fields
open_all = store.open_all                              # {PR key: {id: change}} of the changes still open, any PR
flow, unasked = settled.flow, settled.unasked          # what Auto-push waits for; the fixes the review was not asked
fixes, pushed = settled.fixes, settled.pushed          # the push's words; the push carried these
rebased, local_sha = unpushed.of, unpushed.local_sha  # a rebase done and not pushed yet; the sha a folder's rebase made
card = settled.card                                    # (state_dir, repo name, number, the PR's head) -> the card's list
replace_moves = settled.replace_moves                  # a new move hand closes the older open ones
