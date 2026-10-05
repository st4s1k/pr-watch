#!/usr/bin/env python3
"""Post a comment on a Jira issue through REST v3, as Atlassian document format: jira-comment.py <site> <KEY> <file>."""
import sys, re, json, base64, pathlib, urllib.request
TOKEN = re.compile(r'(`[^`]+`|https?://\S+)')
def inline(text):
    out=[]
    for part in TOKEN.split(text):
        if not part: continue
        if part.startswith('`'): out.append({'type':'text','text':part[1:-1],'marks':[{'type':'code'}]})
        elif part.startswith('http'):
            url=part.rstrip('.,')
            tail=part[len(url):]
            out.append({'type':'text','text':url,'marks':[{'type':'link','attrs':{'href':url}}]})
            if tail: out.append({'type':'text','text':tail})
        else: out.append({'type':'text','text':part})
    return out
def main():
    if len(sys.argv) != 4:
        sys.exit("usage: jira-comment.py <site> <KEY> <file>")
    site, key, path = sys.argv[1], sys.argv[2], sys.argv[3]
    cred = dict(l.split('=',1) for l in pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines() if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()
    content=[]
    for block in pathlib.Path(path).read_text().strip().split('\n\n'):
        lines=block.split('\n')
        if all(l.startswith('- ') for l in lines):
            content.append({'type':'bulletList','content':[{'type':'listItem','content':[{'type':'paragraph','content':inline(l[2:])}]} for l in lines]})
        else:
            content.append({'type':'paragraph','content':inline(' '.join(lines))})
    body={'body':{'type':'doc','version':1,'content':content}}
    req=urllib.request.Request(f"{site}/rest/api/3/issue/{key}/comment", data=json.dumps(body).encode(), method='POST',
        headers={'Authorization':f'Basic {auth}','Content-Type':'application/json','Accept':'application/json'})
    with urllib.request.urlopen(req) as r:
        res=json.load(r); print(r.status, res.get('id'), res.get('self'))
if __name__ == "__main__":
    main()
