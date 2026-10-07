#!/bin/bash
# The tools runner (tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07: "I hoped it would be automated",
# then a third runner, "tool runner"): the tools' own queue (work.md) built by itself, one item at a time, beside the
# feature and bug runners.
#   tools-runner.sh loop      the loop: run-queue.sh start starts it; stop-tools (or stop) ends it after its item
# Per item: the same waits as the others (STOP-tools, Pause, the health check, the usage gate); work.md put in order
# (groom.py); its first item built by one session (runner/prompt-tools.md, the lane's settings) in a fresh worktree of
# the tools' main ($WT, on branch tools/<slug>, the board's types copied in); then the runner's own check
# (devboard/check.sh, never the session's word), rebased on a main that moved, a fast-forward merge into the tools'
# main and the item under work.md's Done with its commit. A failed check gets one fix session; still failing, a clash
# with main, or a session that asks: the item goes under "Waiting for the maintainer", its branch kept. Runner files
# merged (run-queue.sh, runner/, board/, usage/, hooks/): every runner restarts after its item; the board reloads by
# itself. Each stage in state/tools-flight.json (the board's Tools In flight), each step in queue.log ("[tools] ").
set -u
T=$(cd "$(dirname "$0")/.." && pwd)  # the tools root (the live folder): this file is in its runner/
S="$T/state"; mkdir -p "$S"
W="$HOME/Workspace"; REPO="$W/pr-watch"
LOG="$S/queue.log"; STOP="$S/STOP-tools"
LANE=tools; TAG="[tools] "
WT="$T.wt/runner"                   # where each item is built: ~/Workspace/pr-watch-tools.wt/runner
RUNNER_FILES='^(run-queue\.sh|runner/|board/|usage/|hooks/)'   # merged: the runners restart (bash keeps a script it runs)
LAND="$S/.tools-land.lock"          # held from the merge to the Done line and its In flight: Stop now lets it finish
. "$T/runner/common.sh"             # say, session, ready, limited, offline, nap, hold, ts: as the other runners have them

flight() { /usr/bin/python3 "$T/runner/tools-flight.py" "$@" >/dev/null 2>>"$LOG"; }   # the board's Tools In flight

groom_tools() {                     # the tools' own queue (work.md) kept in the queue rule's order, committed in the tools'
  local moved m                     # git; never over an edit in progress there (work.md changed, not committed) or a merge
  git -C "$T" diff --quiet HEAD -- work.md 2>/dev/null || return 0
  [ -e "$(git -C "$T" rev-parse --git-path MERGE_HEAD)" ] && return 0
  moved=$(/usr/bin/python3 "$T/runner/groom.py" sort "$T/work.md" queue 2>>"$LOG") || return 0
  [ -n "$moved" ] || return 0
  printf '%s\n' "$moved" | while IFS= read -r m; do say "  groomed the tools' queue: $m"; done
  git -C "$T" commit -q -m "work.md: groomed by the runner (the queue rule)" -- work.md 2>>"$LOG" \
    || git -C "$T" checkout -q HEAD -- work.md 2>/dev/null
}

first_item() {                      # the first item of work.md's Queue on the tools' main: its bold title
  git -C "$T" show main:work.md 2>/dev/null | /usr/bin/python3 "$T/runner/tools-work.py" first -
}

edit_work() {                       # edit_work <commit message> <done|park> <its args, work.md left out>: work.md on the
  local msg=$1 how=$2 said="" rc; shift 2   # tools' main changed and committed alone; waits while someone edits it
  until git -C "$T" diff --quiet HEAD -- work.md 2>/dev/null; do   # there; 1 when no Queue item has the title
    [ -n "$said" ] || say "  work.md has an edit in progress in the live folder: waiting for it to be committed"; said=1
    sleep 60
  done
  /usr/bin/python3 "$T/runner/tools-work.py" "$how" "$T/work.md" "$@" 2>>"$LOG"; rc=$?
  git -C "$T" diff --quiet HEAD -- work.md && return 1                     # nothing written
  git -C "$T" commit -q -m "$msg" -- work.md 2>>"$LOG" || { say "  work.md: the commit failed (see queue.log)"; return 1; }
  return $rc
}

free_branch() {                     # free_branch <title>: tools/<slug>, or tools/<slug>-2, -3 … when a parked one keeps it
  local slug n=1 b
  slug=$(printf '%s' "$1" | tr 'A-Z' 'a-z' | sed -E 's/[^a-z0-9]+/-/g; s/^-+//' | cut -c1-40 | sed -E 's/-+$//')
  b="tools/$slug"
  while git -C "$T" rev-parse -q --verify "refs/heads/$b" >/dev/null; do n=$((n + 1)); b="tools/$slug-$n"; done
  echo "$b"
}

drop_tree() {                       # drop_tree [branch]: the worktree goes, and that branch with it when named
  if [ -d "$WT" ]; then git -C "$T" worktree remove --force "$WT" >/dev/null 2>&1 || rm -rf "$WT"; fi
  git -C "$T" worktree prune 2>/dev/null
  [ -n "${1:-}" ] && git -C "$T" branch -q -D "$1" >/dev/null 2>&1
  return 0
}

fresh_tree() {                      # fresh_tree <branch>: $WT a new worktree of the tools' main on <branch>, with the
  drop_tree                         # board's types (Claude Code writes them where it loads the board; git ignores them;
  mkdir -p "$(dirname "$WT")"       # tsc needs them)
  git -C "$T" worktree add -q -b "$1" "$WT" main >/dev/null 2>>"$LOG" || return 1
  cp -R "$T/devboard/.claude-plugin/types" "$WT/devboard/.claude-plugin/" 2>/dev/null \
    || say "  no devboard/.claude-plugin/types in the live folder: the type check fails until the board is loaded once"
  return 0
}

build_prompt() {                    # build_prompt <title> <branch>: the build session's task
  printf '%s\n\nRUNNER NOTE: your folder is %s, on branch %s, made from the tools'"'"' main at %s. Your item: %s' \
    "$(cat "$T/runner/prompt-tools.md")" "$WT" "$2" "$(git -C "$WT" rev-parse --short HEAD)" "$1"
}

fix_prompt() {                      # fix_prompt <title> <branch> <why> <log>: the one fix session's task
  printf '%s' "You are the tools runner's fix session (runner/tools-runner.sh); nobody is watching. The item \"$1\" of the pr-watch dev tools' queue was built and committed in $WT (branch $2), and the runner's own check failed there: $3 (its output: $4). In $WT only: find why, fix it the way the build would have (the house rules of $T/runner/prompt-tools.md apply), run devboard/check.sh --no-update until it passes (foreground), and commit everything (amend, or one more commit; keep the first commit's message: it becomes the item's line under work.md's Done). Leave the worktree clean. Never touch $T itself (the live folder: the running runners and the dev board read it), its state/ or sessions/; never start, stop or signal a runner or a tmux session; never push, never merge into main. Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of the branch's top commit> fix, or PARKED <why, in one line, for the maintainer>."
}

verify() {                          # verify <branch> <log>: 0 when the branch, rebased on the tools' main when main moved,
  local dirty clash                 # passes devboard/check.sh in its worktree; else WHY says why: 1 a failure a fix
  WHY=""                            # session may mend, 2 a clash with main
  [ "$(git -C "$WT" symbolic-ref -q --short HEAD)" = "$1" ] || git -C "$WT" checkout -q -B "$1" 2>>"$LOG"   # the session's
  dirty=$(git -C "$WT" status --porcelain | cut -c4- | head -5 | tr '\n' ' ')                              # top commit
  [ -n "$dirty" ] && { WHY="uncommitted changes in the worktree: ${dirty% }"; return 1; }
  [ "$(git -C "$WT" rev-list --count main..HEAD)" -gt 0 ] || { WHY="nothing was committed on $1"; return 1; }
  if ! git -C "$WT" merge-base --is-ancestor main HEAD; then
    if ! git -C "$WT" rebase -q main >/dev/null 2>&1; then
      clash=$(git -C "$WT" diff --name-only --diff-filter=U | head -5 | tr '\n' ' ')
      git -C "$WT" rebase --abort >/dev/null 2>&1
      WHY="it clashes with main (${clash% }): rebase it by hand"; return 2
    fi
    say "  rebased on main: $(git -C "$WT" rev-parse --short HEAD)"
  fi
  (cd "$WT" && ./devboard/check.sh --no-update) > "$2" 2>&1 && { say "  check passed ($(tail -1 "$2"))"; return 0; }
  WHY="devboard/check.sh failed ($(grep -E '^FAILED:' "$2" | tail -1 | sed -E 's/^FAILED: *//'))"
  say "  check failed: ${WHY#devboard/check.sh failed }"; return 1
}

in_the_way() {                      # in_the_way <branch>: the files the merge writes that the live folder has its own
  local changed f                   # edits in (changed, or untracked: git would refuse to write over them)
  changed=$(git -C "$T" diff --name-only main "$1")
  git -C "$T" status --porcelain -uall | cut -c4- | while IFS= read -r f; do
    printf '%s\n' "$changed" | grep -qxF "$f" && printf '%s ' "$f"
  done
}

merge_main() {                      # merge_main <branch>: the tools' main fast-forwards to it (git writes each changed file
  local busy out="" held=""         # anew, so a running loop keeps its old copy), holding $LAND; 1 when main moved meanwhile
  while :; do                       # (check again); waits while the live folder is off main or its own edits are in the way
    busy=""
    [ "$(git -C "$T" symbolic-ref -q --short HEAD)" = main ] || busy="the live folder is not on main"
    if [ -z "$busy" ]; then
      git -C "$T" merge-base --is-ancestor main "$1" || return 1
      busy=$(in_the_way "$1"); busy=${busy:+your edits to ${busy% } in the live folder}
      if [ -z "$busy" ]; then
        hold "$LAND"                # let go by land once the item is under Done and its In flight said
        out=$(git -C "$T" merge -q --ff-only "$1" 2>&1) && return 0
        let_go "$LAND"
      fi
      busy=${busy:-$(printf '%s' "$out" | head -1)}
    fi
    [ "$busy" = "$held" ] || { say "  the merge waits: $busy"; flight merge --note "waits: $busy"; held=$busy; }
    sleep 120
  done
}

summary() {                         # summary <from> <to>: the first commit after <from>, its message after the title, plain,
  local c body                      # for work.md's Done (its title when it has none)
  c=$(git -C "$T" rev-list --reverse "$1..$2" | head -1)
  body=$(git -C "$T" log -1 --format=%b "${c:-$2}" | grep -v -i -E '^(co-authored-by|signed-off-by):' | tr '\n\t' '  ' \
    | sed -E 's/  +/ /g; s/^ //; s/ $//')   # one line; never an unquoted echo (a * in it would list files)
  if [ -n "$body" ]; then printf '%s\n' "$body"; else git -C "$T" log -1 --format=%s "${c:-$2}"; fi
}

goes_live() {                       # goes_live <changed files>: what waits before the item is live. Runner files: every
  local runner board                # runner restarts after its item (restart-wait in its own tmux session, so this
  runner=$(printf '%s\n' "$1" | grep -E "$RUNNER_FILES" | head -1)   # runner never waits on itself: it stops at its
  board=$(printf '%s\n' "$1" | grep -E '^devboard/' | head -1)       # next pass and is started again)
  if [ -n "$runner" ]; then
    say "  restart: the runners start again on the new files, each after its item"
    "$T/run-queue.sh" restart >/dev/null 2>>"$LOG"
    flight live --note "waits for the runners' restart, each after its item${board:+; the board reloads by itself}"
  else
    flight done --note "${board:+the board reloads by itself}"   # (the maintainer, 2026-10-07: the board is loaded from its
  fi                                                              # folder, and Claude Code reloads it when its files change)
}

settle_live() {                     # an item that waited for the restart is live once no runner waits to restart
  ls "$S"/.restart-* >/dev/null 2>&1 || flight done --if live --note "the runners restarted on it"
}

park_item() {                       # park_item <title> <branch> <why>: the item under work.md's "Waiting for the maintainer"
  local item=$1 branch=$2           # with why, committed on main; its branch stays for a look (what the session left
  if [ -d "$WT" ]; then             # uncommitted is committed on it first), the worktree goes
    git -C "$WT" rebase --abort >/dev/null 2>&1
    [ -n "$(git -C "$WT" status --porcelain)" ] && git -C "$WT" add -A \
      && git -C "$WT" commit -q -m "Parked: what the session left uncommitted" 2>>"$LOG"
  fi
  drop_tree
  if [ "$(git -C "$T" rev-list --count "main..$branch" 2>/dev/null || echo 0)" = 0 ]; then
    git -C "$T" branch -q -D "$branch" >/dev/null 2>&1; branch=none   # nothing on it to look at
  fi
  edit_work "work.md: parked $item" park "$item" "$3" "$branch" || say "  park: no Queue item \"$item\" in work.md"
  say "  parked \"$item\": $3$( [ "$branch" = none ] || echo " (its branch: $branch)")"
  flight clear
}

land() {                            # land <title> <branch>: the runner's own check, one fix session when it fails, then the
  local item=$1 branch=$2 fixes=0 rc before sha log="$T/sessions/tools-check-${2#tools/}.log"   # merge; else parked
  while :; do
    flight check --note "the runner's own check"
    verify "$branch" "$log"; rc=$?
    if [ $rc = 0 ]; then
      before=$(git -C "$T" rev-parse main)
      flight merge --note "into the live folder"
      merge_main "$branch" || continue                         # main moved meanwhile: rebased and checked again
      sha=$(git -C "$T" rev-parse --short HEAD)
      say "  merged $sha into the tools' main"
      edit_work "work.md: $item done ($sha)" done "$item" "$sha" "$(summary "$before" "$sha")" \
        || say "  work.md: no Queue item \"$item\": its Done line is there all the same"
      local changed; changed=$(git -C "$T" diff --name-only "$before" "$sha")
      drop_tree "$branch"
      goes_live "$changed"
      let_go "$LAND"
      return 0
    fi
    [ $rc = 2 ] && { park_item "$item" "$branch" "$WHY"; return 0; }
    [ $fixes -ge 1 ] && { park_item "$item" "$branch" "$WHY after a fix session (log: $log)"; return 0; }
    fixes=1
    flight check --note "a fix session: $WHY"
    SESSION_DIR=$WT session "$(fix_prompt "$item" "$branch" "$WHY" "$log")" fix
    case "$RESULT" in
      READY*) ;;
      PARKED*|FAILED*|WAITING*) park_item "$item" "$branch" "the fix session says: ${RESULT#* }"; return 0 ;;
      *) if limited || offline; then say "  the fix session was cut off (the usage limit or the network): the check again in 30 min"
           sleep 1800; fixes=0; continue; fi
         park_item "$item" "$branch" "the fix session did not finish (${RESULT:-no result line})"; return 0 ;;
    esac
  done
}

build_item() {                      # build_item <title>: one item, from a fresh worktree to merged or parked; 3: again later
  local item=$1 branch              # (the account's usage limit, the network down: nothing kept, built afresh)
  branch=$(free_branch "$item")
  fresh_tree "$branch" || { say "stopping: no worktree at $WT for $branch (see queue.log)"; exit 1; }
  flight build --item "$item" --branch "$branch" --by runner
  say "start: $item"
  SESSION_DIR=$WT session "$(build_prompt "$item" "$branch")" build
  case "$RESULT" in
    READY*) land "$item" "$branch" ;;
    PARKED*|FAILED*|WAITING*) park_item "$item" "$branch" "the build session says: ${RESULT#* }" ;;
    *) if limited || offline; then
         say "  $(limited && echo "the account's usage limit" || echo "the network, the API or the login is down"): the same item again in 30 min"
         drop_tree "$branch"; flight clear; nap 1800; return 3
       fi
       park_item "$item" "$branch" "the build session did not finish (${RESULT:-no result line})" ;;
  esac
}

loop() {                            # one item at a time; an empty queue waits, never stops
  local item last="" tries=0
  say "started: work.md's queue, one item at a time"
  while :; do
    [ -f "$STOP" ] && { rm -f "$STOP"; say "stopped (STOP-tools file)"; exit 0; }
    settle_live
    if ! /usr/bin/python3 "$T/usage/usage.py" --gate 2>>"$LOG"; then
      say "paused by the usage gate; looking again in 30 min"; nap 1800; continue
    fi
    groom_tools
    item=$(first_item)
    if [ -z "$item" ]; then         # nothing queued: look again in 5 min
      [ -f "$S/.tools-idle" ] || { say "the tools' queue is empty: waiting for an item"; touch "$S/.tools-idle"; }
      nap 300; continue
    fi
    rm -f "$S/.tools-idle"
    if [ "$item" = "$last" ]; then tries=$((tries + 1)); else last=$item; tries=1; fi
    [ "$tries" -gt 2 ] && { say "no progress on \"$item\" twice: stopping"; exit 1; }
    ready "$STOP" || continue       # paused, or the health check red: nothing new starts; a stop meanwhile ends it
    build_item "$item"; [ $? = 3 ] && tries=$((tries - 1))
    nap 30
  done
}

case "${1:-}" in
  loop) loop ;;
  *) sed -n '2,13p' "$0"; exit 2 ;;
esac
