// The reader around the story: the channels this session joined, the other sessions, the Jira card, Slack links,
// the stories of the local branches (read.py's tests until 0.20.0)
import { expect, test } from 'claude-code/testing'
import { joinedChannels } from '../hooks/reader/chans.ts'
import { adfFirstLine, chains, wording } from '../hooks/reader/jira.ts'
import { jiraOnly } from '../hooks/reader/build.ts'
import { listSessions, slackLinks, storyList } from '../hooks/reader/sessions.ts'
import { readTickets } from '../hooks/reader/tickets.ts'
import type { JiraEvent } from '../hooks/reader/facts.ts'
import DATA from './fixture/data.js'
import { board, CHANNEL, CWD, FAKE, facts, read, STORY, TICKETS, WORK } from './readkit.ts'

// A channel file of two sides, a (this repo) and b, with these messages
const chat = (lines: string[], path = '/chats/CHANNEL-A-B.md') => FAKE.with({}, { [path]: '# Chat log `a-b`: a ⇄ b · ABC-1 · test\n\n> - **a**: `/work/acme-invoices`\n' +
  '> - **b**: `/work/other`\n\n' + lines.join('\n\n') + '\n' })

test('joined: the story\'s channel by file, as this repo\'s side; a name is found in the registry', async () => {
  const j = (await board({ joined: [{ file: CHANNEL }] })).joined
  expect(j.map((c) => [c.name, c.sides, c.me, c.last, c.new, c.state])).toEqual([['abc-101-schema', 'invoices ⇄ platform', 'invoices', '12:21', [], 'open']])
  const reg = FAKE.with({}, { '/state/channels/REGISTRY.md': '| name | file |\n|---|---|\n| abc-101-schema | ' + CHANNEL + ' |\n' })
  const named = (await board({ facts: reg, state: '/state', joined: [{ name: 'abc-101-schema' }, { name: 'not-there' }] })).joined
  expect(named.map((c) => c.file)).toEqual([CHANNEL])
})

test('joined: the new messages since this side last wrote; an alias says which side', async () => {
  const f = chat(['### [2026-10-05 10:00] b → a: first', '### [2026-10-05 10:05] a → b: answer', '### [2026-10-05 10:10] b → a: second',
    '### [2026-10-05 10:11] b → all: third', '### [2026-10-05 10:12] b → a: ack'])
  const c = (await board({ facts: f, joined: [{ file: '/chats/CHANNEL-A-B.md' }] })).joined[0]!
  expect([c.me, c.new.map((n) => [n.from, n.time, n.what]), c.state]).toEqual(['a', [['b', '10:10', 'second'], ['b', '10:11', 'third']], 'open'])
  expect((await board({ facts: f, joined: [{ file: '/chats/CHANNEL-A-B.md', alias: 'b' }] })).joined[0]!.me).toBe('b')
})

test('joined: watching is this session\'s live watch; left, closed and gone', async () => {
  expect((await board({ joined: [{ file: CHANNEL }] })).joined[0]!.watching).toBe(false)
  expect((await board({ joined: [{ file: CHANNEL }], facts: facts({ watching: ['CHANNEL-INVOICES-PLATFORM.md'] }) })).joined[0]!.watching).toBe(true)
  const f = chat(['### [2026-10-05 10:00] a → all: leave'], '/chats/CHANNEL-LEFT.md')
    .with({}, { '/chats/CHANNEL-CLOSED.md': '# Chat log `c`: a ⇄ b\n\n> - **a**: `/work/acme-invoices`\n\n### [2026-10-05 10:00] b → all: close\n' })
  const refs = [{ file: '/chats/CHANNEL-LEFT.md' }, { file: '/chats/CHANNEL-CLOSED.md' }, { file: '/nowhere/CHANNEL-X.md' }]
  expect((await joinedChannels(f, refs, [], CWD)).map((c) => c.state)).toEqual(['left', 'closed', 'gone'])
  const b = await board({ facts: f, joined: [...refs, { file: CHANNEL }] })
  expect([b.joined.map((c) => c.name), b.joined_ended]).toEqual([['abc-101-schema'], 3])
})

test('sessions: live interactive ones, this story\'s repos first; a resumed session\'s old file is not another; PR Watch\'s left out', async () => {
  const b = await board()
  expect(b.me).toEqual({ name: 'ABC-100', sessionId: 's-own' })
  expect(b.sessions.map((x) => [x.name, x.repo, x.branch, x.status, x.for_s, x.story])).toEqual([['ABC-103 tests', 'acme-invoices', 'feature/ABC-103', 'busy', 5, true],
    ['platform-chat', 'acme-platform', 'feature/ABC-101', 'idle', 300, true], ['tools', 'tools', 'main', 'busy', 10, false]])
  expect(b.sessions[1]!.sessionId).toBe('s-platform')
  const names = b.sessions.map((x) => x.name)
  expect([names.includes('ABC-100'), names.filter((n) => n === 'tools').length, names.includes('tools-old')]).toEqual([false, 1, false])
  expect((await listSessions(FAKE, '/elsewhere', new Set()))[0].map((x) => x.name)).toEqual(['ABC-103 tests', 'tools', 'platform-chat'])
  expect((await listSessions(FAKE, '/work', new Set()))[0]).toEqual([])   // every folder under its state folder
})

test('jira: the tickets, where each hangs, and what others changed since seen', async () => {
  const j = (await board({ jiraSeen: {} })).jira!
  expect(j.ok).toBe(true)
  expect(j.tickets.map((t) => [t.key, t.rel, t.status, t.assignee, t.closed, t.via, t.how])).toEqual([
    ['ABC-100', 'story', 'In Progress', 'dev.one', false, '', ''], ['ABC-101', 'subtask', 'Done', 'dev.one', true, 'ABC-100', ''],
    ['ABC-102', 'subtask', 'In Review', 'dev.one', false, 'ABC-100', ''], ['ABC-103', 'subtask', 'Open', 'you', false, 'ABC-100', ''],
    ['ABC-200', 'linked', 'In QA', 'qa.one', false, 'ABC-100', 'relates to']])
  expect(j.events.map((e) => [e.key, e.who, e.what, e.at])).toEqual([
    ['ABC-102', 'rev.one', 'status: In Progress → In Review', 'Oct 6'], ['ABC-102', 'qa.one', 'comment: QA passed on dev', 'Oct 6'],
    ['ABC-200', 'pm.one', 'assigned to qa.one', 'Oct 6'],
    ['ABC-103', 'pm.one', 'status: Closed → Open', 'Oct 6'],              // three moves in a minute: one line
    ['ABC-103', 'pm.one', 'assigned to you', 'Oct 6']])                   // your own comment and move are left out
  expect(j.new).toBe(5)
})

test('jira: a linked ticket shows its status, assignee and comments, not its field moves', async () => {
  const jira = structuredClone(DATA.facts.jira!)
  const moved: JiraEvent = { at: '2026-10-06T11:00:00+0000', who: 'pm.two', kind: 'change', field: 'Rank', from: '', to: 'Ranked higher', url: 'https://jira.example/browse/ABC-200' }
  jira.events!['ABC-200'] = [...jira.events!['ABC-200']!, moved]
  jira.events!['ABC-102'] = [...jira.events!['ABC-102']!, { ...moved, field: 'Roadmap', to: 'Now' }]
  const said = (await board({ facts: facts({ jira }), jiraSeen: {} })).jira!.events.map((e) => e.key + ' ' + e.what)
  expect(said).not.toContain('ABC-200 Rank: - → Ranked higher')
  expect(said).toContain('ABC-102 Roadmap: - → Now')                        // a subtask's: kept
  expect(said).toContain('ABC-200 assigned to qa.one')
})

test('jira: a status there and back shows every stop; a late change stands alone; plain words', () => {
  const e = (at: string, a: string, b: string, who = 'pm.one'): JiraEvent => ({ at: '2026-10-06T' + at + ':00+0000', who, kind: 'change', field: 'status', from: a, to: b, url: '' })
  const out = chains([e('10:00', 'Closed', 'Reopened'), e('10:01', 'Reopened', 'Closed'), e('10:30', 'Closed', 'Open'), e('10:31', 'Open', 'Blocked', 'qa.one')])
  expect(out.map(wording)).toEqual(['status: Closed → Reopened → Closed', 'status: Closed → Open', 'status: Open → Blocked'])
  expect(wording({ kind: 'change', field: 'assignee', from: 'dev.one', to: '' })).toBe('unassigned')
  expect(wording({ kind: 'change', field: 'description', from: 'a', to: 'b' })).toBe('description changed')
  const adf = { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'QA passed' }, { type: 'text', text: ' on dev' }] },
    { type: 'paragraph', content: [{ type: 'text', text: 'second line' }] }] }
  expect(adfFirstLine(adf)).toBe('QA passed on dev')
})

test('jira: mark read hides what was read, a later change shows again; no credentials says so; the Jira read alone', async () => {
  const seen = (s: Record<string, string>) => board({ jiraSeen: s }).then((b) => b.jira!)
  expect((await seen({ 'ABC-102': '2026-10-06T09:05:00+0000', 'ABC-200': '2026-10-06T09:30:00+0000', 'ABC-103': '2026-10-06T10:20:00+0000' })).new).toBe(0)
  const j = await seen({ 'ABC-102': '2026-10-06T09:01:00+0000', 'ABC-103': '2026-10-06T10:20:00+0000' })
  expect(j.events.map((e) => [e.key, e.what])).toEqual([['ABC-102', 'comment: QA passed on dev'], ['ABC-200', 'assigned to qa.one']])
  expect((await board({ facts: facts({ jira: null }), jiraSeen: {} })).jira!.why).toBe('No Jira credentials.')
  expect((await board()).jira).toBeNull()                                     // the board's main read: Jira is read apart
  const alone = await jiraOnly(FAKE, CWD, '', TICKETS, {})
  expect([alone.ok, alone.story, alone.new]).toEqual([true, 'ABC-100', 5])
})

test('slack: the thread links in the story notes, with their file', async () => {
  const f = FAKE.with({}, { [STORY + '/SLACK-ARCHITECT.md']: 'Asked the architect: https://acme.slack.com/archives/C0123/p1700000000123456\n' })
    .edit(WORK, (t) => t + '\n- QA thread (https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1)\n' +
      '- same again https://acme.slack.com/archives/C0123/p1700000000123456\n')
  const links = await slackLinks(f, STORY)
  expect(links.map((l) => [l.file, l.url])).toEqual([['SLACK-ARCHITECT.md', 'https://acme.slack.com/archives/C0123/p1700000000123456'],
    ['WORK.md', 'https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1']])
  expect(links[0]!.what).toBe('Asked the architect')
  expect(links[1]!.what).toBe('QA thread')                                   // a list item loses its dash
})

test('stories: one row per story of a local branch, the branch\'s story first; the branches with no story folder', async () => {
  const b = await board()
  expect(b.stories.map((s) => [s.key, s.status, s.branches, s.sessions, s.this, s.shown, s.closed])).toEqual([
    ['ABC-100', 'In Progress', ['feature/ABC-102'], ['ABC-103 tests'], true, true, false],   // named after its subtask
    ['ABC-110', 'Blocked', ['feature/ABC-111'], [], false, false, false],                    // under its epic; a subtask's branch
    ['ABC-140', 'To Do', [], [], false, false, false],                                        // no branch yet; the epic ABC-90 is no story
    ['ABC-130', 'Closed', [], [], false, false, true]])
  expect(b.no_story).toEqual(['feature/ABC-99', 'feature/ABC-98'])          // their keys have no story folder
  expect([b.stories[0]!.title, b.stories[1]!.subtasks]).toEqual(['INV-7: InvoiceIssued Reports the Revision It Reflects', 2])
  const several = await board({ facts: facts({ local: ['feature/ABC-103', 'feature/ABC-130-fix', 'feature/ABC-120', 'feature/ABC-102', 'main'] }) })
  expect(several.stories.map((s) => [s.key, s.branches, s.closed])).toEqual([['ABC-100', ['feature/ABC-103', 'feature/ABC-102'], false],
    ['ABC-140', [], false], ['ABC-110', [], false], ['ABC-130', ['feature/ABC-130-fix'], true]])
  expect(several.no_story).toEqual(['feature/ABC-120'])                     // only a WORK.md, no Jira export: no board to show
})

test('stories: a session named after a story is on it, whatever the folder\'s branch; a pick is shown', async () => {
  // Two sessions in one folder share its branch: the name tells which story each works on
  const sessions = [{ name: 'INV-8 credit notes', sessionId: '', repo: 'acme-invoices', branch: 'feature/ABC-102' },
    { name: 'helper', sessionId: '', repo: 'acme-invoices', branch: 'feature/ABC-102' }]
  const [rows] = await storyList(FAKE, await readTickets(FAKE, TICKETS), 'acme-invoices', 'feature/ABC-102', '', ['feature/ABC-102', 'feature/ABC-111'], sessions)
  expect(Object.fromEntries(rows.map((r) => [r.key, r.sessions]))).toEqual({ 'ABC-100': ['helper'], 'ABC-110': ['INV-8 credit notes'], 'ABC-140': [], 'ABC-130': [] })
  const b = await board({ key: 'ABC-110' })
  expect([b.story.key, b.pinned, b.stories.filter((s) => s.shown).map((s) => s.key), b.stories.filter((s) => s.this).map((s) => s.key)])
    .toEqual(['ABC-110', true, ['ABC-110'], ['ABC-100']])
  expect((await board({ key: 'ABC-130' })).stories.map((s) => [s.key, s.branches, s.shown]).at(-1)).toEqual(['ABC-130', [], true])
})

test('stories: with no story on the branch they are still listed, and this session named', async () => {
  const d = await read({ key: 'ABC-120', facts: facts({ head: 'main', local: ['main', 'feature/ABC-111', 'feature/ABC-98'] }) })
  if (d.ok) throw new Error('a board for ABC-120')
  expect([d.why, (d.stories || []).map((s) => s.key), d.no_story, d.me]).toEqual(['ABC-120 has no story folder. Save the export with the jira-ticket skill.', ['ABC-110', 'ABC-140', 'ABC-100', 'ABC-130'], ['feature/ABC-98'],
    { name: 'ABC-100', sessionId: 's-own' }])
  expect((d.stories || []).some((s) => s.this || s.shown)).toBe(false)
  expect('root' in d).toBe(false)
})
