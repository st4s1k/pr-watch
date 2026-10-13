#!/bin/bash
# relayout-cutover.sh [--dry-run] [tools root]: a one-off for the layout of 2026-10-06 (runner/, board/, usage/, hooks/,
# state/). Run it in the tools folder right after merging that layout, with every runner, the watchdog, the health
# loop and the tests job stopped and the dev board closed. It moves the files the runners and readers wrote at the top,
# which git does not track, into state/ and usage/: only what exists, never over a file already there (both are left
# as they are, and said), each move printed. gate.json was in git: the merge removes it, so when state/ has none it
# comes back from git's last copy. Then it names what it found at the top that it did not expect. A second run moves
# nothing. --dry-run: says what it would do, changes nothing.
set -u
DRY=""; [ "${1:-}" = --dry-run ] && { DRY=1; shift; }
T=$(cd "${1:-$(dirname "$0")/..}" && pwd) || exit 1
cd "$T" || exit 1
[ -f run-queue.sh ] && [ -d runner ] || { echo "not the tools folder: $T"; exit 1; }
[ -f board/progress.py ] || { echo "the new layout is not merged here yet (no board/progress.py): merge first"; exit 1; }
if [ -z "$DRY" ] && pgrep -f "$T/run-queue\.sh " >/dev/null; then
  echo "run-queue.sh still runs from $T (pgrep -fl '$T/run-queue.sh'): stop it first"; exit 1
fi

# What the runners, the watchdog and the readers wrote at the top, by the folder each goes to
STATE=(queue.log live.log gate.json health.json tests-job.json flaky.log PAUSED STOP STOP-bugs gate-override .test-later
  .tested-tag .full-tested .shipped .shipped-bugs .bugs-idle .restarting .ship.lock .watchdog-seen .watchdog-tries
  .errors-told.json .errors-told.json.lock .progress-costs.json .progress-fetched .progress-releases.json .progress-seen
  .progress-usage .session-size-reminded.json .skill-edits-seen)
USAGE=(usage-anchor.json usage-cache.json usage-calibration.json usage-live.json)
# What belongs at the top after the layout (git's, the plugin's, the editors', and the folders that stay)
TOP=(run-queue.sh README.md .gitignore .git .claude-plugin .claude .idea .DS_Store runner board usage hooks state devboard
  sessions inbox parked specs notes mockups pictures shots examples old)

moved=0; both=0
move() {                            # move <name> <folder>: <name> at the top into <folder>, unless one is there already
  [ -e "$1" ] || [ -L "$1" ] || return 0
  if [ -e "$2/$1" ]; then echo "both here, left as they are: $1 and $2/$1"; both=$((both + 1)); return 0; fi
  if [ -n "$DRY" ]; then echo "would move $1 -> $2/$1"; else mv "$1" "$2/$1" && echo "moved $1 -> $2/$1"; fi
  moved=$((moved + 1))
}

[ -n "$DRY" ] || mkdir -p state usage
for f in "${STATE[@]}"; do
  move "$f" state
  for t in "$f".tmp "$f".*.tmp; do move "$t" state; done   # a write cut off halfway
done
for f in "${USAGE[@]}"; do
  move "$f" usage
  for t in "$f".tmp "$f".*.tmp; do move "$t" usage; done
done

if [ ! -e state/gate.json ] && [ ! -e gate.json ]; then      # the merge took the tracked gate.json away
  c=$(git log -1 --format=%H --diff-filter=D -- gate.json 2>/dev/null)
  kept=$( [ -n "$c" ] && git show "$c^:gate.json" 2>/dev/null)
  if [ -z "$kept" ]; then echo "gate.json: none here and none in git: the gate has its defaults (15 points, on)"
  elif [ -n "$DRY" ]; then echo "would put back gate.json from git ($kept) -> state/gate.json"
  else printf '%s' "$kept" > state/gate.json && echo "put back gate.json from git ($kept) -> state/gate.json"; fi
fi

known() {                           # one of the names above, or a temp file of one: moved, or said already
  local n
  for n in "${STATE[@]}" "${USAGE[@]}"; do
    case "$1" in "$n"|"$n".tmp|"$n".*.tmp) return 0 ;; esac
  done
  return 1
}
odd=0
for f in * .[!.]* ..?*; do
  { [ -e "$f" ] || [ -L "$f" ]; } || continue
  case " ${TOP[*]} " in *" $f "*) continue ;; esac
  known "$f" && continue
  echo "not expected at the top, left as it is: $f"; odd=$((odd + 1))
done
echo "$( [ -n "$DRY" ] && echo "would move" || echo "moved") $moved; both here $both; not expected $odd"
