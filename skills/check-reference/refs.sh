#!/bin/bash
# The reference repos (reference_repos in the pr-watch config.json) at their latest main:
#   refs.sh sync | status | ls <repo> [dir] | show <repo> <path> | grep [opts] <pattern> [repo]
#           | diff <repo> <from> [-- <path>...] | permalink <repo> <path> [line]
# It runs bin/refs.py of the pr-watch repo (no arguments: its help). It never changes the folders' files or branches.
# Works through the ~/.claude/skills/<name> link: it resolves its real folder first, then finds pr-watch through
# ../.pr-watch (the installed copy in pr-watch's state folder), ../.. (the skill inside pr-watch itself) or the app.
DIR=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(head -1 "$DIR/../.pr-watch" 2>/dev/null || true)
[ -f "$REPO/bin/prwatch.py" ] || REPO=$(cd "$DIR/../.." && pwd -P)
[ -f "$REPO/bin/prwatch.py" ] || REPO="/Applications/PR Watch.app/Contents/Resources/pr-watch"
exec /usr/bin/python3 "$REPO/bin/refs.py" "$@"
