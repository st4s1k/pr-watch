#!/usr/bin/python3
"""ticketboard's reader: one ticket story as JSON, for the mod to draw. Read only, stdlib only.

  read.py --probe --cwd DIR                 is DIR a service repo with a tickets folder, and which story it is on
  read.py --json --cwd DIR [--key ABC-123]  the whole board

The story comes from --key, else the checked-out branch's ticket key, else the newest other local branch with one.
Its folder is where <KEY>.xml sits under the tickets folder (`open-channel/config.sh tickets_dir`), at any depth.
Steps per subtask follow the ticket-workflow skill (7 Branch, 8 Code, 9 Tests, 10 Verify, 11 Hand over, Merged)
and come from facts: the branch exists, WORK.md's boxes, a draft folder, the PR and its CI. `gh` answers are cached
30 s in the temp folder (--fresh skips it); nothing else is written anywhere.

Tests: --tickets DIR replaces the tickets folder, --facts FILE answers git and gh from a JSON file, --now HH:MM.
"""
import argparse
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

    def checks(self, repo, number):
        return self._gh(['pr', 'checks', str(number), '--json', 'name,bucket,workflow'], repo) or []

    def runs(self, repo, branch):
        return self._gh(['run', 'list', '--branch', branch, '--limit', '10', '--json',
                         'databaseId,status,conclusion,workflowName,headSha,event'], repo) or []


class FakeFacts:
    """The same answers from a JSON file: {head, local, refs: {repo name: [...]}, prs, checks, runs}."""

    def __init__(self, path):
        with open(path) as f:
            self.f = json.load(f)

    def root(self, cwd):
        return cwd

    def head(self, repo):
        return self.f.get('head', '') if os.path.basename(repo) == self.f.get('repo') else ''

    def branches(self, repo):
        return self.f.get('refs', {}).get(os.path.basename(repo), [])

    def local(self, repo):
        return self.f.get('local', [])

    def prs_for(self, repo, branch):
        return [dict(p, headRefName=b) for b, p in self.f.get('prs', {}).items()
                if b == branch or b.startswith(branch + '-')]

    def checks(self, repo, number):
        return self.f.get('checks', {}).get(str(number), [])

    def runs(self, repo, branch):
        return self.f.get('runs', {}).get(branch, [])


# ---------- the tickets folder ----------

def tickets_dir():
    try:
        r = subprocess.run([CONFIG, 'tickets_dir'], capture_output=True, text=True, timeout=20)
        if r.returncode == 0 and r.stdout.strip():
            return r.stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        pass
    return os.path.expanduser('~/Workspace/tickets')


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


def table(lines):
    """The first markdown table whose header names a Subtask column: [{column: cell}]."""
    rows, header = [], None
    for line in lines:
        if not line.startswith('|'):
            if header and rows:
                break
            continue
        cells = [c.strip() for c in line.strip().strip('|').split('|')]
        if header is None:
            if cells and cells[0].lower().startswith('subtask'):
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
    if bname and not re.search(r'\bnone\b', bname, re.I):
        first = next((b['full'] for b in bullets(blines)), '')
        work['blocker'] = {'keys': sorted(set(KEY.findall(bname + ' ' + '\n'.join(blines)))),
                           'why': plain(re.sub(r'^blockers?:?\s*', '', bname, flags=re.I) or first)}
    _, olines = section(secs, 'build order')
    work['order'] = []
    for line in olines:
        k = re.match(r'^\d+\.\s+\**([A-Z][A-Z0-9]+-\d+)', line)
        if k:
            work['order'].append(k.group(1))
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
    for name, lines in subsections(tlines):
        k = KEY.search(name)
        if not k:
            continue
        base = re.search(r'from\s+`?([\w/.-]+)`?', name)
        work['todo'][k.group(1)] = {
            'heading': name, 'items': [b for b in bullets(lines) if b['box'] is not None],
            'notes': [b['full'] for b in bullets(lines) if b['box'] is None],
            'base': base.group(1) if base else '', 'text': '\n'.join(lines),
        }
    acs = set(int(n) for n in re.findall(r'\bAC (\d+)\b', text))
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
    """Checks on the PR plus workflow runs started by hand on its head: counts and the run id."""
    passed = running = failed = 0
    for c in checks:
        b = c.get('bucket')
        passed += b in ('pass', 'skipping')
        running += b == 'pending'
        failed += b == 'fail'             # 'cancel' is a check a newer push replaced, not a failure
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
    if not (passed or running or failed):
        return None
    state = 'failed' if failed else 'running' if running else 'passed'
    words = ', '.join(w for w in [f'{passed} passed' if passed else '', f'{running} running' if running else '',
                                  f'{failed} failed' if failed else ''] if w)
    return {'state': state, 'text': (f'CI {run_id}: ' if run_id else 'CI: ') + words}


def first_clause(s):
    """The text up to its first "; " or ". ". Not at an arrow: "0.1.58 → 0.1.60" is one fact."""
    return re.split(r';\s|\.\s', plain(s))[0]


def waits_for(todo, story_text):
    """What a subtask waits on, from its own Todo block: a PR to merge, a version to be released."""
    text = (todo or {}).get('text', '')
    pr = re.search(r'only after (#\d+) merges', text)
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


def subtask(key, title, where, repo, work, facts, folder, current, active, story_text, head=''):
    todo = work['todo'].get(key, {}) if work else {}
    items = [i for i in todo.get('items', []) if not re.match(r'^AC \d', i['text'])]
    acs = [i for i in todo.get('items', []) if re.match(r'^AC \d', i['text'])]
    notes = (work or {}).get('progress', {}).get(key, '') + '\n' + todo.get('text', '')
    branch = 'feature/' + key
    names = facts.branches(repo) if repo else []
    has_branch = branch in names
    # Every PR of the subtask: its own branch's, then the follow-ups on feature/<KEY>-<suffix> (ticket-workflow step 7),
    # open or merged; a closed one that never merged is left out. The row takes the worst CI among the open follow-ups.
    found = sorted((p for p in (facts.prs_for(repo, branch) if repo else []) if p.get('state') in ('OPEN', 'MERGED')),
                   key=lambda p: p['number'])
    mains = [p for p in found if p.get('headRefName') == branch]
    pr = max(mains, key=lambda p: (p.get('state') == 'OPEN', p['number'])) if mains else None
    merged = bool(pr and pr.get('state') == 'MERGED')
    has_pr = bool(pr)
    others = [p for p in found if p is not pr]
    follows = [dict(p, branch=p['headRefName'], ci=ci_summary(facts.checks(repo, p['number']),
                                                            facts.runs(repo, p['headRefName']), p))
               for p in others if p.get('state') == 'OPEN']
    rank = lambda f: {'failed': 0, 'running': 1}.get((f['ci'] or {}).get('state'), 2)
    worst = min(follows, key=rank) if follows else None
    follow = next((f for f in follows if f['branch'] == head), None) or worst
    nums = ', '.join('#%d' % f['number'] for f in follows)
    live = follow or (pr if pr and pr.get('state') == 'OPEN' else None)
    if follows:
        ci = worst['ci']
    else:
        ci = ci_summary(facts.checks(repo, live['number']), facts.runs(repo, branch), live) if live else None
    cis = {f['number']: f['ci'] for f in follows}
    if pr and pr.get('state') == 'OPEN':
        cis[pr['number']] = ci
    listed = ([pr] if pr else []) + others
    pr_list = [{'number': p['number'], 'url': p.get('url', ''), 'state': p.get('state'),
                'title': plain(re.sub(r'^\[[A-Z]+-\d+\]\s*', '', p.get('title', ''))),
                'follow': p is not pr, 'ci': (cis.get(p['number']) or {}).get('text', ''),
                'branch': p.get('headRefName', ''), 'base': p.get('baseRefName', '')} for p in listed]
    active = active and (not merged or bool(follow))
    drafted = os.path.isdir(os.path.join(folder, 'draft-' + key)) or \
        bool(re.search(r'^\**Drafted', todo.get('text', ''), re.M))
    base = (pr or {}).get('baseRefName') or todo.get('base', '')
    waits = waits_for(todo, story_text)
    blocked = bool(work and work.get('blocker') and key in work['blocker']['keys'])

    by = {k: [i for i in items if kind(i['full']) == k] for k in ('code', 'tests', 'verify', 'hand')}
    ticked = lambda xs: bool(xs) and all(i['box'] for i in xs)
    st = {}
    st['Branch'] = 'done' if has_branch or has_pr else 'todo'
    st['Code'] = 'done' if has_pr or drafted or ticked(by['code']) else 'todo'
    st['Tests'] = 'done' if has_pr or drafted or ticked(by['tests']) or \
        (not by['tests'] and st['Code'] == 'done' and st['Branch'] == 'done') else 'todo'
    st['Verify'] = 'done' if has_pr or ticked(by['verify']) else 'todo'
    if has_pr:
        st['Hand over'] = 'failed' if ci and ci['state'] == 'failed' else \
            'now' if ci and ci['state'] == 'running' and not merged else 'done'
    else:
        st['Hand over'] = 'todo'
    st['Merged'] = 'done' if merged else 'todo'
    if merged:
        st = {k: 'done' for k in STEPS}
    if merged and follow and ci and ci['state'] in ('running', 'failed'):
        st['Hand over'] = 'now' if ci['state'] == 'running' else 'failed'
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
        'Hand over': ('follow-ups ' + '; '.join('#%d %s' % (f['number'], f['ci']['text'] if f['ci'] else 'no CI')
                                                for f in follows)) if follows else
        (f'PR #{(live or pr)["number"]} into {(live or pr).get("baseRefName", "")}' + (' · ' + ci['text'] if ci else ''))
        if has_pr else '',
        'Merged': (f'#{pr["number"]} merged ' + (pr.get('mergedAt') or '')[:10] +
                   ((', follow-ups ' if len(follows) > 1 else ', follow-up ') + nums + ' open' if follows else '')) if merged else
        ('after ' + stack_pr(work, base) + ' merges' if base and base != 'main' and stack_pr(work, base) else
         'after ' + base + ' merges' if base and base != 'main' else ''),
    }
    steps = [{'name': k, 'state': st[k],
              'fact': facts_[k] if st[k] != 'todo' or k in ('Branch', 'Merged') else ''} for k in STEPS]

    waits_on = waits['pr'] or waits['version']
    prs = 'PR ' + (nums or '#%d' % live['number']) if live else ''
    if live and ci and ci['state'] == 'failed':
        group, tone, words, brief = 'failed', 'red', 'CI failed · ' + prs, 'CI failed'
    elif live and ci and ci['state'] == 'running':
        group, tone, words, brief = 'running', 'blue', 'CI running · ' + prs, 'CI running'
    elif live:
        group, tone, words, brief = 'waiting', 'amber', 'waits merge · ' + prs, 'waits merge'
    elif merged:
        group, tone, words, brief = 'merged', 'green', 'merged · PR #%d' % pr['number'], 'merged'
    elif blocked:
        group, tone, words, brief = 'blocked', 'amber', 'blocked · ' + work['blocker']['why'], 'blocked'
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

    if live and ci and ci['state'] == 'failed':
        next_line = 'fix CI on PR #%d' % (worst or live)['number']
    elif live and ci and ci['state'] == 'running':
        next_line = 'CI on PR #%d finishes, then review' % (worst or live)['number']
    elif live:
        next_line = 'review and merge ' + prs
    elif merged:
        next_line = ''
    else:
        first = next((i for i in items + acs if not i['box']), None)
        next_line = first_clause(first['text']) if first else ''

    return {
        'key': key, 'title': title, 'where': where, 'repo': repo, 'current': current, 'active': active,
        'group': group, 'tone': tone, 'state': words, 'brief': brief, 'steps': steps,
        'done': sum(1 for s in steps if s['state'] == 'done'), 'now': sum(1 for s in steps if s['state'] == 'now'),
        'pr': {'number': (live or pr)['number'], 'url': (live or pr).get('url', ''), 'state': (live or pr).get('state')}
        if (live or pr) else None,
        'prs': pr_list, 'branch': branch, 'has_branch': has_branch, 'base': todo.get('base', ''),
        'drafted': drafted, 'waits': waits['text'] if waiting else '', 'next': next_line,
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
    """Branches stacked on other branches, read from the PRs' bases: chains from the default branch up, each a list
    of {branch, number, url, key, mine, title}. Only open PRs stack (a merged one has left the chain); a subtask branch
    with no PR yet joins on the base its WORK.md names. Chains that are the start of a longer one are dropped."""
    mine = {s['key']: s for s in subs}
    seen = {}

    def node(repo, branch, pr=None, base=''):
        if branch in seen:
            return seen[branch]
        if pr is None:
            open_ = [p for p in (facts.prs_for(repo, branch) if repo else [])
                     if p.get('headRefName') == branch and p.get('state') == 'OPEN']
            pr = open_[0] if open_ else None
        key = (KEY.findall(branch) or [''])[0]
        n = {'branch': branch, 'number': pr['number'] if pr else None, 'url': (pr or {}).get('url', ''),
             'key': key, 'mine': key in mine, 'title': mine[key]['title'] if key in mine else '',
             'base': (pr or {}).get('baseRefName') or (pr or {}).get('base') or base}
        seen[branch] = n
        return n

    chains = []
    for s in subs:
        starts = [p for p in s['prs'] if p['state'] == 'OPEN']
        if not starts and s['has_branch'] and s['base'] and s['base'] not in DEFAULT_BRANCHES:
            starts = [None]
        for p in starts:
            top = node(s['repo'], p['branch'] if p else s['branch'], p, '' if p else s['base'])
            path = [top]
            while path[0]['base'] and path[0]['base'] not in DEFAULT_BRANCHES and len(path) < 12:
                path.insert(0, node(s['repo'], path[0]['base']))
            if len(path) > 1:
                chains.append([path[0]['base'] or 'main'] + path)
    names = [[c[0]] + [n['branch'] for n in c[1:]] for c in chains]
    keep = [c for c, n in zip(chains, names) if not any(len(m) > len(n) and m[:len(n)] == n for m in names)]
    out, done = [], set()
    for c in keep:
        sig = tuple(n['branch'] for n in c[1:])
        if sig not in done:
            done.add(sig)
            out.append({'base': c[0], 'nodes': [{k: v for k, v in n.items() if k != 'base'} for n in c[1:]]})
    return out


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


def acceptance(subs, total):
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
    loose = [n for n in range(1, total + 1) if n not in listed]
    if loose:
        groups[('loose', 'in no todo item', '')] = loose
    order = {'met': 0, 'drafted': 1, 'open': 2, 'waits': 3, 'loose': 4}
    marks = {'met': ('✓', 'green'), 'drafted': ('◐', 'blue'), 'open': ('○', 'dim'), 'waits': ('○', 'amber'),
             'loose': ('·', 'dim')}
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

def sibling_repo(root, alias):
    """A repo beside this one named `alias`, or ending in `-alias` (a platform repo next to a service repo)."""
    parent = os.path.dirname(root)
    try:
        names = sorted(os.listdir(parent))
    except OSError:
        return None
    for n in names:
        if (n == alias or n.endswith('-' + alias)) and os.path.isdir(os.path.join(parent, n)):
            return os.path.join(parent, n)
    return None


def short(key):
    return key.split('-')[-1]


def build(cwd, key, tickets, facts, now, pin_head=None):
    root = facts.root(cwd)
    if not root:
        return {'ok': False, 'why': 'not a git repository: ' + cwd}
    service = os.path.basename(root)
    head = facts.head(root)
    # A pinned key holds until another branch with a story of its own is checked out
    if key and pin_head is not None and head != pin_head and any(story_folder(tickets, k) for k in KEY.findall(head)):
        key = ''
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
        return {'ok': False, 'service': service,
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
    chans = channels(folder)
    people = {}
    for c in chans:
        people.update(c['people'])

    rows = (work or {}).get('table') or [{'subtask': k, 'title': xmls.get(k, {}).get('summary', '')}
                                         for k in sx.get('subtasks', [])]
    order = (work or {}).get('order') or []
    subs_keys = [r.get('subtask', '') for r in rows]
    subs_keys = [k for k in order if k in subs_keys] + [k for k in subs_keys if k not in order]
    by_key = {r.get('subtask'): r for r in rows}
    current_key = next((k for k in KEY.findall(head)), '')
    in_progress = set((work or {}).get('progress', {}))
    mine = service.split('-')[-1]

    jobs = []
    for k in subs_keys:
        r = by_key.get(k, {})
        title = plain(re.sub(r'^\[[^\]]+\]\s*', '', r.get('title') or xmls.get(k, {}).get('summary', '')))
        where = r.get('where', '')
        alias = re.match(r'[\w.-]+', where)
        other = alias.group(0).lower() if alias else ''
        other = '' if other in ('', mine, service) else other
        repo = root
        if other:
            repo = people.get(other) or sibling_repo(root, other)
            repo = repo if isinstance(facts, FakeFacts) or (repo and os.path.isdir(repo)) else None
        jobs.append((k, title, other, repo, k == current_key, k == current_key or k in in_progress))

    with ThreadPoolExecutor(max_workers=3) as pool:
        subs = list(pool.map(lambda j: subtask(j[0], j[1], j[2], j[3], work, facts, folder, j[4], j[5], work_text, head),
                             jobs))

    plan = planning(folder, story_key, work_text, work, any(s['steps'][0]['state'] == 'done' for s in subs))
    total = len(subs) * len(STEPS)
    done = sum(s['done'] for s in subs)
    nowc = sum(s['now'] for s in subs)
    legend = []
    for group, tone in (('merged', 'green'), ('running', 'blue'), ('failed', 'red'), ('waiting', 'amber'),
                        ('blocked', 'amber'), ('to do', 'dim')):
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

    newest = max(chans, key=lambda c: (c['last'] or {}).get('day', '') + (c['last'] or {}).get('time', ''), default=None)
    status = ' · '.join([story_key, f'{done}/{total}'] + [
        short(s['key']) + ' ' + s['brief'] for s in subs if s['group'] not in ('merged', 'to do')])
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
        'acceptance': acceptance(subs, (work or {}).get('ac_total', 0)),
        'stack': stack(subs, facts),
        'next': next_line, 'waits': waits,
        'channels': [{'name': c['name'], 'sides': c['sides'], 'file': c['file'],
                      'last': (c['last'] or {}).get('time', ''), 'unanswered': c['unanswered']} for c in chans],
        'buttons': {'work': work_path if work else '', 'channel': newest['file'] if newest else ''},
        'status': status,
    }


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
    p.add_argument('--pin-head', default=None, help='the branch checked out when --key was pinned')
    p.add_argument('--tickets', default='')
    p.add_argument('--facts', default='')
    p.add_argument('--now', default='')
    p.add_argument('--fresh', action='store_true', help='ask gh again, not the cache')
    a = p.parse_args(argv)
    facts = FakeFacts(a.facts) if a.facts else Facts(a.fresh)
    tickets = os.path.abspath(a.tickets) if a.tickets else tickets_dir()
    if a.probe:
        out = probe(a.cwd, tickets, facts)
    else:
        out = build(a.cwd, a.key.strip().upper(), tickets, facts, a.now or time.strftime('%H:%M'), a.pin_head)
    json.dump(out, sys.stdout, ensure_ascii=False, indent=1 if sys.stdout.isatty() else None)
    sys.stdout.write('\n')


if __name__ == '__main__':
    main()
