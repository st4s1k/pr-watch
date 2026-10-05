#!/bin/bash
# The pr-watch queue runner: one fresh Claude Code session per queue item, one after another, in tmux.
#   run-queue.sh start [sha]  start it in tmux session pr-watch-queue (watch: tmux attach -t pr-watch-queue);
#                             with a sha: test and ship that built commit first
#   run-queue.sh stop         stop after the item that runs now
#   run-queue.sh status       running or not, and the log's last lines
#   inbox/<pos>-<name>.item   a new queue item, put at <pos> before the next build (no stop needed);
#   inbox/remove-<name>.txt   its first line: the title start of a queue item to drop
#   tail -f live.log          each step of the running session as it happens
#   run-queue.sh ship <sha>   the runner's second half by hand: full suite, push, release
#   run-queue.sh park <sha|-> <why> [title]   an item out of the queue, under Waiting for the maintainer; the queue goes on
#   run-queue.sh unwatch      end the watchdog (start starts it), e.g. before working on a stopped runner by hand
# Per item: the usage gate (usage.py --gate, its numbers in gate.json; paused, it looks again every 30 min); a session builds and commits
# the first queue item in ../pr-watch-dev and ends with READY <sha>; the runner (no tokens) runs the full suite in
# ../pr-watch-test, reruns failed modules alone (flakes under load), pushes and releases. A real failure gets one
# short fix session with the log, then the suite again; still failing: a test that passes 3 of 3 alone is a flake
# (flaky.log) and the item ships, anything else parks the item (park) and the queue goes on. It stops when the queue
# is empty, when STOP exists, when an item does not move twice, or after two parked items in a row. A session stopped
# by the account's usage limit is tried again 30 min later, never parked. The watchdog (tmux pr-watch-watchdog) gives
# any other stop, not STOP and not an empty queue, one doctor session (at most 3 in 12 h), then starts it again.
# One line per step in queue.log, with each session's cost.
set -u
T=$(cd "$(dirname "$0")" && pwd)
W="$HOME/Workspace"
REPO="$W/pr-watch"; DEV="$W/pr-watch-dev"; TEST="$W/pr-watch-test"; REL="$W/pr-watch-release"
LOG="$T/queue.log"; STOP="$T/STOP"
CL=(-c "core.attributesFile=$T/runner/changelog.attributes" -c "merge.changelog.driver=$T/runner/changelog-merge.py %O %A %B" -c merge.keepmain.driver=true)  # replays keep CHANGELOG.md whole
say() { echo "$(date '+%Y-%m-%d %H:%M') $*" | tee -a "$LOG"; }
quiet_git() {                       # git, without the SSH warnings; git's own exit status
  local out rc; out=$(git "$@" 2>&1); rc=$?
  [ -n "$out" ] && printf '%s\n' "$out" | grep -v 'post-quantum\|store now\|upgraded'
  return $rc
}

first_item() {                      # the first queue item's bold title, from WORK.md on origin/main
  git -C "$REPO" fetch -q origin 2>/dev/null
  git -C "$REPO" show origin/main:WORK.md | awk '/^## Queue \(in order\)/{q=1; next} /^## /{q=0} q && /^1\. \*\*/{print; exit}' \
    | sed -E 's/^1\. \*\*([^*]+)\*\*.*/\1/'
}

session() {                         # session <prompt file or text> <label>: runs one headless session, prints its last line
  local start out; start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  mkdir -p "$T/sessions"; out="$T/sessions/$(date +%Y%m%d-%H%M%S)-$2.txt"
  (cd "$REPO" && claude -p "$1" --permission-mode auto --effort xhigh --output-format stream-json --verbose \
     2>>"$out.err" | /usr/bin/python3 "$T/runner/live.py" "$out" "$2")            # each step live: live.log, the tmux pane
  RESULT=$(grep -E '^(READY|WAITING|FAILED) ' "$out" | tail -1); LAST_OUT=$out
  say "  $2 session: ${RESULT:-no result line (see $out)} · $(/usr/bin/python3 "$T/usage.py" --since "$start")"
}

limited() {                         # the last session stopped on the account's usage limit (the week's or the 5 h window's)
  tail -5 "$LAST_OUT" "$LAST_OUT.err" 2>/dev/null | grep -q -i "usage limit\\|hit your .*limit\\|limit reached\\|rate limit"
}

named() {                           # named <suite log>: each failed test and its first error line, in queue.log
  /usr/bin/python3 "$T/runner/failed-tests.py" "$1" | while IFS= read -r line; do say "    $line"; done
}

suite() {                           # suite <sha>: 0 when the full suite passes (failed modules rerun alone once)
  local sha=$1 log="$T/sessions/suite-${1:0:7}.log"
  git -C "$TEST" checkout -q --detach "$sha" || return 1
  local changed; changed=$(git -C "$TEST" diff --name-only origin/main "$sha" 2>/dev/null)
  if [ -n "$changed" ] && ! echo "$changed" | grep -v -E '^(skills/.*\.md|docs/.*\.md|README\.md|WORK\.md|DECISIONS\.md|CHANGELOG\.md)$' | grep -q .; then
    (cd "$TEST" && TEST_JOBS=4 tests/run.sh test_decisions test_install > "$log" 2>&1)   # text only: the quick checks
    grep -q '^ALL CHECKS PASSED' "$log" && { say "  quick checks ${sha:0:7} (text only): $(tail -1 "$log")"; return 0; }
  fi
  local t0=$SECONDS                 # the run's time goes into queue.log (DECISIONS "The suite has a budget": 10 min at 4 jobs)
  (cd "$TEST" && TEST_JOBS=4 tests/run.sh > "$log" 2>&1)
  grep -q '^ALL CHECKS PASSED' "$log" && { say "  suite ${sha:0:7}: $(tail -1 "$log") · $(( (SECONDS - t0) / 60 )) min"; return 0; }
  local failed; failed=$(grep -E '^== failed: ' "$log" | sed -E 's/^== failed: ([^ ]+).*/\1/' | sed -E 's/ [0-9]+\/[0-9]+$//' | sort -u | tr '\n' ' ')
  [ -z "$failed" ] && { say "  suite ${sha:0:7}: $(tail -1 "$log") (see $log)"; SUITE_LOG=$log; return 1; }
  local names k rerun=$failed      # only the tests that failed, not their whole class (2026-10-04: test_pages alone took 25 min
  names=$(/usr/bin/python3 "$T/runner/failed-tests.py" "$log" | awk '{print $2}' | sed 's/:$//')   # for 4 failed tests); the class
  if [ -n "$names" ] && ! printf '%s\n' "$names" | grep -vqE '\.test_[A-Za-z0-9_]+$'; then   # when a setUpClass broke, or a
    rerun=$(echo $names)            # failed class has no named test (a part that hung)
    for k in $failed; do printf '%s\n' "$names" | grep -q "^$k\." || rerun=$failed; done
  fi
  say "  suite ${sha:0:7} ($(( (SECONDS - t0) / 60 )) min): failed $failed- rerunning $(echo $rerun | wc -w | tr -d ' ') alone"
  named "$log"                      # which tests, and the first line of what went wrong: a flake is named
  (cd "$TEST" && TEST_JOBS=1 tests/run.sh $rerun > "$log.rerun" 2>&1)
  grep -q '^ALL CHECKS PASSED' "$log.rerun" && { say "  rerun passed: flakes under load"; queue_flakes "$sha" "$log"; return 0; }
  say "  rerun failed too (see $log.rerun)"; named "$log.rerun"; SUITE_LOG="$log.rerun"; return 1
}

push_and_release() {                # push <sha> to main (main must not have moved: only the runner pushes), then release
  local sha=$1
  quiet_git -C "$REPO" fetch -q origin
  if ! git -C "$REPO" merge-base --is-ancestor origin/main "$sha"; then
    # a release commit (CHANGELOG.md and docs/ only) on main since the item's base: replay the item over it
    local fork others; fork=$(git -C "$REPO" merge-base origin/main "$sha")
    others=$(git -C "$REPO" log --format=%s "$fork..origin/main" | grep -v '^Release v')
    [ -z "$others" ] && ! git -C "$REPO" diff --name-only "$fork" origin/main | grep -v -E '^(CHANGELOG\.md|docs/)' | grep -q . \
      && git -C "$TEST" checkout -q --detach "$sha" && git -C "$TEST" "${CL[@]}" rebase -q origin/main \
      || "$T/runner/rebase-resolve.sh" "$TEST" || { git -C "$TEST" rebase --abort 2>/dev/null
           rebase_fix "$sha" origin/main "$fork" && git -C "$TEST" checkout -q --detach "$REBASED" \
             || { say "  main moved under ${sha:0:7}: stopping (rebase by hand)"; return 1; }; }
    say "  ${sha:0:7} replayed over the release: $(git -C "$TEST" rev-parse --short HEAD)"; sha=$(git -C "$TEST" rev-parse HEAD)
  fi
  local try=0                       # no network, VPN off or GitHub down: wait for it (1, 2, 4, 8, then every 10 min)
  until quiet_git -C "$REPO" push -q origin "$sha:main"; do
    try=$((try + 1)); local wait=$(( (60 << (try > 4 ? 4 : try - 1)) > 600 ? 600 : (60 << (try > 4 ? 4 : try - 1)) ))
    [ "$try" = 1 ] || [ $((try % 6)) = 0 ] && say "  push failed (GitHub not reachable?): trying again every $((wait / 60)) min"
    sleep "$wait"; quiet_git -C "$REPO" fetch -q origin
    git -C "$REPO" merge-base --is-ancestor origin/main "$sha" || { say "  main moved under ${sha:0:7} while waiting: stopping"; return 1; }
  done
  echo "$sha" > "$T/.shipped"
  say "  pushed ${sha:0:7} to main"
  local last next; last=$(git -C "$REPO" tag --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1)
  if git -C "$REPO" show "$sha:CHANGELOG.md" | awk '/^## Unreleased/{u=1; next} /^## /{u=0} u' | grep -q '\*\*Added\*\*'; then
    next=$(echo "$last" | awk -F. '{printf "%s.%d.0", $1, $2 + 1}')
  else
    next=$(echo "$last" | awk -F. '{printf "%s.%s.%d", $1, $2, $3 + 1}')
  fi
  quiet_git -C "$REL" fetch -q origin
  git -C "$REL" checkout -q -B release-cut origin/main && git -C "$REL" branch -q --set-upstream-to=origin/main
  local head; head=$(git -C "$REL" rev-parse HEAD)
  (cd "$REL" && RELEASE_TESTS="test \"\$(git rev-parse HEAD)\" = $head" bin/release.sh "$next" > "$T/sessions/release-$next.log" 2>&1) \
    && say "  released $next" || say "  release $next failed (see $T/sessions/release-$next.log)"
}

fix_tree() {                        # a clean worktree at <sha> for a fix session: ../pr-watch-fix
  if [ -d "$W/pr-watch-fix" ]; then git -C "$W/pr-watch-fix" checkout -q --detach "$1" && git -C "$W/pr-watch-fix" reset -q --hard "$1"
  else git -C "$REPO" worktree add -q --detach "$W/pr-watch-fix" "$1"; fi
}

rebase_fix() {                      # rebase_fix <sha> <onto> <from>: <from>..<sha> onto <onto> in ../pr-watch-fix; a clash that
  local F="$W/pr-watch-fix"         # is not only docs pictures gets one short session; REBASED=<new sha>, 1 when it fails
  fix_tree "$1"
  { git -C "$F" "${CL[@]}" rebase -q --onto "$2" "$3" >/dev/null 2>&1 || "$T/runner/rebase-resolve.sh" "$F"; } \
    && { REBASED=$(git -C "$F" rev-parse HEAD); return 0; }
  say "  ${1:0:7} clashes with main ($(git -C "$F" diff --name-only --diff-filter=U | tr '\n' ' ')): a short session settles it"
  session "A rebase stopped with conflicts in ../pr-watch-fix: the queue item $1 (commits $3..$1) is being moved onto $2 (main, or the item before it after a fix). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. In ../pr-watch-fix only: resolve each conflict keeping both sides' intent; where both sides changed the same words for the same reason, keep $2's. CHANGELOG.md: the item's '### ' section under '## Unreleased', released sections untouched. Then GIT_EDITOR=true git rebase --continue until it is done, run the test modules of the files you resolved (TEST_JOBS=4 tests/run.sh <modules>, foreground) and fix what fails there (amend). Do not touch ../pr-watch-dev or ../pr-watch-test. Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of the rebased item> rebase, or FAILED rebase · <why>." rebase
  case "$RESULT" in
    READY*) REBASED=$(echo "$RESULT" | awk '{print $2}')
      git -C "$F" merge-base --is-ancestor "$2" "$REBASED" 2>/dev/null && return 0 ;;
  esac
  git -C "$F" rebase --abort 2>/dev/null; return 1
}

queue_flakes() {                    # queue_flakes <sha> <log>: each test that failed in <log> but passed alone is a bug,
  local line t err m title seen before item   # queued at once (DECISIONS "A flaky test is a bug", 2026-10-04: the
  /usr/bin/python3 "$T/runner/failed-tests.py" "$2" | while IFS= read -r line; do   # maintainer's "gotta fix the flakiness")
    t=$(echo "$line" | awk '{print $2}' | sed 's/:$//'); err=${line#*: }
    echo "$t" | grep -qE '\.test_[A-Za-z0-9_]+$' || continue          # a setUpClass or a hung part: no test to name
    m=${t##*.}; title="$m passes every time."
    before=$(awk -v t="$t" '{for (i = 4; i <= NF; i++) if ($i == t) print $1}' "$T/flaky.log" 2>/dev/null | sort -u | tr '\n' ' ')
    echo "$(date '+%Y-%m-%d %H:%M') ${1:0:7} $t" >> "$T/flaky.log"
    seen=$( { git -C "$DEV" show HEAD:WORK.md; git -C "$REPO" show origin/main:WORK.md; cat "$T/inbox/"*.item; } 2>/dev/null | grep -cF "**$title**")
    [ "$seen" -gt 0 ] && { say "  flaky $m: already queued"; continue; }
    item="$T/sessions/flaky-$m.item"
    printf '%s' "**$title** *(S · bug)* Flaky: it failed in the full run of ${1:0:7} on $(date '+%Y-%m-%d %H:%M') and passed alone. First error: $err. DECISIONS \"A flaky test is a bug\": find why it fails under load (state shared with another test, a wait on time, a read the test does not wait for) and fix the test or the code; its assertions stay. Alone: \`tests/run.sh $t\`." > "$item"
    [ -n "$before" ] && printf '%s' " Flaky before (${before% }): rewrite it or delete it, never retry around it." >> "$item"
    echo >> "$item"
    say "  flaky $m: $("$T/runner/queue-add.py" "flaky-$m" "$item" 2>&1 | head -1)"
  done
}

flaky() {                           # flaky <sha>: 0 when each test that still fails (1 to 3 of them) passes 3 of 3 alone
  local names n t i                 # (2026-10-04: a flaky test stopped the night twice; the maintainer: "I want to be sure
  names=$(/usr/bin/python3 "$T/runner/failed-tests.py" "$SUITE_LOG" | awk '{print $2}' | sed 's/:$//')   # that work is done")
  n=$(printf '%s\n' "$names" | grep -c .); [ "$n" -ge 1 ] && [ "$n" -le 3 ] || return 1
  git -C "$TEST" checkout -q --detach "$1" || return 1
  for t in $names; do
    for i in 1 2 3; do
      (cd "$TEST" && TEST_JOBS=1 tests/run.sh "$t" > "$SUITE_LOG.alone" 2>&1)
      grep -q '^ALL CHECKS PASSED' "$SUITE_LOG.alone" || { say "  $t fails alone too ($i of 3): a real failure"; return 1; }
    done
  done
  say "  flaky: $(echo $names) (3 of 3 alone each): ships anyway, named in flaky.log"
  queue_flakes "$1" "$SUITE_LOG"
}

park() {                            # park <sha|-> <why> [title]: the item leaves the queue for WORK.md's Waiting for the
  local sha=$1 why=$2 subj P="$W/pr-watch-park" c out name slug   # maintainer (its text in parked/<slug>.item, its build
  quiet_git -C "$REPO" fetch -q origin                  # refs/parked/<slug>); the queue changes in the item's base (inbox,
  subj=${3:-$(git -C "$REPO" log -1 --format=%s "$sha")}   # skills) go to main with it; .shipped = that main: the next
  if [ -d "$P" ]; then git -C "$P" checkout -q --detach origin/main && git -C "$P" reset -q --hard origin/main   # item moves onto it
  else git -C "$REPO" worktree add -q --detach "$P" origin/main; fi || { say "  park: no worktree"; return 1; }
  if [ "$sha" != "-" ]; then
    for c in $(git -C "$REPO" rev-list --reverse origin/main.."$sha"); do
      case "$(git -C "$REPO" log -1 --format=%s "$c")" in
        "WORK.md: queued"*|"Skills: edits from other sessions"*)
          git -C "$P" "${CL[@]}" cherry-pick "$c" >/dev/null 2>&1 && continue
          if [ -z "$(git -C "$P" status --porcelain)" ]; then git -C "$P" cherry-pick --skip >/dev/null 2>&1   # already there
          else git -C "$P" cherry-pick --abort 2>/dev/null; say "  park: could not keep $(git -C "$REPO" log -1 --format='%h %s' "$c" | cut -c1-70)"; fi ;;
      esac
    done
  fi
  out=$(/usr/bin/python3 "$T/runner/park.py" "$P/WORK.md" "$subj" "$why" "${sha:0:7}" "$T/parked") \
    || { say "  park: no queue item matches \"$(echo "$subj" | cut -c1-70)\""; return 1; }
  name=${out%%$'\t'*}; slug=${out#*$'\t'}
  [ "$sha" != "-" ] && git -C "$REPO" update-ref "refs/parked/$slug" "$sha"
  git -C "$P" commit -qam "WORK.md: parked $name" && quiet_git -C "$P" push -q origin HEAD:main \
    || { say "  park: the push failed"; return 1; }
  git -C "$P" rev-parse HEAD > "$T/.shipped"
  say "  parked \"$name\": $why (Waiting for the maintainer; the queue goes on)"
}

ship() {                            # ship <sha>: suite, one fix session on a real failure, push, release; 2: parked
  local sha=$1 fixes=0
  while ! suite "$sha"; do
    if [ $fixes -ge 1 ]; then
      flaky "$sha" && break
      park "$sha" "its tests still fail after a fix session ($(/usr/bin/python3 "$T/runner/failed-tests.py" "$SUITE_LOG" | awk '{print $2}' | sed 's/:$//' | head -3 | tr '\n' ' ' | sed 's/ $//'); log $SUITE_LOG)" && return 2
      say "  still failing after a fix session: stopping"; return 1
    fi
    fixes=$((fixes + 1)); fix_tree "$sha"
    session "The full test suite failed for commit $sha (log: $SUITE_LOG). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. The commit is checked out in ../pr-watch-fix: find the cause, fix it there, run the failing modules there (TEST_JOBS=4 tests/run.sh <modules>, foreground), amend the commit there. Do not touch ../pr-watch-dev: the next item is being built in it. Never end your reply while something of yours runs. End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>." fix
    case "$RESULT" in READY*) sha=$(echo "$RESULT" | awk '{print $2}') ;;
      *) if limited; then say "  the usage limit stopped the fix session: the suite again in 30 min"; sleep 1800; fixes=0; continue; fi
         park "$sha" "the fix session did not finish ($RESULT); suite log $SUITE_LOG" && return 2; return 1 ;; esac
  done
  push_and_release "$sha"
}

apply_inbox() {                     # apply_inbox <commit>: queue items from inbox/<position>-<name>.item on top of it,
  local q="$W/pr-watch-queue" f pos titles=""   # one commit the next item builds on; prints that commit (or <commit>)
  [ -d "$q" ] || git -C "$REPO" worktree add -q --detach "$q" "$1" >/dev/null 2>&1 || { echo "$1"; return; }
  git -C "$q" checkout -q --detach "$1" && git -C "$q" reset -q --hard "$1" || { echo "$1"; return; }
  for f in $(ls "$T/inbox/"remove-*.txt 2>/dev/null); do          # remove-<name>.txt: the title of an item to drop
    if "$T/runner/queue-remove.py" "$q/WORK.md" "$(head -1 "$f")" 2>>"$LOG"; then
      titles="$titles; dropped $(head -1 "$f")"; mv "$f" "$T/inbox/done/"
    else mv "$f" "$T/inbox/done/$(basename "$f").failed"; fi
  done
  for f in $(ls "$T/inbox/"*.item 2>/dev/null | sort); do
    pos=$(basename "$f"); pos=${pos%%-*}
    if "$T/runner/queue-insert.py" "$q/WORK.md" "$pos" "$f" >/dev/null 2>>"$LOG"; then
      titles="$titles; $(sed -n '1s/^\*\*\([^*]*\)\*\*.*/\1/p' "$f")"; mv "$f" "$T/inbox/done/"
    else mv "$f" "$T/inbox/done/$(basename "$f").failed"; fi
  done
  [ -n "$titles" ] && git -C "$q" commit -qam "WORK.md: queued ${titles#; }" && { git -C "$q" rev-parse HEAD; return; }
  echo "$1"
}

next_item() {                       # the first queue item as of <commit> (the item being tested removed itself there)
  git -C "$REPO" fetch -q origin 2>/dev/null
  git -C "$REPO" show "$1:WORK.md" | awk '/^## Queue \(in order\)/{q=1; next} /^## /{q=0} q && /^1\. \*\*/{print; exit}' \
    | sed -E 's/^1\. \*\*([^*]+)\*\*.*/\1/'
}

save_queue() {                      # a build that does not finish must not lose the inbox items applied in its base:
  quiet_git -C "$REPO" fetch -q origin  # push that base when it is one WORK.md-only commit on main (2026-10-03: a failed
  [ "$(git -C "$REPO" rev-parse "$1^" 2>/dev/null)" = "$(git -C "$REPO" rev-parse origin/main)" ] || return 0   # trial lost 7)
  [ "$(git -C "$REPO" diff --name-only "$1^" "$1")" = "WORK.md" ] || return 0
  quiet_git -C "$REPO" push -q origin "$1:main" && say "  pushed the queue change (the build did not finish)"
}

loop() {                            # item N+1 builds on item N while N's suite runs (one build and one suite at a time)
  local last="" tries=0 wait_net=300 base="" ship_pid="" base_used sha parks=0
  if [ -n "${FIRST:-}" ]; then                     # start <sha>: that built commit is tested and shipped while the next builds on it
    say "shipping ${FIRST:0:7} first (the next item builds on it meanwhile)"
    ( ship "$FIRST" ) & ship_pid=$!; base=$FIRST
  fi
  finish() {                                       # 2 from ship: parked, the queue goes on (two in a row: something larger)
    local rc=0; [ -n "$ship_pid" ] && { wait "$ship_pid"; rc=$?; }; ship_pid=""
    case $rc in
      0) parks=0 ;;
      2) parks=$((parks + 1)); [ $parks -ge 2 ] && { say "stopping: two items parked in a row"; exit 1; } ;;
      *) say "stopping: the item being tested failed"; exit 1 ;;
    esac
  }
  while :; do
    [ -f "$STOP" ] && { finish; say "stopped (STOP file)"; rm -f "$STOP"; exit 0; }
    if ! /usr/bin/python3 "$T/usage.py" --gate 2>>"$LOG"; then
      finish; say "paused by the usage gate; looking again in 30 min"; sleep 1800; continue
    fi
    quiet_git -C "$REPO" fetch -q origin
    base_used=${base:-$(git -C "$REPO" rev-parse origin/main)}
    if compgen -G "$T/inbox/*.item" >/dev/null || compgen -G "$T/inbox/remove-*.txt" >/dev/null; then                   # new queue items: in the next item's base
      local before=$base_used; base_used=$(apply_inbox "$base_used")
      [ "$base_used" != "$before" ] && say "queued from the inbox: $(git -C "$REPO" log -1 --format=%s "$base_used" | cut -c17-)"
    fi
    local item; item=$(next_item "$base_used")
    [ -z "$item" ] && { finish; say "the queue is empty: done"; exit 0; }
    if [ "$item" = "$last" ]; then tries=$((tries + 1)); else last="$item"; tries=1; fi
    [ "$tries" -gt 2 ] && { finish; say "no progress on \"$item\" twice: stopping"; exit 1; }
    quiet_git -C "$REPO" pull -q --ff-only
    say "start: $item${ship_pid:+ (while the item before is tested)}"
    session "$(cat "$T/runner-prompt.md")

RUNNER NOTE, overrides step 1's base: build on commit $base_used, not origin/main: \`git -C ../pr-watch-dev checkout -B <branch> $base_used\`. It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-dev after the checkout (this folder's may be one item behind). Your item: $item" build
    case "$RESULT" in
      READY*)
        sha=$(echo "$RESULT" | awk '{print $2}')
        finish
        if [ -n "$base" ] && [ "$(cat "$T/.shipped" 2>/dev/null)" != "$base" ]; then      # the item before got a fix, or was replayed over a release
          if git -C "$DEV" checkout -q --detach "$sha" && git -C "$DEV" "${CL[@]}" rebase -q --onto "$(cat "$T/.shipped")" "$base" \
            || "$T/runner/rebase-resolve.sh" "$DEV" || { git -C "$DEV" rebase --abort 2>/dev/null
                 rebase_fix "$sha" "$(cat "$T/.shipped")" "$base" && git -C "$DEV" checkout -q --detach "$REBASED"; }; then
            sha=$(git -C "$DEV" rev-parse HEAD)
          else
            park "$sha" "it does not rebase onto main after the item before it was fixed or parked" \
              || { say "stopping: ${sha:0:7} does not rebase onto the fixed item before"; exit 1; }
            parks=$((parks + 1)); [ $parks -ge 2 ] && { say "stopping: two items parked in a row"; exit 1; }
            base=""; sleep 30; continue
          fi
        fi
        ( ship "$sha" ) & ship_pid=$!; base=$sha; wait_net=300 ;;
      WAITING*) finish; quiet_git -C "$DEV" push -q origin HEAD:main && say "  pushed the queue change"; base="" ;;
      *)
        if limited; then
          say "  the account's usage limit: the same item again in 30 min"   # nothing is lost: the item is built again
          git -C "$DEV" stash -q -u 2>/dev/null; git -C "$DEV" checkout -q --detach "$base_used" 2>/dev/null
          tries=$((tries - 1)); sleep 1800; continue
        fi
        if tail -3 "$LAST_OUT" | grep -q -i "can't reach the api\\|ENOTFOUND\\|ECONNRESET\\|ETIMEDOUT\\|overloaded\\|network"; then
          say "  the network or the API is down: the same item again in $((wait_net / 60)) min"
          git -C "$DEV" stash -q -u 2>/dev/null; git -C "$DEV" checkout -q --detach "$base_used" 2>/dev/null
          tries=$((tries - 1)); sleep "$wait_net"; wait_net=$(( wait_net * 2 > 3600 ? 3600 : wait_net * 2 )); continue
        fi
        finish; save_queue "$base_used"; say "stopping: the build session did not finish"; exit 1 ;;
    esac
    sleep 30
  done
}

watch() {                           # the watchdog: a stop that is not the maintainer's (STOP) or the end (an empty queue)
  local line n seen now tries       # gets one doctor session, at most 3 in 12 h, then the runner starts again; a doctor
  local stops='^[0-9-]{10} [0-9:]{5} ([^ ].*)?(stopping|stopped \(STOP|the queue is empty)'   # is no build: no usage gate,
  touch "$T/.watchdog-tries"        # only the account's limit; what stopped before it started is settled by whoever started it
  last_stop() { grep -n -E "$stops" "$LOG" | grep -v -E '^[0-9]+:[0-9-]{10} [0-9:]{5} watchdog: ' | tail -1; }   # not its own words
  last_stop | cut -d: -f1 > "$T/.watchdog-seen"
  while :; do                       # (2026-10-04, the maintainer: "I want to be sure that work is done, and problems are
    sleep 60                        # resolved, problems like these, when I clear the session and go to sleep")
    tmux has-session -t pr-watch-queue 2>/dev/null && continue
    pgrep -f "run-queue.sh (push|ship|fix|park)" >/dev/null && continue   # a step by hand runs
    line=$(last_stop); n=${line%%:*}; line=${line#*:}; seen=$(cat "$T/.watchdog-seen")
    { [ -z "$n" ] || [ "$n" -le "${seen:-0}" ]; } && continue
    echo "$n" > "$T/.watchdog-seen"
    case "$line" in *"stopped (STOP"*|*"the queue is empty"*) exit 0 ;; esac   # the maintainer's, or done: the Mac may sleep
    now=$(date +%s); tries=$(awk -v t=$((now - 43200)) '$1 > t' "$T/.watchdog-tries" | wc -l | tr -d ' ')
    [ "$tries" -ge 3 ] && { say "watchdog: 3 doctor sessions in 12 h: left for the maintainer"; exit 1; }
    echo "$now" >> "$T/.watchdog-tries"
    say "watchdog: the runner stopped (${line:17}): a doctor session settles it"
    session "The pr-watch queue runner stopped. Its last word in $LOG: \"$line\". The log's last 40 lines:
$(tail -40 "$LOG")

You are a fresh pr-watch session started by the runner's watchdog. Nobody is watching: the maintainer sleeps and wants the queue to go on by morning (\"I want to be sure that work is done, and problems are resolved\"). Read $T/README.md, $T/run-queue.sh and WORK.md's Rules for building, then find why it stopped and settle it the way the maintainer would. You may: rebase a built commit onto main in ../pr-watch-fix (keep both sides' intent; where both changed the same words for the same reason keep main's; CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests there or in ../pr-watch-test (TEST_JOBS=4 for modules, 4 for the full suite, one full suite at a time, foreground); fix the item's code or a test in ../pr-watch-fix and amend; ship a commit whose full suite passed with '$T/run-queue.sh push <sha>'; take an item out of the queue with '$T/run-queue.sh park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the suite but passes 3 of 3 alone is a flake: it does not block, name it. Never push to main any other way, never force-push, never touch the installed app, its LaunchAgent, real GitHub (beyond main through the runner) or ../pr-watch-dev; do not start the runner (the watchdog does); do not edit the tools' scripts (say what should change). Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of a built item, rebased onto main, to test and ship first> doctor · <what you did>, or READY - doctor · <what you did> (the queue goes on from main), or FAILED doctor · <why, for the maintainer>." doctor
    case "$RESULT" in
      "READY - "*) say "watchdog: starting the runner again"; "$T/run-queue.sh" start >/dev/null ;;
      READY*) say "watchdog: starting the runner again, $(echo "$RESULT" | awk '{print substr($2, 1, 7)}') first"
              "$T/run-queue.sh" start "$(echo "$RESULT" | awk '{print $2}')" >/dev/null ;;
      *) if limited; then                                 # the account's limit: not a try, again in 30 min
           say "watchdog: the usage limit stopped the doctor: again in 30 min"
           echo "$((n - 1))" > "$T/.watchdog-seen"; sed -i '' '$d' "$T/.watchdog-tries"; sleep 1800; continue
         fi
         say "watchdog: left for the maintainer: ${RESULT:-no result line}"; exit 1 ;;
    esac
  done
}

case "${1:-}" in
  start)
    tmux has-session -t pr-watch-watchdog 2>/dev/null \
      || tmux new-session -d -s pr-watch-watchdog "taskpolicy -c utility nice -n 10 caffeinate -i $T/run-queue.sh watch"   # awake while it watches
    tmux has-session -t pr-watch-queue 2>/dev/null && { echo "already running: tmux attach -t pr-watch-queue"; exit 0; }
    rm -f "$STOP"
    tmux new-session -d -s pr-watch-queue "FIRST=${2:-} taskpolicy -c utility nice -n 10 caffeinate -i $T/run-queue.sh loop"   # no idle sleep while it works; the lid still sleeps; utility QoS and nice: the Mac's own apps (the dashboard's reads) come first, also at load 70
    echo "started: tmux attach -t pr-watch-queue (log: $LOG)" ;;
  stop) touch "$STOP"; echo "stops after the item that runs now" ;;
  status)
    tmux has-session -t pr-watch-queue 2>/dev/null && echo "running" || echo "not running"
    tail -8 "$LOG" 2>/dev/null ;;
  ship) ship "$2" ;;
  park) park "$2" "$3" "${4:-}" ;;
  watch) watch ;;
  unwatch) tmux kill-session -t pr-watch-watchdog 2>/dev/null; echo "the watchdog is off (start turns it on)" ;;
  fix)                              # fix <sha> <failing log>: one fix session on that commit, then ship it, then go on
    fix_tree "$2"
    session "The full test suite failed for commit $2 (log: $3). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. The commit is checked out in ../pr-watch-fix: find the cause IN THIS CHANGE (a test of this item fails: read it, run it alone, make it pass for the right reason; do not blame the clock or the load without proof), fix it there, run the failing modules there (TEST_JOBS=4 tests/run.sh <modules>, foreground), amend the commit there. Never end your reply while something of yours runs. End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>." fix
    case "$RESULT" in READY*) ship "$(echo "$RESULT" | awk '{print $2}')" && loop ;; *) say "stopping: the fix session did not finish"; exit 1 ;; esac ;;
  push) push_and_release "$2" ;;                  # a commit whose suite already passed
  loop) loop ;;
  *) sed -n '2,11p' "$0"; exit 2 ;;
esac
