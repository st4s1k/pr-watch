#!/usr/bin/env python3
"""List an issue's transitions, or apply one.

usage: jira-transition.py <site> <ISSUE-KEY>                 # list status + transitions
       jira-transition.py <site> <ISSUE-KEY> <transition id> # apply it
The token is read from ~/.config/jira/credentials, never from the command line.
"""
import base64
import json
import pathlib
import sys
import urllib.request


def request(site, path, body=None):
    cred_lines = pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines()
    cred = dict(l.split('=', 1) for l in cred_lines if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()
    req = urllib.request.Request(f'{site}/rest/api/3/{path}', method='POST' if body else 'GET',
                                 data=json.dumps(body).encode() if body else None,
                                 headers={'Authorization': f'Basic {auth}', 'Content-Type': 'application/json',
                                          'Accept': 'application/json'})
    with urllib.request.urlopen(req) as res:
        raw = res.read()
        return res.status, json.loads(raw) if raw else None


def main():
    if len(sys.argv) < 3:
        sys.exit('usage: jira-transition.py <site> <ISSUE-KEY> [<transition id>]')
    site, key = sys.argv[1].rstrip('/'), sys.argv[2]
    if len(sys.argv) > 3:
        status, _ = request(site, f'issue/{key}/transitions', {'transition': {'id': sys.argv[3]}})
        print('applied', status)
    _, issue = request(site, f'issue/{key}?fields=status')
    print(key, 'status:', issue['fields']['status']['name'])
    _, tr = request(site, f'issue/{key}/transitions')
    for t in tr['transitions']:
        print(f"  {t['id']}: {t['name']} -> {t['to']['name']}")


if __name__ == '__main__':
    main()
