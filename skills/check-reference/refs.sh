#!/bin/bash
# The reference repos (reference_repos in the pr-watch config.json) at their latest main:
#   refs.sh sync | status | ls <repo> [dir] | show <repo> <path> | grep [opts] <pattern> [repo]
#           | permalink <repo> <path> [line]
# It runs bin/refs.py of the pr-watch repo (no arguments: its help). It never changes the folders' files or branches.
# Works through the ~/.claude/skills/<name> link: it resolves its real folder first.
DIR=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$DIR/../.." && pwd -P)
exec /usr/bin/python3 "$REPO/bin/refs.py" "$@"
