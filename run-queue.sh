#!/bin/bash
# The pr-watch queue runner: one fresh Claude Code session per queue item, one after another, in tmux.
#   run-queue.sh start [sha]  start it in tmux session pr-watch-queue (watch: tmux attach -t pr-watch-queue);
#                             with a sha: test and ship that built commit first
#   run-queue.sh stop         stop both runners after the item each runs now (stop-bugs: the bug runner only)
#   run-queue.sh status       running or not, and the log's last lines
#   inbox/<pos>-<name>.item   a new queue item, put at <pos> before the next build (no stop needed);
#   inbox/remove-<name>.txt   its first line: the title start of a queue item to drop
#   tail -f state/live.log    each step of the running session as it happens
#   run-queue.sh ship <sha>   the runner's second half by hand: full suite, push, release
#   run-queue.sh park <sha|-> <why> [title]   an item out of the queue, under Waiting for the maintainer; the queue goes on
#   run-queue.sh unwatch      end the watchdog (start starts it), e.g. before working on a stopped runner by hand
#   run-queue.sh stop-tests   end the tests job (start starts it); its state: state/tests-job.json
#   run-queue.sh pause|resume the dev board's Pause and Resume: the Claude sessions stop now and go on at Resume
#   run-queue.sh health       the health loop (start starts it): state/health.json every 30 s
#   run-queue.sh errors       the errors loop (start starts it, stop-errors ends it): PR Watch's new error records triaged
# Per item: the usage gate (usage/usage.py --gate, its numbers in state/gate.json; paused, it looks again every 30 min); a session builds and commits
# the first queue item in ../pr-watch-dev and ends with READY <sha>; the runner (no tokens) checks that its changed
# Python and shell scripts parse (seconds), pushes and releases: shipping never waits for tests. A failed check gets
# one short fix session, then the check again; still failing parks the item (park) and the queue goes on.
# The tests job (tmux pr-watch-tests, beside the builds; the maintainer, 2026-10-06: "tests can be a separate parallel
# job on the release tag or something, and you can add bugfixes to the queue later"): the full suite on each new
# release tag in ../pr-watch-test (one at a time: a newer tag waits, tags in between are covered by it); failed tests
# are rerun alone; a flake goes to flaky.log, a real failure becomes an S · bug queue item ("<test> fails on vX.Y.Z").
# Its state is in tests-job.json for the devboard. Builders write tests and run none while .test-later exists.
# The bug runner (tmux pr-watch-bugs, LANE=bugs; the maintainer, 2026-10-06: "I want a separate queue for the bugs,
# given that we have a separate runner for them"): the same loop on WORK.md's "## Bugs (in order)" list, beside the
# feature runner, in its own folders (../pr-watch-bugs, ../pr-watch-bugfix, inbox/bugs/, STOP-bugs, .shipped-bugs);
# its queue.log lines start "[bugs] "; an empty Bugs list waits, never stops. queue-add.py puts an item tagged
# *(<size> · bug)* in inbox/bugs/. The two take turns to push and release (.ship.lock), and each replays its item
# over what the other pushed.
# It stops when the queue
# is empty, when STOP exists, when an item does not move twice, or after two parked items in a row. A session stopped
# by the account's usage limit is tried again 30 min later, never parked. The watchdog (tmux pr-watch-watchdog) gives
# any other stop, not STOP and not an empty queue, one doctor session (at most 3 in 12 h), then starts it again.
# One line per step in queue.log, with each session's cost.
# Each Claude session takes its lane's settings from the dev board (state/sessions.json, runner/settings.py) as it
# starts: --model, --effort, and with workflows on a build may run its review as one workflow.
# Groomed by itself (the maintainer, 2026-10-07: "you can even groom the queue"): each pass puts its list in order
# (runner/groom.py: "Pinned: first" items on top, then size, then kind, move-outs last; each move in queue.log), the
# feature runner the tools' work.md too; once a week one short groom session drops what it proves shipped or there
# twice, and asks the maintainer about the rest (state/groom.json, the dev board's Waiting on the side).
# Paused (the maintainer, 2026-10-06: "if connection disappears assume it's paused, to avoid a multitude of errors",
# "when connection reappears resume", "resumed automatically if healthcheck is green", "operations that don't require
# claude let them finish"): no Claude session starts while PAUSED exists (the dev board's Pause) or the health check
# (runner/health.py: GitHub, Claude's servers, Claude's login; health.json, kept by tmux pr-watch-health) is red; a
# session the network or a Pause cut off goes on in the same session once it is green (or at Resume). Suites, parse
# checks and git steps go on; a push waits for GitHub as before; a pause the maintainer pressed waits for Resume.
# The errors loop (tmux pr-watch-errors; the maintainer, 2026-10-06: "why isn't it auto handled by the main job ...
# orchestrator"): every 2 min, unless paused or the health check is red, PR Watch's new error records
# (runner/errorwatch.py --take, at most a batch per 10 min); a batch gets one short triage session that queues a
# PR Watch defect as an S · bug item, or says why nothing is queued, and records each outcome (state/errors.json, the
# dev board's Errors card); after READY the records are acknowledged in PR Watch, otherwise they come again in the
# next batch. Its queue.log lines start "errors: ".
set -u
T=$(cd "$(dirname "$0")" && pwd)    # the tools root: the code in runner/, board/, usage/ and hooks/
S="$T/state"; mkdir -p "$S"         # what the runners write as they run (not in git): the logs, the marks, gate.json
W="$HOME/Workspace"
REPO="$W/pr-watch"; DEV="$W/pr-watch-dev"; TEST="$W/pr-watch-test"; REL="$W/pr-watch-release"
SHIP="$W/pr-watch-ship"             # replays over a release: never in ../pr-watch-test, where the tests job runs
LOG="$S/queue.log"; STOP="$S/STOP"
LANE=${LANE:-}                      # "": the feature runner (the Queue); bugs: the bug runner (the Bugs)
if [ "$LANE" = bugs ]; then
  DEV="$W/pr-watch-bugs"; FIX="$W/pr-watch-bugfix"; SHIPPED="$S/.shipped-bugs"; INBOX="$T/inbox/bugs"
  STOP="$S/STOP-bugs"; SECTION="Bugs"; TAG="[bugs] "; QWT="$W/pr-watch-queue-bugs"
else
  FIX="$W/pr-watch-fix"; SHIPPED="$S/.shipped"; INBOX="$T/inbox"; SECTION="Queue"; TAG=""; QWT="$W/pr-watch-queue"
fi
CL=(-c "core.attributesFile=$T/runner/changelog.attributes" -c "merge.changelog.driver=$T/runner/changelog-merge.py %O %A %B" -c merge.keepmain.driver=true
    -c "merge.workmd.driver=$T/runner/workmd-merge.py %O %A %B" -c "merge.ratchet.driver=$T/runner/ratchet-merge.py %O %A %B")   # the two runners' WORK.md lists and the test ratchet merge by themselves  # replays keep CHANGELOG.md whole
say() { echo "$(date '+%Y-%m-%d %H:%M') $TAG$*" | tee -a "$LOG"; }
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

session() {                         # session <prompt file or text> <label>: runs one headless session, prints its last line.
  local start out prompt=$1 sid="" cuts=0 model effort flows   # It starts once ready; one the network or a Pause cut
  start=$(date -u +%Y-%m-%dT%H:%M:%SZ); mkdir -p "$T/sessions"   # off goes on in the same session when it is green again
  read -r model effort flows <<<"$(/usr/bin/python3 "$T/runner/settings.py" "$LANE" --says-default)"   # (at most 6 times). Its model,
  [ "$model" = default ] && model=""  # effort and workflows: the dev board's for this lane (state/sessions.json), read
  [ "$effort" = default ] && effort=""   # ("default": no --model, no --effort, Claude Code's own)
  if [ "$flows" = on ] && [ "$2" = build ]; then   # once: a session keeps them to its end
    prompt="$prompt

$(workflows_note)"
  fi
  while :; do
    ready
    out="$T/sessions/$(date +%Y%m%d-%H%M%S)-$2.txt"
    printf '%s\n%s\n' "${model:-default} · ${effort:-default} · workflows ${flows:-off}" "${LANE:-runner}" > "$out.how"   # the
    # dev board's Watch names it; with the lane, its "default (Opus 5.5)" and "default (xhigh)" find what live.py saw
    # (<answer>.model, <answer>.effort)
    (cd "$REPO" && sh -c 'echo $$ > "$0"; exec "$@"' "$out.pid" \
       claude -p "$prompt" ${sid:+--resume "$sid"} ${model:+--model "$model"} --permission-mode auto ${effort:+--effort "$effort"} \
       --output-format stream-json --verbose \
       2>>"$out.err" | /usr/bin/python3 "$T/runner/live.py" "$out" "$2")            # each step live: live.log, the tmux pane
    rm -f "$out.pid"                                                                  # (the pid: Pause ends it)
    RESULT=$(grep -E '^(READY|WAITING|FAILED) ' "$out" | tail -1); LAST_OUT=$out
    [ -n "$RESULT" ] && break
    { [ -f "$S/PAUSED" ] || offline; } && [ "$cuts" -lt 6 ] && [ -s "$out.sid" ] || break
    cuts=$((cuts + 1)); sid=$(head -1 "$out.sid")
    say "  $2 session cut off ($( [ -f "$S/PAUSED" ] && echo "paused by you" || echo "the network, the API or the login")): it goes on in the same session when it is green"
    prompt="You were cut off mid-work ($( [ -f "$S/PAUSED" ] && echo "the maintainer paused the runners" || echo "the network or Claude's servers dropped")); it is back now. A step of yours may have been stopped halfway (a command, an edit, a commit): look at the state of your folder first, then go on with your task from where you were. End as your task says, with its one last line."
    [ -f "$S/PAUSED" ] || sleep 60  # the API dropped with the network up: not at once
  done
  say "  $2 session: ${RESULT:-no result line (see $out)} · $(/usr/bin/python3 "$T/usage/usage.py" --since "$start") · $(head -1 "$out.how")"
}

workflows_note() {                  # the build prompt's words when the dev board turned workflows on for this lane
  printf '%s' "WORKFLOWS ON, overrides step 4's \"No Workflow tool\" for the review only (the maintainer, 2026-10-06: \"yes and it should be a part of the dashboard session configuration alonside model, effort, and workflows toggle\"; he turned it on in the dev board): run step 4's review as ONE workflow: 3 or 4 reviewers at once on the diff (correctness and edge cases; clean code and the house rules; docs and the tour; tests), then one more that checks their findings against the code and keeps only the real ones. Fix what it keeps (at most two rounds). No other workflow anywhere in your task."
}

ready() {                           # returns once a Claude session may start: not paused by the maintainer (PAUSED, the dev
  local why said=""                 # board's Pause) and the health check green (runner/health.py: GitHub, Claude's servers,
  while :; do                       # Claude's login; health.json, kept fresh by tmux pr-watch-health)
    if [ -f "$S/PAUSED" ]; then why="paused by you: no Claude session starts until Resume"
    elif ! why=$(/usr/bin/python3 "$T/runner/health.py" --cached 90); then why="paused: ${why#red: }; goes on by itself when green"
    else [ -n "$said" ] && say "resumed: nothing paused, the health check is green"; return 0; fi
    [ "$why" = "$said" ] || say "$why"; said=$why
    sleep 30
  done
}

limited() {                         # the last session stopped on the account's usage limit (the week's or the 5 h window's)
  tail -5 "$LAST_OUT" "$LAST_OUT.err" 2>/dev/null | grep -q -i "usage limit\\|hit your .*limit\\|limit reached\\|rate limit"
}

offline() {                         # the last session died on the network, the API or its login (no network, VPN off, an
  tail -q -n 3 "$LAST_OUT" "$LAST_OUT.err" 2>/dev/null \
    | grep -q -i "can't reach the api\\|ENOTFOUND\\|ECONNRESET\\|ETIMEDOUT\\|overloaded\\|network\\|not logged in"
}                                   # outage; "Not logged in" after the VPN dropped, 2026-10-06: the maintainer "retry on it too")

slept() {                           # seconds this Mac has slept since boot: the clock that counts sleep minus the one that
  /usr/bin/python3 -c 'import time; print(int(time.clock_gettime(time.CLOCK_MONOTONIC) - time.clock_gettime(time.CLOCK_UPTIME_RAW)))'
}                                   # does not (a lid closed mid-run: its timeouts fail tests that are fine)

named() {                           # named <suite log>: each failed test and its first error line, in queue.log
  /usr/bin/python3 "$T/runner/failed-tests.py" "$1" | while IFS= read -r line; do say "    $line"; done
}

suite() {                           # suite <sha> [quick]: 0 when the full suite (or the quick checks) pass (failed modules
  local sha=$1 log="$T/sessions/suite-${1:0:7}${2:+-quick}.log" what=suite mods=""   # rerun alone once)
  git -C "$TEST" checkout -q --detach "$sha" || return 1
  local changed; changed=$(git -C "$TEST" diff --name-only origin/main "$sha" 2>/dev/null)
  if [ -n "$changed" ] && ! echo "$changed" | grep -v -E '^(skills/.*\.md|docs/.*\.md|README\.md|WORK\.md|DECISIONS\.md|CHANGELOG\.md)$' | grep -q .; then
    (cd "$TEST" && TEST_JOBS=4 tests/run.sh test_decisions test_install > "$log" 2>&1)   # text only: the quick checks
    grep -q '^ALL CHECKS PASSED' "$log" && { say "  quick checks ${sha:0:7} (text only): $(tail -1 "$log")"; return 0; }
  fi
  [ -n "${2:-}" ] && { what="quick checks"; mods=$(/usr/bin/python3 "$T/runner/quick-modules.py" "$TEST" "$sha"); }
  local t0=$SECONDS z0; z0=$(slept)   # the run's time goes into queue.log (DECISIONS "The suite has a budget": 10 min at 4 jobs)
  (cd "$TEST" && TEST_JOBS=4 tests/run.sh $mods > "$log" 2>&1)
  grep -q '^ALL CHECKS PASSED' "$log" && { say "  $what ${sha:0:7}: $(tail -1 "$log") · $(( (SECONDS - t0) / 60 )) min"; return 0; }
  [ $(( $(slept) - z0 )) -gt 60 ] && { say "  $what ${sha:0:7}: the Mac slept during the run: it does not count, run again"; return 3; }
  local failed; failed=$(grep -E '^== failed: ' "$log" | sed -E 's/^== failed: ([^ ]+).*/\1/' | sed -E 's/ [0-9]+\/[0-9]+$//' | sort -u | tr '\n' ' ')
  [ -z "$failed" ] && { say "  $what ${sha:0:7}: $(tail -1 "$log") (see $log)"; SUITE_LOG=$log; return 1; }
  local names k rerun=$failed      # only the tests that failed, not their whole class (2026-10-04: test_pages alone took 25 min
  names=$(/usr/bin/python3 "$T/runner/failed-tests.py" "$log" | awk '{print $2}' | sed 's/:$//')   # for 4 failed tests); the class
  if [ -n "$names" ] && ! printf '%s\n' "$names" | grep -vqE '\.test_[A-Za-z0-9_]+$'; then   # when a setUpClass broke, or a
    rerun=$(echo $names)            # failed class has no named test (a part that hung)
    for k in $failed; do printf '%s\n' "$names" | grep -q "^$k\." || rerun=$failed; done
  fi
  say "  $what ${sha:0:7} ($(( (SECONDS - t0) / 60 )) min): failed $failed- rerunning $(echo $rerun | wc -w | tr -d ' ') alone"
  named "$log"                      # which tests, and the first line of what went wrong: a flake is named
  (cd "$TEST" && TEST_JOBS=1 tests/run.sh $rerun > "$log.rerun" 2>&1)
  grep -q '^ALL CHECKS PASSED' "$log.rerun" && { say "  rerun passed: flakes under load"; queue_flakes "$sha" "$log"; return 0; }
  if ! grep -q -E '^Ran [1-9][0-9]* tests?' "$log.rerun"; then   # the rerun ran nothing (it could not list the
    say "  the rerun ran no test ($(grep -m1 -E 'could not|Error' "$log.rerun" | cut -c1-80)): the full run's failures stand"
    SUITE_LOG="$log"; return 1        # tests): name and queue what the full run found, never "nothing named"
  fi
  say "  rerun failed too (see $log.rerun)"; named "$log.rerun"; SUITE_LOG="$log.rerun"; return 1
}

syntax_check() {                    # syntax_check <sha>: the one check before a push: each changed Python and shell script
  local sha=$1 f bad="" log="$T/sessions/syntax-${1:0:7}.log" text   # parses, read from git (no checkout, no test run)
  : > "$log"
  for f in $(git -C "$REPO" diff --name-only "origin/main...$sha"); do
    text=$(git -C "$REPO" show "$sha:$f" 2>/dev/null) || continue   # a file the item removed
    case "$f" in
      *.py) printf '%s\n' "$text" | /usr/bin/python3 -c 'import ast, sys; ast.parse(sys.stdin.read(), sys.argv[1])' "$f" >>"$log" 2>&1 || bad="$bad $f" ;;
      *.sh) printf '%s\n' "$text" | bash -n >>"$log" 2>&1 || bad="$bad $f" ;;
      *) printf '%s\n' "$text" | head -1 | grep -q '^#!.*python' && { printf '%s\n' "$text" | /usr/bin/python3 -c 'import ast, sys; ast.parse(sys.stdin.read(), sys.argv[1])' "$f" >>"$log" 2>&1 || bad="$bad $f"; } ;;
    esac
  done
  [ -z "$bad" ] && { say "  ${sha:0:7} parses (the tests job tests its release)"; return 0; }
  say "  ${sha:0:7} does not parse:$bad"; SUITE_LOG=$log; return 1
}

checks() { syntax_check "$1"; }      # checks <sha>: before a push, only that it parses

ship_lock() {                       # the two runners (and a doctor's push) take turns to push and release
  local p
  until mkdir "$S/.ship.lock" 2>/dev/null; do
    p=$(cat "$S/.ship.lock/pid" 2>/dev/null)
    [ -n "$p" ] && ! kill -0 "$p" 2>/dev/null && { rm -rf "$S/.ship.lock"; continue; }   # its holder is gone
    sleep 5
  done
  echo "$$" > "$S/.ship.lock/pid"           # the runner's own process: bash 3.2 has no BASHPID
}
ship_unlock() { rm -rf "$S/.ship.lock"; }

push_and_release() { local rc; ship_lock; push_only "$1" && release_cut; rc=$?; ship_unlock; return $rc; }   # the doctor's push

ship_tree() {                       # ../pr-watch-ship, where a push is replayed over a release
  [ -d "$SHIP" ] || git -C "$REPO" worktree add -q --detach "$SHIP" origin/main >/dev/null 2>&1
  git -C "$SHIP" rebase --abort >/dev/null 2>&1; git -C "$SHIP" reset -q --hard >/dev/null 2>&1; return 0
}

push_only() {                       # push <sha> to main (under ship_lock: one runner at a time)
  local sha=$1
  quiet_git -C "$REPO" fetch -q origin
  if ! git -C "$REPO" merge-base --is-ancestor origin/main "$sha"; then
    # main got a release, or the other runner's item, since the item's base: replay the item over it
    local fork; fork=$(git -C "$REPO" merge-base origin/main "$sha")
    ship_tree && git -C "$SHIP" checkout -q --detach "$sha" && git -C "$SHIP" "${CL[@]}" rebase -q origin/main \
      || "$T/runner/rebase-resolve.sh" "$SHIP" || { git -C "$SHIP" rebase --abort 2>/dev/null
           rebase_fix "$sha" origin/main "$fork" && git -C "$SHIP" checkout -q --detach "$REBASED" \
             || { say "  main moved under ${sha:0:7}: stopping (rebase by hand)"; return 1; }; }
    say "  ${sha:0:7} replayed over main: $(git -C "$SHIP" rev-parse --short HEAD)"; sha=$(git -C "$SHIP" rev-parse HEAD)
  fi
  local try=0                       # no network, VPN off or GitHub down: wait for it (1, 2, 4, 8, then every 10 min)
  until quiet_git -C "$REPO" push -q origin "$sha:main"; do
    try=$((try + 1)); local wait=$(( (60 << (try > 4 ? 4 : try - 1)) > 600 ? 600 : (60 << (try > 4 ? 4 : try - 1)) ))
    [ "$try" = 1 ] || [ $((try % 6)) = 0 ] && say "  push failed (GitHub not reachable?): trying again every $((wait / 60)) min"
    sleep "$wait"; quiet_git -C "$REPO" fetch -q origin
    git -C "$REPO" merge-base --is-ancestor origin/main "$sha" || { say "  main moved under ${sha:0:7} while waiting: stopping"; return 1; }
  done
  echo "$sha" > "$SHIPPED"
  say "  pushed ${sha:0:7} to main"
}

release_cut() {                     # release main's head as the next version
  quiet_git -C "$REPO" fetch -q origin
  local sha last next; sha=$(git -C "$REPO" rev-parse origin/main); last=$(git -C "$REPO" tag --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1)
  git -C "$REPO" show "$sha:CHANGELOG.md" | grep -m1 '^## ' | grep -q '^## Unreleased' || {   # a test-only fix writes no
    say "  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)"; return 0; }   # section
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

fix_tree() {                        # a clean worktree at <sha> for a fix session: ../pr-watch-fix (../pr-watch-bugfix)
  if [ -d "$FIX" ]; then git -C "$FIX" rebase --abort >/dev/null 2>&1; git -C "$FIX" checkout -q --detach "$1" && git -C "$FIX" reset -q --hard "$1"
  else git -C "$REPO" worktree add -q --detach "$FIX" "$1"; fi
}

rebase_fix() {                      # rebase_fix <sha> <onto> <from>: <from>..<sha> onto <onto> in ../pr-watch-fix; a clash that
  local F="$FIX" wait=300           # is not only docs pictures gets one short session; REBASED=<new sha>, 1 when it fails
  while :; do                       # a session the network or the API dropped: the same rebase again later, never a stop
  fix_tree "$1"                     # (2026-10-06: the Mac offline for an hour; the maintainer: "yes go")
  { git -C "$F" "${CL[@]}" rebase -q --onto "$2" "$3" >/dev/null 2>&1 || "$T/runner/rebase-resolve.sh" "$F"; } \
    && { REBASED=$(git -C "$F" rev-parse HEAD); return 0; }
  say "  ${1:0:7} clashes with main ($(git -C "$F" diff --name-only --diff-filter=U | tr '\n' ' ')): a short session settles it"
  session "A rebase stopped with conflicts in ../${FIX##*/}: the queue item $1 (commits $3..$1) is being moved onto $2 (main, or the item before it after a fix). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. In ../pr-watch-fix only: resolve each conflict keeping both sides' intent; where both sides changed the same words for the same reason, keep $2's. CHANGELOG.md: the item's '### ' section under '## Unreleased', released sections untouched. Then GIT_EDITOR=true git rebase --continue until it is done, run the test modules of the files you resolved (TEST_JOBS=4 tests/run.sh <modules>, foreground) and fix what fails there (amend). Do not touch ../pr-watch-dev or ../pr-watch-test. Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of the rebased item> rebase, or FAILED rebase · <why>." rebase
  case "$RESULT" in
    READY*) REBASED=$(echo "$RESULT" | awk '{print $2}')
      git -C "$F" merge-base --is-ancestor "$2" "$REBASED" 2>/dev/null && return 0 ;;
  esac
  git -C "$F" rebase --abort 2>/dev/null
  offline || return 1
  say "  the network, the API or the login is down: the rebase again in $((wait / 60)) min"
  sleep "$wait"; wait=$(( wait * 2 > 3600 ? 3600 : wait * 2 )); quiet_git -C "$REPO" fetch -q origin
  done
}

queue_flakes() {                    # queue_flakes <sha> <log>: each test that failed in <log> but passed alone is a bug,
  local line t err m title seen before item   # queued at once (DECISIONS "A flaky test is a bug", 2026-10-04: the
  /usr/bin/python3 "$T/runner/failed-tests.py" "$2" | while IFS= read -r line; do   # maintainer's "gotta fix the flakiness")
    t=$(echo "$line" | awk '{print $2}' | sed 's/:$//'); err=${line#*: }
    echo "$t" | grep -qE '\.test_[A-Za-z0-9_]+$' || continue          # a setUpClass or a hung part: no test to name
    m=${t##*.}; title="$m passes every time."
    before=$(awk -v t="$t" '{for (i = 4; i <= NF; i++) if ($i == t) print $1}' "$S/flaky.log" 2>/dev/null | sort -u | tr '\n' ' ')
    echo "$(date '+%Y-%m-%d %H:%M') ${1:0:7} $t" >> "$S/flaky.log"
    seen=$( { git -C "$DEV" show HEAD:WORK.md; git -C "$REPO" show origin/main:WORK.md; cat "$T/inbox/"*.item "$T/inbox/bugs/"*.item; } 2>/dev/null | grep -cF "**$title**")
    [ "$seen" -gt 0 ] && { say "  flaky $m: already queued"; continue; }
    item="$T/sessions/flaky-$m.item"
    printf '%s' "**$title** *(S · bug)* Flaky: it failed in the full run of ${1:0:7} on $(date '+%Y-%m-%d %H:%M') and passed alone. First error: $err. DECISIONS \"A flaky test is a bug\": find why it fails under load (state shared with another test, a wait on time, a read the test does not wait for) and fix the test or the code; its assertions stay. Alone: \`tests/run.sh $t\`." > "$item"
    [ -n "$before" ] && printf '%s' " Flaky before (${before% }): rewrite it or delete it, never retry around it." >> "$item"
    echo >> "$item"
    say "  flaky $m: $("$T/runner/queue-add.py" "flaky-$m" "$item" 2>&1 | head -1)"
  done
}

tests_state() {                     # tests_state <state> [tag] [detail]: tests-job.json, what the devboard shows
  /usr/bin/python3 - "$S/tests-job.json" "$1" "${2:-}" "${3:-}" <<'PY'
import json, os, sys, time
path, state, tag, detail = sys.argv[1:5]
try:
    old = json.load(open(path))
except Exception:
    old = {}
now = time.strftime("%Y-%m-%dT%H:%M:%S")
new = dict(old, state=state, at=now)
if tag:
    new["tag"] = tag
if state == "running":
    new.update(since=now, failed=[], queued=[])
if detail:
    key = "queued" if state == "queued" else "failed" if state == "failed" else "note"
    new[key] = (old.get(key) or []) + [detail] if key != "note" else detail
    if state == "queued":
        new["state"] = "failed"
if state in ("passed", "failed") and old.get("since"):
    new["minutes"] = round((time.time() - time.mktime(time.strptime(old["since"], "%Y-%m-%dT%H:%M:%S"))) / 60)
    new["lastDone"] = {"tag": new.get("tag"), "state": state, "at": now}
tmp = path + ".tmp"
json.dump(new, open(tmp, "w"), indent=1)
os.replace(tmp, path)
PY
}

queue_bugs() {                      # queue_bugs <tag> <log>: each test that still fails alone becomes an S · bug item
  local line t err title seen item n=0
  /usr/bin/python3 "$T/runner/failed-tests.py" "$2" | while IFS= read -r line; do
    t=$(echo "$line" | awk '{print $2}' | sed 's/:$//'); err=${line#*: }; n=$((n + 1))
    [ $n -gt 8 ] && { say "  tests $1: more failures than 8: the rest are in $2"; break; }
    title="$t fails on $1."
    tests_state failed "$1" "$t"
    seen=$( { git -C "$DEV" show HEAD:WORK.md; git -C "$REPO" show origin/main:WORK.md; cat "$T/inbox/"*.item "$T/inbox/bugs/"*.item; } 2>/dev/null | grep -cF "**${t} fails on")
    [ "$seen" -gt 0 ] && { say "  tests $1: $t already queued"; continue; }
    item="$T/sessions/bug-${t//./-}.item"
    case "$t" in
      check.*) printf '%s\n' "**$title** *(S · bug)* Found by the tests job, the full suite on release $1 ($(date '+%Y-%m-%d %H:%M')): the check \"${t#check.}\" of tests/run.sh failed, no test: $err. Every tests/run.sh run makes its checks first (\`tests/run.sh test_decisions\`). Fix what it names (the item that brought it: its release notes); the check stays as it is." > "$item" ;;
      *) printf '%s\n' "**$title** *(S · bug)* Found by the tests job, the full suite on release $1 ($(date '+%Y-%m-%d %H:%M')), and it fails alone too. First error: $err. Alone: \`tests/run.sh $t\`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose." > "$item" ;;
    esac
    say "  tests $1: $t: $("$T/runner/queue-add.py" "bug-${t//./-}" "$item" 2>&1 | head -1)"
    tests_state queued "$1" "$t"
  done
}

tests_job() {                       # the tests job: the full suite on each new release tag, beside the builds
  local tag sha rc newest
  while :; do
    quiet_git -C "$REPO" fetch -q --tags origin
    tag=$(git -C "$REPO" tag --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1)
    if [ -n "$tag" ] && [ "$tag" != "$(cat "$S/.tested-tag" 2>/dev/null)" ] && [ -f "$S/PAUSED" ]; then
      tests_state paused "$tag"     # the dev board's Pause: a suite that runs finishes, a new one waits for Resume
    elif [ -n "$tag" ] && [ "$tag" != "$(cat "$S/.tested-tag" 2>/dev/null)" ]; then
      sha=$(git -C "$REPO" rev-list -n1 "$tag")
      say "tests $tag: the full suite, beside the builds"; tests_state running "$tag"
      suite "$sha"; rc=$?
      if [ $rc = 3 ]; then          # the Mac slept through it: no bugs from that run, the same tag again
        continue
      elif [ $rc = 0 ]; then
        say "tests $tag: passed"; tests_state passed "$tag"
      else
        tests_state failed "$tag"
        quiet_git -C "$REPO" fetch -q --tags origin
        newest=$(git -C "$REPO" tag --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1)
        if [ "$newest" != "$tag" ]; then   # a newer release came out meanwhile, maybe with the fix: its run decides
          say "tests $tag: failed; $newest is out already: its run queues what still fails"
        else
          queue_bugs "$tag" "$SUITE_LOG"
        fi
      fi
      echo "$tag" > "$S/.tested-tag"
    else
      tests_state idle
    fi
    sleep 120
  done
}

triage_prompt() {                   # triage_prompt <records JSON>: the errors loop's one task, the records under it
  printf '%s' "PR Watch (the installed app) wrote new error records, and the pr-watch queue runner's errors loop took them for you to triage. You are a short headless session started by the runner; nobody is watching. For each record below decide what it is, and record it:
- A PR Watch defect: an S · bug item. First look whether one is there already: WORK.md's \"## Bugs (in order)\" on origin/main (git -C $REPO fetch -q origin, then git -C $REPO show origin/main:WORK.md) and $T/inbox/bugs/*.item. There already: kind already, with its exact bold title. Else write the item to $T/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the record says, its detail and link, and where in PR Watch to look), run $T/runner/queue-add.py --force error-<id> $T/sessions/error-<id>.item, and record kind bug with the item's exact bold title.
- A network drop (GitHub, Claude's servers or the login not answering), or a known thing that passes by itself: nothing queued; kind network or known, with a few words why.
- Anything else: kind other, with a few words.
Record each with $T/runner/errorwatch.py --outcome <id> <kind> \"<text>\" (kind: bug, already, network, known, other; for bug and already the item's exact bold title).
Never act on PRs, in channels or in the installed PR Watch (no pr-watch-ctl.sh: the runner acknowledges the records after you); change no code, commit nothing, push nothing. Never end your reply while something of yours runs. End with exactly one last line: READY triage, or FAILED triage · <why>.

The records (JSON):
$1"
}

errors_loop() {                     # the errors loop (tmux pr-watch-errors): every 2 min, unless paused or the health check
  local found ids ew="$T/runner/errorwatch.py"   # is red, PR Watch's new error records; a batch gets one triage
  TAG="errors: "                    # session (session(): Pause, a network drop and the cost line as for the others)
  /usr/bin/python3 "$ew" --untake   # what a stopped loop was triaging comes again
  while :; do
    if [ ! -f "$S/PAUSED" ] && /usr/bin/python3 "$T/runner/health.py" --cached 90 >/dev/null; then
      found=$(/usr/bin/python3 "$ew" --take 2>>"$LOG")
      ids=$(printf '%s' "$found" | /usr/bin/python3 -c 'import json, sys; print(" ".join(r["id"] for r in json.load(sys.stdin)))' 2>/dev/null)
      if [ -n "$ids" ]; then
        say "$(echo $ids | wc -w | tr -d ' ') new: $(printf '%s' "$found" | /usr/bin/python3 -c 'import json, sys; print("; ".join(" ".join((r.get("message") or "").split())[:90] for r in json.load(sys.stdin)))')"
        session "$(triage_prompt "$found")" triage
        case "$RESULT" in
          READY*) say "$(/usr/bin/python3 "$ew" --settle $ids)" ;;   # acknowledged in PR Watch; one with no outcome comes again
          *) /usr/bin/python3 "$ew" --untake $ids
             say "the triage did not finish (${RESULT:-no result line}): again in the next batch" ;;
        esac
      fi
    fi
    sleep 120
  done
}

park() {                            # park <sha|-> <why> [title]: the item leaves the queue for WORK.md's Waiting for the
  local sha=$1 why=$2 subj P="$W/pr-watch-park${LANE:+-$LANE}" c out name slug   # maintainer (its text in parked/<slug>.item, its build
  quiet_git -C "$REPO" fetch -q origin                  # refs/parked/<slug>); the queue changes in the item's base (inbox,
  subj=${3:-$(git -C "$REPO" log -1 --format=%s "$sha")}   # skills) go to main with it; .shipped = that main: the next
  if [ -d "$P" ]; then git -C "$P" checkout -q --detach origin/main && git -C "$P" reset -q --hard origin/main   # item moves onto it
  else git -C "$REPO" worktree add -q --detach "$P" origin/main; fi || { say "  park: no worktree"; return 1; }
  if [ "$sha" != "-" ]; then
    for c in $(git -C "$REPO" rev-list --reverse origin/main.."$sha"); do
      case "$(git -C "$REPO" log -1 --format=%s "$c")" in
        "WORK.md: queued"*|"WORK.md: groomed"*|"Skills: edits from other sessions"*)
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
  ship_lock
  git -C "$P" commit -qam "WORK.md: parked $name" && quiet_git -C "$P" push -q origin HEAD:main \
    || { ship_unlock; say "  park: the push failed"; return 1; }
  ship_unlock
  git -C "$P" rev-parse HEAD > "$SHIPPED"
  say "  parked \"$name\": $why (Waiting for the maintainer; the queue goes on)"
}

ship() {                            # ship <sha>: the parse check, one fix session when it fails, push, release; 2: parked
  local sha=$1 fixes=0
  while ! checks "$sha"; do
    if [ $fixes -ge 1 ]; then
      park "$sha" "it still does not parse after a fix session ($(/usr/bin/python3 "$T/runner/failed-tests.py" "$SUITE_LOG" | awk '{print $2}' | sed 's/:$//' | head -3 | tr '\n' ' ' | sed 's/ $//'); log $SUITE_LOG)" && return 2
      say "  still failing after a fix session: stopping"; return 1
    fi
    fixes=$((fixes + 1)); fix_tree "$sha"
    session "Scripts of commit $sha do not parse (log: $SUITE_LOG). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. The commit is checked out in ../${FIX##*/}: fix the syntax there and amend the commit there; run no tests (the tests job tests each release). Do not touch ../${DEV##*/}: the next item is being built in it, nor ../pr-watch-dev or ../pr-watch-bugs (the two runners build there). Never end your reply while something of yours runs. End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>." fix
    case "$RESULT" in READY*) sha=$(echo "$RESULT" | awk '{print $2}') ;;
      *) if limited; then say "  the usage limit stopped the fix session: the suite again in 30 min"; sleep 1800; fixes=0; continue; fi
         park "$sha" "the fix session did not finish ($RESULT); suite log $SUITE_LOG" && return 2; return 1 ;; esac
  done
  local rc; ship_lock; push_only "$sha" && release_cut; rc=$?; ship_unlock; return $rc
}

apply_inbox() {                     # apply_inbox <commit>: on top of it, one commit the next item builds on: the queue
  local q="$QWT" f pos titles="" moved msg   # items from inbox/<position>-<name>.item and the removals, then its list
  # in its order (runner/groom.py: Pinned items, the queue rule; each move in queue.log); prints that commit (or <commit>)
  [ -d "$q" ] || git -C "$REPO" worktree add -q --detach "$q" "$1" >/dev/null 2>&1 || { echo "$1"; return; }
  git -C "$q" checkout -q --detach "$1" && git -C "$q" reset -q --hard "$1" || { echo "$1"; return; }
  mkdir -p "$INBOX/done"
  for f in $(ls "$INBOX/"remove-*.txt 2>/dev/null); do            # remove-<name>.txt: the title of an item to drop
    if "$T/runner/queue-remove.py" "$q/WORK.md" "$(head -1 "$f")" 2>>"$LOG"; then
      titles="$titles; dropped $(head -1 "$f")"; mv "$f" "$INBOX/done/"
    else mv "$f" "$INBOX/done/$(basename "$f").failed"; fi
  done
  for f in $(ls "$INBOX/"*.item 2>/dev/null | sort); do
    pos=$(basename "$f"); pos=${pos%%-*}
    if "$T/runner/queue-insert.py" "$q/WORK.md" "$pos" "$f" >/dev/null 2>>"$LOG"; then
      titles="$titles; $(sed -n '1s/^\*\*\([^*]*\)\*\*.*/\1/p' "$f")"; mv "$f" "$INBOX/done/"
    else mv "$f" "$INBOX/done/$(basename "$f").failed"; fi
  done
  moved=$(/usr/bin/python3 "$T/runner/groom.py" sort "$q/WORK.md" "$(echo "$SECTION" | tr 'A-Z' 'a-z')" 2>>"$LOG")
  [ -n "$moved" ] && printf '%s\n' "$moved" | while IFS= read -r f; do say "  groomed: $f" >/dev/null; done   # stdout: the commit
  msg=${titles:+queued ${titles#; }}
  [ -n "$moved" ] && msg="${msg:+$msg; }groomed: $(printf '%s\n' "$moved" | wc -l | tr -d ' ') moved by the queue rule"
  [ -n "$msg" ] && git -C "$q" commit -qam "WORK.md: $msg" && { git -C "$q" rev-parse HEAD; return; }
  echo "$1"
}

groom_tools() {                     # the tools' own queue (work.md) kept in the same order, committed in the tools' git;
  local moved m                     # never over an edit in progress there (work.md changed, not committed) or a merge
  [ "$LANE" = bugs ] && return 0
  git -C "$T" diff --quiet HEAD -- work.md 2>/dev/null || return 0
  [ -e "$(git -C "$T" rev-parse --git-path MERGE_HEAD)" ] && return 0
  moved=$(/usr/bin/python3 "$T/runner/groom.py" sort "$T/work.md" queue 2>>"$LOG") || return 0
  [ -n "$moved" ] || return 0
  printf '%s\n' "$moved" | while IFS= read -r m; do say "  groomed the tools' queue: $m"; done
  git -C "$T" commit -q -m "work.md: groomed by the runner (the queue rule)" -- work.md 2>>"$LOG" \
    || git -C "$T" checkout -q HEAD -- work.md 2>/dev/null
}

groom_prompt() {                    # the weekly groom session's task
  printf '%s' "Once a week the pr-watch queue runner grooms its lists, and you are that short session, started by the runner; nobody is watching. The lists: WORK.md's \"## Queue (in order)\", \"## Bugs (in order)\" and \"## Waiting for the maintainer\" on origin/main (git -C $REPO fetch -q origin, then git -C $REPO show origin/main:WORK.md), the inbox's pending items ($T/inbox/*.item, $T/inbox/bugs/*.item), and the dev tools' own queue ($T/work.md, its \"## Queue (in order)\"). For each item decide: shipped (what it asks is on main already: its code and tests, CHANGELOG.md, a release; git -C $REPO log --oneline -300, grep the code; a tools item: git -C $T log and the files in $T), duplicated (another item in any of these lists asks the same; keep the one with the maintainer's words or the fuller spec), or neither. Drop only what you prove: $T/runner/groom.py drop <queue|bugs|waiting|tools> \"<title start>\" \"<the proof in a few words: the commit, the release or the other item>\". What you suspect and cannot prove: $T/runner/groom.py ask <list> \"<title start>\" \"<why, in a few words>\"; the maintainer answers it. Leave everything else as it is: never reorder (the runner does, by the rule), never change an item's words, never touch code, commit or push. Never end your reply while something of yours runs. End with exactly one last line: READY groom, or FAILED groom · <why>."
}

groom_week() {                      # once a week (the feature runner): one short session drops what it proves shipped or
  [ "$LANE" = bugs ] && return 0    # duplicated in the Queue, the Bugs, Waiting for the maintainer and the tools' queue,
  [ -n "$(find "$S/.groomed" -mtime -7 2>/dev/null)" ] && return 0   # and asks about the rest (state/groom.json: the
  touch "$S/.groomed"               # dev board's Waiting on the side); its removals reach WORK.md through the inbox
  /usr/bin/python3 "$T/runner/groom.py" begin
  say "groom: the weekly look for what shipped or is there twice"
  session "$(groom_prompt)" groom
  say "groom: $(/usr/bin/python3 "$T/runner/groom.py" summary)"
  git -C "$T" diff --quiet HEAD -- work.md 2>/dev/null \
    || git -C "$T" commit -q -m "work.md: the weekly groom dropped what shipped or was there twice" -- work.md 2>>"$LOG" || true
}

next_item() {                       # the first queue item as of <commit> (the item being tested removed itself there)
  git -C "$REPO" fetch -q origin 2>/dev/null
  git -C "$REPO" show "$1:WORK.md" | awk -v h="## $SECTION (in order)" '$0 == h {q=1; next} /^## /{q=0} q && /^1\. \*\*/{print; exit}' \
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
  [ -d "$DEV" ] || git -C "$REPO" worktree add -q --detach "$DEV" origin/main >/dev/null 2>&1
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
    if ! /usr/bin/python3 "$T/usage/usage.py" --gate 2>>"$LOG"; then
      finish; say "paused by the usage gate; looking again in 30 min"; sleep 1800; continue
    fi
    groom_week                      # once a week: what shipped or is there twice leaves the lists
    quiet_git -C "$REPO" fetch -q origin
    base_used=${base:-$(git -C "$REPO" rev-parse origin/main)}
    local before=$base_used; base_used=$(apply_inbox "$base_used")   # new items, removals, the list's order: in the
    [ "$base_used" != "$before" ] && say "$(git -C "$REPO" log -1 --format=%s "$base_used")"   # next item's base
    groom_tools
    local item; item=$(next_item "$base_used")
    if [ -z "$item" ] && [ "$LANE" = bugs ]; then  # no bug waits: look again in 5 min, from main
      finish; base=""; [ -f "$S/.bugs-idle" ] || { say "no bugs queued: waiting for one"; touch "$S/.bugs-idle"; }
      sleep 300; continue
    fi
    rm -f "$S/.bugs-idle" 2>/dev/null
    [ -z "$item" ] && { finish; say "the queue is empty: done"; exit 0; }
    if [ "$item" = "$last" ]; then tries=$((tries + 1)); else last="$item"; tries=1; fi
    [ "$tries" -gt 2 ] && { finish; say "no progress on \"$item\" twice: stopping"; exit 1; }
    quiet_git -C "$REPO" pull -q --ff-only
    ready                           # paused, or the health check red: nothing new starts
    say "start: $item${ship_pid:+ (while the item before is tested)}"
    session "$(cat "$T/runner/prompt.md")

RUNNER NOTE, overrides step 1's base: build on commit $base_used, not origin/main: \`git -C ../${DEV##*/} checkout -B <branch> $base_used\`.$( [ "$LANE" = bugs ] && printf '%s' " You are the BUG runner: your build folder is ../pr-watch-bugs wherever the steps say ../pr-watch-dev (never touch ../pr-watch-dev: the feature runner builds there), and your item is the first of WORK.md's \"## Bugs (in order)\" list, not the Queue: remove it from that list when you commit, as the steps say for the Queue.") It holds the items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-dev after the checkout (this folder's may be one item behind).$( [ -f "$S/.test-later" ] && printf '%s' "

TEST LATER, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-06: \"can you write the tests for the features, don't run them, deliver the features\", then \"tests can be a separate parallel job on the release tag or something, and you can add bugfixes to the queue later\"): write the tests step 3 asks for, that would fail without the change, but run none: no tests/run.sh, no test class, not the tour's page test, not a module. The runner checks only that your scripts parse, then releases; the tests job runs the full suite on each release beside the builds and queues what fails as bug items. The one exception: the item \"The full suite runs in under 15 min\" runs tests, as its spec says.")

Your item: $item" build
    case "$RESULT" in
      READY*)
        sha=$(echo "$RESULT" | awk '{print $2}')
        finish
        if [ -n "$base" ] && [ "$(cat "$SHIPPED" 2>/dev/null)" != "$base" ]; then      # the item before got a fix, or was replayed over a release
          if git -C "$DEV" checkout -q --detach "$sha" && git -C "$DEV" "${CL[@]}" rebase -q --onto "$(cat "$SHIPPED")" "$base" \
            || "$T/runner/rebase-resolve.sh" "$DEV" || { git -C "$DEV" rebase --abort 2>/dev/null
                 rebase_fix "$sha" "$(cat "$SHIPPED")" "$base" && git -C "$DEV" checkout -q --detach "$REBASED"; }; then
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
        if offline; then
          say "  the network, the API or the login is down: the same item again in $((wait_net / 60)) min"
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
  touch "$S/.watchdog-tries"        # only the account's limit; what stopped before it started is settled by whoever started it
  last_stop() { grep -n -E "$stops" "$LOG" | grep -v -E '^[0-9]+:[0-9-]{10} [0-9:]{5} ((watchdog|errors|groom): |(\[bugs\] )? +groomed)' | tail -1; }   # not its own words, an error record's or a groomed title
  last_stop | cut -d: -f1 > "$S/.watchdog-seen"
  while :; do                       # (2026-10-04, the maintainer: "I want to be sure that work is done, and problems are
    sleep 60                        # resolved, problems like these, when I clear the session and go to sleep")
    tmux has-session -t pr-watch-queue 2>/dev/null && continue
    pgrep -f "run-queue.sh (push|ship|fix|park)" >/dev/null && continue   # a step by hand runs
    line=$(last_stop); n=${line%%:*}; line=${line#*:}; seen=$(cat "$S/.watchdog-seen")
    { [ -z "$n" ] || [ "$n" -le "${seen:-0}" ]; } && continue
    echo "$n" > "$S/.watchdog-seen"
    case "$line" in *"stopped (STOP"*|*"the queue is empty"*) exit 0 ;; esac   # the maintainer's, or done: the Mac may sleep
    now=$(date +%s); tries=$(awk -v t=$((now - 43200)) '$1 > t' "$S/.watchdog-tries" | wc -l | tr -d ' ')
    [ "$tries" -ge 3 ] && { say "watchdog: 3 doctor sessions in 12 h: left for the maintainer"; exit 1; }
    echo "$now" >> "$S/.watchdog-tries"
    say "watchdog: the runner stopped (${line:17}): a doctor session settles it"
    session "The pr-watch queue runner stopped. Its last word in $LOG: \"$line\". The log's last 40 lines:
$(tail -40 "$LOG")

You are a fresh pr-watch session started by the runner's watchdog. Nobody is watching: the maintainer sleeps and wants the queue to go on by morning (\"I want to be sure that work is done, and problems are resolved\"). Read $T/README.md, $T/run-queue.sh and WORK.md's Rules for building, then find why it stopped and settle it the way the maintainer would. You may: rebase a built commit onto main in ../pr-watch-fix (keep both sides' intent; where both changed the same words for the same reason keep main's; CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests only in ../pr-watch-fix (TEST_JOBS=4, foreground; ../pr-watch-test belongs to the tests job, which runs the full suite on each release by itself); fix the item's code or a test in ../pr-watch-fix and amend; ship a commit whose scripts parse with '$T/run-queue.sh push <sha>' (the tests job tests its release); take an item out of the queue with '$T/run-queue.sh park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the suite but passes 3 of 3 alone is a flake: it does not block, name it. Never push to main any other way, never force-push, never touch the installed app, its LaunchAgent, real GitHub (beyond main through the runner) or ../pr-watch-dev; do not start the runner (the watchdog does); do not edit the tools' scripts (say what should change). Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of a built item, rebased onto main, to test and ship first> doctor · <what you did>, or READY - doctor · <what you did> (the queue goes on from main), or FAILED doctor · <why, for the maintainer>." doctor
    case "$RESULT" in
      "READY - "*) say "watchdog: starting the runner again"; "$T/run-queue.sh" start >/dev/null ;;
      READY*) say "watchdog: starting the runner again, $(echo "$RESULT" | awk '{print substr($2, 1, 7)}') first"
              "$T/run-queue.sh" start "$(echo "$RESULT" | awk '{print $2}')" >/dev/null ;;
      *) if limited; then                                 # the account's limit: not a try, again in 30 min
           say "watchdog: the usage limit stopped the doctor: again in 30 min"
           echo "$((n - 1))" > "$S/.watchdog-seen"; sed -i '' '$d' "$S/.watchdog-tries"; sleep 1800; continue
         fi
         say "watchdog: left for the maintainer: ${RESULT:-no result line}"; exit 1 ;;
    esac
  done
}

case "${1:-}" in
  start)
    tmux has-session -t pr-watch-watchdog 2>/dev/null \
      || tmux new-session -d -s pr-watch-watchdog "nice -n 10 caffeinate -i $T/run-queue.sh watch"   # awake while it watches
    tmux has-session -t pr-watch-health 2>/dev/null \
      || tmux new-session -d -s pr-watch-health "$T/run-queue.sh health"   # health.json every 30 s: the runners and the dev board read it
    tmux has-session -t pr-watch-errors 2>/dev/null \
      || tmux new-session -d -s pr-watch-errors "nice -n 10 $T/run-queue.sh errors"   # PR Watch's new error records, triaged
    tmux has-session -t pr-watch-tests 2>/dev/null \
      || tmux new-session -d -s pr-watch-tests "nice -n 10 caffeinate -i $T/run-queue.sh tests"   # the full suite on each release
    tmux has-session -t pr-watch-bugs 2>/dev/null || { rm -f "$S/STOP-bugs"
      tmux new-session -d -s pr-watch-bugs "LANE=bugs nice -n 10 caffeinate -i $T/run-queue.sh loop"; }   # the bug runner
    tmux has-session -t pr-watch-queue 2>/dev/null && { echo "already running: tmux attach -t pr-watch-queue"; exit 0; }
    rm -f "$STOP"
    tmux new-session -d -s pr-watch-queue "FIRST=${2:-} nice -n 10 caffeinate -i $T/run-queue.sh loop"   # no idle sleep while it works; the lid still sleeps; nice: the Mac's own apps (the dashboard's reads) come first. No utility QoS clamp (2026-10-06): on this M1 Pro it held the tests mostly to the 2 efficiency cores, one test 9.1 s against 6.3 s, and the full suite took 44 min (the maintainer: "even our services run under 15 min")
    rm -f "$S/.restarting"
    echo "started: tmux attach -t pr-watch-queue (log: $LOG)" ;;
  stop) touch "$STOP" "$S/STOP-bugs"; echo "both runners stop after the item each runs now" ;;
  stop-bugs) touch "$S/STOP-bugs"; echo "the bug runner stops after the item it runs now" ;;
  restart)                          # the runner stops after its item and starts again at once (a new runner script):
    touch "$S/.restarting" "$STOP"  # the board says "restarts after this item", never "stopping" or "stopped"
    tmux has-session -t pr-watch-restart 2>/dev/null || tmux new-session -d -s pr-watch-restart "$T/run-queue.sh restart-wait"
    echo "the runner restarts after its item" ;;
  restart-wait) while tmux has-session -t pr-watch-queue 2>/dev/null; do sleep 3; done; "$T/run-queue.sh" start >/dev/null ;;
  pause)                            # the dev board's Pause: the Claude sessions stop now, kept; suites and pushes go on
    date '+%Y-%m-%dT%H:%M:%S' > "$S/PAUSED"
    for f in "$T"/sessions/*.pid; do [ -f "$f" ] && kill "$(cat "$f")" 2>/dev/null; done
    say "paused by you: the Claude sessions stop now and go on at Resume"; echo "paused" ;;
  resume) rm -f "$S/PAUSED"; say "resume pressed"; echo "resumed (each runner goes on once the health check is green)" ;;
  health) while :; do /usr/bin/python3 "$T/runner/health.py" >/dev/null; sleep 30; done ;;
  status)
    tmux has-session -t pr-watch-queue 2>/dev/null && echo "running" || echo "not running"
    tmux has-session -t pr-watch-bugs 2>/dev/null && echo "bug runner: running" || echo "bug runner: not running"
    tmux has-session -t pr-watch-tests 2>/dev/null && echo "tests job: $(cat "$S/tests-job.json" 2>/dev/null | tr -d '\n ' | cut -c1-160)" || echo "tests job: not running"
    tmux has-session -t pr-watch-errors 2>/dev/null && echo "errors loop: running" || echo "errors loop: not running"
    tail -8 "$LOG" 2>/dev/null ;;
  ship) ship "$2" ;;
  park) park "$2" "$3" "${4:-}" ;;
  watch) watch ;;
  tests) tests_job ;;
  stop-tests) tmux kill-session -t pr-watch-tests 2>/dev/null; echo "the tests job is off (start turns it on)" ;;
  errors) errors_loop ;;
  stop-errors) tmux kill-session -t pr-watch-errors 2>/dev/null   # a batch it was triaging comes again at its next start
    echo "the errors loop is off (start turns it on)" ;;
  unwatch) tmux kill-session -t pr-watch-watchdog 2>/dev/null; echo "the watchdog is off (start turns it on)" ;;
  fix)                              # fix <sha> <failing log>: one fix session on that commit, then ship it, then go on
    fix_tree "$2"
    session "The full test suite failed for commit $2 (log: $3). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read WORK.md's Rules for building. The commit is checked out in ../${FIX##*/}: find the cause IN THIS CHANGE (a test of this item fails: read it, run it alone, make it pass for the right reason; do not blame the clock or the load without proof), fix it there, run the failing modules there (TEST_JOBS=4 tests/run.sh <modules>, foreground), amend the commit there. Never end your reply while something of yours runs. End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>." fix
    case "$RESULT" in READY*) ship "$(echo "$RESULT" | awk '{print $2}')" && loop ;; *) say "stopping: the fix session did not finish"; exit 1 ;; esac ;;
  push) push_and_release "$2" ;;                  # a commit whose suite already passed
  queue-bugs) queue_bugs "$2" "$3" ;;             # queue-bugs <tag> <suite log>: its failures as bug items, by hand
  loop) loop ;;
  *) sed -n '2,16p' "$0"; exit 2 ;;
esac
