#!/usr/bin/env bash
# Print an issue's description and comments through the REST API. Usage: jira-desc-rest.sh ABC-123 [ABC-124 ...]
# Use it to tell an XML-export bug (empty <description> in the XML) from a ticket that really has no text.
set -euo pipefail
set -a; . "$HOME/.config/jira/credentials"; set +a
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONFIG_SITE="$("$HERE/config.sh" jira_site 2>/dev/null || true)"   # the site lives in the pr-watch config
JIRA_SITE="${CONFIG_SITE:-${JIRA_SITE:-}}"
: "${JIRA_SITE:?no Jira site: set jira_site in the pr-watch Settings}"
for k in "$@"; do
  curl -sS --max-time 60 -u "$JIRA_EMAIL:$JIRA_TOKEN" -H 'Accept: application/json' \
    "$JIRA_SITE/rest/api/3/issue/$k?fields=summary,description,comment,status" \
  | python3 -c "
import sys,json
d=json.load(sys.stdin); f=d.get('fields',{})
def text(node):
    if node is None: return ''
    if isinstance(node,dict):
        if node.get('type')=='text': return node.get('text','')
        return ''.join(text(c) for c in node.get('content',[])) + ('\n' if node.get('type') in ('paragraph','heading','listItem') else '')
    if isinstance(node,list): return ''.join(text(c) for c in node)
    return ''
desc=text(f.get('description'))
print('=====', d.get('key'), '|', f.get('status',{}).get('name'), '|', f.get('summary'))
print('description chars:', len(desc.strip()))
print(desc.strip()[:3000])
print('comments:', f.get('comment',{}).get('total'))
for c in f.get('comment',{}).get('comments',[]):
    print('--- comment', c.get('id'), 'by', c.get('author',{}).get('displayName'), c.get('created'))
    print(text(c.get('body')).strip()[:2000])
"
done
