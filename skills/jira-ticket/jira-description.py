#!/usr/bin/env python3
"""Read or replace a Jira issue's description as Atlassian document format (ADF) JSON.

usage: jira-description.py <site> <ISSUE-KEY> get <out.json>
       jira-description.py <site> <ISSUE-KEY> put <in.json> [--dry-run]

`get` saves the current description, so an edit starts from what Jira holds now and the file doubles as the backup.
`put` replaces the description with the ADF in the file. Edit the saved JSON (change one list item, add one) rather
than re-rendering the whole text, so nothing else in the ticket moves. The token is read from
~/.config/jira/credentials, never from the command line.
"""
import base64
import json
import pathlib
import sys
import urllib.request


def headers():
    cred_lines = pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines()
    cred = dict(l.split('=', 1) for l in cred_lines if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()
    return {'Authorization': f'Basic {auth}', 'Content-Type': 'application/json', 'Accept': 'application/json'}


def main():
    usage = 'usage: jira-description.py <site> <ISSUE-KEY> get <out.json> | put <in.json> [--dry-run]'
    if len(sys.argv) < 5 or sys.argv[3] not in ('get', 'put'):
        sys.exit(usage)
    site, key, action, path = sys.argv[1].rstrip('/'), sys.argv[2], sys.argv[3], pathlib.Path(sys.argv[4])
    url = f'{site}/rest/api/3/issue/{key}'
    if action == 'get':
        with urllib.request.urlopen(urllib.request.Request(url + '?fields=description', headers=headers())) as res:
            description = json.load(res)['fields']['description']
        path.write_text(json.dumps(description, indent=1, ensure_ascii=False))
        print(f'saved {key} description to {path}')
        return
    description = json.loads(path.read_text())
    if description.get('type') != 'doc':
        sys.exit(f'{path} is not an ADF document (top-level type must be "doc")')
    if '--dry-run' in sys.argv:
        print(json.dumps(description, indent=1, ensure_ascii=False))
        return
    req = urllib.request.Request(url, data=json.dumps({'fields': {'description': description}}).encode(),
                                 method='PUT', headers=headers())
    with urllib.request.urlopen(req) as res:
        print(res.status, f'{site}/browse/{key}')


if __name__ == '__main__':
    main()
