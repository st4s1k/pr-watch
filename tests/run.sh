#!/bin/bash
# Runs every automated check, headless, in throwaway HOME folders (tests/sandbox.py):
#   decisions   what each card says, the health chip, Unblock's filter, config and log wording (no processes)
#   server      the dashboard API against a temp config: turns, links, Unblock, login check, pause, release,
#               Check now, port and token reuse, a repo that goes down, the setup wizard's install and gh login
#   install     install.sh --help / --check / --dry-run / a real install / uninstall.sh, the three questions
#   watcher     one cycle: holds, a wrong login, notifications, pause, GitHub down
#   update      automatic updates against a local bare remote
#   pages       the pages themselves: the dashboard and the setup page in headless Chrome (tests/browser.py; that
#               part is skipped without Google Chrome)
# Nothing reaches GitHub or launchd: tests/fake-gh holds a fake gh (answers from tests/fixtures, records every
# change in the sandbox's ~/.fake-gh/mutations.log instead of sending it) and fake launchctl, osascript,
# osacompile, terminal-notifier, open and brew.
#   tests/run.sh                 everything
#   tests/run.sh test_server     one module (or any unittest name, e.g. test_server.Changes)
# The tests run with their own temp folder (TMPDIR): whatever is left in it afterwards is a FAIL, and it is
# deleted in any case, also on Ctrl-C.
set -u
cd "$(dirname "$0")/.." || exit 1
PY=/usr/bin/python3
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
for file in bin/*.py dashboard/server.py tests/*.py tests/fake-gh/gh tests/fake-gh/launchctl; do
  "$PY" -c 'import ast, sys; ast.parse(open(sys.argv[1]).read(), sys.argv[1])' "$file" || { echo "FAIL $file"; FAIL=1; }
done
for file in install.sh uninstall.sh "Install PR Watch.command" bin/*.sh tests/run.sh skills/*/*.sh; do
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
if git grep -n -i -E "s[g]irlea|t[h]eunit|s[t]anislav|n[e]xtgen|n[x]t-api|g[i]sd88|b[a]yview|5[0]1" -- . ':!*.png' ':!support.json' ':!presets/default-presets.json'; then
  echo "FAIL personal or company strings above"; FAIL=1
else
  echo "ok   none"
fi

echo "== tests"
tests_tmp="$RUN_TMP/tests"; mkdir "$tests_tmp"
if [ $# -gt 0 ]; then
  targets=(); for name in "$@"; do targets+=("tests.$name"); done
  TMPDIR="$tests_tmp" "$PY" -W ignore::ResourceWarning -m unittest -v "${targets[@]}" 2>&1 | tee "$report"
else
  TMPDIR="$tests_tmp" "$PY" -W ignore::ResourceWarning -m unittest discover -s tests -t . -p 'test_*.py' -v 2>&1 | tee "$report"
fi
status=${PIPESTATUS[0]}
summary=$(grep -E "^(Ran|OK|FAILED)" "$report" | tr '\n' ' ')
[ "$status" = 0 ] || FAIL=1

echo "== temp folders"
left=$(ls -A "$tests_tmp")
if [ -n "$left" ]; then
  echo "FAIL the tests left temp folders behind: $(echo $left)"; FAIL=1
else
  echo "ok   the tests left no temp folders"
fi
echo
if [ $FAIL = 0 ]; then echo "ALL CHECKS PASSED ($summary)"; else echo "SOME CHECKS FAILED ($summary)"; fi
exit $FAIL
