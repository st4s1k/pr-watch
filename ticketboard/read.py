#!/usr/bin/python3
"""ticketboard's reader: one ticket story as JSON, for the mod to draw. Read only, stdlib only.

  read.py --probe --cwd DIR                 is DIR a service repo with a tickets folder, and which story it is on
  read.py --json --cwd DIR [--key ABC-123]  the whole board

The story comes from --key, else the checked-out branch's ticket key, else the newest other local branch with one.
Its folder is where <KEY>.xml sits under the tickets folder (`open-channel/config.sh tickets_dir`), at any depth.
The answer also lists the repo's other stories (tickets/<service>/), to pick one; with no story found, only those.
Steps per subtask follow the ticket-workflow skill (7 Branch, 8 Code, 9 Tests, 10 Verify, 11 Hand over, Merged)
and come from facts: the branch exists, WORK.md's boxes, a draft folder, the PR and its CI. `gh` answers are cached
30 s in the temp folder (--fresh skips it); nothing else is written anywhere.

Tests: --tickets DIR replaces the tickets folder, --facts FILE answers git and gh from a JSON file, --now HH:MM.
"""
import argparse
import base64
import fcntl
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
import urllib.parse
import urllib.request

KEY = re.compile(r'\b([A-Z][A-Z0-9]+-\d+)\b')
STEPS = ['Branch', 'Code', 'Tests', 'Verify', 'Hand over', 'Merged']
CACHE_S = 30
CONFIG = os.path.expanduser('~/.claude/skills/open-channel/config.sh')


# ---------- facts: git and gh, or a JSON file in tests ----------

class Facts:
    """git and gh, read only. gh answers are cached CACHE_S seconds; one gh read at a time across processes."""

    def __init__(self, fresh=False):
        self.cache = os.path.join(tempfile.gettempdir(), 'ticketboard-cache')
        self.fresh = fresh

    def _run(self, argv, cwd, timeout=30):
        try:
            r = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, timeout=timeout)
        except (OSError, subprocess.TimeoutExpired):
            return None
        return r.stdout if r.returncode == 0 else None

    def _gh(self, argv, cwd):
        os.makedirs(self.cache, exist_ok=True)
        name = hashlib.sha1(json.dumps([cwd] + argv).encode()).hexdigest()
        path = os.path.join(self.cache, name + '.json')
        try:
            if not self.fresh and time.time() - os.path.getmtime(path) < CACHE_S:
                with open(path) as f:
                    return json.load(f)
        except (OSError, ValueError):
            pass
        with open(os.path.join(self.cache, 'lock'), 'w') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            out = self._run(['gh'] + argv, cwd)
        value = json.loads(out) if out else None
        if value is not None:
            tmp = path + '.tmp'
            with open(tmp, 'w') as f:
                json.dump(value, f)
            os.replace(tmp, path)
        return value

    def root(self, cwd):
        out = self._run(['git', 'rev-parse', '--show-toplevel'], cwd)
        return out.strip() if out else None

    def head(self, repo):
        out = self._run(['git', 'rev-parse', '--abbrev-ref', 'HEAD'], repo)
        return out.strip() if out else ''

    def branches(self, repo):
        """Local and origin branch names, newest commit first."""
        out = self._run(['git', 'for-each-ref', '--sort=-committerdate', '--format=%(refname)',
                         'refs/heads', 'refs/remotes/origin'], repo)
        names = []
        for ref in (out or '').split():
            name = re.sub(r'^refs/(heads|remotes/origin)/', '', ref)
            if name != 'HEAD' and name not in names:
                names.append(name)
        return names

    def local(self, repo):
        out = self._run(['git', 'for-each-ref', '--sort=-committerdate', '--format=%(refname:short)',
                         'refs/heads'], repo)
        return (out or '').split()

    def prs_for(self, repo, branch):
        """Every PR from `branch` or a follow-up `branch-<suffix>`: GitHub's head: search matches a prefix, and it
        finds merged follow-ups whose branch is deleted."""
        prs = self._gh(['pr', 'list', '--state', 'all', '--search', 'head:' + branch, '--limit', '30', '--json',
                        'number,state,headRefName,baseRefName,url,title,headRefOid,mergedAt'], repo) or []
        return [p for p in prs if p.get('headRefName') == branch or p.get('headRefName', '').startswith(branch + '-')]

    def pr_info(self, repo, pr):
        """The PR's checks (each marked required or not), its reviews and its unresolved threads."""
        m = re.match(r'https?://([^/]+)/([^/]+)/([^/]+)/pull/(\d+)', (pr or {}).get('url', ''))
        if not m:
            return pr_info({})
        host, owner, name, number = m.groups()
        raw = self._gh(['api', 'graphql', '--hostname', host, '-f', 'query=' + PR_QUERY, '-F', 'owner=' + owner,
                        '-F', 'name=' + name, '-F', 'number=' + number], repo)
        return pr_info(raw or {})

    def _jira(self, path, params):
        """One Jira REST read, cached JIRA_CACHE_S seconds; raises JiraError when it cannot be had."""
        os.makedirs(self.cache, exist_ok=True)
        name = hashlib.sha1(json.dumps(['jira', path, sorted(params.items())]).encode()).hexdigest()
        cached = os.path.join(self.cache, name + '.json')
        try:
            if not self.fresh and time.time() - os.path.getmtime(cached) < JIRA_CACHE_S:
                with open(cached) as f:
                    return json.load(f)
        except (OSError, ValueError):
            pass
        site, auth = jira_login()
        url = site + path + ('?' + urllib.parse.urlencode(params) if params else '')
        request = urllib.request.Request(url, headers={'Authorization': auth, 'Accept': 'application/json'})
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                value = json.load(response)
        except Exception as failure:
            raise JiraError('Jira: ' + str(failure)[:120])
        tmp = cached + '.tmp'
        with open(tmp, 'w') as f:
            json.dump(value, f)
        os.replace(tmp, cached)
        return value

    def jira_site(self):
        return jira_login()[0]

    def jira_issues(self, keys):
        """Each issue's summary, type, status, assignee ("you" for the person's own), last change and the keys it links to."""
        if not keys:
            return []
        me = self._jira('/rest/api/3/myself', {}).get('accountId')
        found = self._jira('/rest/api/3/search/jql', {'jql': 'key in (%s)' % ','.join(sorted(keys)),
                                                      'fields': 'summary,issuetype,status,assignee,updated,issuelinks',
                                                      'maxResults': len(keys)})
        out = []
        for i in found.get('issues', []):
            f = i.get('fields', {})
            links, how = [], {}
            for l in f.get('issuelinks', []):
                other = (l.get('outwardIssue') or l.get('inwardIssue') or {}).get('key')
                if other:
                    # Jira's own words, read from this issue: "implements", "is blocked by", "relates to"
                    words = (l.get('type') or {}).get('outward' if l.get('outwardIssue') else 'inward') or 'linked'
                    links.append(other)
                    how.setdefault(other, re.sub(r'^is\s+', '', words))
            out.append({'key': i['key'], 'summary': f.get('summary', ''), 'type': (f.get('issuetype') or {}).get('name', ''),
                        'status': (f.get('status') or {}).get('name', ''),
                        'assignee': 'you' if me and (f.get('assignee') or {}).get('accountId') == me
                        else (f.get('assignee') or {}).get('displayName', ''), 'updated': f.get('updated', ''),
                        'links': links, 'how': how})
        return out

    def jira_events(self, key):
        """An issue's changes {at, who, kind: change, field, from, to, url} and comments {at, who, kind: comment, what,
        url}, oldest first; who is "you" for the person's own, and so is an assignee's to."""
        me = self._jira('/rest/api/3/myself', {}).get('accountId')
        site = self.jira_site()
        who = lambda a: 'you' if (a or {}).get('accountId') == me else (a or {}).get('displayName', '?')
        events, start = [], 0
        while True:
            page = self._jira('/rest/api/3/issue/%s/changelog' % key, {'startAt': start, 'maxResults': 100})
            for h in page.get('values', []):
                for item in h.get('items', []):
                    field = item.get('field', '')
                    to = 'you' if field == 'assignee' and me and item.get('to') == me else item.get('toString') or ''
                    events.append({'at': h.get('created', ''), 'who': who(h.get('author')), 'kind': 'change', 'field': field,
                                   'from': item.get('fromString') or '', 'to': to, 'url': site + '/browse/' + key})
            if page.get('isLast', True) or not page.get('values'):
                break
            start += len(page['values'])
        comments = self._jira('/rest/api/3/issue/%s/comment' % key, {'orderBy': '-created', 'maxResults': 30})
        for c in comments.get('comments', []):
            events.append({'at': c.get('updated') or c.get('created', ''), 'who': who(c.get('author')), 'kind': 'comment',
                           'what': adf_first_line(c.get('body')),
                           'url': site + '/browse/%s?focusedCommentId=%s' % (key, c.get('id', ''))})
        return sorted(events, key=lambda e: e['at'])

    def default_branch(self, repo):
        """The repo's default branch, as origin names it (origin/HEAD); main when it cannot tell."""
        out = (self._run(['git', 'symbolic-ref', '--short', 'refs/remotes/origin/HEAD'], repo) or '').strip()
        return out.split('/', 1)[1] if '/' in out else 'main'

    def test_present(self, repo, ref, cls, method):
        """Whether `cls` has a `method` at `ref` (a commit or branch this clone has); None when it cannot tell."""
        if not repo or not self._run(['git', 'rev-parse', '--verify', '--quiet', ref + '^{commit}'], repo):
            return None
        simple = cls.split('.')[-1]
        # no \b: git grep -E does not know it, so the end of the name is spelled out
        files = (self._run(['git', 'grep', '-l', '-E', r'(class|object|record) ' + simple + r'([^A-Za-z0-9_$]|$)', ref, '--',
                            '*.java', '*.kt', '*.groovy'], repo) or '').split()
        for f in files:
            path = f.split(':', 1)[1] if ':' in f else f
            if self._run(['git', 'grep', '-q', '-w', method, ref, '--', path], repo) is not None:
                return True
        return False

    def sessions_dir(self):
        return os.path.expanduser('~/.claude/sessions')

    def own_pid(self):
        return os.getppid()                       # read.py runs under this session's Claude process

    def alive(self, pid):
        try:
            os.kill(pid, 0)
            return True
        except PermissionError:
            return True
        except OSError:
            return False

    def now_ms(self):
        return int(time.time() * 1000)

    def git_info(self, cwd):
        """A folder's repo (its origin's name, else its root's) and checked-out branch; ('', '') outside git."""
        root = self.root(cwd) if cwd and os.path.isdir(cwd) else None
        if not root:
            return '', ''
        url = (self._run(['git', 'remote', 'get-url', 'origin'], root) or '').strip()
        name = re.sub(r'\.git$', '', url.rstrip('/').split('/')[-1].split(':')[-1]) if url else os.path.basename(root)
        return name, self.head(root)

    def watched(self, paths):
        """The channel files this session watches now: read.py runs under the session's Claude process, and so does a
        watch it started (a Monitor's shell); one of those whose command names the file. Another session's watch on the
        same file (PR Watch's review side) runs under another process and does not count."""
        out = self._run(['ps', '-ax', '-o', 'pid=,ppid=,command='], None) or ''
        kids, cmd = {}, {}
        for line in out.splitlines():
            parts = line.strip().split(None, 2)
            if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit():
                kids.setdefault(int(parts[1]), []).append(int(parts[0]))
                cmd[int(parts[0])] = parts[2]
        mine, todo = set(), [os.getppid()]
        while todo:
            for k in kids.get(todo.pop(), []):
                if k not in mine and k != os.getpid():
                    mine.add(k)
                    todo.append(k)
        return {p for p in paths if any(p in cmd.get(k, '') for k in mine)}

    def runs(self, repo, branch):
        return self._gh(['run', 'list', '--branch', branch, '--limit', '10', '--json',
                         'databaseId,status,conclusion,workflowName,headSha,event'], repo) or []

    def siblings(self, root):
        """The folders beside this repo (the other repos of the workspace)."""
        parent = os.path.dirname(root)
        try:
            return [os.path.join(parent, n) for n in sorted(os.listdir(parent))
                    if os.path.isdir(os.path.join(parent, n))]
        except OSError:
            return []

    def key_branches(self, repo, keys):
        """Local and origin branch names in `repo` that carry one of `keys`, read from its .git folder: no git process,
        so every repo of the workspace can be asked on each read."""
        git = os.path.join(repo, '.git')
        if not keys or not os.path.isdir(git):
            return []
        names = []
        for base in ('refs/heads', 'refs/remotes/origin'):
            top = os.path.join(git, base)
            for d, _, files in os.walk(top):
                names += [os.path.relpath(os.path.join(d, f), top) for f in files]
        try:
            with open(os.path.join(git, 'packed-refs'), errors='replace') as f:
                names += re.findall(r'^\w+ refs/(?:heads|remotes/origin)/(\S+)$', f.read(), re.M)
        except OSError:
            pass
        return sorted({n for n in names if n != 'HEAD' and key_of(n, keys)})


class FakeFacts:
    """The same answers from a JSON file: {head, local, refs: {repo name: [...]}, prs (or repo_prs: {repo name: prs}),
    checks, runs, siblings: [repo names beside this one]}."""

    def __init__(self, path):
        with open(path) as f:
            self.f = json.load(f)
        self.base = os.path.dirname(os.path.abspath(path))

    def root(self, cwd):
        return cwd

    def head(self, repo):
        return self.f.get('head', '') if os.path.basename(repo) == self.f.get('repo') else ''

    def branches(self, repo):
        return self.f.get('refs', {}).get(os.path.basename(repo), [])

    def local(self, repo):
        return self.f.get('local', [])

    def prs_for(self, repo, branch):
        prs = self.f.get('repo_prs', {}).get(os.path.basename(repo or ''), self.f.get('prs', {}))
        return [dict(p, headRefName=b) for b, p in prs.items() if b == branch or b.startswith(branch + '-')]

    def pr_info(self, repo, pr):
        n = str(pr['number'])
        return dict(NO_REVIEW, checks=self.f.get('checks', {}).get(n, []), **self.f.get('reviews', {}).get(n, {}))

    def runs(self, repo, branch):
        return self.f.get('runs', {}).get(branch, [])

    def watched(self, paths):
        return {p for p in paths if p in self.f.get('watching', []) or os.path.basename(p) in self.f.get('watching', [])}

    def test_present(self, repo, ref, cls, method):
        return (cls + '#' + method) in self.f.get('tests', [])

    def default_branch(self, repo):
        return self.f.get('default_branch', {}).get(os.path.basename(repo or ''), 'main')

    def jira_site(self):
        return 'https://jira.example'

    def jira_issues(self, keys):
        j = self.f.get('jira')
        if j is None:
            raise JiraError('no Jira credentials')
        return [i for k, i in j.get('issues', {}).items() if k in keys]

    def jira_events(self, key):
        return self.f.get('jira', {}).get('events', {}).get(key, [])

    def sessions_dir(self):
        return os.path.join(self.base, self.f.get('sessions_dir', '/nowhere'))

    def own_pid(self):
        return self.f.get('own_pid', -1)

    def alive(self, pid):
        return pid in self.f.get('alive', [])

    def now_ms(self):
        return self.f.get('now_ms', 0)

    def git_info(self, cwd):
        return tuple(self.f.get('git', {}).get(cwd, ['', '']))

    def siblings(self, root):
        return [os.path.join(os.path.dirname(root), n) for n in self.f.get('siblings', [])]

    def key_branches(self, repo, keys):
        return sorted(n for n in self.branches(repo) if key_of(n, keys))


PR_QUERY = '''query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){
pullRequest(number:$number){author{login} reviewDecision
latestOpinionatedReviews(first:30){nodes{state author{login}}}
reviewThreads(first:100){nodes{isResolved comments(last:1){nodes{author{login}}}}}
commits(last:1){nodes{commit{statusCheckRollup{contexts(first:100){nodes{__typename
... on CheckRun{name status conclusion isRequired(pullRequestNumber:$number)}
... on StatusContext{context state isRequired(pullRequestNumber:$number)}}}}}}}}}}'''

NO_REVIEW = {'checks': [], 'decision': '', 'approvals': 0, 'changes': 0, 'threads': 0, 'comments': 0}


def pr_info(raw):
    """GraphQL's pullRequest as plain facts: checks as {name, bucket, required} (bucket as `gh pr checks` names
    them), the review decision, approvals, change requests, unresolved threads, and of those the comments to answer
    (unresolved, last word not the author's)."""
    p = (((raw or {}).get('data') or {}).get('repository') or {}).get('pullRequest') or {}
    if not p:
        return dict(NO_REVIEW)
    me = ((p.get('author') or {}).get('login') or '')
    checks = []
    commits = (p.get('commits') or {}).get('nodes') or []
    rollup = ((commits[-1].get('commit') or {}).get('statusCheckRollup') or {}) if commits else {}
    for c in ((rollup.get('contexts') or {}).get('nodes') or []):
        if c.get('__typename') == 'StatusContext':
            st = c.get('state')
            bucket = 'pass' if st == 'SUCCESS' else 'pending' if st in ('PENDING', 'EXPECTED') else 'fail'
            name = c.get('context')
        else:
            done, con = c.get('status') == 'COMPLETED', c.get('conclusion')
            bucket = 'pending' if not done else 'pass' if con in ('SUCCESS', 'NEUTRAL', 'SKIPPED') else \
                'cancel' if con in ('CANCELLED', 'STALE') else 'fail'
            name = c.get('name')
        checks.append({'name': name or '', 'bucket': bucket, 'required': bool(c.get('isRequired'))})
    reviews = (p.get('latestOpinionatedReviews') or {}).get('nodes') or []
    threads = [t for t in ((p.get('reviewThreads') or {}).get('nodes') or []) if not t.get('isResolved')]
    last = lambda t: ((((t.get('comments') or {}).get('nodes') or [{}])[-1].get('author') or {}).get('login') or '')
    return {
        'checks': checks, 'decision': p.get('reviewDecision') or '',
        'approvals': sum(1 for r in reviews if r.get('state') == 'APPROVED'),
        'changes': sum(1 for r in reviews if r.get('state') == 'CHANGES_REQUESTED'),
        'threads': len(threads), 'comments': sum(1 for t in threads if last(t) != me),
    }


# What one open PR needs, worst first: a word, its tone, and what to do next
def pr_status(state, ci, rv):
    n = rv.get('comments', 0)
    if state == 'MERGED':
        return 'merged', 'green', ''
    if ci and ci['state'] == 'failed':
        return 'CI failed', 'red', 'fix CI on PR #%d' + (' (' + ', '.join(ci['failed']) + ')' if ci.get('failed') else '')
    if rv.get('changes'):
        return 'changes asked', 'red', 'address the requested changes on PR #%d'
    if n:
        return '%d comment%s' % (n, '' if n == 1 else 's'), 'red', 'answer %d comment%s on PR #%%d' % (n, '' if n == 1 else 's')
    if ci and ci['state'] == 'running':
        return 'CI running', 'blue', 'CI on PR #%d finishes, then review'
    if rv.get('decision') == 'APPROVED' or (not rv.get('decision') and rv.get('approvals')):
        return 'approved', 'green', 'merge PR #%d'
    return 'waits review', 'amber', 'get PR #%d reviewed'


SEVERITY = {'CI failed': 0, 'changes asked': 1, 'CI running': 3, 'waits review': 4, 'approved': 5, 'merged': 6}


def severity(word):
    return 2 if word.endswith('comment') or word.endswith('comments') else SEVERITY.get(word, 4)


# ---------- the tickets folder ----------

def config(key):
    """One value from the pr-watch config, through the open-channel skill's config.sh; '' when it cannot say."""
    try:
        r = subprocess.run([CONFIG, key], capture_output=True, text=True, timeout=20)
        if r.returncode == 0 and r.stdout.strip():
            return r.stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        pass
    return ''


def tickets_dir():
    return config('tickets_dir') or os.path.expanduser('~/Workspace/tickets')


def find_xml(tickets, key):
    """The folder holding <key>.xml, searched at any depth; symlinked folders (sprint views) are skipped."""
    for dirpath, dirnames, filenames in os.walk(tickets):
        dirnames[:] = sorted(d for d in dirnames if not d.startswith('.'))
        if key + '.xml' in filenames:
            return dirpath
    return None


def story_folder(tickets, key):
    """The story folder for a story or subtask key: the XML's folder, or the nearest one above it with a WORK.md."""
    where = find_xml(tickets, key)
    if not where:
        return None
    d = where
    while d.startswith(tickets) and d != tickets:
        if os.path.exists(os.path.join(d, 'WORK.md')):
            return d
        d = os.path.dirname(d)
    return where


def read_xml(path):
    try:
        item = ET.parse(path).getroot().find('./channel/item')
    except (OSError, ET.ParseError):
        return None
    if item is None:
        return None

    def text(tag):
        e = item.find(tag)
        return (e.text or '').strip() if e is not None else ''
    subs = item.find('subtasks')
    return {
        'key': text('key'), 'summary': text('summary'), 'type': text('type'), 'parent': text('parent'),
        'status': text('status'), 'subtasks': [s.text for s in subs] if subs is not None else [],
    }


# ---------- WORK.md ----------

def plain(s):
    """Markdown to plain text for a terminal line: no backticks or bold, one space between words."""
    s = re.sub(r'\*\*|`', '', s)
    return re.sub(r'\s+', ' ', s).strip()


def sections(text):
    """The `## ` sections in order: [(heading, [lines])]; the lines before the first one are under ''."""
    out = [('', [])]
    for line in text.splitlines():
        if line.startswith('## '):
            out.append((line[3:].strip(), []))
        else:
            out[-1][1].append(line)
    return out


def section(secs, prefix):
    for name, lines in secs:
        if name.lower().startswith(prefix):
            return name, lines
    return None, []


def bullets(lines):
    """Top-level list items with their continuation lines: [{text, box: None|True|False, more: [lines]}]."""
    items = []
    for line in lines:
        m = re.match(r'^- (\[( |x|X)\] )?(.*)$', line)
        if m:
            items.append({'text': m.group(3), 'box': None if not m.group(1) else m.group(2).lower() == 'x',
                          'more': []})
        elif items and (line.startswith('  ') or line.startswith('\t')) and line.strip():
            items[-1]['more'].append(line.strip())
        elif line.strip() and not line.startswith('#'):
            items.append({'text': line.strip(), 'box': None, 'more': [], 'loose': True})
    for it in items:
        it['full'] = ' '.join([it['text']] + [m for m in it['more'] if not m.startswith('- ')])
    return items


def subsections(lines):
    """`### ` blocks inside a section: [(heading, [lines])]."""
    out = []
    for line in lines:
        if line.startswith('### '):
            out.append((line[4:].strip(), []))
        elif out:
            out[-1][1].append(line)
    return out


def table(lines, first='subtask'):
    """The first markdown table whose header names a Subtask column: [{column: cell}]."""
    rows, header = [], None
    for line in lines:
        if not line.startswith('|'):
            if header and rows:
                break
            continue
        cells = [c.strip() for c in line.strip().strip('|').split('|')]
        if header is None:
            if cells and cells[0].lower().startswith(first):
                header = [c.lower() for c in cells]
            continue
        if set(''.join(cells)) <= set('-: '):
            continue
        rows.append(dict(zip(header, cells)))
    return rows


def parse_work(text):
    secs = sections(text)
    head = secs[0][1]
    h1 = next((l for l in head if l.startswith('# ')), '# ')
    m = re.match(r'#\s+([A-Z][A-Z0-9]+-\d+)\s*[—–-]\s*(?:([A-Z]+-\d+):\s*)?(.*)', h1)
    meta = next((l for l in head[head.index(h1) + 1:] if l.strip()), '') if h1 in head else ''
    work = {
        'key': m.group(1) if m else '', 'code': (m.group(2) or '') if m else '', 'title': plain(m.group(3)) if m else '',
        'kind': plain(meta.split('·')[0]).lower() if '·' in meta else '',
        'table': table(head), 'sections': [n for n, _ in secs[1:]],
    }
    bname, blines = section(secs, 'blocker')
    work['blocker'] = None
    why, said = {}, {}                        # the short reason (the row), and the blocker's own words (opened)
    if bname and not re.search(r'\bnone\b', bname, re.I):
        rest = plain(re.sub(r'^blockers?\W*', '', bname, flags=re.I))
        first = next((plain(b['full']) for b in bullets(blines)), '')
        for k in KEY.findall(bname):
            why[k] = rest
            said[k] = first or rest
        for b in bullets(blines):
            k = KEY.search(b['text'])
            if k and k.start() < 4:                  # the bullet is about that subtask
                said.setdefault(k.group(1), plain(b['full']))
                if k.group(1) not in why:
                    why[k.group(1)] = first_clause(b['text'][k.end():]).strip(' *:—-')
    for name, _ in subsections(section(secs, 'todo')[1]):
        k, on = KEY.search(name), re.search(r'\(blocked\s+(on [^)]+)\)', name, re.I)
        if k and on:
            why[k.group(1)] = plain(on.group(1))
    if why:
        work['blocker'] = {'keys': sorted(why), 'why': why, 'said': said}
    _, olines = section(secs, 'build order')
    work['order'] = []
    work['covers'] = {}                       # the ACs a subtask's build-order line says it covers ("tests for AC 1–6")
    for line in olines:
        k = re.match(r'^\d+\.\s+\**([A-Z][A-Z0-9]+-\d+)', line)
        if k:
            work['order'].append(k.group(1))
            work['covers'][k.group(1)] = ac_mentions(line)
    _, slines = section(secs, 'stack')
    work['stack'] = '\n'.join(slines)
    _, dlines = section(secs, 'done')
    work['done'] = [b for b in bullets(dlines) if b['box'] is not None]
    _, plines = section(secs, 'in progress')
    work['progress'] = {}
    for b in bullets(plines):
        k = re.match(r'^\**([A-Z][A-Z0-9]+-\d+)\**', b['text'])
        if k:
            work['progress'][k.group(1)] = ' '.join([b['text']] + b['more'])
    _, tlines = section(secs, 'todo')
    work['todo'] = {}
    work['todo_blocks'] = {}                  # every block of a key: one per repo when its Where names several
    for name, lines in subsections(tlines):
        k = KEY.search(name)
        if not k:
            continue
        base = re.search(r'from\s+`?([\w/.-]+)`?', name)
        block = {
            'heading': name, 'items': [b for b in bullets(lines) if b['box'] is not None],
            'notes': [b['full'] for b in bullets(lines) if b['box'] is None],
            'base': base.group(1) if base else '', 'text': '\n'.join(lines),
        }
        work['todo'].setdefault(k.group(1), block)
        work['todo_blocks'].setdefault(k.group(1), []).append(block)
    _, alines = section(secs, 'acceptance')
    work['acceptance'] = []
    for r in table(alines, 'ac'):
        cell = plain(r.get('ac', ''))
        n = re.search(r'\d+', cell)
        nfr = re.match(r'NFR\b\s*(.*)', cell, re.I)
        if not n and not nfr:
            continue
        proven = r.get('proven by', '')
        key = KEY.search(r.get('in', ''))
        work['acceptance'].append({
            'n': 0 if nfr else int(n.group()), 'nfr': (nfr.group(1).strip() or 'NFR') if nfr else '',
            'what': plain(r.get('what', '')), 'in': key.group(1) if key else '',
            'tests': re.findall(r'`([\w.$]+)#(\w+)`', proven),
            'ignored': plain(proven) if re.match(r'\W*ignored', proven, re.I) else '',
            'other': plain(proven) if plain(proven) not in ('', '—', '-') else '',
        })
    acs = set(int(n) for n in re.findall(r'\bAC (\d+)\b', text)) | set(ac_mentions(text))
    work['ac_total'] = max(acs) if acs else 0
    return work


# ---------- channels ----------

MSG = re.compile(r'^### \[(\d{4}-\d\d-\d\d) (\d\d:\d\d)\]\s+([\w.-]+)\s*→\s*([\w.-]+):\s*(.*)$')
DONE_WORDS = ('ack', 'leave', 'close')


def read_channel(path):
    with open(path) as f:
        text = f.read()
    h1 = next((l for l in text.splitlines() if l.startswith('# ')), '')
    name = re.search(r'`([^`]+)`', h1)
    sides = re.search(r':\s*([^·]+?)\s*(·|$)', h1)
    people = dict(re.findall(r'^>\s*- \*\*([\w.-]+)\*\*:\s*`([^`]+)`', text, re.M))
    msgs = [m.groups() for m in map(MSG.match, text.splitlines()) if m]
    left = {m[2] for m in msgs if m[4].strip().lower() in ('leave', 'close')}
    open_ = []
    for i, (day, hm, frm, to, what) in enumerate(msgs):
        if to == 'all' or what.strip().lower() in DONE_WORDS or to in left:
            continue
        if not any(m[2] == to for m in msgs[i + 1:]):
            open_.append({'from': frm, 'to': to, 'time': hm, 'what': plain(what)})
    last = msgs[-1] if msgs else None
    return {
        'name': name.group(1) if name else os.path.basename(path)[:-3], 'file': path,
        'sides': plain(sides.group(1)) if sides else '', 'people': people,
        'last': {'day': last[0], 'time': last[1]} if last else None, 'unanswered': open_,
    }


def registries(tickets, state):
    """The channel registries the open-channel skill keeps: pr-watch's, and the older one in the tickets folder."""
    return ([os.path.join(state, 'channels', 'REGISTRY.md')] if state else []) + \
        [os.path.join(tickets, '_channels', 'REGISTRY.md')]


def registry_file(name, regs):
    for reg in regs:
        try:
            with open(reg) as f:
                for line in f:
                    cells = [c.strip() for c in line.strip().strip('|').split('|')]
                    if len(cells) >= 2 and cells[0] == name:
                        return cells[1]
        except OSError:
            continue
    return ''


def joined_channels(refs, regs, root, facts=None):
    """The channels this session joined, opened or wrote to ({file} or {name}, maybe {alias}), each as: its name,
    sides, which side this session is, the last message, the messages for it since it last wrote, open or not."""
    out, seen = [], set()
    for ref in refs:
        path = ref.get('file') or registry_file(ref.get('name', ''), regs)
        if not path or path in seen:
            continue
        seen.add(path)
        if not os.path.exists(path):
            out.append({'name': ref.get('name') or os.path.basename(path)[:-3], 'file': path, 'sides': '', 'me': '',
                        'last': '', 'new': [], 'state': 'gone'})
            continue
        with open(path) as f:
            text = f.read()
        c = read_channel(path)
        msgs = [m.groups() for m in map(MSG.match, text.splitlines()) if m]
        me = ref.get('alias') or next((a for a, p in c['people'].items()
                                       if os.path.realpath(p) == os.path.realpath(root)), '')
        mine = [i for i, m in enumerate(msgs) if m[2] == me]
        since = mine[-1] + 1 if mine else 0
        new = [{'from': m[2], 'time': m[1], 'what': plain(m[4])} for m in msgs[since:]
               if m[2] != me and m[3] in (me, 'all') and m[4].strip().lower() != 'ack'] if me else []
        closed = any(m[4].strip().lower() == 'close' for m in msgs)
        left = bool(mine) and msgs[mine[-1]][4].strip().lower() == 'leave'
        out.append({'name': c['name'], 'file': path, 'sides': c['sides'], 'me': me,
                    'last': (c['last'] or {}).get('time', ''), 'new': new,
                    'state': 'closed' if closed else 'left' if left else 'open'})
    watched = facts.watched({c['file'] for c in out if c['state'] == 'open'}) if facts else set()
    for c in out:
        c['watching'] = c['file'] in watched
    return out


def channels(folder):
    out = []
    for f in sorted(os.listdir(folder)):
        if f.endswith('.md') and re.match(r'^(CHANNEL.*|.*-CHANNEL)\.md$', f):
            try:
                out.append(read_channel(os.path.join(folder, f)))
            except OSError:
                pass
    return out


# ---------- steps ----------

KIND = [('verify', re.compile(r'full reactor|reactor|\bverify|BUILD SUCCESS|checkstyle', re.I)),
        ('hand', re.compile(r'\bstage\b|\bstaged\b|hand over|PR text|\bpush\b|\bcommit\b', re.I)),
        ('tests', re.compile(r'\btests?\b|\bAC \d|IT helper|undo check', re.I))]


def kind(text):
    for name, rx in KIND:
        if rx.search(text):
            return name
    return 'code'


def ci_summary(checks, runs, pr):
    """The PR's required checks (every check when none is required) plus workflow runs started by hand on its head:
    counts, the failed names, the run id. A check that is not required and failed is counted apart."""
    passed = running = failed = 0
    failed_names = []
    required = [c for c in checks if c.get('required')]
    optional_failed = [c.get('name', '') for c in checks if required and not c.get('required') and c.get('bucket') == 'fail']
    for c in required or checks:
        b = c.get('bucket')
        passed += b in ('pass', 'skipping')
        running += b == 'pending'
        failed += b == 'fail'             # 'cancel' is a check a newer push replaced, not a failure
        if b == 'fail':
            failed_names.append(c.get('name', ''))
    run_id = None
    head = (pr or {}).get('headRefOid')
    seen = set()
    for r in runs:
        if r.get('event') != 'workflow_dispatch' or (head and r.get('headSha') != head):
            continue
        if r.get('workflowName') in seen:
            continue
        seen.add(r.get('workflowName'))
        run_id = run_id or r.get('databaseId')
        if r.get('status') != 'completed':
            running += 1
        elif r.get('conclusion') in ('success', 'skipped', 'neutral'):
            passed += 1
        elif r.get('conclusion') != 'cancelled':
            failed += 1
            failed_names.append(r.get('workflowName', ''))
    if not (passed or running or failed or optional_failed):
        return None
    state = 'failed' if failed else 'running' if running else 'passed'
    words = ', '.join(w for w in [f'{passed} passed' if passed else '', f'{running} running' if running else '',
                                  f'{failed} failed' if failed else ''] if w)
    words += f' ({", ".join(failed_names)})' if failed_names else ''
    words += f' · {len(optional_failed)} optional failed' if optional_failed else ''
    return {'state': state, 'text': (f'CI {run_id}: ' if run_id else 'CI: ') + words, 'failed': failed_names,
            'optional': len(optional_failed)}


def first_clause(s):
    """The text up to its first "; " or ". ". Not at an arrow: "0.1.58 → 0.1.60" is one fact."""
    return re.split(r';\s|\.\s', plain(s))[0]


def waits_for(todo, story_text):
    """What a subtask waits on, from its own Todo block: a PR to merge, a version to be released."""
    text = (todo or {}).get('text', '')
    pr = re.search(r'only after ((?:[\w.-]+ )?#\d+) merges', text)       # "platform #358": a PR in another repo
    version = re.search(r'→\s*`?(\d+\.\d+\.\d+)`?\s+once released', text) or \
        re.search(r'needs\s+`?(\d+\.\d+\.\d+)', text)
    parts = []
    if pr:
        parts.append(pr.group(1) + ' merge')
    if version:
        parts.append(version.group(1) + ' release')
    return {'pr': pr.group(1) if pr else '', 'version': version.group(1) if version else '',
            'text': ', then '.join(parts)}


def tests_fact(notes):
    m = re.search(r'(full (?:reactor run|build) green[^:]*:\s*\d+ tests)', notes)
    if m:
        return plain(m.group(1))
    m = re.search(r'module tests green:[^\n]*', notes)
    return plain(m.group(0))[:60] if m else ''


def subtask(key, title, where, repo, work, facts, folder, current, active, story_text, head='', todo=None, part=None):
    """One row: a subtask in one repo. `part` is set for a subtask whose Where names several repos: {id, name, home}
    (the home repo's row carries the blocker, the drafts and the In progress notes; `todo` is the row's own Todo block)."""
    home = not part or part['home']
    todo = (work['todo'].get(key, {}) if work else {}) if todo is None else todo
    items = [i for i in todo.get('items', []) if not re.match(r'^AC \d', i['text'])]
    acs = [i for i in todo.get('items', []) if re.match(r'^AC \d', i['text'])]
    notes = ((work or {}).get('progress', {}).get(key, '') if home else '') + '\n' + todo.get('text', '')
    names = facts.branches(repo) if repo else []
    # The subtask's branches in this repo: feature/KEY and feature/KEY-<suffix> (ticket-workflow step 7), or another
    # stem carrying the key (fix/KEY, KEY-<suffix>). Every PR of each stem, open or merged; a closed one that never
    # merged is left out.
    ours = [n for n in names if key_of(n, [key])]
    stems = ['feature/' + key] + sorted({branch_stem(n, key) for n in ours} - {'feature/' + key})
    found = {}
    for st_ in stems if repo else []:
        for p in facts.prs_for(repo, st_):
            found[p['number']] = p
    found = sorted((p for p in found.values() if p.get('state') in ('OPEN', 'MERGED')), key=lambda p: p['number'])
    # Its own branch: a stem that exists or had a PR (feature/KEY first), else the first PR's, else the oldest branch.
    # The others are follow-ups; the row takes the worst CI among the open ones.
    heads = set(ours) | {p.get('headRefName') for p in found}
    branch = next((b for b in stems if b in heads), None) or \
        (found[0]['headRefName'] if found else ours[-1] if ours else 'feature/' + key)
    has_branch = branch in names
    mains = [p for p in found if p.get('headRefName') == branch]
    pr = max(mains, key=lambda p: (p.get('state') == 'OPEN', p['number'])) if mains else None
    merged = bool(pr and pr.get('state') == 'MERGED')
    has_pr = bool(pr)
    others = [p for p in found if p is not pr]
    info = {p['number']: facts.pr_info(repo, p) for p in found if p.get('state') == 'OPEN'}
    follows = [dict(p, branch=p['headRefName'], ci=ci_summary(info[p['number']]['checks'],
                                                            facts.runs(repo, p['headRefName']), p))
               for p in others if p.get('state') == 'OPEN']
    for f in follows:
        f['status'] = pr_status('OPEN', f['ci'], info[f['number']])
    worst = min(follows, key=lambda f: severity(f['status'][0])) if follows else None
    follow = next((f for f in follows if f['branch'] == head), None) or worst
    nums = ', '.join('#%d' % f['number'] for f in follows)
    main_open = bool(pr and pr.get('state') == 'OPEN')
    # The steps and the row's CI are the subtask's own PR's; a follow-up's CI shows only on its own PR line
    main_ci = ci_summary(info[pr['number']]['checks'], facts.runs(repo, branch), pr) if main_open else None
    main_status = pr_status('OPEN', main_ci, info[pr['number']]) if main_open else None
    live = pr if main_open else follow
    ci = main_ci if main_open else (worst['ci'] if worst else None)
    cis = {f['number']: f['ci'] for f in follows}
    if main_open:
        cis[pr['number']] = main_ci
    listed = ([pr] if pr else []) + others
    def entry(p):
        rv = info.get(p['number'], NO_REVIEW)
        word, tone_, todo_ = pr_status(p.get('state'), cis.get(p['number']), rv)
        return {'number': p['number'], 'url': p.get('url', ''), 'state': p.get('state'),
                'title': plain(re.sub(r'^\[[A-Z]+-\d+\]\s*', '', p.get('title', ''))),
                'follow': p is not pr, 'ci': (cis.get(p['number']) or {}).get('text', ''),
                'ci_state': (cis.get(p['number']) or {}).get('state', ''), 'ci_failed': (cis.get(p['number']) or {}).get('failed', []),
                'ci_optional': (cis.get(p['number']) or {}).get('optional', 0),
                'branch': p.get('headRefName', ''), 'base': p.get('baseRefName', ''),
                'status': word, 'tone': tone_, 'todo': (todo_ % p['number']) if todo_ else '',
                'approvals': rv.get('approvals', 0), 'changes': rv.get('changes', 0), 'comments': rv.get('comments', 0),
                'threads': rv.get('threads', 0)}
    pr_list = [entry(p) for p in listed]
    active = active and (not merged or bool(follow))
    drafted = (home and os.path.isdir(os.path.join(folder, 'draft-' + key))) or \
        bool(re.search(r'^\**Drafted', todo.get('text', ''), re.M))
    base = (pr or {}).get('baseRefName') or todo.get('base', '')
    waits = waits_for(todo, story_text)
    blocked = bool(home and work and work.get('blocker') and key in work['blocker']['keys'])

    by = {k: [i for i in items if kind(i['full']) == k] for k in ('code', 'tests', 'verify', 'hand')}
    ticked = lambda xs: bool(xs) and all(i['box'] for i in xs)
    st = {}
    st['Branch'] = 'done' if has_branch or has_pr else 'todo'
    st['Code'] = 'done' if has_pr or drafted or ticked(by['code']) else 'todo'
    st['Tests'] = 'done' if has_pr or drafted or ticked(by['tests']) or \
        (not by['tests'] and st['Code'] == 'done' and st['Branch'] == 'done') else 'todo'
    st['Verify'] = 'done' if has_pr or ticked(by['verify']) else 'todo'
    if has_pr:
        st['Hand over'] = 'failed' if main_ci and main_ci['state'] == 'failed' else \
            'now' if main_ci and main_ci['state'] == 'running' else 'done'
    else:
        st['Hand over'] = 'todo'
    st['Merged'] = 'done' if merged else 'todo'
    if merged:
        st = {k: 'done' for k in STEPS}
    waiting = not has_pr and (blocked or (drafted and waits['text']))
    if active and not has_pr and not waiting:
        for k in STEPS:
            if st[k] == 'todo':
                st[k] = 'now'
                break

    done_items = sum(1 for i in items if i['box'])
    facts_ = {
        'Branch': (branch + (' from ' + base if base else '')) if has_branch or has_pr else
        ('not cut yet, draft in draft-' + key + '/' if drafted else 'not cut yet'),
        'Code': ('in ' + os.path.basename(repo) if repo and where else
                 'drafted in draft-' + key + '/' if drafted and not has_pr else
                 f'{done_items} of {len(items)} todo items done' if items else ''),
        'Tests': tests_fact(notes),
        'Verify': 'full reactor green' if re.search(r'full reactor run green|full build green', notes) else '',
        'Hand over': (f'PR #{pr["number"]} into {pr.get("baseRefName", "")}' + (' · CI ' + main_ci['state'] if main_ci else ''))
        if has_pr else '',
        'Merged': (f'#{pr["number"]} merged ' + (pr.get('mergedAt') or '')[:10] +
                   ((', follow-ups ' if len(follows) > 1 else ', follow-up ') + nums + ' open' if follows else '')) if merged else
        ('after ' + stack_pr(work, base) + ' merges' if base and base != 'main' and stack_pr(work, base) else
         'after ' + base + ' merges' if base and base != 'main' else ''),
    }
    steps = [{'name': k, 'state': st[k],
              'fact': facts_[k] if st[k] != 'todo' or k in ('Branch', 'Merged') else ''} for k in STEPS]

    waits_on = waits['pr'] or waits['version']
    prs = 'PR ' + (nums if follows and not main_open else '#%d' % live['number']) if live else ''
    GROUP = {'red': 'needs you', 'blue': 'running', 'green': 'approved', 'amber': 'waiting'}
    if main_open:
        word, tone = main_status[0], main_status[1]
        group, words, brief = GROUP[tone], word + ' · ' + prs, word
    elif merged and follows:
        group, tone, words, brief = 'waiting', 'amber', 'follow-ups · ' + prs, 'follow-ups open'
    elif merged:
        group, tone, words, brief = 'merged', 'green', 'merged · PR #%d' % pr['number'], 'merged'
    elif blocked:
        group, tone, words, brief = 'blocked', 'amber', 'blocked · ' + work['blocker']['why'].get(key, ''), 'blocked'
    elif waiting:
        group, tone = 'waiting', 'amber'
        words = ('drafted · waits ' if drafted else 'waits ') + waits_on
        brief = 'waits ' + waits_on
    elif active:
        now = next((s['name'] for s in steps if s['state'] == 'now'), '')
        words = {'Branch': 'branching', 'Code': 'coding', 'Tests': 'testing', 'Verify': 'verifying',
                 'Hand over': 'handing over'}.get(now, 'working')
        group, tone, brief = 'running', 'blue', words
    else:
        group, tone, words, brief = 'to do', 'dim', 'to do', ''

    if main_open:
        next_line = main_status[2] % pr['number']
    elif worst:
        next_line = worst['status'][2] % worst['number']
    elif merged:
        next_line = ''
    else:
        first = next((i for i in items + acs if not i['box']), None)
        next_line = first_clause(first['text']) if first else ''
    blocker = work['blocker']['said'].get(key, '') if blocked else ''
    if blocked and (not next_line or re.match(r'^see (the )?blocker', next_line, re.I)):
        # "see Blocker" says nothing on its own: the blocker's plan, else its first sentence
        plan = re.search(r'\bPlan:\s*(.+)', blocker)
        next_line = first_clause(plan.group(1) if plan else blocker)

    return {
        'id': part['id'] if part else key, 'part': part['name'] if part else '',
        'key': key, 'title': title, 'where': where, 'repo': repo, 'current': current, 'active': active,
        'group': group, 'tone': tone, 'state': words, 'brief': brief, 'steps': steps,
        'done': sum(1 for s in steps if s['state'] == 'done'), 'now': sum(1 for s in steps if s['state'] == 'now'),
        'pr': {'number': (live or pr)['number'], 'url': (live or pr).get('url', ''), 'state': (live or pr).get('state')}
        if (live or pr) else None,
        'prs': pr_list, 'branch': branch, 'has_branch': has_branch, 'base': todo.get('base', ''),
        'drafted': drafted, 'waits': waits['text'] if waiting else '', 'next': next_line, 'blocker': blocker,
        'acs': [{'n': n, 'box': a['box'], 'text': a['full']} for a in acs for n in ac_numbers(a['text'])],
        'version': waits['version'],
    }


def ac_numbers(text):
    """The ACs an AC item covers: the one before its colon ("AC 2: ..."), else every AC it names ("AC 1 raise, AC 2 cut")."""
    one = re.match(r'^AC (\d+)\s*(\([^)]*\))?\s*:', text)
    if one:
        return [int(one.group(1))]
    return sorted(set(int(n) for n in re.findall(r'\bAC (\d+)\b', text)))


DEFAULT_BRANCHES = ('main', 'master', 'develop')


def stack(subs, facts):
    """Every open branch of the story as chains from its repo's default branch up, read from the PRs' bases: a PR on
    main is a chain of one, a stack a longer one, and a story may have several of each, in more than one repo. Each
    chain: {repo, base (the default branch's real name), nodes [{branch, number, url, key, mine, title}]}. Only open PRs
    count (a merged one has left the chain); a subtask branch with no PR yet joins on the base its WORK.md names.
    Chains that are the start of a longer one are dropped."""
    mine = {}
    for s in subs:
        mine.setdefault(s['key'], s)
    rows = {(s['repo'], s['key']): s for s in subs}   # the same key may have a row in each of several repos
    seen, defaults = {}, {}

    def default(repo):
        if repo not in defaults:
            defaults[repo] = facts.default_branch(repo) if repo else 'main'
        return defaults[repo]

    def node(repo, branch, pr=None, base=''):
        if (repo, branch) in seen:
            return seen[(repo, branch)]
        if pr is None:
            open_ = [p for p in (facts.prs_for(repo, branch) if repo else [])
                     if p.get('headRefName') == branch and p.get('state') == 'OPEN']
            pr = open_[0] if open_ else None
        key = (KEY.findall(branch) or [''])[0]
        sub = rows.get((repo, key)) or mine.get(key)
        n = {'branch': branch, 'number': pr['number'] if pr else None, 'url': (pr or {}).get('url', ''),
             'key': key, 'id': sub['id'] if sub else '', 'mine': key in mine, 'title': sub['title'] if sub else '',
             'base': (pr or {}).get('baseRefName') or (pr or {}).get('base') or base}
        seen[(repo, branch)] = n
        return n

    chains = []
    for s in subs:
        root = default(s['repo'])
        is_root = lambda b: not b or b == root or b in DEFAULT_BRANCHES
        starts = [p for p in s['prs'] if p['state'] == 'OPEN']
        if not starts and s['has_branch']:
            starts = [None]
        for p in starts:
            top = node(s['repo'], p['branch'] if p else s['branch'], p, '' if p else s['base'])
            path = [top]
            while not is_root(path[0]['base']) and len(path) < 12:
                path.insert(0, node(s['repo'], path[0]['base']))
            chains.append((os.path.basename(s['repo'] or ''), path[0]['base'] or root, path))
    names = [[r, b] + [n['branch'] for n in c] for r, b, c in chains]
    keep = [ch for ch, n in zip(chains, names) if not any(len(m) > len(n) and m[:len(n)] == n for m in names)]
    out, done = [], set()
    for repo, base, c in keep:
        sig = (repo,) + tuple(n['branch'] for n in c)
        if sig not in done:
            done.add(sig)
            out.append({'repo': repo, 'base': base, 'nodes': [{k: v for k, v in n.items() if k != 'base'} for n in c]})
    return out


def found_in(root, keys, facts):
    """The repos beside this one with a branch carrying one of `keys`, by key: {key: [repo path]}. Read from each repo's
    .git folder (Facts.key_branches), so the whole workspace costs about 50 ms."""
    out = {}
    for repo in facts.siblings(root):
        if repo == root:
            continue
        for k in dict.fromkeys(key_of(n, keys) for n in facts.key_branches(repo, keys)):
            out.setdefault(k, []).append(repo)
    return out


def repo_alias(service, name):
    """A repo's short name beside this one: what its name adds to the part both share (acme-platform beside
    acme-billing: platform)."""
    a, b = service.split('-'), name.split('-')
    i = 0
    while i < min(len(a), len(b)) - 1 and a[i] == b[i]:
        i += 1
    return '-'.join(b[i:]) or name


def stack_pr(work, branch):
    m = re.search(r'#(\d+)\s+`?' + re.escape(branch) + r'`?', (work or {}).get('stack', ''))
    return '#' + m.group(1) if m else ''


# ---------- acceptance criteria ----------

def ranges(ns):
    ns = sorted(set(ns))
    out, i = [], 0
    while i < len(ns):
        j = i
        while j + 1 < len(ns) and ns[j + 1] == ns[j] + 1:
            j += 1
        out.append(str(ns[i]) if i == j else f'{ns[i]}–{ns[j]}')
        i = j + 1
    return 'AC ' + ', '.join(out)


def ac_mentions(text):
    """Every AC a line names: "AC 1–6", "AC 1+6", "ACs 2, 3", "AC 1–4, 7"."""
    out = set()
    for m in re.finditer(r'\bACs?\s+(\d+(?:\s*(?:[–-]|\+|,|and|&)\s*\d+)*)', text):
        for part in re.split(r'\s*(?:\+|,|and|&)\s*', m.group(1)):
            r = re.match(r'(\d+)\s*[–-]\s*(\d+)', part)
            if r:
                out.update(range(int(r.group(1)), int(r.group(2)) + 1))
            elif part.strip().isdigit():
                out.add(int(part))
    return sorted(out)


def covered(s):
    """Where the ACs a subtask covers stand, from where the subtask stands."""
    if s['group'] == 'merged':
        return 'met', 'met in ' + s['key']
    main = next((p for p in s.get('prs', []) if not p['follow'] and p['state'] == 'OPEN'), None)
    if main:
        return 'review', 'in review in %s (#%d)' % (s['key'], main['number'])
    if s['drafted']:
        return 'drafted', 'tests drafted in ' + s['key']
    return 'open', 'open in ' + s['key']


def acceptance_from_table(rows, subs, facts):
    """Each AC's state from WORK.md's Acceptance table (ticket-workflow step 6): which test proves it and in which
    subtask, read against that subtask's PR, its CI, and the code (is the test there?)."""
    by_key = {}
    for s in subs:
        by_key.setdefault(s['key'], s)              # a key's home row, when its Where names several repos
    groups, met, nfrs = {}, set(), []
    for r in rows:
        s = by_key.get(r['in'])
        if r['ignored']:
            g = ('ignored', r['ignored'], '')
        elif not r['tests'] and r['other'] and s:
            # proven another way (a one-time check, a code reading): it follows its subtask's PR, marked not a test
            main = next((p for p in s['prs'] if not p['follow']), None)
            merged = s['group'] == 'merged' or (main and main['state'] == 'MERGED')
            pr = ' (#%d)' % main['number'] if main else ''
            g = ('met', 'met in ' + s['key'] + pr + ', not a test', '') if merged else \
                ('review', 'in review in ' + s['key'] + pr + ', not a test', '') if main else ('open', 'to do in ' + s['key'] + ', not a test', '')
        elif not r['tests']:
            g = ('untested', 'no test named' + (' · ' + r['in'] if r['in'] else ''), '')
        elif not s:
            g = ('open', 'named, in no subtask of this story', '')
        else:
            main = next((p for p in s['prs'] if not p['follow']), None)
            merged = s['group'] == 'merged' or (main and main['state'] == 'MERGED')
            ref = 'origin/main' if merged else ('origin/' + main['branch'] if main else '')
            missing = [c + '#' + m for c, m in r['tests'] if ref and facts.test_present(s['repo'], ref, c, m) is False]
            pr = ' (#%d)' % main['number'] if main else ''
            if missing:
                g = ('missing', 'test not found: ' + ', '.join(missing), '')
            elif merged:
                g = ('met', 'met in ' + s['key'] + pr, '')
            elif main and main['ci_state'] == 'failed':
                g = ('failing', 'CI failing in ' + s['key'] + pr, '')
            elif main and main['ci_state'] == 'running':
                g = ('running', 'in ' + s['key'] + pr + ', CI running', '')
            elif main:
                g = ('tested', 'tested in ' + s['key'] + pr + (', CI green' if main['ci_state'] == 'passed' else ''), '')
            elif s['drafted']:
                g = ('drafted', 'tests drafted in ' + s['key'], '')
            else:
                g = ('open', 'to do in ' + s['key'], '')
        if r['nfr']:                                   # an NFR: a line of its own, under the ACs
            nfrs.append((g, r['nfr']))
            continue
        if g[0] == 'met':
            met.add(r['n'])
        groups.setdefault(g, []).append(r['n'])
    order = ['met', 'tested', 'review', 'running', 'failing', 'missing', 'drafted', 'open', 'untested', 'ignored']
    marks = {'met': ('✓', 'green'), 'tested': ('◐', 'green'), 'review': ('◐', 'blue'), 'running': ('◐', 'blue'), 'failing': ('✗', 'red'),
             'missing': ('!', 'amber'), 'drafted': ('◐', 'blue'), 'open': ('○', 'dim'), 'untested': ('○', 'amber'),
             'ignored': ('·', 'dim')}
    out = [{'state': st, 'mark': marks[st][0], 'tone': marks[st][1], 'acs': ranges(ns), 'what': what, 'need': need}
           for (st, what, need), ns in sorted(groups.items(), key=lambda kv: (order.index(kv[0][0]), min(kv[1])))]
    out += [{'state': st, 'mark': marks[st][0], 'tone': marks[st][1], 'acs': 'NFR ' + name, 'what': what, 'need': need}
            for (st, what, need), name in nfrs]
    counted = [r for r in rows if not r['ignored'] and not r['nfr']]
    return {'total': len(counted), 'met': len(met), 'groups': out, 'table': True}


def acceptance(subs, total, covers=None):
    groups = {}
    met = set()
    for s in subs:
        for a in s['acs']:
            note = re.match(r'^AC \d+\s*\(([^)]*)\)', a['text'])
            text = first_clause(re.sub(r'^AC \d+\s*(\([^)]*\))?\s*:?\s*', '', a['text']))
            if a['box']:
                met.add(a['n'])
                g = ('met', 'met in ' + s['key'], '')
            elif note and 'need' in note.group(1):
                need = note.group(1).strip()
                if 'release' in need and s['version']:
                    need = 'needs ' + s['version']
                g = ('waits', text, need)
            elif s['drafted']:
                g = ('drafted', 'tests drafted in ' + s['key'], '')
            else:
                g = ('open', 'open in ' + s['key'], '')
            groups.setdefault(g, []).append(a['n'])
    total = max(total, max((n for s in subs for n in (a['n'] for a in s['acs'])), default=0))
    listed = {n for s in subs for n in (a['n'] for a in s['acs'])}
    # An AC with no item of its own follows the subtask whose build-order line covers it
    by_key = {}
    for s in subs:
        by_key.setdefault(s['key'], s)              # a key's home row, when its Where names several repos
    loose = []
    for n in range(1, total + 1):
        if n in listed:
            continue
        # several lines may name it ("gates the AC 1 test"): the one that names the most ACs is the tests' subtask
        lines = sorted(((k, ns) for k, ns in (covers or {}).items() if n in ns and k in by_key), key=lambda kv: -len(kv[1]))
        cover = by_key[lines[0][0]] if lines else None
        if cover:
            state, what = covered(cover)
            if state == 'met':
                met.add(n)
            groups.setdefault((state, what, ''), []).append(n)
        else:
            loose.append(n)
    if loose:
        groups[('loose', 'in no todo item', '')] = loose
    order = {'met': 0, 'review': 1, 'drafted': 2, 'open': 3, 'waits': 4, 'loose': 5}
    marks = {'met': ('✓', 'green'), 'review': ('◐', 'blue'), 'drafted': ('◐', 'blue'), 'open': ('○', 'dim'),
             'waits': ('○', 'amber'), 'loose': ('·', 'dim')}
    out = []
    for (state, what, need), ns in sorted(groups.items(), key=lambda kv: (order[kv[0][0]], min(kv[1]))):
        if state == 'waits' and len(ns) == 1:
            pass
        out.append({'state': state, 'mark': marks[state][0], 'tone': marks[state][1], 'acs': ranges(ns),
                    'what': what, 'need': need})
    return {'total': total, 'met': len(met), 'groups': out}


# ---------- planning (steps 1–6) ----------

def planning(folder, story_key, work_text, work, started=False):
    have = lambda f: os.path.exists(os.path.join(folder, f))
    secs = (work or {}).get('sections', [])
    has = lambda p: any(s.lower().startswith(p) for s in secs)
    xmls = [f for f in os.listdir(folder) if f.endswith('.xml')]
    said = re.search(r'synced (\d{4}-\d\d-\d\d(?: \d\d:\d\d)?)', work_text)
    synced = said.group(1) if said else ''
    if not synced and have(story_key + '.xml'):
        synced = time.strftime('%Y-%m-%d %H:%M', time.localtime(os.path.getmtime(os.path.join(folder, story_key + '.xml'))))
    steps = [
        {'name': 'Read', 'state': 'done' if have(story_key + '.xml') else 'todo',
         'fact': f'{len(xmls)} XML exports, synced {synced}' if synced else 'no export yet: jira-ticket'},
        {'name': 'Brief', 'state': 'done' if have('BRIEFING.md') or started else 'todo',
         'fact': 'BRIEFING.md' if have('BRIEFING.md') else 'skipped' if started else 'only when the ticket is not obvious'},
        {'name': 'Architecture', 'state': 'done' if re.search(r'architecture checked', work_text, re.I) or
         have('BRIEFING.md') or started else 'todo', 'fact': ''},
        {'name': 'Survey', 'state': 'done' if re.search(r'already in the repo|\bsurvey\b', work_text, re.I) or
         have('BRIEFING.md') or started else 'todo', 'fact': ''},
        {'name': 'Order', 'state': 'done' if any('build order' in x.lower() for x in secs) or started else 'todo',
         'fact': 'WORK.md build order'},
        {'name': 'WORK.md', 'state': 'done' if work and has('done') and has('todo') else 'todo',
         'fact': 'Done, In progress, Todo' if work else 'not written yet'},
    ]
    return {'done': all(s['state'] == 'done' for s in steps), 'steps': steps}


# ---------- the board ----------

def sibling_repo(root, alias, facts):
    """A repo beside this one named `alias`, or ending in `-alias` (a platform repo next to a service repo)."""
    for path in facts.siblings(root):
        n = os.path.basename(path)
        if n == alias or n.endswith('-' + alias):
            return path
    return None


def where_repos(where):
    """The repos a subtask's Where cell names, home first: the names at its start, separated by commas
    ("trading, platform"). The first name not followed by a comma ends the list ("platform #353, merged" is platform)."""
    m = re.match(r'\s*`?([\w.-]+)`?((?:\s*,\s*`?[\w.-]+`?)*)', where or '')
    if not m:
        return []
    return [m.group(1)] + re.findall(r'[\w.-]+', m.group(2))


def key_of(branch, keys):
    """The key a branch carries, of `keys`: `feature/KEY`, `feature/KEY-<suffix>`, `fix/KEY`, `KEY-<suffix>`."""
    for k in keys:
        if re.search(r'(^|/)' + re.escape(k) + r'(-|$)', branch):
            return k
    return ''


def branch_stem(branch, key):
    """`feature/KEY-<suffix>` → `feature/KEY`."""
    m = re.search(r'(^|/)' + re.escape(key) + r'(?=-|$)', branch)
    return branch[:m.end()] if m else branch


def short(key):
    return key.split('-')[-1]


JIRA_CACHE_S = 120          # Jira is asked at most every 2 minutes


class JiraError(Exception):
    pass


def jira_login():
    """The Jira site and a Basic header, from ~/.config/jira/credentials and jira_site (the jira-ticket skill's own)."""
    path = os.environ.get('JIRA_CREDENTIALS', os.path.expanduser('~/.config/jira/credentials'))
    values = {}
    try:
        with open(path) as f:
            for line in f:
                if '=' in line and not line.lstrip().startswith('#'):
                    k, v = line.strip().split('=', 1)
                    values[k] = v.strip().strip('"').strip("'")
    except OSError:
        raise JiraError('no Jira credentials')
    site = (config('jira_site') or values.get('JIRA_SITE', '')).rstrip('/')
    if not site or not values.get('JIRA_EMAIL') or not values.get('JIRA_TOKEN'):
        raise JiraError('no Jira credentials')
    return site, 'Basic ' + base64.b64encode((values['JIRA_EMAIL'] + ':' + values['JIRA_TOKEN']).encode()).decode()


def adf_first_line(node):
    """A Jira comment body (Atlassian document format) as its first line of text."""
    parts = []

    def walk(n):
        if isinstance(n, dict):
            if n.get('type') == 'text':
                parts.append(n.get('text', ''))
            elif n.get('type') in ('hardBreak', 'paragraph') and parts and not parts[-1].endswith('\n'):
                parts.append('\n')
            for c in n.get('content', []) or []:
                walk(c)
        elif isinstance(n, list):
            for c in n:
                walk(c)
    walk(node if not isinstance(node, str) else {'type': 'text', 'text': node})
    text = ''.join(parts).strip()
    return next((l.strip() for l in text.splitlines() if l.strip()), '')[:160]


def when(iso):
    """A Jira time as a datetime, or None."""
    try:
        return datetime.strptime(re.sub(r'\.\d+', '', iso.strip()), '%Y-%m-%dT%H:%M:%S%z')
    except (ValueError, AttributeError):
        return None


WHOLE = ('description', 'summary', 'Acceptance Criteria', 'environment')


def chains(events):
    """One ticket's changes, oldest first, with each run of one field changed by one person within 10 minutes as one
    change from the first value to the last (Closed → Reopened → In Progress → Pending is Closed → Pending)."""
    out = []
    for e in events:
        last = out[-1] if out else None
        if last and e['kind'] == 'change' == last['kind'] and e['who'] == last['who'] and e.get('field') == last.get('field') \
                and when(e['at']) and when(last['at']) and when(e['at']) - when(last['at']) <= timedelta(minutes=10):
            last.update(to=e['to'], at=e['at'], via=last['via'] + [e['from']])
            continue
        out.append(dict(e, via=[]))
    return out


def wording(e):
    """A change in a few plain words: "assigned to you", "status: Closed → Pending", "description changed"."""
    if e['kind'] == 'comment':
        return 'comment: ' + e['what']
    field, old, new = e.get('field', ''), e.get('from', ''), e.get('to', '')
    if field in WHOLE:
        return field + ' changed'
    if field == 'assignee':
        return 'assigned to ' + new if new else 'unassigned'
    path = [old] + e.get('via', []) + [new] if old == new else [old, new]   # there and back: every stop
    return field + ': ' + ' → '.join(x or '-' for x in path)


def jira_card(facts, story_key, sub_keys, seen, synced):
    """The story, its subtasks and the tickets they link to: status and assignee ("you"), closed ones marked; and what
    others changed since the board's "seen" for that ticket (the person presses "mark read"), else since the story's
    last Jira sync: one line per change, a status changed several times in a row as one. The person's own changes are
    left out: they know them. Read only."""
    try:
        own = facts.jira_issues([story_key] + list(sub_keys))
        linked = sorted({k for i in own for k in i['links']} - {i['key'] for i in own})[:12]
        others = facts.jira_issues(linked) if linked else []
    except JiraError as failure:
        return {'ok': False, 'why': str(failure), 'tickets': [], 'events': [], 'new': 0}
    rel = lambda i: 'story' if i['key'] == story_key else 'subtask' if i['key'] in sub_keys else 'linked'
    order = {'story': 0, 'subtask': 1, 'linked': 2}
    tickets = sorted(own + others, key=lambda i: (order[rel(i)], i['key']))
    # Each linked ticket hangs under the first of the story's own tickets that links it, the story first, with the link's
    # words from that side ("implements JS-18", "blocked by API-3326")
    via = {}
    for i in tickets:
        for k in i['links'] if rel(i) != 'linked' else []:
            via.setdefault(k, (i['key'], (i.get('how') or {}).get(k, 'linked')))
    today = datetime.fromtimestamp(facts.now_ms() / 1000).astimezone().date()

    def shown_at(dt):
        dt = dt.astimezone()
        return dt.strftime('%H:%M') if dt.date() == today else '%s %d' % (dt.strftime('%b'), dt.day)

    def news(t):
        base = when(seen.get(t['key'], '')) or when(synced)
        if base and when(t['updated']) and when(t['updated']) <= base:
            return []
        try:
            found = [e for e in facts.jira_events(t['key']) if when(e['at']) and (not base or when(e['at']) > base)]
        except JiraError:
            return []
        if rel(t) == 'linked':
            # Another team's ticket: its status, its assignee and its comments; not its field moves (a roadmap's Rank and
            # Roadmap, labels). The maintainer, 2026-10-07, on JS-18's three roadmap lines in API-018's card.
            found = [e for e in found if e['kind'] == 'comment' or e.get('field') in ('status', 'assignee')]
        return [{'key': t['key'], 'at': shown_at(when(e['at'])), 'who': e['who'], 'kind': e['kind'], 'what': wording(e),
                 'url': e['url'], 'sort': e['at']} for e in chains(found) if e['who'] != 'you']
    with ThreadPoolExecutor(max_workers=6) as pool:
        events = [e for found in pool.map(news, tickets) for e in found]
    events.sort(key=lambda e: when(e.pop('sort')))
    return {'ok': True, 'why': '', 'new': len(events), 'events': events[-30:],
            'tickets': [{'key': t['key'], 'rel': rel(t), 'summary': t['summary'], 'status': t['status'],
                         'via': via.get(t['key'], ('', ''))[0] if rel(t) == 'linked' else (story_key if rel(t) == 'subtask' else ''),
                         'how': via.get(t['key'], ('', ''))[1] if rel(t) == 'linked' else '',
                         'assignee': t['assignee'], 'updated': t['updated'], 'closed': t['status'].lower() in CLOSED,
                         'url': facts.jira_site() + '/browse/' + t['key']} for t in tickets]}


SLACK = re.compile(r'https://[\w.-]+\.slack\.com/archives/[A-Z0-9]+/p\d+(?:\?[^\s)>\]`]*)?')


def slack_links(folder):
    """Slack thread links in the story folder's notes (WORK.md, SLACK-*.md, JIRA-*.md), each with its file and the words
    around it. No Slack access: the links only."""
    out, seen = [], set()
    try:
        files = sorted(f for f in os.listdir(folder) if f == 'WORK.md' or re.match(r'^(SLACK|JIRA)-.*\.md$', f))
    except OSError:
        return []
    for f in files:
        try:
            with open(os.path.join(folder, f)) as fh:
                lines = fh.read().splitlines()
        except OSError:
            continue
        for line in lines:
            for url in SLACK.findall(line):
                if url in seen:
                    continue
                seen.add(url)
                words = plain(re.sub(r'\[([^\]]*)\]\([^)]*\)', r'\1', line.replace(url, ''))).strip(' -*:()[]<>')
                out.append({'url': url, 'file': f, 'what': words[:80]})
    return out


CLOSED = {'closed', 'done', "won't do", 'resolved', 'cancelled', 'canceled'}


def story_index(tickets):
    """Every ticket export under the tickets folder, walked once: {key: the story folder it belongs to}, as
    story_folder finds it (the XML's folder, or the nearest one above it with a WORK.md)."""
    out = {}
    for dirpath, dirnames, filenames in os.walk(tickets):
        dirnames[:] = sorted(d for d in dirnames if not d.startswith('.'))
        for f in filenames:
            if f.endswith('.xml') and KEY.fullmatch(f[:-4]) and f[:-4] not in out:
                d = dirpath
                while d.startswith(tickets) and d != tickets and not os.path.exists(os.path.join(d, 'WORK.md')):
                    d = os.path.dirname(d)
                out[f[:-4]] = d if d.startswith(tickets) and d != tickets else dirpath
    return out


def story_list(tickets, service, head, shown, local, sessions):
    """The stories of this repo's local branches, for the board's Stories view: each branch's key leads to its story
    folder (a subtask's export sits in its story's), one row per story with its branches; the story shown is listed
    too when no branch has it. Each row: title (the export's, else WORK.md's heading), Jira status as last synced,
    subtasks, branches, and the other sessions on it: a session whose name carries the story's key, a subtask's key or
    its code (API-013) is on that story; any other one is on the story of its checked-out branch. The checked-out
    branch's story first, then by the newest commit; closed ones after. Returns (rows, branches with no story folder)."""
    head_keys = set(KEY.findall(head or ''))
    index = story_index(tickets)
    folders, nofolder = {}, []
    for b in local:
        keys = KEY.findall(b)
        if not keys:
            continue
        folder = next((index[k] for k in keys if k in index), None)
        if folder:
            folders.setdefault(folder, []).append(b)
        else:
            nofolder.append(b)
    if shown and shown in index and index[shown] not in folders:
        folders[index[shown]] = []
    out = []
    for rank, (folder, branches) in enumerate(folders.items()):
        name = os.path.basename(folder)
        try:
            files = os.listdir(folder)
        except OSError:
            files = []
        x = read_xml(os.path.join(folder, name + '.xml')) if name + '.xml' in files else None
        h1 = ''
        if 'WORK.md' in files:
            try:
                with open(os.path.join(folder, 'WORK.md')) as f:
                    h1 = next((l[2:].strip() for l in f if l.startswith('# ')), '')
            except OSError:
                pass
        key = name if KEY.fullmatch(name) else (KEY.findall(h1) or [name])[0]
        title = plain((x or {}).get('summary', '')) or plain(re.sub(r'^[A-Z][A-Z0-9]+-\d+\s*[—–-]\s*', '', h1))
        code = (re.match(r'([A-Z][A-Z0-9]*-\d+):', title) or [None, ''])[1]
        keys = {key} | set((x or {}).get('subtasks') or []) | {f[:-4] for f in files if f.endswith('.xml') and KEY.fullmatch(f[:-4])}
        status = (x or {}).get('status', '')
        out.append({'key': key, 'title': title, 'status': status, 'kind': ((x or {}).get('type') or '').lower(),
                    'subtasks': len((x or {}).get('subtasks') or []), 'branches': branches, 'keys': keys,
                    'names': keys | ({code} if code else set()), 'sessions': [],
                    'this': bool(keys & head_keys), 'shown': key == shown, 'closed': status.lower() in CLOSED,
                    'rank': rank if branches else len(local)})
    # Sessions: by name first (several sessions share one folder, so one branch), else by their branch
    says = lambda text, k: re.search(r'(?<![\w-])' + re.escape(k) + r'(?!\d)', text or '')
    for sess in sessions:
        named = [r for r in out if any(says(sess.get('name'), k) for k in r['names'])]
        on = named or [r for r in out if sess.get('repo') == service and r['keys'] & set(KEY.findall(sess.get('branch') or ''))]
        for r in on:
            if sess['name'] not in r['sessions']:
                r['sessions'].append(sess['name'])
    out.sort(key=lambda r: (r['closed'], not r['this'], r['rank'], -int((re.findall(r'\d+', r['key']) or ['0'])[-1])))
    for r in out:
        del r['rank'], r['keys'], r['names']
    return out, nofolder


def list_sessions(facts, state, story_repos):
    """The other Claude sessions on this Mac, from Claude Code's session files: live ones only, not headless ones, not
    PR Watch's own (named "review …", or in its state folder). Each with its repo, branch, busy or idle and since when;
    this story's repos first, then the latest active. And this session's own name and id."""
    out, me = [], None
    try:
        files = sorted(f for f in os.listdir(facts.sessions_dir()) if f.endswith('.json'))
    except OSError:
        files = []
    for f in files:
        try:
            with open(os.path.join(facts.sessions_dir(), f)) as fh:
                s = json.load(fh)
        except (OSError, ValueError):
            continue
        pid = s.get('pid')
        if not isinstance(pid, int) or not facts.alive(pid):
            continue
        if pid == facts.own_pid():
            me = {'name': s.get('name', ''), 'sessionId': s.get('sessionId', '')}
            continue
        name, cwd = s.get('name') or '', s.get('cwd') or ''
        if s.get('entrypoint') == 'sdk-cli' or s.get('kind', 'interactive') != 'interactive' or name.startswith('review '):
            continue
        if state and os.path.realpath(cwd).startswith(os.path.realpath(state) + os.sep):
            continue
        repo, branch = facts.git_info(cwd)
        since = s.get('statusUpdatedAt') or s.get('updatedAt') or 0
        out.append({'name': name, 'sessionId': s.get('sessionId', ''), 'pid': pid, 'cwd': cwd, 'repo': repo,
                    'branch': branch, 'status': s.get('status', ''), 'for_s': max(0, (facts.now_ms() - since) // 1000),
                    'socket': s.get('messagingSocketPath', ''), 'started': s.get('startedAt') or 0,
                    'story': bool(repo) and any(repo == r or r.endswith('-' + repo) or repo.endswith('-' + r)
                                                for r in story_repos)})
    # A resumed session leaves its old file behind, sometimes with that process still alive: never this session under
    # another pid, and one entry per session, the newest
    mine = (me or {}).get('sessionId')
    newest = {}
    for e in out:
        if e['sessionId'] and e['sessionId'] != mine and (e['sessionId'] not in newest or e['started'] > newest[e['sessionId']]['started']):
            newest[e['sessionId']] = e
    out = [e for e in out if not e['sessionId'] or (e['sessionId'] != mine and newest[e['sessionId']] is e)]
    for e in out:
        e.pop('started', None)
    out.sort(key=lambda e: (not e['story'], e['for_s']))
    return out, me


def locate(cwd, key, tickets, facts):
    """The story this session is on: its folder, WORK.md, exports, story and subtask keys (build's first half, and all
    the Jira read needs)."""
    root = facts.root(cwd)
    if not root:
        return {'ok': False, 'why': 'not a git repository: ' + cwd}
    service = os.path.basename(root)
    head = facts.head(root)
    # A picked key holds until the next pick: sessions sharing one folder switch its branch, so a checkout may be
    # another session's
    pinned = bool(key)
    keys = [key] if key else []
    if not keys:
        keys = KEY.findall(head)
        keys += [k for b in facts.local(root) for k in KEY.findall(b) if k not in keys]
    folder, used = None, ''
    for k in keys:
        folder = story_folder(tickets, k)
        if folder:
            used = k
            break
    if not folder:
        return {'ok': False, 'service': service, 'root': root, 'head': head,
                'why': ('no story folder for ' + ', '.join(keys[:3])) if keys else 'no ticket key on this branch'}

    work_path = os.path.join(folder, 'WORK.md')
    work_text = ''
    if os.path.exists(work_path):
        with open(work_path) as f:
            work_text = f.read()
    work = parse_work(work_text) if work_text else None
    xmls = {}
    for f in os.listdir(folder):
        if f.endswith('.xml'):
            x = read_xml(os.path.join(folder, f))
            if x and x['key']:
                xmls[x['key']] = x
    story_key = (work or {}).get('key') or next((k for k, x in xmls.items() if x['subtasks']), '') or \
        (xmls.get(used, {}).get('parent') if xmls.get(used, {}).get('type', '').lower().startswith('sub') else used)
    sx = xmls.get(story_key, {})
    rows = (work or {}).get('table') or [{'subtask': k, 'title': xmls.get(k, {}).get('summary', '')}
                                         for k in sx.get('subtasks', [])]
    order = (work or {}).get('order') or []
    subs_keys = [r.get('subtask', '') for r in rows]
    subs_keys = [k for k in order if k in subs_keys] + [k for k in subs_keys if k not in order]
    return {'ok': True, 'root': root, 'service': service, 'head': head, 'pinned': pinned, 'folder': folder, 'used': used,
            'work_path': work_path, 'work_text': work_text, 'work': work, 'xmls': xmls, 'story_key': story_key, 'sx': sx,
            'rows': rows, 'order': order, 'subs_keys': subs_keys}


def build(cwd, key, tickets, facts, now, joined=(), regs=(), state='', jira_seen=None):
    at = locate(cwd, key, tickets, facts)
    if not at['ok']:
        # No story to draw: the repo's stories still, to pick one from
        if at.get('root'):
            sessions, me = list_sessions(facts, state, {at['service']})
            stories, loose = story_list(tickets, at['service'], at['head'], '', facts.local(at['root']), sessions)
            at = dict(at, stories=stories, no_story=loose, me=me)     # me: the board keeps this session's pick under its id
            del at['root'], at['head']
        return at
    root, service, head, pinned, folder, used = at['root'], at['service'], at['head'], at['pinned'], at['folder'], at['used']
    work_path, work_text, work, xmls = at['work_path'], at['work_text'], at['work'], at['xmls']
    story_key, sx, rows, order, subs_keys = at['story_key'], at['sx'], at['rows'], at['order'], at['subs_keys']
    chans = channels(folder)
    people = {}
    for c in chans:
        people.update(c['people'])
    by_key = {r.get('subtask'): r for r in rows}
    current_key = next((k for k in KEY.findall(head)), '')
    in_progress = set((work or {}).get('progress', {}))
    mine = service.split('-')[-1]

    # Every repo beside this one with a branch carrying a subtask's key is read for it, named in Where or not (the
    # maintainer, 2026-10-07: API-3853's open PRs in architecture and platform hid behind a 100% bar)
    elsewhere = found_in(root, subs_keys, facts)
    jobs = []
    for k in subs_keys:
        r = by_key.get(k, {})
        title = plain(re.sub(r'^\[[^\]]+\]\s*', '', r.get('title') or xmls.get(k, {}).get('summary', '')))
        # One row per repo the Where cell names, home first ("trading, platform"); a later name that is no repo is a
        # word of the note, not a repo
        parts = []
        for i, name in enumerate(where_repos(r.get('where', '')) or ['']):
            other = name.lower()
            other = '' if other in ('', mine, service) else other
            repo = root
            if other:
                repo = people.get(other) or sibling_repo(root, other, facts)
                repo = repo if isinstance(facts, FakeFacts) or (repo and os.path.isdir(repo)) else None
                if i and not repo:
                    continue
            if all(repo != q[1] for q in parts):
                parts.append((other or mine, repo, other))
        for repo in elsewhere.get(k, []):
            alias = repo_alias(service, os.path.basename(repo))
            if all(repo != q[1] for q in parts):
                parts.append((alias, repo, alias))
        blocks = (work or {}).get('todo_blocks', {}).get(k, [])
        names = [q[0] for q in parts]
        here = next((i for i, q in enumerate(parts) if q[1] == root), 0)     # the row the checked-out branch is on
        for i, (name, repo, other) in enumerate(parts):
            part = None
            todo = None
            if len(parts) > 1:
                part = {'id': k if i == 0 else k + '@' + name, 'name': name, 'home': i == 0}
                # the row's own Todo block names its repo ("### KEY (platform), …"); the home row also takes one that
                # names no repo of this subtask
                says = lambda b, n: re.search(r'(?<![\w-])' + re.escape(n) + r'(?![\w-])', b['heading'], re.I)
                todo = next((b for b in blocks if says(b, name)), None) or \
                    (next((b for b in blocks if not any(says(b, n) for n in names)), {}) if i == 0 else {})
            jobs.append((k, title, other, repo, k == current_key and i == here,
                         (k == current_key and i == here) or k in in_progress, todo, part))

    with ThreadPoolExecutor(max_workers=3) as pool:
        subs = list(pool.map(lambda j: subtask(j[0], j[1], j[2], j[3], work, facts, folder, j[4], j[5], work_text, head,
                                               j[6], j[7]), jobs))

    plan = planning(folder, story_key, work_text, work, any(s['steps'][0]['state'] == 'done' for s in subs))
    total = len(subs) * len(STEPS)
    done = sum(s['done'] for s in subs)
    nowc = sum(s['now'] for s in subs)
    legend = []
    for group, tone in (('needs you', 'red'), ('running', 'blue'), ('waiting', 'amber'), ('blocked', 'amber'),
                        ('approved', 'green'), ('merged', 'green'), ('to do', 'dim')):
        n = sum(1 for s in subs if s['group'] == group)
        if n:
            legend.append({'label': group, 'count': n, 'tone': tone})
    segments = []
    for tone in ('green', 'blue', 'red', 'amber'):
        n = sum(s['done'] for s in subs if s['tone'] == tone)
        if n:
            segments.append({'tone': tone, 'steps': n})

    cur = next((s for s in subs if s['current']), None) or next((s for s in subs if s['active']), None)
    next_line = ''
    if not plan['done']:
        step = next(s for s in plan['steps'] if s['state'] != 'done')
        next_line = 'planning: ' + step['name']
    elif cur:
        next_line = cur['next'] and (cur['next'] + ('' if cur['key'] in cur['next'] else ' (' + cur['key'] + ')'))
        if not cur['next']:
            later = next((s for s in subs if s['group'] not in ('merged',) and s is not cur), None)
            next_line = later['key'] + ': ' + later['next'] if later and later['next'] else ''
    waits = '; '.join(s['key'] + ' waits ' + s['waits'] for s in subs if s['waits'])
    # Every open PR of the story that needs you (required CI failed, changes asked, comments), and the approved ones
    open_prs = [dict(p, key=s['key']) for s in subs for p in s['prs'] if p['state'] == 'OPEN']
    attention = sorted((p for p in open_prs if p['tone'] == 'red'), key=lambda p: (severity(p['status']), p['number']))
    approved = [p for p in open_prs if p['status'] == 'approved']
    pick = lambda p: {'number': p['number'], 'url': p['url'], 'status': p['status'], 'key': p['key']}

    joined_all = joined_channels(joined, regs, root, facts)
    story_repos = {service} | {os.path.basename(s['repo']) for s in subs if s['repo']}
    sessions_all, me_session = list_sessions(facts, state, story_repos)
    newest = max(chans, key=lambda c: (c['last'] or {}).get('day', '') + (c['last'] or {}).get('time', ''), default=None)
    stories, no_story = story_list(tickets, service, head, story_key, facts.local(root), sessions_all)
    status = ' · '.join([story_key, f'{done}/{total}'] + [
        short(s['key']) + (' ' + s['part'] if s['id'] != s['key'] else '') + ' ' + s['brief']
        for s in subs if s['group'] not in ('merged', 'to do')])
    return {
        'ok': True, 'now': now, 'service': service, 'branch': head, 'pinned': pinned,
        'story': {'key': story_key, 'code': (work or {}).get('code') or (re.match(r'([A-Z]+-\d+):', sx.get('summary', '')) or [None, ''])[1],
                  'title': (work or {}).get('title') or plain(re.sub(r'^[A-Z]+-\d+:\s*', '', sx.get('summary', ''))),
                  'kind': (work or {}).get('kind') or sx.get('type', '').lower(), 'folder': folder,
                  'work': work_path if work else ''},
        'planning': plan,
        'subtasks': subs,
        'bar': {'done': done, 'now': nowc, 'total': total, 'segments': segments},
        'legend': legend,
        'acceptance': acceptance_from_table(work['acceptance'], subs, facts) if work and work.get('acceptance')
        else acceptance(subs, (work or {}).get('ac_total', 0), (work or {}).get('covers')),
        'stack': stack(subs, facts),
        'next': next_line, 'waits': waits,
        'attention': [pick(p) for p in attention], 'approved': [pick(p) for p in approved],
        'channels': [{'name': c['name'], 'sides': c['sides'], 'file': c['file'],
                      'last': (c['last'] or {}).get('time', ''), 'unanswered': c['unanswered']} for c in chans],
        # Only channels still joined: one this session left, or that was closed (its file is deleted on close), is
        # counted, not listed
        'joined': [c for c in joined_all if c['state'] == 'open'],
        'sessions': sessions_all, 'me': me_session,
        'stories': stories, 'no_story': no_story,
        'jira': jira_card(facts, story_key, list(subs_keys), jira_seen or {}, xml_updated(folder, story_key))
        if jira_seen is not None else None,         # None: the board reads Jira apart (--jira), on its own timer
        'slack': slack_links(folder),
        'joined_ended': sum(1 for c in joined_all if c['state'] != 'open'),
        'buttons': {'work': work_path if work else '', 'channel': newest['file'] if newest else ''},
        'status': status,
    }


def xml_updated(folder, key):
    """The <updated> of a ticket's Jira export in the story folder: when it was last synced."""
    try:
        with open(os.path.join(folder, key + '.xml'), encoding='utf-8', errors='replace') as f:
            text = f.read()
    except OSError:
        return ''
    m = re.search(r'<item>.*?<updated>(.*?)</updated>', text, re.S)
    if not m:
        return ''
    try:
        import email.utils
        return email.utils.parsedate_to_datetime(m.group(1).strip()).strftime('%Y-%m-%dT%H:%M:%S%z')
    except (TypeError, ValueError):
        return ''


def jira_only(cwd, key, tickets, facts, seen):
    """Only the Jira card, for the board's own 2-minute Jira read: a cold Jira (about 15 s) never holds up the board."""
    at = locate(cwd, key, tickets, facts)
    if not at['ok']:
        return {'ok': False, 'why': at.get('why', '')}
    card = jira_card(facts, at['story_key'], list(at['subs_keys']), seen or {}, xml_updated(at['folder'], at['story_key']))
    return dict(card, story=at['story_key'])


def probe(cwd, tickets, facts):
    root = facts.root(cwd)
    if not root:
        return {'service': None, 'key': None}
    service = os.path.basename(root)
    if not os.path.isdir(os.path.join(tickets, service)):
        return {'service': None, 'key': None}
    head = facts.head(root)
    keys = KEY.findall(head) + [k for b in facts.local(root) for k in KEY.findall(b)]
    for k in keys:
        if story_folder(tickets, k):
            return {'service': service, 'key': k if k in KEY.findall(head) else None, 'branch': head}
    return {'service': service, 'key': None, 'branch': head}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('--json', action='store_true')
    p.add_argument('--probe', action='store_true')
    p.add_argument('--cwd', default=os.getcwd())
    p.add_argument('--key', default='')
    p.add_argument('--tickets', default='')
    p.add_argument('--facts', default='')
    p.add_argument('--now', default='')
    p.add_argument('--fresh', action='store_true', help='ask gh again, not the cache')
    p.add_argument('--joined', default='[]', help='the channels this session joined: JSON [{file|name, alias?}]')
    p.add_argument('--state-dir', default=None, help="pr-watch's state folder (its channels registry)")
    p.add_argument('--jira-seen', default=None, help='the board\'s own seen record: JSON {key: Jira updated}')
    p.add_argument('--jira', action='store_true', help='only the Jira card (the board reads it on its own timer)')
    a = p.parse_args(argv)
    facts = FakeFacts(a.facts) if a.facts else Facts(a.fresh)
    tickets = os.path.abspath(a.tickets) if a.tickets else tickets_dir()
    if a.probe:
        out = probe(a.cwd, tickets, facts)
    elif a.jira:
        out = jira_only(a.cwd, a.key.strip().upper(), tickets, facts, json.loads(a.jira_seen or '{}'))
    else:
        state = a.state_dir if a.state_dir is not None else config('state_dir')
        out = build(a.cwd, a.key.strip().upper(), tickets, facts, a.now or time.strftime('%H:%M'),
                    json.loads(a.joined or '[]'), registries(tickets, state), state,
                    json.loads(a.jira_seen) if a.jira_seen is not None else None)
    json.dump(out, sys.stdout, ensure_ascii=False, indent=1 if sys.stdout.isatty() else None)
    sys.stdout.write('\n')


if __name__ == '__main__':
    main()
