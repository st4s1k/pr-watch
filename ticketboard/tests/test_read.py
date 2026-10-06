#!/usr/bin/python3
"""read.py on the ABC-100 fixture, git and gh answered from tests/fixture/facts.json.

  python3 tests/test_read.py            run the tests
  python3 tests/test_read.py --update   write tests/fixture/board.js again (the mod's tests draw it)
"""
import json
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
import read  # noqa: E402

TICKETS = os.path.join(HERE, 'fixture', 'tickets')
FACTS = os.path.join(HERE, 'fixture', 'facts.json')
BOARD = os.path.join(HERE, 'fixture', 'board.js')
HEAD = '// Written by tests/test_read.py --update: read.py --json on the ABC-100 fixture.\nexport default '
CWD = '/work/acme-invoices'


CHANNEL = os.path.join(TICKETS, 'acme-invoices', 'ABC-100', 'CHANNEL-INVOICES-PLATFORM.md')


def board(key='', facts=FACTS, tickets=TICKETS, joined=(), regs=(), jira_seen=None):
    return read.build(CWD, key, tickets, read.FakeFacts(facts), '12:52', list(joined), list(regs), '', jira_seen)


def portable(data):
    """The board with the fixture's absolute folder written as FIXTURE, so board.js is the same on any machine."""
    return json.loads(json.dumps(data, ensure_ascii=False).replace(HERE, 'FIXTURE'))


def facts_with(**changes):
    with open(FACTS) as f:
        facts = json.load(f)
    facts.update(changes)
    path = os.path.join(tempfile.mkdtemp(), 'facts.json')
    with open(path, 'w') as f:
        json.dump(facts, f)
    return path


class Story(unittest.TestCase):
    def setUp(self):
        self.b = board()
        self.subs = {s['key']: s for s in self.b['subtasks']}

    def steps(self, key):
        return [s['state'] for s in self.subs[key]['steps']]

    def test_the_story_comes_from_the_checked_out_branch(self):
        self.assertTrue(self.b['ok'])
        self.assertEqual(self.b['story']['key'], 'ABC-100')
        self.assertEqual(self.b['story']['code'], 'INV-7')
        self.assertEqual(self.b['branch'], 'feature/ABC-102')
        self.assertEqual(list(self.subs), ['ABC-101', 'ABC-102', 'ABC-103'])

    def test_planning_collapses_once_work_md_has_its_sections(self):
        self.assertTrue(self.b['planning']['done'])

    def test_a_delegated_subtask_is_read_in_its_own_repo(self):
        s = self.subs['ABC-101']
        self.assertEqual(s['repo'], '/work/acme-platform')
        self.assertEqual(self.steps('ABC-101'), ['done'] * 5 + ['todo'])
        self.assertEqual(s['state'], 'approved · PR #353')
        self.assertEqual(s['tone'], 'green')

    def test_an_open_pr_with_ci_running_is_handing_over(self):
        s = self.subs['ABC-102']
        self.assertEqual(self.steps('ABC-102'), ['done', 'done', 'done', 'done', 'now', 'todo'])
        self.assertEqual(s['steps'][4]['fact'], 'PR #152 into feature/ABC-99 · CI running')
        self.assertEqual(s['steps'][5]['fact'], 'after #150 merges')
        self.assertEqual(s['state'], 'CI running · PR #152')
        self.assertEqual(s['tone'], 'blue')

    def test_an_open_pr_with_ci_green_has_hand_over_done(self):
        b = board(facts=facts_with(runs={}))
        s = next(x for x in b['subtasks'] if x['key'] == 'ABC-102')
        self.assertEqual(s['steps'][4]['state'], 'done')
        self.assertEqual(s['state'], 'waits review · PR #152')
        # a check that is not required failed: noted, not a CI failure
        self.assertEqual(s['steps'][4]['fact'], 'PR #152 into feature/ABC-99 · CI passed')
        self.assertEqual((s['prs'][0]['ci'], s['prs'][0]['ci_optional']), ('CI: 1 passed · 1 optional failed', 1))

    def test_failed_ci_and_a_merged_pr(self):
        failed = {'feature/ABC-102': [{'databaseId': 1, 'status': 'completed', 'conclusion': 'failure',
                                        'workflowName': 'ci-deploy', 'headSha': '637f1c83',
                                        'event': 'workflow_dispatch'}]}
        s = next(x for x in board(facts=facts_with(runs=failed))['subtasks'] if x['key'] == 'ABC-102')
        self.assertEqual(s['steps'][4]['state'], 'failed')
        self.assertEqual((s['state'], s['tone']), ('CI failed · PR #152', 'red'))
        with open(FACTS) as f:
            prs = json.load(f)['prs']
        prs['feature/ABC-101'] = dict(prs['feature/ABC-101'], state='MERGED', mergedAt='2026-10-05T14:00:00Z')
        s = next(x for x in board(facts=facts_with(prs=prs))['subtasks'] if x['key'] == 'ABC-101')
        self.assertEqual(s['done'], 6)
        self.assertEqual(s['state'], 'merged · PR #353')

    def test_checks_a_newer_push_cancelled_are_not_a_failure(self):
        checks = {'152': [{'name': 'build', 'bucket': 'cancel'}, {'name': 'build', 'bucket': 'pending'}]}
        s = next(x for x in board(facts=facts_with(checks=checks, runs={}))['subtasks'] if x['key'] == 'ABC-102')
        self.assertEqual(s['state'], 'CI running · PR #152')

    def test_comments_changes_and_approvals(self):
        def sub_with(**reviews):
            b = board(facts=facts_with(runs={}, reviews=dict({'353': {'decision': 'APPROVED', 'approvals': 1}}, **reviews)))
            return b, next(x for x in b['subtasks'] if x['key'] == 'ABC-102')
        b, s = sub_with(**{'152': {'comments': 2, 'threads': 3}})
        self.assertEqual((s['state'], s['tone'], s['group']), ('2 comments · PR #152', 'red', 'needs you'))
        self.assertEqual(s['next'], 'answer 2 comments on PR #152')
        self.assertEqual(b['attention'], [{'number': 152, 'url': 'https://github.example/acme/acme-invoices/pull/152',
                                           'status': '2 comments', 'key': 'ABC-102'}])
        self.assertEqual([p['number'] for p in b['approved']], [353])
        b, s = sub_with(**{'152': {'changes': 1, 'comments': 2}})
        self.assertEqual((s['state'], s['next']), ('changes asked · PR #152', 'address the requested changes on PR #152'))
        b, s = sub_with(**{'152': {'decision': 'APPROVED', 'approvals': 2}})
        self.assertEqual((s['state'], s['tone'], s['next']), ('approved · PR #152', 'green', 'merge PR #152'))

    def test_a_required_check_that_failed_is_a_ci_failure(self):
        checks = {'152': [{'name': 'test', 'bucket': 'fail', 'required': True}, {'name': 'scan', 'bucket': 'pass'}]}
        s = next(x for x in board(facts=facts_with(checks=checks, runs={}))['subtasks'] if x['key'] == 'ABC-102')
        self.assertEqual((s['state'], s['next']), ('CI failed · PR #152', 'fix CI on PR #152 (test)'))

    def test_graphql_answer_to_facts(self):
        raw = {'data': {'repository': {'pullRequest': {
            'author': {'login': 'dev-one'}, 'reviewDecision': 'CHANGES_REQUESTED',
            'latestOpinionatedReviews': {'nodes': [{'state': 'APPROVED', 'author': {'login': 'rev-a'}},
                                                   {'state': 'CHANGES_REQUESTED', 'author': {'login': 'rev-b'}}]},
            'reviewThreads': {'nodes': [
                {'isResolved': False, 'comments': {'nodes': [{'author': {'login': 'rev-b'}}]}},
                {'isResolved': False, 'comments': {'nodes': [{'author': {'login': 'dev-one'}}]}},
                {'isResolved': True, 'comments': {'nodes': [{'author': {'login': 'rev-a'}}]}}]},
            'commits': {'nodes': [{'commit': {'statusCheckRollup': {'contexts': {'nodes': [
                {'__typename': 'CheckRun', 'name': 'test', 'status': 'COMPLETED', 'conclusion': 'FAILURE', 'isRequired': True},
                {'__typename': 'CheckRun', 'name': 'scan', 'status': 'IN_PROGRESS', 'conclusion': None, 'isRequired': False},
                {'__typename': 'CheckRun', 'name': 'old', 'status': 'COMPLETED', 'conclusion': 'CANCELLED', 'isRequired': False},
                {'__typename': 'StatusContext', 'context': 'stale-main', 'state': 'SUCCESS', 'isRequired': True}]}}}}]},
        }}}}
        info = read.pr_info(raw)
        self.assertEqual(info['checks'], [{'name': 'test', 'bucket': 'fail', 'required': True},
                                          {'name': 'scan', 'bucket': 'pending', 'required': False},
                                          {'name': 'old', 'bucket': 'cancel', 'required': False},
                                          {'name': 'stale-main', 'bucket': 'pass', 'required': True}])
        self.assertEqual({k: info[k] for k in ('decision', 'approvals', 'changes', 'threads', 'comments')},
                         {'decision': 'CHANGES_REQUESTED', 'approvals': 1, 'changes': 1, 'threads': 2, 'comments': 1})
        self.assertEqual(read.pr_info({'errors': ['no']}), read.NO_REVIEW)

    def test_a_drafted_subtask_without_a_branch_waits(self):
        s = self.subs['ABC-103']
        self.assertEqual(self.steps('ABC-103'), ['todo', 'done', 'done', 'todo', 'todo', 'todo'])
        self.assertEqual(s['steps'][0]['fact'], 'not cut yet, draft in draft-ABC-103/')
        self.assertEqual(s['state'], 'drafted · waits #353')
        self.assertEqual(s['waits'], '#353 merge, then 0.1.60 release')
        self.assertEqual(s['tone'], 'amber')

    def test_active_is_the_checked_out_branch_and_in_progress(self):
        self.assertEqual([k for k, s in self.subs.items() if s['active']], ['ABC-101', 'ABC-102'])
        self.assertEqual([k for k, s in self.subs.items() if s['current']], ['ABC-102'])

    def test_blocked_only_when_the_blocker_section_names_it(self):
        self.assertFalse(any(s['group'] == 'blocked' for s in self.b['subtasks']))
        folder = copy_story()
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read().replace('## Blocker: none for the code', '## Blocker: ABC-103 needs the 0.1.60 release')
        with open(work, 'w') as f:
            f.write(text)
        s = next(x for x in board(tickets=folder)['subtasks'] if x['key'] == 'ABC-103')
        self.assertEqual(s['group'], 'blocked')
        self.assertEqual(s['state'], 'blocked · ABC-103 needs the 0.1.60 release')

    def test_acceptance_is_grouped_by_state(self):
        a = self.b['acceptance']
        self.assertEqual((a['met'], a['total']), (0, 6))
        self.assertEqual([(g['mark'], g['acs'], g['what'], g['need']) for g in a['groups']], [
            ('◐', 'AC 2–6', 'tests drafted in ABC-103', ''),
            ('○', 'AC 1', 'InvoiceIssued schema declares optional integer', 'needs 0.1.60'),
        ])

    def test_bar_legend_next_waits_status(self):
        self.assertEqual(self.b['bar'], {'done': 11, 'now': 1, 'total': 18,
                                         'segments': [{'tone': 'green', 'steps': 5}, {'tone': 'blue', 'steps': 4}, {'tone': 'amber', 'steps': 2}]})
        self.assertEqual([(l['label'], l['count']) for l in self.b['legend']], [('running', 1), ('waiting', 1), ('approved', 1)])
        self.assertEqual(self.b['next'], 'CI on PR #152 finishes, then review (ABC-102)')
        self.assertEqual(self.b['waits'], 'ABC-103 waits #353 merge, then 0.1.60 release')
        self.assertEqual(self.b['status'], 'ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits #353')

    def test_channel_sides_last_message_and_nothing_unanswered(self):
        c = self.b['channels'][0]
        self.assertEqual((c['name'], c['sides'], c['last'], c['unanswered']),
                         ('abc-101-schema', 'invoices ⇄ platform', '12:21', []))

    def test_buttons(self):
        bt = self.b['buttons']
        self.assertTrue(bt['work'].endswith('ABC-100/WORK.md'))
        self.assertTrue(bt['channel'].endswith('CHANNEL-INVOICES-PLATFORM.md'))

    def test_each_subtask_lists_its_prs(self):
        self.assertEqual([(p['number'], p['state'], p['follow']) for p in self.subs['ABC-102']['prs']], [(152, 'OPEN', False)])
        self.assertEqual(self.subs['ABC-102']['prs'][0]['title'], 'Publish revision from invoices.revision')
        self.assertEqual(self.subs['ABC-103']['prs'], [])

    def test_every_open_branch_from_its_repo_s_default_branch_up(self):
        chains = [(c['repo'], c['base'], [(n['number'], n['key'], n['mine']) for n in c['nodes']]) for c in self.b['stack']]
        self.assertEqual(chains, [
            ('acme-platform', 'main', [(353, 'ABC-101', True)]),                       # on main alone: a chain of one
            ('acme-invoices', 'main', [(149, 'ABC-98', False), (150, 'ABC-99', False), (152, 'ABC-102', True)]),
        ])

    def test_two_stacks_in_one_repo_and_the_default_branch_s_real_name(self):
        with open(FACTS) as f:
            facts = json.load(f)
        facts['prs']['feature/ABC-103'] = {'number': 153, 'state': 'OPEN', 'baseRefName': 'develop', 'headRefOid': 'x',
                                           'title': '[ABC-103] Tests', 'url': 'https://github.example/acme/acme-invoices/pull/153'}
        facts['prs']['feature/ABC-98']['baseRefName'] = 'develop'
        facts['default_branch'] = {'acme-invoices': 'develop'}
        chains = board(facts=facts_with(**facts))['stack']
        mine = [c for c in chains if c['repo'] == 'acme-invoices']
        self.assertEqual([(c['base'], [n['number'] for n in c['nodes']]) for c in mine],
                         [('develop', [149, 150, 152]), ('develop', [153])])

    def test_board_json_is_current(self):
        with open(BOARD) as f:
            self.assertEqual(json.loads(f.read()[len(HEAD):]), portable(board(joined=[{'file': CHANNEL}], jira_seen={})),
                             'run: python3 tests/test_read.py --update')


NEW_TICKET = facts_with(head='main', local=['main'], refs={'acme-invoices': ['main']}, prs={}, runs={})


def copy_story():
    folder = tempfile.mkdtemp()
    shutil.copytree(TICKETS, folder, dirs_exist_ok=True)
    return folder


class Finding(unittest.TestCase):
    def test_probe_a_service_repo_and_anything_else(self):
        facts = read.FakeFacts(FACTS)
        self.assertEqual(read.probe(CWD, TICKETS, facts),
                         {'service': 'acme-invoices', 'key': 'ABC-102', 'branch': 'feature/ABC-102'})
        self.assertEqual(read.probe('/work/tools', TICKETS, facts), {'service': None, 'key': None})

    def test_a_key_finds_its_story_from_a_subtask_or_the_story(self):
        self.assertEqual(board('ABC-103')['story']['key'], 'ABC-100')
        self.assertEqual(board('ABC-100')['story']['key'], 'ABC-100')
        self.assertFalse(board('ABC-999')['ok'])

    def test_on_main_the_newest_branch_with_a_story_is_used(self):
        b = board(facts=facts_with(head='main'))
        self.assertEqual(b['story']['key'], 'ABC-100')
        self.assertFalse(any(s['current'] for s in b['subtasks']))

    def test_a_pick_holds_whatever_branch_the_folder_is_on(self):
        # two sessions share one folder: the other one's checkout must not undo this one's pick
        for head in ('feature/ABC-102', 'feature/ABC-111', 'main'):
            b = board('ABC-110', facts=facts_with(head=head))
            self.assertEqual((b['story']['key'], b['pinned']), ('ABC-110', True))

    def test_nested_folders_are_found(self):
        folder = tempfile.mkdtemp()
        shutil.copytree(os.path.join(TICKETS, 'acme-invoices', 'ABC-100'),
                        os.path.join(folder, 'acme-invoices', 'ABC-90', 'ABC-100'))
        self.assertEqual(board('ABC-102', tickets=folder)['story']['key'], 'ABC-100')

    def test_before_work_md_the_board_shows_planning(self):
        folder = copy_story()
        story = os.path.join(folder, 'acme-invoices', 'ABC-100')
        for f in ('WORK.md', 'BRIEFING.md', 'CHANNEL-INVOICES-PLATFORM.md'):
            os.remove(os.path.join(story, f))
        b = board('ABC-100', tickets=folder, facts=NEW_TICKET)
        self.assertTrue(b['ok'])
        self.assertFalse(b['planning']['done'])
        self.assertEqual([s['state'] for s in b['planning']['steps']], ['done'] + ['todo'] * 5)
        self.assertEqual(b['story']['title'], 'InvoiceIssued Reports the Revision It Reflects')
        self.assertEqual([s['title'] for s in b['subtasks']], [
            'Schema dry-run and optional revision in InvoiceIssued',
            'Publish revision from invoices.revision',
            'Tests: revision reporting and non-ordering'])
        self.assertEqual(b['next'], 'planning: Brief')


class Joined(unittest.TestCase):
    """The channels this session joined: by file or by registry name, its side, what is new for it."""

    def chat(self, lines):
        path = os.path.join(tempfile.mkdtemp(), 'CHANNEL-A-B.md')
        with open(path, 'w') as f:
            f.write('# Chat log `a-b`: a ⇄ b · ABC-1 · test\n\n> - **a**: `/work/acme-invoices`\n> - **b**: `/work/other`\n\n'
                    + '\n\n'.join(lines) + '\n')
        return path

    def test_the_story_channel_by_file_as_this_repo_s_side(self):
        j = board(joined=[{'file': CHANNEL}])['joined']
        self.assertEqual([(c['name'], c['sides'], c['me'], c['last'], c['new'], c['state']) for c in j],
                         [('abc-101-schema', 'invoices ⇄ platform', 'invoices', '12:21', [], 'open')])

    def test_a_name_is_found_in_the_registry(self):
        state = tempfile.mkdtemp()
        os.makedirs(os.path.join(state, 'channels'))
        with open(os.path.join(state, 'channels', 'REGISTRY.md'), 'w') as f:
            f.write('| name | file |\n|---|---|\n| abc-101-schema | %s |\n' % CHANNEL)
        regs = read.registries(TICKETS, state)
        j = board(joined=[{'name': 'abc-101-schema'}, {'name': 'not-there'}], regs=regs)['joined']
        self.assertEqual([c['file'] for c in j], [CHANNEL])

    def test_new_messages_since_this_side_last_wrote(self):
        path = self.chat(['### [2026-10-05 10:00] b → a: first', '### [2026-10-05 10:05] a → b: answer',
                          '### [2026-10-05 10:10] b → a: second', '### [2026-10-05 10:11] b → all: third',
                          '### [2026-10-05 10:12] b → a: ack'])
        c = board(joined=[{'file': path}])['joined'][0]
        self.assertEqual((c['me'], [(n['from'], n['time'], n['what']) for n in c['new']], c['state']),
                         ('a', [('b', '10:10', 'second'), ('b', '10:11', 'third')], 'open'))
        self.assertEqual(board(joined=[{'file': path, 'alias': 'b'}])['joined'][0]['me'], 'b')

    def test_watching_is_this_session_s_live_watch(self):
        self.assertFalse(board(joined=[{'file': CHANNEL}])['joined'][0]['watching'])
        c = board(joined=[{'file': CHANNEL}], facts=facts_with(watching=['CHANNEL-INVOICES-PLATFORM.md']))['joined'][0]
        self.assertTrue(c['watching'])

    def test_left_closed_and_gone(self):
        left = self.chat(['### [2026-10-05 10:00] a → all: leave'])
        closed = self.chat(['### [2026-10-05 10:00] b → all: close'])
        regs = [{'file': left}, {'file': closed}, {'file': '/nowhere/CHANNEL-X.md'}]
        self.assertEqual([c['state'] for c in read.joined_channels(regs, [], CWD)], ['left', 'closed', 'gone'])
        b = board(joined=regs + [{'file': CHANNEL}])
        self.assertEqual(([c['name'] for c in b['joined']], b['joined_ended']), (['abc-101-schema'], 3))


class Sessions(unittest.TestCase):
    """The other Claude sessions on this Mac, from Claude Code's session files."""

    def test_live_interactive_sessions_this_story_s_repos_first(self):
        b = board()
        self.assertEqual(b['me'], {'name': 'ABC-100', 'sessionId': 's-own'})
        self.assertEqual([(x['name'], x['repo'], x['branch'], x['status'], x['for_s'], x['story']) for x in b['sessions']],
                         [('ABC-103 tests', 'acme-invoices', 'feature/ABC-103', 'busy', 5, True),
                          ('platform-chat', 'acme-platform', 'feature/ABC-101', 'idle', 300, True),
                          ('tools', 'tools', 'main', 'busy', 10, False)])
        self.assertEqual(b['sessions'][1]['sessionId'], 's-platform')

    def test_a_resumed_session_s_old_file_is_not_another_session(self):
        names = [x['name'] for x in board()['sessions']]
        self.assertNotIn('ABC-100', names)            # this session, under its old pid (107)
        self.assertEqual(names.count('tools'), 1)      # the newest of two files of one session
        self.assertNotIn('tools-old', names)

    def test_pr_watch_s_own_sessions_are_left_out(self):
        facts = read.FakeFacts(facts_with(sessions_dir=os.path.join(HERE, 'fixture', 'sessions')))
        self.assertEqual([x['name'] for x in read.list_sessions(facts, '/elsewhere', set())[0]], ['ABC-103 tests', 'tools', 'platform-chat'])
        self.assertEqual(read.list_sessions(facts, '/work', set())[0], [])   # every folder under its state folder


class RealGit(unittest.TestCase):
    """The test lookup against a real repository: `git grep -E` knows no \\b (2026-10-06: every test read as missing)."""

    def test_a_test_method_is_found_at_a_ref(self):
        import subprocess
        repo = tempfile.mkdtemp()
        os.makedirs(os.path.join(repo, 'src', 'test'))
        with open(os.path.join(repo, 'src', 'test', 'StaleCountIT.java'), 'w') as f:
            f.write('class StaleCountIT {\n    void shouldCountAStaleBet() {}\n}\n')
        git = lambda *a: subprocess.run(['git', '-c', 'user.name=t', '-c', 'user.email=t@example.com'] + list(a),
                                        cwd=repo, capture_output=True, check=True)
        git('init', '-q')
        git('add', '.')
        git('commit', '-q', '-m', 'test')
        facts = read.Facts()
        self.assertTrue(facts.test_present(repo, 'HEAD', 'StaleCountIT', 'shouldCountAStaleBet'))
        self.assertFalse(facts.test_present(repo, 'HEAD', 'StaleCountIT', 'shouldNotBeHere'))
        self.assertFalse(facts.test_present(repo, 'HEAD', 'StaleCount', 'shouldCountAStaleBet'))   # a prefix is not it
        self.assertIsNone(facts.test_present(repo, 'no-such-branch', 'StaleCountIT', 'shouldCountAStaleBet'))


class Jira(unittest.TestCase):
    """The Jira card: the story, its subtasks, the tickets they link to; what is new since the board's own "seen"."""

    def test_tickets_and_what_others_changed_since_seen(self):
        j = board(jira_seen={})['jira']
        self.assertTrue(j['ok'])
        self.assertEqual([(t['key'], t['rel'], t['status'], t['assignee'], t['closed']) for t in j['tickets']], [
            ('ABC-100', 'story', 'In Progress', 'dev.one', False), ('ABC-101', 'subtask', 'Done', 'dev.one', True),
            ('ABC-102', 'subtask', 'In Review', 'dev.one', False), ('ABC-103', 'subtask', 'Open', 'you', False),
            ('ABC-200', 'linked', 'In QA', 'qa.one', False)])
        self.assertEqual([(e['key'], e['who'], e['what'], e['at']) for e in j['events']], [
            ('ABC-102', 'rev.one', 'status: In Progress → In Review', 'Oct 6'),
            ('ABC-102', 'qa.one', 'comment: QA passed on dev', 'Oct 6'),
            ('ABC-200', 'pm.one', 'assigned to qa.one', 'Oct 6'),
            ('ABC-103', 'pm.one', 'status: Closed → Open', 'Oct 6'),       # three moves in a minute: one line
            ('ABC-103', 'pm.one', 'assigned to you', 'Oct 6'),             # your own comment and move are left out
        ])
        self.assertEqual(j['new'], 5)

    def test_each_ticket_knows_where_it_hangs_in_the_tree_and_a_link_says_jira_s_words(self):
        j = board(jira_seen={})['jira']
        self.assertEqual([(t['key'], t['via'], t['how']) for t in j['tickets']], [
            ('ABC-100', '', ''), ('ABC-101', 'ABC-100', ''), ('ABC-102', 'ABC-100', ''), ('ABC-103', 'ABC-100', ''),
            ('ABC-200', 'ABC-100', 'relates to')])

    def test_a_linked_ticket_shows_its_status_assignee_and_comments_not_its_field_moves(self):
        with open(FACTS) as f:
            jira = json.load(f)['jira']
        moved = {'at': '2026-10-06T11:00:00+0000', 'who': 'pm.two', 'kind': 'change', 'field': 'Rank', 'from': '', 'to': 'Ranked higher',
                 'url': 'https://jira.example/browse/ABC-200'}
        jira['events']['ABC-200'] = jira['events']['ABC-200'] + [moved]
        jira['events']['ABC-102'] = jira['events']['ABC-102'] + [dict(moved, field='Roadmap', to='Now')]
        j = board(facts=facts_with(jira=jira), jira_seen={})['jira']
        self.assertNotIn(('ABC-200', 'Rank: - → Ranked higher'), [(e['key'], e['what']) for e in j['events']])
        self.assertIn(('ABC-102', 'Roadmap: - → Now'), [(e['key'], e['what']) for e in j['events']])   # a subtask's: kept
        self.assertIn(('ABC-200', 'assigned to qa.one'), [(e['key'], e['what']) for e in j['events']])

    def test_a_status_there_and_back_shows_every_stop_and_a_late_change_stands_alone(self):
        e = lambda at, a, b, who='pm.one': {'at': '2026-10-06T' + at + ':00+0000', 'who': who, 'kind': 'change', 'field': 'status', 'from': a, 'to': b}
        out = read.chains([e('10:00', 'Closed', 'Reopened'), e('10:01', 'Reopened', 'Closed'), e('10:30', 'Closed', 'Open'),
                           e('10:31', 'Open', 'Blocked', who='qa.one')])
        self.assertEqual([read.wording(x) for x in out], ['status: Closed → Reopened → Closed', 'status: Closed → Open',
                                                          'status: Open → Blocked'])
        self.assertEqual(read.wording({'kind': 'change', 'field': 'assignee', 'from': 'dev.one', 'to': ''}), 'unassigned')
        self.assertEqual(read.wording({'kind': 'change', 'field': 'description', 'from': 'a', 'to': 'b'}), 'description changed')

    def test_mark_read_hides_what_was_read_and_a_later_change_shows_again(self):
        j = board(jira_seen={'ABC-102': '2026-10-06T09:05:00+0000', 'ABC-200': '2026-10-06T09:30:00+0000',
                             'ABC-103': '2026-10-06T10:20:00+0000'})['jira']
        self.assertEqual(j['new'], 0)
        j = board(jira_seen={'ABC-102': '2026-10-06T09:01:00+0000', 'ABC-103': '2026-10-06T10:20:00+0000'})['jira']
        self.assertEqual([(e['key'], e['what']) for e in j['events']], [('ABC-102', 'comment: QA passed on dev'),
                                                                        ('ABC-200', 'assigned to qa.one')])

    def test_no_credentials_says_so_and_the_main_read_skips_jira(self):
        with open(FACTS) as f:
            facts = json.load(f)
        facts.pop('jira')
        path = os.path.join(tempfile.mkdtemp(), 'facts.json')
        with open(path, 'w') as f:
            json.dump(dict(facts, sessions_dir=os.path.join(HERE, 'fixture', 'sessions')), f)
        self.assertEqual(board(facts=path, jira_seen={})['jira']['why'], 'no Jira credentials')
        self.assertIsNone(board()['jira'])                     # the board's main read: Jira is read apart

    def test_the_jira_read_alone(self):
        j = read.jira_only(CWD, '', TICKETS, read.FakeFacts(FACTS), {})
        self.assertEqual((j['ok'], j['story'], j['new']), (True, 'ABC-100', 5))

    def test_a_comment_body_s_first_line(self):
        adf = {'type': 'doc', 'content': [{'type': 'paragraph', 'content': [{'type': 'text', 'text': 'QA passed'}, {'type': 'text', 'text': ' on dev'}]},
                                          {'type': 'paragraph', 'content': [{'type': 'text', 'text': 'second line'}]}]}
        self.assertEqual(read.adf_first_line(adf), 'QA passed on dev')


class Slack(unittest.TestCase):
    def test_thread_links_in_the_story_notes_with_their_file(self):
        folder = copy_story()
        story = os.path.join(folder, 'acme-invoices', 'ABC-100')
        with open(os.path.join(story, 'SLACK-ARCHITECT.md'), 'w') as f:
            f.write('Asked the architect: https://acme.slack.com/archives/C0123/p1700000000123456\n')
        with open(os.path.join(story, 'WORK.md'), 'a') as f:
            f.write('\n- QA thread (https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1)\n'
                    '- same again https://acme.slack.com/archives/C0123/p1700000000123456\n')
        links = read.slack_links(story)
        self.assertEqual([(l['file'], l['url']) for l in links], [
            ('SLACK-ARCHITECT.md', 'https://acme.slack.com/archives/C0123/p1700000000123456'),
            ('WORK.md', 'https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1')])
        self.assertEqual(links[0]['what'], 'Asked the architect')


class Stories(unittest.TestCase):
    """The stories of the repo's local branches, to pick one: each branch's key leads to its story folder."""

    def rows(self, b):
        return [(s['key'], s['status'], s['branches'], s['sessions'], s['this'], s['shown'], s['closed']) for s in b['stories']]

    def test_one_row_per_story_of_a_local_branch_the_branch_s_story_first(self):
        b = board()
        self.assertEqual(self.rows(b), [
            ('ABC-100', 'In Progress', ['feature/ABC-102'], ['ABC-103 tests'], True, True, False),   # named after its subtask
            ('ABC-110', 'Blocked', ['feature/ABC-111'], [], False, False, False),                    # under its epic; a subtask's branch
        ])
        self.assertEqual(b['no_story'], ['feature/ABC-99', 'feature/ABC-98'])          # their keys have no story folder
        titles = {s['key']: s['title'] for s in b['stories']}
        self.assertEqual(titles['ABC-100'], 'INV-7: InvoiceIssued Reports the Revision It Reflects')
        self.assertEqual({s['key']: s['subtasks'] for s in b['stories']}['ABC-110'], 2)

    def test_several_branches_of_one_story_newest_first_and_closed_last(self):
        local = ['feature/ABC-103', 'feature/ABC-130-fix', 'feature/ABC-120', 'feature/ABC-102', 'main']
        b = board(facts=facts_with(local=local))
        self.assertEqual([(s['key'], s['branches'], s['closed']) for s in b['stories']], [
            ('ABC-100', ['feature/ABC-103', 'feature/ABC-102'], False),       # the checked-out branch's story first
            ('ABC-130', ['feature/ABC-130-fix'], True),
        ])
        self.assertEqual(b['no_story'], ['feature/ABC-120'])     # only a WORK.md, no Jira export: no board to show

    def test_a_session_named_after_a_story_is_on_it_whatever_the_folder_s_branch(self):
        # Two sessions in one folder share its branch: the name tells which story each works on
        sessions = [{'name': 'INV-8 credit notes', 'repo': 'acme-invoices', 'branch': 'feature/ABC-102'},
                    {'name': 'helper', 'repo': 'acme-invoices', 'branch': 'feature/ABC-102'}]
        rows, _ = read.story_list(TICKETS, 'acme-invoices', 'feature/ABC-102', '', ['feature/ABC-102', 'feature/ABC-111'], sessions)
        self.assertEqual({r['key']: r['sessions'] for r in rows}, {'ABC-100': ['helper'], 'ABC-110': ['INV-8 credit notes']})

    def test_a_picked_story_is_shown_and_the_branchs_stays_marked(self):
        b = board('ABC-110')
        self.assertEqual(b['story']['key'], 'ABC-110')
        self.assertTrue(b['pinned'])
        self.assertEqual([s['key'] for s in b['stories'] if s['shown']], ['ABC-110'])
        self.assertEqual([s['key'] for s in b['stories'] if s['this']], ['ABC-100'])
        # a story picked by key with no local branch is listed too
        b = board('ABC-130')
        self.assertEqual([(s['key'], s['branches'], s['shown']) for s in b['stories']][-1], ('ABC-130', [], True))

    def test_with_no_story_on_the_branch_the_stories_are_still_listed(self):
        b = board('ABC-120', facts=facts_with(head='main', local=['main', 'feature/ABC-111', 'feature/ABC-98'],
                                              sessions_dir=os.path.join(HERE, 'fixture', 'sessions')))
        self.assertFalse(b['ok'])
        self.assertEqual(b['why'], 'no story folder for ABC-120')
        self.assertEqual([s['key'] for s in b['stories']], ['ABC-110'])
        self.assertEqual(b['no_story'], ['feature/ABC-98'])
        self.assertEqual(b['me'], {'name': 'ABC-100', 'sessionId': 's-own'})    # the board keeps a pick under it
        self.assertFalse(any(s['this'] or s['shown'] for s in b['stories']))
        self.assertNotIn('root', b)


class Older(unittest.TestCase):
    """WORK.md files written before the skill's current shape, and follow-up work (2026-10-05)."""

    def edited(self, old, new):
        folder = copy_story()
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read()
        self.assertIn(old, text)
        with open(work, 'w') as f:
            f.write(text.replace(old, new))
        return folder

    def test_the_build_order_may_sit_under_another_heading(self):
        folder = self.edited('## Build order', '## Subtasks (build order top to bottom)')
        order = board(tickets=folder, facts=NEW_TICKET, key='ABC-100')['planning']['steps'][4]
        self.assertEqual((order['name'], order['state']), ('Order', 'done'))

    def test_a_started_subtask_puts_planning_behind_it(self):
        folder = self.edited('## Build order', '## Order of work')
        b = board(tickets=folder)
        self.assertTrue(b['planning']['done'])
        self.assertEqual(b['next'], 'CI on PR #152 finishes, then review (ABC-102)')

    def test_an_open_follow_up_pr_is_the_live_one(self):
        with open(FACTS) as f:
            facts = json.load(f)
        facts['prs']['feature/ABC-101'] = dict(facts['prs']['feature/ABC-101'], state='MERGED',
                                                mergedAt='2026-10-05T14:00:00Z')
        facts['prs']['feature/ABC-101-fix'] = {'number': 360, 'state': 'OPEN', 'baseRefName': 'main',
                                                'headRefOid': 'aa', 'url': 'https://github.example/acme/acme-platform/pull/360'}
        facts['refs']['acme-platform'].append('feature/ABC-101-fix')
        s = next(x for x in board(facts=facts_with(**facts))['subtasks'] if x['key'] == 'ABC-101')
        self.assertEqual(s['done'], 6)
        self.assertEqual(s['state'], 'follow-ups · PR #360')
        self.assertEqual([(p['number'], p['status']) for p in s['prs']], [(353, 'merged'), (360, 'waits review')])
        self.assertEqual([(p['number'], p['state'], p['follow']) for p in s['prs']], [(353, 'MERGED', False), (360, 'OPEN', True)])
        self.assertTrue(s['active'])
        self.assertEqual(s['steps'][5]['fact'], '#353 merged 2026-10-05, follow-up #360 open')
        self.assertEqual(s['next'], 'get PR #360 reviewed')

    def test_every_open_follow_up_pr_shows(self):
        with open(FACTS) as f:
            facts = json.load(f)
        facts['prs']['feature/ABC-101'] = dict(facts['prs']['feature/ABC-101'], state='MERGED', mergedAt='2026-10-05')
        for n, b in ((362, 'feature/ABC-101-acca'), (369, 'feature/ABC-101-void')):
            facts['prs'][b] = {'number': n, 'state': 'OPEN', 'baseRefName': 'main', 'headRefOid': str(n), 'url': 'u'}
            facts['refs']['acme-platform'].append(b)
        facts['checks'] = {'369': [{'name': 'build', 'bucket': 'pending'}], '362': [{'name': 'build', 'bucket': 'pass'}]}
        s = next(x for x in board(facts=facts_with(**facts))['subtasks'] if x['key'] == 'ABC-101')
        self.assertEqual(s['state'], 'follow-ups · PR #362, #369')
        # Hand over is the subtask's own PR: done, whatever the follow-ups' CI does; theirs is on their own lines
        self.assertEqual([x['state'] for x in s['steps']], ['done'] * 6)
        self.assertEqual(s['steps'][4]['fact'], 'PR #353 into main')
        self.assertEqual([(p['number'], p['ci']) for p in s['prs']],
                         [(353, ''), (362, 'CI: 1 passed'), (369, 'CI: 1 running')])
        self.assertEqual(s['steps'][5]['fact'], '#353 merged 2026-10-05, follow-ups #362, #369 open')
        self.assertEqual(s['next'], 'CI on PR #369 finishes, then review')

    def test_a_merged_subtask_still_named_in_progress_is_not_active(self):
        with open(FACTS) as f:
            prs = json.load(f)['prs']
        prs['feature/ABC-101'] = dict(prs['feature/ABC-101'], state='MERGED')
        s = next(x for x in board(facts=facts_with(prs=prs))['subtasks'] if x['key'] == 'ABC-101')
        self.assertFalse(s['active'])

    def test_one_item_may_cover_several_acs_and_the_rest_get_a_line(self):
        self.assertEqual(read.ac_numbers('AC 1 raise, AC 2 cut (one element), AC 3 fields, AC 7 VOID leg'), [1, 2, 3, 7])
        self.assertEqual(read.ac_numbers('AC 2: same as AC 1, at g1'), [2])
        folder = self.edited('- [ ] AC 2: first issue', '- [x] AC 2 and AC 3 first issue')
        a = board(tickets=folder)['acceptance']
        self.assertEqual(a['met'], 2)
        self.assertEqual(a['groups'][0]['acs'], 'AC 2–3')

    def test_acs_without_items_follow_the_subtask_whose_build_order_line_covers_them(self):
        self.assertEqual(read.ac_mentions('3. ABC-103 — tests for AC 1–4, 7; AC 2+6 again; ACs 8 and 9'), [1, 2, 3, 4, 6, 7, 8, 9])
        folder = copy_story()
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read()
        text = '\n'.join(l for l in text.splitlines() if not l.startswith('- [ ] AC '))
        text = text.replace('3. **ABC-103** last: tests on the ACs;', '3. **ABC-103** last: tests for AC 1–6;')
        with open(work, 'w') as f:
            f.write(text)
        a = board(tickets=folder)['acceptance']
        self.assertEqual((a['met'], [(g['acs'], g['what']) for g in a['groups']]), (0, [('AC 1–6', 'tests drafted in ABC-103')]))
        with open(FACTS) as f:
            prs = json.load(f)['prs']
        prs['feature/ABC-103'] = {'number': 153, 'state': 'OPEN', 'baseRefName': 'feature/ABC-102', 'headRefOid': 'x',
                                  'title': '[ABC-103] Tests', 'url': 'https://github.example/acme/acme-invoices/pull/153'}
        a = board(tickets=folder, facts=facts_with(prs=prs))['acceptance']
        self.assertEqual([(g['mark'], g['acs'], g['what']) for g in a['groups']], [('◐', 'AC 1–6', 'in review in ABC-103 (#153)')])
        prs['feature/ABC-103']['state'] = 'MERGED'
        a = board(tickets=folder, facts=facts_with(prs=prs))['acceptance']
        self.assertEqual((a['met'], a['groups'][0]['what']), (6, 'met in ABC-103'))

    def table_story(self):
        return self.edited('## Decisions', '''## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| 2 | first issue carries 0 | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |
| 3 | correction republishes with 1 | `InvoiceIssuedIT#correctionCarriesOne`, `IssuedInvoiceTest#keepsRevision` | ABC-102 |
| 4 | replay publishes nothing | — | ABC-103 |
| 5 | sequence is the version | `InvoiceIssuedIT#sequenceIsVersion` | ABC-102 |
| 6 | unsettle consumes a revision | ignored: Phase 2 | — |

## Decisions''')

    def acc(self, folder, **facts):
        tests = ['RevisionSchemaTest#declaresOptionalRevision', 'InvoiceIssuedIT#firstIssueCarriesZero',
                 'InvoiceIssuedIT#correctionCarriesOne', 'IssuedInvoiceTest#keepsRevision']
        a = board(tickets=folder, facts=facts_with(tests=tests, **facts))['acceptance']
        return a['met'], a['total'], [(g['state'], g['acs'], g['what']) for g in a['groups']]

    def test_the_acceptance_table_gives_each_ac_its_state(self):
        folder = self.table_story()
        self.assertEqual(self.acc(folder), (0, 5, [
            ('running', 'AC 2–3', 'in ABC-102 (#152), CI running'),
            ('missing', 'AC 5', 'test not found: InvoiceIssuedIT#sequenceIsVersion'),
            ('drafted', 'AC 1', 'tests drafted in ABC-103'),
            ('untested', 'AC 4', 'no test named · ABC-103'),
            ('ignored', 'AC 6', 'ignored: Phase 2'),
        ]))
        _, _, groups = self.acc(folder, runs={})
        self.assertEqual(groups[0], ('tested', 'AC 2–3', 'tested in ABC-102 (#152), CI green'))
        failed = {'feature/ABC-102': [{'databaseId': 1, 'status': 'completed', 'conclusion': 'failure',
                                       'workflowName': 'ci', 'headSha': '637f1c83', 'event': 'workflow_dispatch'}]}
        self.assertEqual(self.acc(folder, runs=failed)[2][0], ('failing', 'AC 2–3', 'CI failing in ABC-102 (#152)'))
        with open(FACTS) as f:
            prs = json.load(f)['prs']
        prs['feature/ABC-102'] = dict(prs['feature/ABC-102'], state='MERGED')
        met, total, groups = self.acc(folder, prs=prs)
        self.assertEqual((met, total, groups[0]), (2, 5, ('met', 'AC 2–3', 'met in ABC-102 (#152)')))

    def test_an_nfr_row_is_listed_under_the_acs(self):
        folder = self.edited('## Decisions', '''## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| NFR latency | one sweep under a second | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |

## Decisions''')
        met, total, groups = self.acc(folder)
        self.assertEqual((total, groups), (1, [('drafted', 'AC 1', 'tests drafted in ABC-103'),
                                               ('running', 'NFR latency', 'in ABC-102 (#152), CI running')]))

    def test_the_blocker_reason_is_the_subtask_s_own(self):
        folder = self.edited('## Blocker: none for the code', '## Blocker / overlap\n\n- **ABC-103 overlaps PR #68 (ABC-102 helps).** More.')
        s = {x['key']: x for x in board(tickets=folder, facts=NEW_TICKET, key='ABC-100')['subtasks']}
        self.assertEqual(s['ABC-103']['state'], 'blocked · overlaps PR #68 (ABC-102 helps)')
        self.assertNotEqual(s['ABC-102']['group'], 'blocked')       # named inside the bullet, not its subject
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read().replace('### ABC-103 (invoices),', '### ABC-103 (blocked on #68) (invoices),')
        with open(work, 'w') as f:
            f.write(text)
        s = {x['key']: x for x in board(tickets=folder, facts=NEW_TICKET, key='ABC-100')['subtasks']}
        self.assertEqual(s['ABC-103']['state'], 'blocked · on #68')

    def test_see_blocker_becomes_the_blocker_s_plan_and_its_text_travels(self):
        folder = self.edited('## Blocker: none for the code',
                             '## Blocker / overlap\n\n- **ABC-103 overlaps PR #68.** It adds the same rule.\n'
                             '  Plan: when #68 merges, check the rule; if #68 drops it, add it here.')
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read().replace('- [ ] AC 2: first issue', '- [ ] see Blocker\n- [ ] AC 2: first issue')
        with open(work, 'w') as f:
            f.write(text)
        s = next(x for x in board(tickets=folder, facts=NEW_TICKET, key='ABC-100')['subtasks'] if x['key'] == 'ABC-103')
        self.assertEqual(s['next'], 'when #68 merges, check the rule')
        self.assertEqual(s['blocker'], 'ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here.')

    def test_a_title_loses_any_tag_in_brackets(self):
        folder = self.edited('| ABC-102 | Publish', '| ABC-102 | [BE/Infra] Publish')
        s = next(x for x in board(tickets=folder)['subtasks'] if x['key'] == 'ABC-102')
        self.assertEqual(s['title'], 'Publish revision from invoices.revision')


class SeveralRepos(unittest.TestCase):
    """One key, branches in several repos: Where names them, home first; a branch may carry a suffix."""

    def edited(self, *pairs):
        folder = copy_story()
        work = os.path.join(folder, 'acme-invoices', 'ABC-100', 'WORK.md')
        with open(work) as f:
            text = f.read()
        for old, new in pairs:
            self.assertIn(old, text)
            text = text.replace(old, new)
        with open(work, 'w') as f:
            f.write(text)
        return folder

    def test_where_names_the_repos_at_its_start(self):
        self.assertEqual(read.where_repos('trading, platform'), ['trading', 'platform'])
        self.assertEqual(read.where_repos('`invoices`, `platform` (schema part delegated)'), ['invoices', 'platform'])
        self.assertEqual(read.where_repos('platform #353, merged `50cb52ad`'), ['platform'])
        self.assertEqual(read.where_repos('platform repo, via `CHANNEL-INVOICES-PLATFORM.md`'), ['platform'])
        self.assertEqual(read.where_repos(''), [])

    def two_repos(self, **facts):
        folder = self.edited(('| ABC-102 | Publish revision from invoices.revision | dev.one | invoices |',
                              '| ABC-102 | Publish revision from invoices.revision | dev.one | invoices, platform |'),
                             ('### ABC-103 (invoices)', '### ABC-102 (platform), branch `feature/ABC-102-schema` from `main`\n'
                              '- [x] the schema half\n\n### ABC-103 (invoices)'))
        with open(FACTS) as f:
            prs = json.load(f)['prs']
        platform = {'feature/ABC-102-schema': {'number': 360, 'state': 'OPEN', 'baseRefName': 'main', 'title': '[ABC-102] Schema half',
                                               'url': 'https://github.example/acme/acme-platform/pull/360'},
                    'feature/ABC-101': prs['feature/ABC-101']}
        refs = {'acme-invoices': ['feature/ABC-102', 'feature/ABC-99', 'feature/ABC-98', 'main'],
                'acme-platform': ['feature/ABC-102-schema', 'feature/ABC-101', 'main']}
        b = board(tickets=folder, facts=facts_with(refs=refs, repo_prs={'acme-platform': platform}, **facts))
        return b, [s for s in b['subtasks'] if s['key'] == 'ABC-102']

    def test_a_row_per_repo_each_with_its_own_branch_steps_and_pr(self):
        b, (home, other) = self.two_repos()
        self.assertEqual([(s['id'], s['part'], s['repo']) for s in (home, other)],
                         [('ABC-102', 'invoices', '/work/acme-invoices'), ('ABC-102@platform', 'platform', '/work/acme-platform')])
        self.assertEqual(home['state'], 'CI running · PR #152')
        self.assertEqual([p['number'] for p in other['prs']], [360])      # feature/ABC-102-schema: a suffix, its own branch
        self.assertEqual(other['steps'][0]['fact'], 'feature/ABC-102-schema from main')
        self.assertEqual(other['state'], 'waits review · PR #360')
        self.assertTrue(home['current'] and not other['current'])
        self.assertEqual(len(b['subtasks']), 4)
        self.assertEqual(b['bar']['total'], 24)
        self.assertIn('102 platform waits review', b['status'])

    def test_the_branches_card_has_a_tree_in_each_repo(self):
        b, _ = self.two_repos()
        platform = [c for c in b['stack'] if c['repo'] == 'acme-platform']
        nodes = [(n['branch'], n['number'], n['id']) for c in platform for n in c['nodes']]
        self.assertIn(('feature/ABC-102-schema', 360, 'ABC-102@platform'), nodes)
        invoices = [n['id'] for c in b['stack'] if c['repo'] == 'acme-invoices' for n in c['nodes'] if n['key'] == 'ABC-102']
        self.assertEqual(invoices, ['ABC-102'])

    def test_the_blocker_and_the_notes_stay_on_the_home_row(self):
        folder = self.edited(('| invoices |\n| ABC-103', '| invoices, platform |\n| ABC-103'),
                             ('## Blocker: none for the code', '## Blocker\n\n- ABC-102: waits for the platform release'))
        s = [x for x in board(tickets=folder, facts=facts_with(repo_prs={'acme-platform': {}}))['subtasks'] if x['key'] == 'ABC-102']
        self.assertEqual([x['id'] for x in s], ['ABC-102', 'ABC-102@platform'])
        self.assertEqual(s[1]['blocker'], '')
        self.assertEqual(s[1]['steps'][2]['fact'], '')                     # the home row's test count is not its
        self.assertEqual(s[1]['steps'][0]['fact'], 'not cut yet')

    def test_a_word_after_a_comma_that_is_no_repo_is_not_a_row(self):
        folder = self.edited(('| invoices |\n| ABC-103', '| invoices, see notes |\n| ABC-103'))
        b = board(tickets=folder, facts=facts_with(siblings=['acme-platform']))
        self.assertEqual([s['id'] for s in b['subtasks']], ['ABC-101', 'ABC-102', 'ABC-103'])

    def test_a_branch_with_only_a_suffix_is_the_subtask_s_branch(self):
        refs = {'acme-invoices': ['feature/ABC-103-tests', 'feature/ABC-102', 'main']}
        s = next(x for x in board(facts=facts_with(refs=refs))['subtasks'] if x['key'] == 'ABC-103')
        self.assertTrue(s['has_branch'])
        self.assertEqual((s['branch'], s['steps'][0]['state']), ('feature/ABC-103-tests', 'done'))

    def test_a_wait_on_a_pr_in_another_repo_names_it(self):
        folder = self.edited(('push only after #353 merges', 'push only after platform #353 merges'))
        s = next(x for x in board(tickets=folder)['subtasks'] if x['key'] == 'ABC-103')
        self.assertEqual(s['waits'], 'platform #353 merge, then 0.1.60 release')

    def test_a_repo_with_a_branch_of_the_key_gets_its_own_row_named_in_where_or_not(self):
        refs = {'acme-invoices': ['feature/ABC-102', 'main'], 'acme-platform': ['feature/ABC-101', 'main'],
                'acme-billing': ['feature/ABC-103-fix', 'main'], 'acme-tools': ['main']}
        prs = {'acme-billing': {'feature/ABC-103-fix': {'number': 7, 'state': 'OPEN', 'baseRefName': 'main', 'title': '[ABC-103] Fix',
                                                        'url': 'https://github.example/acme/acme-billing/pull/7'}}}
        b = board(facts=facts_with(refs=refs, repo_prs=prs, siblings=['acme-billing', 'acme-invoices', 'acme-platform', 'acme-tools']))
        rows = [(s['id'], s['part'], s['repo']) for s in b['subtasks'] if s['key'] == 'ABC-103']
        self.assertEqual(rows, [('ABC-103', 'invoices', '/work/acme-invoices'), ('ABC-103@billing', 'billing', '/work/acme-billing')])
        billing = next(s for s in b['subtasks'] if s['id'] == 'ABC-103@billing')
        self.assertEqual((billing['branch'], billing['state']), ('feature/ABC-103-fix', 'waits review · PR #7'))
        # ABC-101's Where names platform, read there already: no second row
        self.assertEqual([s['id'] for s in b['subtasks'] if s['key'] == 'ABC-101'], ['ABC-101'])
        self.assertNotIn('unlisted', b)

    def test_a_repo_alias_is_what_its_name_adds(self):
        self.assertEqual(read.repo_alias('acme-billing', 'acme-platform'), 'platform')
        self.assertEqual(read.repo_alias('acme-billing', 'acme-architecture'), 'architecture')
        self.assertEqual(read.repo_alias('acme-billing', 'acme-trading'), 'trading')
        self.assertEqual(read.repo_alias('acme-invoices', 'tools'), 'tools')


if __name__ == '__main__':
    if '--update' in sys.argv:
        with open(BOARD, 'w') as f:
            f.write(HEAD + json.dumps(portable(board(joined=[{'file': CHANNEL}], jira_seen={})), ensure_ascii=False, indent=1) + '\n')
        print('wrote', BOARD)
    else:
        unittest.main()
