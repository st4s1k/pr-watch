#!/usr/bin/env bash
# Download a ticket and its siblings into <tickets_dir>/<service>/<EPIC-KEY>/<ROOT-KEY>/.
# tickets_dir, jira_team and the team's own services come from the pr-watch config (config.sh);
# TICKETS_DIR / JIRA_TEAM in the environment override them.
#
#   jira-sync.sh ABC-123                 # service = the repo you are standing in
#   jira-sync.sh ABC-123 payments-api    # service given explicitly
#
# Layout: tickets are grouped by the SERVICE whose repo the work lands in, then by EPIC.
#   <tickets_dir>/<service>/<EPIC>/<EPIC>.xml            the epic itself (fetched, never a work item)
#   <tickets_dir>/<service>/<EPIC>/<ROOT-KEY>/           our tickets
#   <tickets_dir>/_external/<service>/<EPIC>/<ROOT-KEY>/ another team's ticket we only track
#   <tickets_dir>/<service>/<ROOT-KEY>/                  legacy flat layout; kept as-is when it
#                                                        already exists
#
# Root rules:
#   sub-task            -> root is its parent story; epic is the story's parent
#   story / bug / task  -> root is itself; epic is its parent
#   no epic parent      -> flat <service>/<ROOT-KEY>/
set -euo pipefail

KEY="${1:-}"
SERVICE="${2:-}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TICKETS="${TICKETS_DIR:-$("$HERE/config.sh" tickets_dir)}"
OUR_TEAM="${JIRA_TEAM:-$("$HERE/config.sh" jira_team)}"
OUR_SERVICES="$("$HERE/config.sh" services)"
[ -n "$TICKETS" ] || { echo "jira-sync: tickets_dir is not set. Set it in the pr-watch Settings (or TICKETS_DIR)" \
  "to say where ticket folders go." >&2; exit 2; }
FETCH="$HERE/jira-fetch.sh"

[ -n "$KEY" ] || { echo "usage: jira-sync.sh <ISSUE-KEY>" >&2; exit 2; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

xml_field() { # xml_field <file> <tag>
  python3 - "$1" "$2" <<'PY'
import re,sys,html
x=open(sys.argv[1],encoding='utf-8',errors='replace').read()
m=re.search(r"<item>(.*?)</item>",x,re.S); it=m.group(1) if m else x
m=re.search(rf"<{sys.argv[2]}(?:\s[^>]*)?>(.*?)</{sys.argv[2]}>",it,re.S)
print(html.unescape(re.sub(r"<[^>]+>","",m.group(1))).strip() if m else "")
PY
}

team_field() { # team_field <file>  -> the Jira "Team" custom field, or "" when absent
  python3 - "$1" <<'TEAMPY'
import re,sys,html
x=open(sys.argv[1],encoding='utf-8',errors='replace').read()
m=re.search(r"<customfield[^>]*>\s*<customfieldname>Team</customfieldname>\s*<customfieldvalues>(.*?)</customfieldvalues>",x,re.S)
print(html.unescape(re.sub(r"<[^>]+>","",m.group(1))).strip() if m else "")
TEAMPY
}

subtask_keys() {
  python3 - "$1" <<'PY'
import re,sys
x=open(sys.argv[1],encoding='utf-8',errors='replace').read()
print("\n".join(re.findall(r"<subtask[^>]*>([^<]+)</subtask>",x)))
PY
}

echo "fetching $KEY ..." >&2
"$FETCH" "$KEY" "$tmp/$KEY.xml" >/dev/null

TYPE="$(xml_field "$tmp/$KEY.xml" type)"
PARENT="$(xml_field "$tmp/$KEY.xml" parent)"

ROOT="$KEY"
EPIC=""
if [ -n "$PARENT" ]; then
  echo "checking parent $PARENT ..." >&2
  "$FETCH" "$PARENT" "$tmp/$PARENT.xml" >/dev/null
  PTYPE="$(xml_field "$tmp/$PARENT.xml" type)"
  if [ "$PTYPE" = "Epic" ]; then
    EPIC="$PARENT"
    echo "parent $PARENT is the epic, root stays $KEY" >&2
  else
    ROOT="$PARENT"
    GRANDPARENT="$(xml_field "$tmp/$PARENT.xml" parent)"
    if [ -n "$GRANDPARENT" ]; then
      echo "checking epic $GRANDPARENT ..." >&2
      "$FETCH" "$GRANDPARENT" "$tmp/$GRANDPARENT.xml" >/dev/null
      if [ "$(xml_field "$tmp/$GRANDPARENT.xml" type)" = "Epic" ]; then
        EPIC="$GRANDPARENT"
      else
        rm -f "$tmp/$GRANDPARENT.xml"
      fi
    fi
  fi
fi

# Which service folder? Explicit arg wins, else the repo we are standing in.
if [ -z "$SERVICE" ]; then
  SERVICE="$(basename "$(git rev-parse --show-toplevel 2>/dev/null || true)")"
fi
if [ -z "$SERVICE" ] || [ "$SERVICE" = "." ]; then
  echo "jira-sync: cannot tell which service $ROOT belongs to." >&2
  echo "Run it inside the service's repo, or name the repo: jira-sync.sh $KEY <service-repo-name>" >&2
  exit 2
fi

# Ours vs _external/ is decided by the SERVICE, not by the Jira Team field: the team's own services
# (the watched repos in the pr-watch config) are ours, and any ticket whose work lands in one of them
# is ours regardless of which team the epic reads. The Team field only decides for services
# outside that list.
if printf '%s\n' "$OUR_SERVICES" | grep -qx -- "$SERVICE"; then
    BASE="$TICKETS/$SERVICE"
else
    if [ -n "$EPIC" ]; then
      TEAM="$(team_field "$tmp/$EPIC.xml")"
    else
      TEAM="$(team_field "$tmp/$KEY.xml")"
    fi
    if [ -n "$OUR_TEAM" ] && [ "$TEAM" = "$OUR_TEAM" ]; then
      BASE="$TICKETS/$SERVICE"
    else
      BASE="$TICKETS/_external/$SERVICE"
      echo "Service $SERVICE is not ours and Team is '${TEAM:-<absent>}', not ${OUR_TEAM:-<unset>}, so it goes under _external/" >&2
    fi
fi

# Epic layer. A root that already sits flat under the service keeps its place (legacy layout).
if [ -d "$BASE/$ROOT" ]; then
  DIR="$BASE/$ROOT"
elif [ -n "$EPIC" ]; then
  DIR="$BASE/$EPIC/$ROOT"
  mkdir -p "$BASE/$EPIC"
  cp "$tmp/$EPIC.xml" "$BASE/$EPIC/$EPIC.xml"
else
  DIR="$BASE/$ROOT"
fi
mkdir -p "$DIR"

# root xml
if [ ! -f "$tmp/$ROOT.xml" ]; then
  "$FETCH" "$ROOT" "$tmp/$ROOT.xml" >/dev/null
fi
cp "$tmp/$ROOT.xml" "$DIR/$ROOT.xml"

# every sub-task of the root
for s in $(subtask_keys "$tmp/$ROOT.xml"); do
  if [ -f "$tmp/$s.xml" ]; then
    cp "$tmp/$s.xml" "$DIR/$s.xml"
  else
    echo "fetching sub-task $s ..." >&2
    "$FETCH" "$s" "$DIR/$s.xml" >/dev/null
  fi
done

echo
echo "$DIR"
for f in "$DIR"/*.xml; do
  k="$(basename "$f" .xml)"
  printf '  %-12s %-10s %-12s %s\n' \
    "$k" "$(xml_field "$f" type)" "$(xml_field "$f" status)" "$(xml_field "$f" summary)"
done
[ -f "$DIR/WORK.md" ] || echo "  (No WORK.md yet. Create one as section 5 of the jira-ticket skill says.)"
