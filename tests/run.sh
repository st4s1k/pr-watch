#!/bin/bash
# Runs every automated check, headless, in throwaway HOME folders (tests/sandbox.py):
#   decisions   what each card says, the health chip, the Stale main status, config and log wording, team presets and
#               the built-in presets file's format (no processes)
#   errors      errors.log: one record per error with a count, secrets blanked out, rotation, two writers at once
#   server      the dashboard API against a temp config: turns, links, Approve, login check, Manual,
#               Check now, port and token reuse, a repo that goes down, the setup wizard's install and gh login,
#               the team presets, their preview and the manager (yours, the built-in ones hidden and restored)
#   install     install.sh --help / --check / --dry-run / a real install / uninstall.sh, the three questions
#   watcher     one cycle: the sweep after an update, a wrong login, notifications, Manual, GitHub down
#   sessions    claims and the watch owner: one session per review pass, the hook, the event monitor; the
#               background review sessions (fake tmux and claude): start, limit, stay open, Stop, the queue
#   update      updates and releases against a local bare remote: the watcher, the dashboard's look at its
#               start, the automatic update, bin/release.sh (the fake gh records gh release create and upload)
#   refs        bin/refs.py: the reference repos fetched and read at origin's main (local bare remotes), never the
#               folder's own work; the dashboard's /api/refs and Fetch now
#   app         the desktop app: built with the real swiftc (skipped without it), its DMG, the dashboard run from
#               inside it, its update (download, SHA-256, signature, swap), its install and notifications, the
#               release workflow
#   pages       the pages themselves: the dashboard and the setup page in headless Chrome (tests/browser.py), and
#               the README pictures (docs/development/make-screenshots.sh); that part is skipped without Google
#               Chrome
#   architecture the guard tests: the big files only shrink, gh and the clock through their module, colours in the
#               tokens, components through ui/api.js, small vendored libraries (no browser)
#   components  the dashboard's components in headless Chrome: the gallery in every theme, the Repos list, the
#               render budgets
#   harness     the harness itself: nothing left behind, the parallel runner, each sandbox's own ports
# Nothing reaches GitHub or launchd: tests/fake-gh holds a fake gh (answers from tests/fixtures, records every
# change in the sandbox's ~/.fake-gh/mutations.log instead of sending it) and fake launchctl, osascript,
# swiftc, lipo, terminal-notifier, open, brew, tmux and claude (a background review session that plays a pass), and
# codesign (the real one, able to name a team). No notification reaches the Mac's screen either: each job's
# notifications go to a log of its own, and tests/noscreen (first on its PATH) refuses osascript and
# terminal-notifier and fails the job.
#   tests/run.sh                 everything (about 13 min at TEST_JOBS=4, 2026-10-06)
#   tests/run.sh test_server     one module (or any unittest name, e.g. test_server.Changes; a feature's own:
#                                errors.tests.test_plugin)
#   tests/run.sh --changed <path>...   the tests that cover those files (tests/changed.py: a feature's own, those of
#                                the features that use its api, its older module, the guards; all of them when a
#                                source file maps to none); paths from the repo
#   TEST_JOBS=1 tests/run.sh     one job at a time
# The tests run side by side (tests/parallel.py): each class in parts of a few tests, each part a job (one unittest
# process), at most TEST_JOBS at once (default: the CPU count minus one). install.sh runs once per starting state and
# every other sandbox that starts so gets a copy (tests/installs.py), as do test_update's git repos
# (tests/repocopies.py); each part starts one Chrome, a private window per test (tests/browser.py). Every module is
# compiled once for the run and read from there by every process (tests/bytecode.py): a sandbox's fresh HOME has no
# bytecode cache of its own. == budget says the tests' minutes and counts the installs, dashboard starts and Chrome
# starts; after a full run that passed with nothing skipped the counts are held to "suite" in tests/architecture.json,
# which only goes down (tests/budget.py). It also says the waits that gave up (each job's output names the line: 60 s
# for nothing) and the ten slowest tests (tests/slowest.py times each one): where the next cut of the run's time
# starts. Each job's output is shown whole, in a fixed order; a failed job's output comes last. Each job has its own
# temp folder (TMPDIR) inside the run's, with its HOME in it: whatever is left in one afterwards is a FAIL, and it is
# all deleted in any case, also on Ctrl-C (an interrupted test still stops its servers and deletes its sandbox). Each
# sandbox has its own dashboard ports, so no job takes another's.
set -u
cd "$(dirname "$0")/.." || exit 1
PY=/usr/bin/python3
if [ "${1:-}" = --changed ]; then                       # ARCHITECTURE.md's map read backwards
  shift
  names=$("$PY" tests/changed.py "$@") || exit 1
  if [ "$names" = ALL ]; then echo "== a changed file maps to no test: every test"; set --
  else
    set -- $names
    if [ $# = 0 ]; then echo "no tests cover these files"; exit 0; fi
    echo "== the changed files' tests: $*"
  fi
fi
FAIL=0
export PYTHONDONTWRITEBYTECODE=1                         # no __pycache__ here, no ~/Library/Caches/com.apple.python
RUN_TMP=$(mktemp -d -t pr-watch-run) || exit 1
report="$RUN_TMP.report"
trap 'rm -rf "$RUN_TMP" "$report"' EXIT
trap 'exit 130' INT TERM

echo "== safety"
tmp_home="$RUN_TMP/safety-home"; mkdir "$tmp_home"
found=$(env -i HOME="$tmp_home" PATH="$PWD/tests/fake-gh:/usr/bin:/bin:/usr/sbin:/sbin" sh -c 'command -v gh; command -v launchctl' | tr '\n' ' ')
rm -rf "$tmp_home"
if [ "$found" = "$PWD/tests/fake-gh/gh $PWD/tests/fake-gh/launchctl " ]; then
  echo "ok   the sandbox PATH finds the fake gh and the fake launchctl first"
else
  echo "FAIL the sandbox PATH does not find the fakes first: $found"; exit 1
fi

echo "== syntax"
for file in bin/*.py bin/*/*.py bin/*/*/*.py dashboard/server.py tests/*.py tests/fake-gh/*.py tests/fake-gh/gh tests/fake-gh/launchctl \
            tests/fake-gh/swiftc tests/fake-gh/codesign tests/fake-gh/tmux tests/fake-gh/claude; do
  "$PY" -c 'import ast, sys; ast.parse(open(sys.argv[1]).read(), sys.argv[1])' "$file" || { echo "FAIL $file"; FAIL=1; }
done
for file in install.sh uninstall.sh "Install PR Watch.command" bin/*.sh docs/development/*.sh tests/run.sh \
            tests/fake-gh/lipo tests/noscreen/osascript skills/*/*.sh; do
  bash -n "$file" || { echo "FAIL $file"; FAIL=1; }
done
if command -v node > /dev/null; then
  for page in dashboard/index.html dashboard/setup.html; do
    work="$RUN_TMP/page"; mkdir -p "$work"
    { cat dashboard/common.js                           # inlined before the page's own script: no name may clash
      "$PY" -c 'import re, sys; print("\n".join(re.findall(r"<script>(.*?)</script>", open(sys.argv[1]).read(), re.S)))' \
        "$page"; } > "$work/page.js"
    if node --check "$work/page.js" 2> "$work/errors"; then echo "ok   $page script"
    else echo "FAIL $page script"; cat "$work/errors"; FAIL=1; fi
    rm -rf "$work"
  done
else
  echo "skip page scripts (node not installed)"
fi
[ $FAIL = 0 ] && echo "ok   every file parses"

echo "== no personal or company strings in tracked files"
# each word is written with one letter in brackets: the pattern matches the word, but this file does not
# contain it, so the check covers this file too. Exempt on purpose, and only these: support.json (the
# maintainer's donation details, shown in the dashboard) and presets/default-presets.json (built-in team presets).
# The user id only as a number of its own: minified code (dashboard/vendor/) has it inside longer ones.
if git grep -n -i -E "s[g]irlea|t[h]eunit|s[t]anislav|n[e]xtgen|n[x]t-api|g[i]sd88|b[a]yview|(^|[^0-9])5[0]1([^0-9]|$)|s[p]ortsbook|w[a]gering|b[e]tslip|b[e]tsettled|c[o]mmon-tenancy|s[e]ttlement|c[u]rrent_tenant|p[e]ndingsweep|a[d]r-0062" -- . ':!*.png' ':!support.json' ':!presets/default-presets.json'; then
  echo "FAIL personal or company strings above"; FAIL=1
else
  echo "ok   none"
fi

echo "== tests"
export PYTHONPYCACHEPREFIX="$RUN_TMP/bytecode"     # every module compiled once, read by every process (tests/bytecode.py)
"$PY" tests/bytecode.py "$PYTHONPYCACHEPREFIX" || echo "     some modules did not compile: their processes compile them"
tests_tmp="$RUN_TMP/tests"; mkdir "$tests_tmp"
counts="$RUN_TMP/counts"; mkdir "$counts"          # each test process's installs, dashboard and Chrome starts
installs="$RUN_TMP/installs"; mkdir "$installs"    # one install.sh per starting state, copied (tests/installs.py)
# Claude's servers answer in every test, never the real ones (bin/healthcheck.py asks them while a login check fails)
TMPDIR="$tests_tmp" PR_WATCH_TEST_COUNTS="$counts" PR_WATCH_TEST_INSTALLS="$installs" PR_WATCH_CLAUDE_URL=file:///dev/null \
  "$PY" tests/parallel.py "$@" 2>&1 | tee "$report"
status=${PIPESTATUS[0]}
summary=$(grep -E "^(Ran|OK|FAILED)" "$report" | tail -n 2 | tr '\n' ' ')   # the last two: all jobs added up
[ "$status" = 0 ] || FAIL=1

echo "== budget"                                 # DECISIONS "The suite has a budget, held by counts"
hold=                                             # only a whole run counts what the whole suite costs
if [ $# = 0 ] && [ "$status" = 0 ] && [ "$(tail -n 1 "$report")" = OK ]; then hold=--full
elif [ $# = 0 ]; then echo "     not held: the run failed or skipped tests"; fi
took=$(grep -E "^Ran [0-9]+ tests? in [0-9.]+s$" "$report" | tail -n 1 | sed -E 's/.* in ([0-9.]+)s$/\1/')   # the wall time
"$PY" tests/budget.py --check "$counts" $hold ${took:+--took "$took"} || FAIL=1
"$PY" tests/slowest.py --report "$counts"         # where the next cut of the run's time starts

echo "== temp folders"
# each job's own folder is gone once the job left it empty: whatever is still in one, or next to them, was left
left=$(cd "$tests_tmp" && find . -mindepth 1 -maxdepth 2 \( -path './*/*' -o ! -type d -o -empty \) | sed 's|^\./||')
if [ -n "$left" ]; then
  echo "FAIL the tests left temp folders behind: $(echo $left)"; FAIL=1
else
  echo "ok   the tests left no temp folders"
fi
echo
if [ $FAIL = 0 ]; then echo "ALL CHECKS PASSED ($summary)"; else echo "SOME CHECKS FAILED ($summary)"; fi
exit $FAIL
