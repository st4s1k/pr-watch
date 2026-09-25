#!/usr/bin/env bash
# Fetch one Jira issue as XML. Usage: jira-fetch.sh ABC-123 [outfile]
# Exits non-zero with a clear message when auth is missing or the answer is not issue XML.
set -euo pipefail

KEY="${1:-}"
OUT="${2:-}"
CRED="${JIRA_CREDENTIALS:-$HOME/.config/jira/credentials}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SITE_HINT="$("$HERE/config.sh" jira_site 2>/dev/null || true)"
SITE_HINT="${SITE_HINT:-https://<your-site>.atlassian.net}"

if [ -z "$KEY" ]; then
  echo "usage: jira-fetch.sh <ISSUE-KEY> [outfile]" >&2
  exit 2
fi

if [ ! -f "$CRED" ]; then
  cat >&2 <<EOF
jira-fetch: no credentials at $CRED

Create an API token at https://id.atlassian.com/manage-profile/security/api-tokens then:

  mkdir -p ~/.config/jira
  printf 'JIRA_SITE=$SITE_HINT\nJIRA_EMAIL=<work email>\nJIRA_TOKEN=<token>\n' > ~/.config/jira/credentials
  chmod 600 ~/.config/jira/credentials
EOF
  exit 3
fi

# shellcheck disable=SC1090
set -a; . "$CRED"; set +a
: "${JIRA_SITE:?JIRA_SITE missing in $CRED}"
: "${JIRA_EMAIL:?JIRA_EMAIL missing in $CRED}"
: "${JIRA_TOKEN:?JIRA_TOKEN missing in $CRED}"

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT

# -u keeps the token off the process list of anything but curl itself.
CODE="$(curl -sS -L --max-time 60 \
  -u "$JIRA_EMAIL:$JIRA_TOKEN" \
  -H 'Accept: application/xml' \
  -o "$TMP" -w '%{http_code}' \
  "$JIRA_SITE/si/jira.issueviews:issue-xml/$KEY/$KEY.xml")" || {
    echo "jira-fetch: curl failed for $KEY" >&2; exit 4; }

BYTES="$(wc -c < "$TMP" | tr -d ' ')"

if [ "$CODE" != "200" ]; then
  echo "jira-fetch: $KEY returned HTTP $CODE ($BYTES bytes)." >&2
  case "$CODE" in
    202) echo "  202 with an empty body means the request was not authenticated." >&2 ;;
    401|403) echo "  Check JIRA_EMAIL / JIRA_TOKEN in $CRED, and that the account can see $KEY." >&2 ;;
    404) echo "  No such issue, or the account cannot see it." >&2 ;;
  esac
  exit 5
fi

if ! grep -q "<key[^>]*>$KEY</key>" "$TMP"; then
  echo "jira-fetch: $KEY returned $BYTES bytes that are not issue XML (login page?)." >&2
  head -c 200 "$TMP" >&2; echo >&2
  exit 6
fi

if [ -n "$OUT" ]; then
  mkdir -p "$(dirname "$OUT")"
  cp "$TMP" "$OUT"
  echo "$OUT"
else
  cat "$TMP"
fi
