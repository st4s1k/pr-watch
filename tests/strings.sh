#!/bin/bash
# strings.sh [--staged]: no personal or company strings in tracked files. Run by tests/run.sh, by the tools' check
# (dev/devboard/check.sh) and by the pre-commit hook (dev/git-hooks/pre-commit, with --staged: the files as staged).
# Prints file:line:text for each hit and exits 1; exits 0 when none.
# Each word is written with one letter in brackets: the pattern matches the word, but this file does not
# contain it, so the check covers this file too. Exempt on purpose, and only these: support.json (the
# maintainer's donation details, shown in the dashboard) and presets/default-presets.json (built-in team presets), and Cargo.lock (hex checksums can spell the user id)
# The user id only as a number of its own: minified code (dashboard/vendor/) has it inside longer ones.
cd "$(dirname "$0")/.." || exit 2
mode=""; [ "${1:-}" = --staged ] && mode=--cached
# shellcheck disable=SC2086
git grep $mode -n -i -E "j[d]oe|b[i]gteam|a[l]ex|b[i]gshop|a[c]me-api|a[c]me88|s[h]opview|(^|[^0-9])5[0]1([^0-9]|$)|w[e]bshop|s[h]elving|c[a]rtslip|c[a]rtpaid|c[o]mmon-shops|p[a]yment|c[u]rrent_shop|s[t]ocktake|a[d]r-0001" -- . ':!*.png' ':!support.json' ':!presets/default-presets.json' ':!*Cargo.lock' && exit 1
exit 0
