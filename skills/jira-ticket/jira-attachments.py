#!/usr/bin/env python3
"""Download an issue's attachments (screenshots in the description and in comments are attachments too).

usage: jira-attachments.py <site> <ISSUE-KEY> <out dir>
Saves each file under its own name (a pasted screenshot is named image-<date>-<time>, so the names sort in
the order it was taken), with the attachment id in front only when two share a name. Skips a file already there
with the same size. Prints path, size, author and upload time per file. The token is read from ~/.config/jira/credentials, never from
the command line.
"""
import base64
import json
import pathlib
import re
import sys
import urllib.request


def auth_header():
    cred_lines = pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines()
    cred = dict(l.split('=', 1) for l in cred_lines if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()
    return {'Authorization': f'Basic {auth}'}


def get(url, headers):
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers)) as res:
        return res.read()


def main():
    if len(sys.argv) < 4:
        sys.exit('usage: jira-attachments.py <site> <ISSUE-KEY> <out dir>')
    site, key, out = sys.argv[1].rstrip('/'), sys.argv[2], pathlib.Path(sys.argv[3])
    headers = auth_header()
    issue = json.loads(get(f'{site}/rest/api/3/issue/{key}?fields=attachment', {**headers, 'Accept': 'application/json'}))
    files = issue['fields'].get('attachment') or []
    if not files:
        print(f'{key}: no attachments')
        return
    out.mkdir(parents=True, exist_ok=True)
    names = [f['filename'] for f in files]
    for f in sorted(files, key=lambda a: (a['filename'], a['created'])):
        name = re.sub(r'[^\w.\-]', '_', f['filename'])
        path = out / (f"{f['id']}-{name}" if names.count(f['filename']) > 1 else name)
        if not (path.exists() and path.stat().st_size == f['size']):
            path.write_bytes(get(f"{site}/rest/api/3/attachment/content/{f['id']}", headers))
        print(path, f['size'], f['author']['displayName'], f['created'])


if __name__ == '__main__':
    main()
