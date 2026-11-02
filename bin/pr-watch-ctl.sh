#!/bin/bash
# Controls the PR watcher (the LaunchAgent named by "label" in config.json).
#   pr-watch-ctl.sh status | run | events | log | notify-test
#                   shutdown             stops everything (PR checks, reviews, updates): the job is disabled and
#                                        booted out, and stays off after a login or a restart until power-on
#                   power-on             loads it again (also one not loaded) and checks at once (Manual: none)
#                   quit                 the app's Quit: shutdown (it stays off: the app's next start powers it on,
#                                        unless you had shut it down), every review session and the timer ended,
#                                        every dashboard of this install stopped
#                   reopen               the app's start: power-on when its Quit turned the watcher off, else nothing
#                   notify-on | notify-off
#                   auto-review-on [repo] | auto-review-off [repo]   automatic review by a coding agent
#                   auto-review-hours <from> <to>|on|off the working hours, local time, 24 h (08:00 19:00),
#                                                        or their switch (off: always working)
#                   auto-rebase-on | auto-rebase-off     Auto-rebase (bin/rebase/): your PRs behind main rebased
#                                        and pushed by the watcher's check, in every repo (a repo named is refused:
#                                        no switch per repo); on starts a check at once (not while off, nor in Manual)
#                   auto-fix-on | auto-fix-off           Auto-fix: each My PRs card's own Auto-fix (bin/myprs/)
#                                        fixes, tests and stages the findings; pushes only with its Auto-push
#                   auto-push-on | auto-push-off         Auto-push (on by default): each My PRs card's own
#                                        Auto-push (bin/fixpush/); off, the settled fixes stay staged for your push
#                   auto-merge-on | auto-merge-off       Auto-merge (bin/automerge/, off by default): each PR of yours
#                                        into main is merged once approved and green, with nothing open on its card
#                   switches <repo> <pr> [--json]        that PR's switches (bin/prswitches.py), read only: one
#                                        line each, its own value and the flow step that holds it ("Auto-push
#                                        on, but the Push step is off"); --json: one object for a script; a PR
#                                        not yours, not open or not read: one line why, exit 1
#                   mine-review-on | mine-review-off     Private review (bin/minereview.py): your PRs' private
#                                        reviews start by themselves; off, only Review now starts one
#                   ticket-plan-on | ticket-plan-off     My tickets' Plan, Build and Fully automatic (bin/tickets/flow.py,
#                   ticket-build-on | ticket-build-off   off by default): your To Do tickets planned, a ready plan
#                   ticket-full-on | ticket-full-off     built, each by itself in the working hours; the PRs of the
#                                        tickets PR Watch starts get Auto-fix and Auto-push
#                   review-stop <repo> <pr>              a background review session (bin/background.py): ends its
#                                        pass now (claim released, lock dismissed), or closes its finished window
#                   review-now <repo> <pr>               puts that PR in the queue for a full background review,
#                                        asks in press order, at any hour, also with nothing new (size,
#                                        daily limit say at once why it does not start); on a PR
#                                        queued already it sends it to the front (Go first)
#                   review-mine <repo> <pr>              a private review of your own PR (My PRs): nothing goes
#                                        to GitHub; its findings show on the dashboard's My PRs page
#                   queue-order <repo> <pr> [<repo> <pr> ...] | reset   your own order of the review queue (the
#                                        dashboard's drag); reset: back to the automatic order
#                   mac-waits [--json]                   the sessions that wait for the Mac now, one line each
#                                        (bin/guard/macwait.py: "ABC-123 waits for the Mac since 13:17 (pid 75681)"); none: nothing
#                   errors [--all] [--json]              the open errors (bin/errorsctl.py: neither acknowledged nor
#                                        working again; --all: every one), newest first; --json: one list for a script
#                   errors-ack <id>... | --all           acknowledges those (--all: every one not acknowledged yet),
#                                        as the Errors panel's Acknowledge; prints how many
#                   states [--json]                      every state table (bin/statesctl.py) with its time limits
#                                        and expected next steps, and the path of the move log (state-machine.log)
#                   health [--json]                      PR Watch's own answer to "am I healthy?" (bin/healthctl.py):
#                                        "PR Watch: green", or one line per problem with its time, owner and rule;
#                                        exit 1 when not green; --json: {"green", "problems", "at"}
#                   report "<what went wrong>" [--pr <repo> <pr>] [--detail <text>]   a PR Watch problem its caller
#                                        noticed, for a terminal, a script or any session (bin/errorsctl.py): one
#                                        warning in the Errors panel, "reported by" the session that runs it (else
#                                        "a terminal"), never a notification by itself; prints the record's id
#                   reply <repo> <pr> <id>[,<id>...]|all "<text>" [--diff <file>|- | --folder <path>]   what a
#                                        Claude session says about findings of a private review (bin/threadreply.py):
#                                        your session's goes to the review, the review's to your session; shown under
#                                        each finding on its My PRs card, a diff (a file, "-": stdin) as one line that
#                                        opens to it; a fix's folder (--folder, else where a reply that says fixed
#                                        runs) checked now, the only one the review reads; the review may also answer
#                                        about a teammate's comment it read (c<id>)
#                   comment <repo> <pr> <c-id> fixed|"your call"|"not changed" "<why>" [--reply "<text>"]
#                           [--folder <path> | --diff <file>|-]   your session's word on a teammate's comment
#                                        (bin/commentreport.py), shown under it on its My PRs card, with the reply it
#                                        drafted for your Post there; a fix's folder (--folder, else where it runs)
#                                        checked now, or its diff, the only one the review reads
#                   change <repo> <pr> "<what>" [--why <link>]   a session (the ticket's) hands the PR's fix session a
#                                        change (bin/handchange.py): an open item of that session on its My PRs card;
#                                        prints its id (h1)
#                   change-done <repo> <pr> <h-id> "<what it did>" [--folder <path> | --diff <file>|-]   the fix
#                                        session staged it there: the review reads it
#                   fixes-staged <repo> <pr> [--note <file>] [--folder <path> | --diff <file>|-]   every fix staged
#                                        (bin/pushfixes.py): the review reads it, then PR Watch folds it into
#                                        the PR's one commit, pushes with a lease and posts the note and the replies
#                   conflicts-solved <repo> <pr>         the conflict session staged every file: PR Watch continues the
#                                        rebase and pushes with a lease (bin/conflictsession/solved.py)
#                   conflicts-call <repo> <pr> "<why>"   the conflict is not the session's to settle: the maintainer is asked
#                   check-staged <repo> <pr> [--note <file>]   the check session staged the fix of its check: PR
#                                        Watch pushes it as fixes-staged's are (bin/checksession/staged.py)
#                   check-call <repo> <pr> "<why>"       the check is not the session's to fix: the maintainer is asked
#                   post-replies <repo> <pr>             posts the replies the session drafted to the comments a push
#                                        fixed (PR Watch does it after its push; bin/postreplies.py)
#                   net-failed <repo> <pr> replies|description "<the error>"   a fix session's GitHub step
#                                        failed on the network (bin/pushfixes.py): PR Watch pauses, and tells
#                                        the session once to finish it when GitHub answers; not the network: exit 1
#                   claim <repo> <pr> | unclaim <repo> <pr>   the Claude session that runs it takes the PR (its ticket
#                                        in that repo) or lets it go (bin/claims.py): PR Watch tells the session that
#                                        claimed it
#                   wait <repo> <pr> "<who>" "<what>" [--link <url>] [--story] | unwait <repo> <pr>   the PR waits
#                                        for someone outside GitHub (bin/waitmark.py): it and the PRs stacked on it
#                                        (--story: every PR of its ticket) amber, Merge holds them until unwait
#                   now <KEY or repo pr> "<doing>" [--waits "<what>" --on "<who>"] | now <KEY or repo pr> --clear
#                                        that session's line: what it does and what it waits for (bin/devsession/sessionnow.py),
#                                        for its card; set whenever its turn ends with work still going
#                   ack <repo> <pr> [<id>,...|all]       that session is on the items PR Watch told it (bin/answers.py)
#                   not-mine <repo> <pr> "<why>" [<id>,...|all]   they are not its: its words go on the card, and
#                                        nothing more about the PR goes to it
#                   open <repo> <pr>                     that PR's open findings, teammates' comments and handed
#                                        changes, each with its id, owner, state and full text, read only
#                                        (bin/openlist.py): the fallback when a message to the session timed out
#                   step <KEY> read|plan|planned|build|test|pr   PR Watch's own session on a ticket says the step it
#                                        starts (bin/ticketctl.py), for the ticket's row and card on My tickets
#                   ask <KEY> "<question>" [--recommended "<answer>" [--why "<line>"]] ["<question>" ...]   that session asks
#                                        you its round of questions, each with the answer it recommends, then waits
#                   unask <KEY> "<why>"   that session takes its open question back: it was answered elsewhere
#                   question <KEY> --for <role> --blocks <what|none> --file <json>   a question for someone else, in
#                                        parts, for My tickets' Questions for others (bin/tickets/questions.py)
#                   decided <KEY> <id> "<what it read>"   that session read the answer to its question for others
#                   repo <KEY> <repo>    you named another watched repo for it: PR Watch ends that session and
#                                        starts one there, the ticket's notes kept (bin/tickets/repomove.py)
#                   claim-ticket <KEY> | unclaim-ticket <KEY>   you are on the ticket, for the ticket board or any tool
#                                        (bin/tickets/ticketclaim.py): PR Watch starts nothing on it, and its own session on
#                                        it stops before its next step; unclaim-ticket lets it go
#                   chat <id> <kind> "<text>" [--file <path>] [--old <a> --new <b> --undo <token>] [--source <label>=<link>]...
#                                        a chat's session shows a message in its thread (bin/chat/ctl.py): only the
#                                        kinds of that chat's spec (say, ask, changed, working and its own), any other
#                                        refused; only the sessions PR Watch starts for a chat run it
#                   ticket-draft <chat> set <field>=<value>... | body <file or one line with \n breaks> | edit <KEY> | needs | show
#                                        the New ticket chat's session builds its draft (bin/newticket/ctl.py); only
#                                        that chat's session runs it, and it never writes to Jira
#                   ticket-needed <KEY> --what "<one line>" --why "<one line>"
#                                        a ticket's session says a ticket is needed (bin/newticket/neededctl.py): it shows
#                                        on My tickets and the session goes on; it never drafts or writes a ticket
#                   ticket-needed-done <KEY> <id> --why "<one line>"
#                                        the story's session takes an ask back: the work went into a PR of its own
#                                        ticket; the ask leaves My tickets
#                   code <repo> <pattern> [-- <path>...] | code <repo> show <path>
#                                        git grep, or one file, at origin's main of a watched repo, fetched first,
#                                        never the work tree (bin/chatreads/); a chat's session reads with it
#                   board [open] | board <words>         the open tickets of the team's Jira project, or a search
#                                        by words, done ones too: key, summary, state, assignee; reads only
#                   prs [all|<repo>]                     the open PRs of a watched repo or all, reads only
#                   pr-checks <repo> <number>            that PR (title, author, branch, state, link) and the checks
#                                        failing on it, reads only
#                   refs sync|status|ls|show|grep|diff|permalink ...   the reference repos at their latest main
#                                        (bin/refs.py, which prints its words with none)
#                   paths                the config file, then the state folder, one per line (~/.pr-watch, or where
#                                        $PR_WATCH_CONFIG points), also before they exist (bin/core/home.py)
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one).
HERE=$(cd "$(dirname "$0")" && pwd)
PY=/usr/bin/python3
export PATH="$(dirname "$(command -v gh 2>/dev/null || echo /opt/homebrew/bin/gh)"):/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
export PR_WATCH_BY=${PR_WATCH_BY:-pr-watch-ctl}           # settings.log says who changed a setting
[ "${1:-}" != paths ] || exec "$PY" "$HERE/prwatch.py" paths     # before the config is read: it is asked also without one
[ "${1:-}" != now ] || { shift; exec "$PY" -B "$HERE/devsession/sessionnow.py" "$@"; }   # before the config calls: a line answers at once
cfg() { "$PY" "$HERE/prwatch.py" get "$1"; }
LABEL=$(cfg label) || exit 1
STATE=$(cfg state_dir)
DOMAIN=gui/$(id -u)
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist

loaded() { "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; }
on_off() { [ -e "$STATE/$1" ] && echo off || echo on; }
off() { "$PY" "$HERE/prwatch.py" off-state; }                   # "since <iso> by <shut down|quit>" while off
manual() { [ "$(cfg check_interval)" = 0 ] || [ -e "$STATE/.pr-watchd.paused" ]; }   # only Check now checks
                                                                # (a pause from before counts as Manual)
hhmm() { date -j -u -f "%Y-%m-%dT%H:%M:%SZ" "$1" +%s 2>/dev/null | xargs -I{} date -r {} "+%H:%M"; }
looks() { [ "$(cfg update_check_interval)" != 0 ]; }            # update_check_interval 0: no update look by itself

status() {
  down=$(off)
  if [ -n "$down" ]; then
    set -- $down
    echo "Watcher: off since $(hhmm "$2"): no PR checks, no reviews, no updates ($0 power-on)"
  elif loaded && manual; then echo "Watcher: on, manual (checks only when you press Check now, or: $0 run$(looks && echo "; updates still run"))"
  elif loaded; then
    from=$("$PY" "$HERE/prwatch.py" watcher-from)
    echo "Watcher: running (checks $(cfg check_interval) s after the end of the last check)${from:+ · from $from}"
  else echo "Watcher: stopped (./install.sh or: $0 power-on)"; fi
  last=$("$PY" "$HERE/prwatch.py" last-end)
  if [ -n "$last" ]; then
    ago=$(( $(date -u +%s) - $(date -u -j -f "%Y-%m-%dT%H:%M:%SZ" "$last" +%s) ))
    echo "Last check: ended $(hhmm "$last"), ${ago}s ago"
  else
    echo "Last check: never"
  fi
  "$PY" "$HERE/update.py" summary 2>/dev/null || true
  echo "Notifications: $(on_off .pr-watchd.no-notify)"
  "$PY" "$HERE/prwatch.py" auto-review
  "$PY" -B "$HERE/prswitches.py" status
  "$PY" "$HERE/background.py" list
  echo
  echo "Repos:"
  "$PY" "$HERE/prwatch.py" repos | while read -r name host repo; do
    pending=$("$PY" "$HERE/watch-prs.py" check "$name" 2>/dev/null)
    count=$(printf '%s' "$pending" | grep -c '^PR ' || true)
    echo "  $name ($host/$repo): $count waiting for a review"
    [ -n "$pending" ] && echo "$pending" | sed 's/^/    /'
  done
  echo
  echo "Last events:"
  if [ -s "$STATE/events.log" ]; then tail -5 "$STATE/events.log" | sed 's/^/  /'; else echo "  none"; fi
  echo "Last actions:"
  if [ -s "$STATE/actions.log" ]; then tail -5 "$STATE/actions.log" | sed 's/^/  /'; else echo "  none"; fi
}

open_log() {
  mkdir -p "$STATE" && touch "$STATE/$1"
  if [ -d "/Applications/Visual Studio Code.app" ]; then open -a "Visual Studio Code" "$STATE/$1"; else open -t "$STATE/$1"; fi
}

off_first() { [ -z "$(off)" ] || { echo "The watcher is off: Power on first"; exit 1; }; }

shutdown() {
  # the marker first: a start that comes meanwhile does nothing (pr-watchd.py, tick_due), and a check that runs skips
  # what is left of it; it is waited for (up to 45 s), so no review starts half recorded and no update stops half way.
  # disable keeps launchd from loading the job at the next login, bootout ends it. $1: who ("quit": the app's Quit)
  "$PY" "$HERE/prwatch.py" off-write --by "${1:-shut down}" || exit 1
  rm -f "$STATE/.pr-watchd.check-now"
  "$PY" "$HERE/prwatch.py" wait-idle 45 || true
  "$LAUNCHCTL" disable "$DOMAIN/$LABEL"
  out=$("$LAUNCHCTL" bootout "$DOMAIN/$LABEL" 2>&1)
  for _ in 1 2 3 4 5 6 7 8 9 10; do loaded || break; sleep 0.5; done
  if loaded; then                                    # the marker stays: every start does nothing while it is there
    echo "Watcher off, but launchd still lists it: ${out:-still loaded}"; exit 1
  fi
  echo "Watcher off: no PR checks, no reviews, no updates until you power it on"
}

power_on() {
  # a Power on that fails leaves it off, as it was (the marker put back, the job disabled again)
  since=$(off); by=${since#* by }; since=${since#since }; since=${since%% by *}
  "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
  if manual; then check=; running="Watcher on, manual: checks only when you press Check now"
  else
    check=1; running="Watcher on, checking now"
    mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"
  fi
  if loaded; then
    "$PY" "$HERE/prwatch.py" off-clear
    [ -n "$check" ] && "$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" > /dev/null 2>&1
    echo "$running"; return
  fi
  failed() {
    rm -f "$STATE/.pr-watchd.check-now"
    [ -z "$since" ] || "$LAUNCHCTL" disable "$DOMAIN/$LABEL"      # still off: also after a restart
    echo "$1"; exit 1
  }
  [ -f "$PLIST" ] || failed "Watcher not installed: run the setup's Install"
  "$PY" "$HERE/prwatch.py" off-clear               # RunAtLoad: the start the bootstrap makes must find it gone
  out=$("$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST" 2>&1) && { echo "$running"; return; }
  [ -z "$since" ] || "$PY" "$HERE/prwatch.py" off-write "$since" --by "$by"
  failed "Could not start the watcher: $out"
}

quit_all() {
  # the app's Quit: nothing of PR Watch runs after it. Off as Shut down, marked "quit" (one you shut down yourself
  # stays yours: then the app's next start leaves it off); a running pass is stopped as its Stop (claim released,
  # lock dismissed) and every session and the timer closed; the dashboards last (the app's own runs this). A step
  # that fails never keeps the next from running. No watcher installed: nothing to turn off
  failed=
  if [ -z "$(off)" ] && { loaded || [ -f "$PLIST" ]; }; then (shutdown quit) || failed=1; fi
  "$PY" "$HERE/background.py" end-all --by Quit || { echo "Closing the review sessions failed"; failed=1; }
  "$PY" "$HERE/prwatch.py" stop-running --leave-app || { echo "Stopping the dashboards failed"; failed=1; }
  [ -z "$failed" ] || exit 1
  echo "Everything stopped: the watcher starts again when you open the app"
}

reopen() {
  # the app's start: a watcher its Quit turned off goes on again (a Shut down of yours stays, until Power on)
  case "$(off)" in
    *" by quit") power_on ;;
    *) echo "Nothing to do" ;;
  esac
}

run_now() {
  off_first
  if ! loaded; then echo "The watcher is not running: Power on first"; exit 1; fi
  mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"       # this start checks PRs (Manual: the others do not)
  # no -k: a start that runs goes on (launchd starts no second copy of it), and checks again at its end for the flag
  out=$("$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" 2>&1) && echo "Check started" \
    || { rm -f "$STATE/.pr-watchd.check-now"; echo "Could not start a check: $out"; exit 1; }
}

check_soon() {                                  # Automatic review, Auto review or Auto-rebase on: a check now, quietly
  [ -z "$(off)" ] && ! manual && loaded || return 0   # Manual: only Check now checks
  mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"
  "$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" > /dev/null 2>&1 || rm -f "$STATE/.pr-watchd.check-now"
}

case "$1" in
  status)      status ;;
  shutdown)    shutdown ;;
  power-on)    power_on ;;
  quit)        quit_all ;;
  reopen)      reopen ;;
  run)         run_now ;;
  auto-review-on)  "$PY" "$HERE/prwatch.py" set-auto-review true ${2:+"$2"} && check_soon ;;
  auto-review-off) "$PY" "$HERE/prwatch.py" set-auto-review false ${2:+"$2"} ;;
  auto-rebase-on)  "$PY" "$HERE/prwatch.py" set-auto-rebase true ${2:+"$2"} && check_soon ;;
  auto-rebase-off) "$PY" "$HERE/prwatch.py" set-auto-rebase false ${2:+"$2"} ;;
  auto-fix-on)     "$PY" "$HERE/prwatch.py" set-auto-fix true ;;
  auto-fix-off)    "$PY" "$HERE/prwatch.py" set-auto-fix false ;;
  auto-push-on)    "$PY" "$HERE/prwatch.py" set-auto-push true ;;
  auto-push-off)   "$PY" "$HERE/prwatch.py" set-auto-push false ;;
  auto-merge-on)   "$PY" "$HERE/prwatch.py" set-auto-merge true && check_soon ;;
  auto-merge-off)  "$PY" "$HERE/prwatch.py" set-auto-merge false ;;
  switches)        shift; "$PY" -B "$HERE/prswitches.py" "$@" ;;
  mine-review-on)  "$PY" "$HERE/prwatch.py" set-mine-review true && check_soon ;;
  mine-review-off) "$PY" "$HERE/prwatch.py" set-mine-review false ;;
  ticket-plan-on|ticket-build-on|ticket-full-on)       "$PY" "$HERE/prwatch.py" "set-${1%-on}" true && check_soon ;;
  ticket-plan-off|ticket-build-off|ticket-full-off)    "$PY" "$HERE/prwatch.py" "set-${1%-off}" false ;;
  auto-review-hours) "$PY" "$HERE/prwatch.py" set-auto-review-hours ${2:+"$2"} ${3:+"$3"} ;;
  review-stop) "$PY" "$HERE/background.py" stop ${2:+"$2"} ${3:+"$3"} ;;
  review-now)  "$PY" "$HERE/background.py" review-now ${2:+"$2"} ${3:+"$3"} ;;
  review-mine) "$PY" "$HERE/background.py" review-mine ${2:+"$2"} ${3:+"$3"} ;;
  queue-order) shift; "$PY" "$HERE/background.py" order "$@" ;;
  mac-waits)   shift; "$PY" -B "$HERE/guard/macwait.py" list "$@" ;;
  errors)      shift; "$PY" "$HERE/errorsctl.py" list "$@" ;;
  errors-ack)  shift; "$PY" "$HERE/errorsctl.py" ack "$@" ;;
  report)      shift; "$PY" "$HERE/errorsctl.py" report "$@" ;;
  states)      shift; "$PY" -B "$HERE/statesctl.py" "$@" ;;
  health)      shift; "$PY" -B "$HERE/healthctl.py" "$@" ;;
  reply)       shift; "$PY" -B "$HERE/threadreply.py" "$@" ;;
  comment)     shift; "$PY" -B "$HERE/commentreport.py" "$@" ;;
  change|change-done) "$PY" -B "$HERE/handchange.py" "$@" ;;
  post-replies) shift; "$PY" -B "$HERE/postreplies.py" "$@" ;;
  fixes-staged) shift; "$PY" -B "$HERE/pushfixes.py" "$@" ;;
  conflicts-solved) shift; "$PY" -B "$HERE/devhands.py" conflict solved "$@" ;;
  conflicts-call) shift; "$PY" -B "$HERE/devhands.py" conflict call "$@" ;;
  check-staged) shift; "$PY" -B "$HERE/devhands.py" check staged "$@" ;;
  check-call) shift; "$PY" -B "$HERE/devhands.py" check call "$@" ;;
  net-failed)  shift; "$PY" -B "$HERE/pushfixes.py" net-failed "$@" ;;
  claim|unclaim) "$PY" -B "$HERE/claims.py" "$@" ;;
  wait|unwait) "$PY" -B "$HERE/waitmark.py" "$@" ;;
  ack|not-mine) "$PY" -B "$HERE/answers.py" "$@" ;;
  open)        "$PY" -B "$HERE/openlist.py" "$@" ;;
  step|ask|unask|repo|question|decided) "$PY" -B "$HERE/ticketctl.py" "$@" ;;
  claim-ticket|unclaim-ticket) "$PY" -B "$HERE/tickets/ticketclaim.py" "$@" ;;
  chat)        shift; "$PY" -B "$HERE/chatctl.py" "$@" ;;
  ticket-draft) shift; "$PY" -B "$HERE/ticketdraftctl.py" "$@" ;;
  ticket-needed) shift; "$PY" -B "$HERE/ticketdraftctl.py" needed "$@" ;;
  ticket-needed-done) shift; "$PY" -B "$HERE/ticketdraftctl.py" needed done "$@" ;;
  code|board|prs|pr-checks) "$PY" -B "$HERE/chatreadsctl.py" "$@" ;;
  refs)        shift; "$PY" -B "$HERE/refs.py" "$@" ;;
  notify-on)   rm -f "$STATE/.pr-watchd.no-notify" && echo "Notifications on" ;;
  notify-off)  mkdir -p "$STATE" && touch "$STATE/.pr-watchd.no-notify" && echo "Notifications off" ;;
  notify-test) "$PY" "$HERE/prwatch.py" notify-test ;;
  events)      open_log events.log ;;
  log)         open_log actions.log ;;
  *)           me=$(basename "$0")
               echo "usage: $me status | run | events | log | notify-test"
               echo "       $me shutdown | power-on    off: no checks, reviews or updates, also after a restart"
               echo "       $me notify-on | notify-off"
               echo "       $me paths   the config file and the state folder, one per line"
               echo "       $me auto-review-on [repo] | auto-review-off [repo] | auto-review-hours <from> <to>|on|off"
               echo "       $me switches <repo> <pr> [--json]   that PR's switches, read only (Auto-fix, Auto-push, Auto-merge, ...)"
               echo "       $me review-stop <repo> <pr>    ends a background review session (or closes its window)"
               echo "       $me review-now <repo> <pr>     puts that PR in the queue for a background review"
               echo "       $me review-mine <repo> <pr>    a private review of your own PR (nothing on GitHub)"
               echo "       $me queue-order <repo> <pr> ... | reset   your own order of the review queue"
               echo "       $me errors [--all] [--json] | errors-ack <id>... | --all   list or acknowledge the errors"
               echo "       $me states [--json]   every state table, its time limits and next steps, and the move log's path"
               echo "       $me health [--json]   \"PR Watch: green\", or one line per problem; exit 1 when not green"
               echo "       $me report \"<what went wrong>\" [--pr <repo> <pr>] [--detail <text>]   a PR Watch problem"
               echo "       $me reply <repo> <pr> <id>[,<id>...]|all \"<text>\" [--diff <file>|- | --folder <path>]   about a private review's findings"
               echo "       $me comment <repo> <pr> <c-id> fixed|\"your call\"|\"not changed\" \"<why>\" [--reply \"<text>\"] [--folder <path> | --diff <file>|-]   about a teammate's comment"
               echo "       $me change <repo> <pr> \"<what>\" [--why <link>] | change-done <repo> <pr> <h-id> \"<what it did>\" [--folder <path> | --diff <file>|-]   a change handed to the PR's fix session"
               echo "       $me post-replies <repo> <pr>  posts the replies to the comments your push fixed"
               echo "       $me conflicts-solved <repo> <pr> | conflicts-call <repo> <pr> \"<why>\"   the conflict session: every file staged (PR Watch pushes) | not its to settle"
               echo "       $me check-staged <repo> <pr> [--note <file>] | check-call <repo> <pr> \"<why>\"   the check session: its fix staged (PR Watch pushes) | not its to fix"
               echo "       $me fixes-staged <repo> <pr> [--note <file>] [--folder <path> | --diff <file>|-]   every fix staged: PR Watch pushes"
               echo "       $me claim <repo> <pr> | unclaim <repo> <pr>   the Claude session running it takes the PR or lets it go"
               echo "       $me net-failed <repo> <pr> replies|description \"<the error>\"   a step of a fix session failed on the network: told again once GitHub answers"
               echo "       $me wait <repo> <pr> \"<who>\" \"<what>\" [--link <url>] [--story] | unwait <repo> <pr>   the PR and the ones on it (--story: its story) wait for someone: Merge holds"
               echo "       $me ack <repo> <pr> [<id>,...|all] | not-mine <repo> <pr> \"<why>\" [<id>,...|all]   its answer to what PR Watch told it"
               echo "       $me open <repo> <pr>  the PR's open findings, comments and handed changes in full, read only"
               echo "       $me step <KEY> read|plan|planned|build|test|pr | ask <KEY> \"<question>\" [--recommended \"<answer>\"] ... | unask <KEY> \"<why>\"   PR Watch's own session on a ticket"
               echo "       $me repo <KEY> <repo>   that session moves to the watched repo you named"
               echo "       $me question <KEY> --for <role> --blocks <what|none> --file <json> | decided <KEY> <id> \"<what it read>\"   a question for others"
               echo "       $me claim-ticket <KEY> | unclaim-ticket <KEY>   you are on the ticket: PR Watch keeps off it"
               echo "       $me chat <id> <kind> \"<text>\" [options]   a chat's session shows a message (its chat only)"
               echo "       $me ticket-draft <chat> set|body|edit|needs|show   the New ticket chat's session builds its draft"
               echo "       $me code <repo> <pattern> [-- <path>...] | code <repo> show <path> | board [open] | board <words>   reads for a chat's session"
               echo "       $me prs [all|<repo>] | pr-checks <repo> <number> | refs <word> ...   open PRs, a PR's failing checks, the reference repos"
               echo "       $me ticket-needed <KEY> --what \"<line>\" --why \"<line>\"   a ticket's session says a ticket is needed"
               echo "       $me ticket-needed-done <KEY> <id> --why \"<line>\"   the story's session takes an ask back: the work went into a PR of its own ticket"
               exit 2 ;;
esac
