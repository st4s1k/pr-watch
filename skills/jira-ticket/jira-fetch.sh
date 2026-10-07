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

Create an API token at https://id.atlassian.com/manage-profile/security/api-tokens then run, in the
pr-watch folder:  ./install.sh --jira   (it asks for your work email and the token, and saves them
with mode 600). The site comes from jira_site in the pr-watch config (now: $SITE_HINT).
EOF
  exit 3
fi

# shellcheck disable=SC1090
set -a; . "$CRED"; set +a
# The site lives in the pr-watch config (jira_site); an old credentials file may still carry JIRA_SITE.
CONFIG_SITE="$("$HERE/config.sh" jira_site 2>/dev/null || true)"
JIRA_SITE="${CONFIG_SITE:-${JIRA_SITE:-}}"
: "${JIRA_SITE:?no Jira site: set jira_site in the pr-watch Settings}"
: "${JIRA_EMAIL:?JIRA_EMAIL missing in $CRED (./install.sh --jira)}"
: "${JIRA_TOKEN:?JIRA_TOKEN missing in $CRED (./install.sh --jira)}"

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT

# -u keeps the token off the process list of anything but curl itself.
CODE="$(curl -sS -L --max-time 60 \
  -u "$JIRA_EMAIL:$JIRA_TOKEN" \
  -H 'Accept: application/xml' \
  -o "$TMP" -w '%{http_code}' \
  "$JIRA_SITE/si/jira.issueviews:issue-xml/$KEY/$KEY.xml")" || {
    echo "jira-fetch: could not reach $JIRA_SITE for $KEY." >&2
    echo "  Check the network, and jira_site in the pr-watch Settings." >&2; exit 4; }

BYTES="$(wc -c < "$TMP" | tr -d ' ')"

if [ "$CODE" != "200" ]; then
  echo "jira-fetch: $KEY returned HTTP $CODE ($BYTES bytes)." >&2
  case "$CODE" in
    202) echo "  Jira did not accept the login (an empty 202). Check JIRA_EMAIL and JIRA_TOKEN in $CRED." >&2 ;;
    401|403) echo "  Check JIRA_EMAIL and JIRA_TOKEN in $CRED, and that the account can see $KEY." >&2 ;;
    404) echo "  Jira has no $KEY, or the account cannot see it. Check the key." >&2 ;;
  esac
  exit 5
fi

if ! grep -q "<key[^>]*>$KEY</key>" "$TMP"; then
  echo "jira-fetch: $KEY returned $BYTES bytes that are not issue XML." >&2
  echo "  A login page means the token is wrong, so check $CRED. The first 200 bytes:" >&2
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
