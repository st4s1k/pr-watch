#!/usr/bin/env python3
"""Create a Jira issue from a markdown ticket body, with the fields copied from a sibling ticket.

usage: jira-create.py <site> <body.md> --project ABC --type Task --like ABC-120
                      [--parent ABC-100] [--relates ABC-111,ABC-112] [--dry-run]

The summary is the body's "# " title line. The description is the rest, converted with jira-comment.py's to_adf
after unwrapping soft-wrapped lines (a line ending in two spaces keeps its break). From --like it copies every field
on the target type's create screen that the sibling has set (team, work-stream, labels, priority, components ...),
except planning fields: assignee, sprint, rank, estimates. The parent defaults to the sibling's.
The token is read from ~/.config/jira/credentials, never from the command line.
"""
import base64
import importlib.util
import json
import pathlib
import re
import sys
import urllib.request

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
HERE = pathlib.Path(__file__).parent
spec = importlib.util.spec_from_file_location('jira_comment', HERE / 'jira-comment.py')
jc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(jc)

SKIP = {'summary', 'description', 'issuetype', 'project', 'parent', 'assignee', 'reporter', 'issuelinks',
        'attachment', 'timetracking', 'timeoriginalestimate', 'timeestimate', 'duedate'}
SKIP_NAMES = {'Sprint', 'Rank', 'Epic Link', 'Development', 'Restrict to'}
BLOCK = re.compile(r'(#|\||```|- |\d+\. )')


def unwrap(text):
    out, fence = [], False
    for line in text.split('\n'):
        if line.startswith('```'):
            fence = not fence
        prev = out[-1] if out else ''
        joinable = (not fence and line.strip() and prev.strip() and not prev.endswith('  ')
                    and not prev.lstrip().startswith(('#', '|', '```')) and not BLOCK.match(line.lstrip()))
        if joinable:
            out[-1] = prev.rstrip() + ' ' + line.strip()
        else:
            out.append(line)
    text = '\n'.join(out)
    return re.sub(r'(?<![*\w])\*([^*\n]+)\*(?![*\w])', r'**\1**', text)  # *italic* is not supported: bold it


def call(site, auth, path, body=None, method=None):
    req = urllib.request.Request(site + path, data=json.dumps(body).encode() if body is not None else None,
                                 method=method or ('POST' if body is not None else 'GET'),
                                 headers={'Authorization': f'Basic {auth}', 'Content-Type': 'application/json',
                                          'Accept': 'application/json'})
    with urllib.request.urlopen(req) as res:
        raw = res.read()
        return json.loads(raw) if raw else None


def create_value(schema, value):
    kind, custom = schema.get('type'), schema.get('custom', '')
    if custom.endswith('atlassian-team'):
        return value['id']
    if kind == 'option':
        return {'id': value['id']}
    if kind in ('priority', 'securitylevel'):
        return {'id': value['id']}
    if kind == 'array' and schema.get('items') == 'string':
        return value
    if kind == 'array' and schema.get('items') in ('component', 'version', 'option'):
        return [{'id': v['id']} for v in value]
    return None


def copy_fields(meta, like):
    """(the fields to send, 'Name=value' words of those copied, the names left) of a sibling's `like` fields: every
    field on the create screen `meta` (its list of fields) that the sibling has set, except planning fields."""
    fields, copied, left = {}, [], []
    for f in meta:
        fid, name = f['fieldId'], f['name']
        if fid in SKIP or name in SKIP_NAMES or like.get(fid) in (None, [], {}, ''):
            continue
        value = create_value(f['schema'], like[fid])
        if value is None:
            left.append(name)
        else:
            fields[fid] = value
            copied.append(f'{name}={like[fid].get("name") or like[fid].get("value") if isinstance(like[fid], dict) else like[fid]}')
    return fields, copied, left


def main():
    args = sys.argv[1:]
    opt = lambda name: args[args.index(name) + 1] if name in args else None
    if len(args) < 2 or not opt('--project') or not opt('--type') or not opt('--like'):
        sys.exit(__doc__)
    site, body = args[0].rstrip('/'), pathlib.Path(args[1]).read_text()
    title = re.match(r'# (.+)\n', body)
    if not title:
        sys.exit('the body must start with a "# <title>" line')
    summary, text = title.group(1).strip(), unwrap(body[title.end():])
    cred_lines = pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines()
    cred = dict(l.split('=', 1) for l in cred_lines if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()

    types = call(site, auth, f"/rest/api/3/issue/createmeta/{opt('--project')}/issuetypes")['issueTypes']
    type_id = next(t['id'] for t in types if t['name'] == opt('--type'))
    meta = call(site, auth, f"/rest/api/3/issue/createmeta/{opt('--project')}/issuetypes/{type_id}?maxResults=200")
    like = call(site, auth, f"/rest/api/3/issue/{opt('--like')}")['fields']

    fields = {'project': {'key': opt('--project')}, 'issuetype': {'id': type_id}, 'summary': summary,
              'description': jc.to_adf(text)}
    parent = opt('--parent') or (like.get('parent') or {}).get('key')
    if parent:
        fields['parent'] = {'key': parent}
    copied_fields, copied, left = copy_fields(meta['fields'], like)
    fields.update(copied_fields)
    print('summary:', summary)
    print('parent:', parent, '| copied from', opt('--like') + ':', ', '.join(copied))
    print('not copied (planning or unknown format):', ', '.join(left + ['assignee', 'sprint']))
    if '--dry-run' in args:
        print(json.dumps(fields['description'], indent=1)[:4000])
        return
    key = call(site, auth, '/rest/api/3/issue', {'fields': fields})['key']
    for other in filter(None, (opt('--relates') or '').split(',')):
        call(site, auth, '/rest/api/3/issueLink', {'type': {'name': 'Relates'}, 'inwardIssue': {'key': key},
                                                    'outwardIssue': {'key': other.strip()}})
    print('created', key, f'{site}/browse/{key}')


if __name__ == '__main__':
    main()
