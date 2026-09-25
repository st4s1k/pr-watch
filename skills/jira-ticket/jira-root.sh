#!/usr/bin/env bash
# Print the "work root" key for one or more issues, one per line: "<KEY> -> <ROOT> (<type>)".
#
#   jira-root.sh ABC-123 ABC-120 ABC-131
#
# Root rules (same as jira-sync.sh):
#   sub-task            -> its parent story
#   story / bug / task  -> itself (its parent is an epic; jira-sync.sh files the root under that epic's folder)
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
FETCH="$HERE/jira-fetch.sh"
[ $# -gt 0 ] || { echo "usage: jira-root.sh <ISSUE-KEY> [more keys...]" >&2; exit 2; }

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

field() {
  python3 - "$1" "$2" <<'PY'
import re,sys,html
x=open(sys.argv[1],encoding='utf-8',errors='replace').read()
m=re.search(r"<item>(.*?)</item>",x,re.S); it=m.group(1) if m else x
m=re.search(rf"<{sys.argv[2]}(?:\s[^>]*)?>(.*?)</{sys.argv[2]}>",it,re.S)
print(html.unescape(re.sub(r"<[^>]+>","",m.group(1))).strip() if m else "")
PY
}

for key in "$@"; do
  "$FETCH" "$key" "$tmp/$key.xml" >/dev/null
  type_="$(field "$tmp/$key.xml" type)"
  parent="$(field "$tmp/$key.xml" parent)"
  root="$key"; ptype=""
  if [ -n "$parent" ]; then
    "$FETCH" "$parent" "$tmp/$parent.xml" >/dev/null
    ptype="$(field "$tmp/$parent.xml" type)"
    [ "$ptype" = "Epic" ] || root="$parent"
  fi
  printf '%-10s %-10s -> %-10s %s\n' "$key" "$type_" "$root" \
    "$( [ -n "$parent" ] && echo "(parent $parent is $ptype)" )"
done
