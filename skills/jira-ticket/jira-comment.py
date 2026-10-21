#!/usr/bin/env python3
"""Post (or edit) a Jira comment written in a small markdown subset, rendered as Atlassian document format.

usage: jira-comment.py <site> <ISSUE-KEY> <file> [--update <comment id>] [--reply-to <comment id>] [--dry-run]

Supported: `#### heading`, paragraphs (lines inside one keep their line breaks), `- ` bullets, `1. ` numbered
items, | tables | with a |---| line under the header, ```lang fenced code blocks, **bold**, `inline code`,
[text](url) and bare URLs. The token is read from ~/.config/jira/credentials, never from the command line.
Each comment posted or edited is recorded as "<KEY> <id>" in ~/.config/jira/own-comments: PR Watch's own comments are no
change of the ticket for the private review (bin/myprs/ticketchange.py).
--reply-to <comment id> posts a threaded reply: `parentId` = the thread's first comment (the target's own parentId when
the target is itself a reply).
"""
import base64
import json
import pathlib
import re
import sys
import urllib.request

INLINE = re.compile(r'(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)]+\)|https?://[^\s)]+)')


def text_node(text, marks):
    node = {'type': 'text', 'text': text}
    if marks:
        node['marks'] = list(marks)
    return node


def inline(text, marks=()):
    out = []
    for part in INLINE.split(text):
        if not part:
            continue
        if part.startswith('**'):
            out += inline(part[2:-2], marks + ({'type': 'strong'},))
        elif part.startswith('`'):
            # Jira rejects code combined with any mark but link (HTTP 400), so code inside bold drops the bold.
            links = tuple(m for m in marks if m['type'] == 'link')
            out.append(text_node(part[1:-1], links + ({'type': 'code'},)))
        elif part.startswith('['):
            label, url = re.match(r'\[([^\]]+)\]\(([^)]+)\)', part).groups()
            out.append(text_node(label, marks + ({'type': 'link', 'attrs': {'href': url}},)))
        elif part.startswith('http'):
            url = part.rstrip('.,;')
            out.append(text_node(url, marks + ({'type': 'link', 'attrs': {'href': url}},)))
            if part[len(url):]:
                out.append(text_node(part[len(url):], marks))
        else:
            out.append(text_node(part, marks))
    return out


def paragraph(lines):
    content = []
    for i, line in enumerate(lines):
        if i:
            content.append({'type': 'hardBreak'})
        content += inline(line)
    return {'type': 'paragraph', 'content': content}


def cells(line):
    return [c.strip() for c in line.strip().strip('|').split('|')]


def to_adf(text):
    lines = text.strip('\n').split('\n')
    blocks, i = [], 0
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
        elif line.startswith('```'):
            lang, body, i = line[3:].strip(), [], i + 1
            while i < len(lines) and not lines[i].startswith('```'):
                body.append(lines[i])
                i += 1
            i += 1
            block = {'type': 'codeBlock', 'content': [{'type': 'text', 'text': '\n'.join(body)}]}
            if lang:
                block['attrs'] = {'language': lang}
            blocks.append(block)
        elif line.startswith('#'):
            level = len(line) - len(line.lstrip('#'))
            blocks.append({'type': 'heading', 'attrs': {'level': level}, 'content': inline(line[level:].strip())})
            i += 1
        elif line.startswith('|'):
            rows = []
            while i < len(lines) and lines[i].startswith('|'):
                if not re.fullmatch(r'\|[\s:|-]+\|', lines[i].strip()):
                    rows.append(cells(lines[i]))
                i += 1
            table = []
            for r, row in enumerate(rows):
                kind = 'tableHeader' if r == 0 else 'tableCell'
                table.append({'type': 'tableRow', 'content': [
                    {'type': kind, 'content': [{'type': 'paragraph', 'content': inline(c)}]} for c in row]})
            blocks.append({'type': 'table', 'attrs': {'layout': 'default'}, 'content': table})
        elif re.match(r'(- |\d+\. )', line):
            ordered = not line.startswith('- ')
            pattern = r'\d+\. ' if ordered else r'- '
            start = int(line.split('.')[0]) if ordered else None
            items = []
            while i < len(lines) and re.match(pattern, lines[i]):
                # Continuation lines join with a space; a line ending in two spaces keeps its break (criteria).
                parts = [re.sub('^' + pattern, '', lines[i])]
                i += 1
                while i < len(lines) and lines[i].startswith('   ') and lines[i].strip():
                    if parts[-1].endswith('  '):
                        parts.append(lines[i].lstrip())
                    else:
                        parts[-1] = parts[-1].rstrip() + ' ' + lines[i].lstrip()
                    i += 1
                items.append({'type': 'listItem', 'content': [paragraph([p.rstrip() for p in parts])]})
            if ordered:
                blocks.append({'type': 'orderedList', 'attrs': {'order': start}, 'content': items})
            else:
                blocks.append({'type': 'bulletList', 'content': items})
        else:
            para = []
            while i < len(lines) and lines[i].strip() and not re.match(r'(#|```|\||- |\d+\. )', lines[i]):
                para.append(lines[i])
                i += 1
            blocks.append(paragraph(para))
    return {'type': 'doc', 'version': 1, 'content': blocks}


def thread_root(site, key, comment_id, headers):
    """Jira threads comments one level deep: a reply carries `parentId`, the id of the thread's first comment. Replying
    to a reply goes into the same thread, so the root is the target's own parentId when it has one."""
    req = urllib.request.Request(f'{site}/rest/api/3/issue/{key}/comment/{comment_id}', headers=headers)
    with urllib.request.urlopen(req) as res:
        target = json.load(res)
    return int(target.get('parentId') or target['id'])


def record(key, comment_id):
    """Keep the id of a comment this script wrote, where PR Watch reads it."""
    path = pathlib.Path.home().joinpath('.config/jira/own-comments')
    with path.open('a') as out:
        out.write(f'{key} {comment_id}\n')


def main():
    usage = 'usage: jira-comment.py <site> <ISSUE-KEY> <file> [--update <comment id>] [--reply-to <comment id>] [--dry-run]'
    if len(sys.argv) < 4:
        sys.exit(usage)
    site, key, path = sys.argv[1].rstrip('/'), sys.argv[2], sys.argv[3]
    adf = to_adf(pathlib.Path(path).read_text())
    update = sys.argv[sys.argv.index('--update') + 1] if '--update' in sys.argv else None
    reply_to = sys.argv[sys.argv.index('--reply-to') + 1] if '--reply-to' in sys.argv else None
    if '--dry-run' in sys.argv and not reply_to:
        print(json.dumps(adf, indent=1))
        return
    cred_lines = pathlib.Path.home().joinpath('.config/jira/credentials').read_text().splitlines()
    cred = dict(l.split('=', 1) for l in cred_lines if '=' in l and not l.startswith('#'))
    auth = base64.b64encode(f"{cred['JIRA_EMAIL'].strip()}:{cred['JIRA_TOKEN'].strip()}".encode()).decode()
    payload = {'body': adf}
    if reply_to:
        payload['parentId'] = thread_root(site, key, reply_to, {'Authorization': f'Basic {auth}',
                                                                'Accept': 'application/json'})
    if '--dry-run' in sys.argv:
        print(json.dumps(payload, indent=1))
        return
    url = f'{site}/rest/api/3/issue/{key}/comment' + (f'/{update}' if update else '')
    req = urllib.request.Request(url, data=json.dumps(payload).encode(), method='PUT' if update else 'POST',
                                 headers={'Authorization': f'Basic {auth}', 'Content-Type': 'application/json',
                                          'Accept': 'application/json'})
    with urllib.request.urlopen(req) as res:
        out = json.load(res)
        record(key, out.get('id'))
        thread = f' in thread {out["parentId"]}' if out.get('parentId') else ''
        print(res.status, out.get('id'), f'{site}/browse/{key}?focusedCommentId={out.get("id")}{thread}')


if __name__ == '__main__':
    main()
