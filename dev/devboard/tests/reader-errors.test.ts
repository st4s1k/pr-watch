// The board's Errors card from a made-up state/errors.json and queue.log lines (the board's part; the runner's: runner/ts/tests/errorwatch.test.mjs):
// how far a bug the triage queued got, which rows are finished, newest first with this Mac's times, and the counts.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { errors } from '../hooks/reader/errors.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const STORE = STATE + '/errors.json'
const NOW = new Date(2026, 9, 6, 21, 0)
const TAKEN = '2026-10-06T21:00:00'
const TITLE = 'Background reviews may run git log.'

// A record as the runner's errors loop keeps it (runner/ts/errorstore.ts): taken at TAKEN, failing since 17:00 UTC
const entry = (id: string, more: Record<string, unknown> = {}) => ({ id, severity: 'warning', source: 'background reviews',
  message: 'record ' + id, detail: 'd', link: null, failingSince: '2026-10-06T17:00:00Z', taken: TAKEN, untaken: null, outcome: null, ...more })
// What the triage decided: its kind and words (a bug's or an already queued one's words are the item's title)
const outcome = (kind: string, text: string, at = TAKEN) =>
  ({ kind, text, title: ['bug', 'already', 'back'].includes(kind) ? text : null, at })

const INBOX = TOOLS + '/inbox/bugs'
const DONE = INBOX + '/done'
const read = (entries: object[], log: string[] = [], now = NOW, done: Record<string, string> = {}, mtimes: Record<string, number> = {}) =>
  errors(fakeIo({ files: { [STORE]: JSON.stringify(entries), ...done }, mtimes, now }), STORE, log, INBOX)

// A UTC time as this Mac's HH:MM
const local = (utc: string) => new Date(utc).toTimeString().slice(0, 5)

// Where a bug queued at TAKEN is after these lines, and whether it is finished
async function status(...lines: string[]) {
  const [rows] = await read([{ id: 'a', taken: TAKEN, outcome: outcome('bug', TITLE) }], lines)
  return [rows[0]!.status, rows[0]!.done]
}

test("a queued bug is followed through the bug runner's lines", async () => {
  const start = `2026-10-06 21:10 [bugs] start: ${TITLE}`
  const ready = `2026-10-06 21:20 [bugs]   build session: READY abcdef1234 ${TITLE} · 1.00 M units since x (40 replies)`
  const nothing = '2026-10-06 21:22 [bugs]   nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)'
  const parked = `2026-10-06 21:30 [bugs]   parked "${TITLE}": it still does not parse after a fix session (Waiting for the maintainer)`
  expect(await status()).toEqual(['queued', false])
  expect(await status(start)).toEqual(['building', false])
  expect(await status(start, ready, '2026-10-06 21:21 [bugs]   pushed abcdef1 to main')).toEqual(['shipping', false])
  expect(await status(start, ready, '2026-10-06 21:21 [bugs] start: Another bug. (while the item before is tested)',
    '2026-10-06 21:24 [bugs]   released v1.88.1')).toEqual(['fixed in v1.88.1', true])
  expect(await status(start, ready, nothing)).toEqual(['pushed', false])
  expect(await status(start, ready, nothing, '2026-10-06 22:00   released v1.89.0')).toEqual(['fixed in v1.89.0', true])
  expect(await status(start, '2026-10-06 21:12 [bugs] stopping: the build session did not finish')).toEqual(['queued', false])
  expect(await status(start, ready, parked)).toEqual(['parked', true])
})

test("only the bug runner's lines after the record was taken count", async () => {
  expect(await status(`2026-10-06 20:10 [bugs] start: ${TITLE}`)).toEqual(['queued', false])               // before: another
  expect(await status(`2026-10-06 21:10 start: ${TITLE}`)).toEqual(['queued', false])                      // the feature runner's
  expect(await status(`2026-10-06 21:10 [bugs] start: ${TITLE.slice(0, -1)}`)).toEqual(['building', false])   // its . or not
})

test('one with no word yet is being looked at, one given back comes again, any word but bug is done, a queued bug is not', async () => {
  const [rows] = await read([entry('a', { outcome: outcome('known', 'the nightly restart') }), entry('b', { untaken: TAKEN }),
    entry('c', { outcome: outcome('bug', TITLE) }), entry('d'), entry('e', { outcome: outcome('already', TITLE) }),
    entry('f', { outcome: outcome('network', 'GitHub did not answer') })])
  expect(rows.map((r) => [r.id, r.status, r.done])).toEqual([['a', 'done', true], ['b', 'again in the next batch', false],
    ['c', 'queued', false], ['d', 'being looked at', false], ['e', 'done', true], ['f', 'done', true]])
})

test('a record failing again is a new row, newest first, the old one kept', async () => {
  const [rows] = await read([entry('a', { outcome: outcome('network', 'x') }),
    entry('a', { failingSince: '2026-10-06T21:05:00Z', taken: '2026-10-06T21:11:00' })], [], new Date(2026, 9, 6, 21, 11))
  expect(rows.map((r) => [r.id, r.status])).toEqual([['a', 'being looked at'], ['a', 'done']])
  expect(rows.map((r) => r.time.slice(-5))).toEqual([local('2026-10-06T21:05:00Z'), local('2026-10-06T17:00:00Z')])
})

test("the board's rows are newest first, with this Mac's times, and the counts", async () => {
  const [rows, counts] = await read([entry('a', { outcome: outcome('network', 'x') }), entry('b'),
    entry('c', { failingSince: '2026-10-06T19:30:00Z', taken: '2026-10-06T21:11:00' })], [], new Date(2026, 9, 6, 21, 11))
  expect(rows.map((r) => [r.id, r.status, r.done])).toEqual([['c', 'being looked at', false], ['a', 'done', true], ['b', 'being looked at', false]])
  expect(rows[0]!.time).toEndWith(local('2026-10-06T19:30:00Z'))
  expect(counts).toEqual({ handled_today: 1, in_progress: 2, done: 1, came_back: 0 })
})

test('one that came back is followed like a bug, and counted when it came back in the last 7 days', async () => {
  const back = (id: string, at: string) => entry(id, { outcome: { ...outcome('back', TITLE, at), fix: 'Reviews run git log.', fixedIn: 'v1.156.3' } })
  const [rows, counts] = await read([back('a', TAKEN), back('b', '2026-09-28T21:00:00'), entry('c', { outcome: outcome('bug', 'Another.') })],
    [`2026-10-06 21:10 [bugs] start: ${TITLE}`])
  expect(rows.map((r) => [r.id, r.status, r.done])).toEqual([['a', 'building', false], ['b', 'building', false], ['c', 'queued', false]])
  expect(rows[0]!.outcome).toMatchObject({ kind: 'back', fixedIn: 'v1.156.3', fix: 'Reviews run git log.' })
  expect(counts.came_back).toBe(1)                                              // b came back 8 days ago: not this week
})

// A bug dropped and queued again under a new title (2026-10-13: api #196's two errors said "bug queued" for ever)
const OLD = 'A long message from your session still reaches the review.'
const NEW = 'A review or a message from your session starts even when its text is long.'
const ship = (title: string) => [`2026-10-06 21:40 [bugs] start: ${title}`,
  `2026-10-06 21:50 [bugs]   build session: READY abcdef1234 ${title} · 1.00 M units since x (40 replies)`,
  '2026-10-06 21:55 [bugs]   released v1.152.2']
const dropped = (...queued: string[]) => `2026-10-06 21:29 [bugs] WORK.md: queued dropped ${OLD.slice(0, -1)}; ${queued.join('; ')}`
const follows = async (log: string[], done: Record<string, string> = {}, mtimes: Record<string, number> = {}) => {
  const [rows] = await read([entry('a', { outcome: outcome('bug', OLD) })], log, NOW, done, mtimes)
  return [rows[0]!.status, rows[0]!.done, rows[0]!.queuedAs]
}

test('a drop and its same-named item: the record follows the new title to its release', async () => {
  const done = { [DONE + '/remove-tmux-long.txt']: OLD.slice(0, -1) + '\n', [DONE + '/02-tmux-long.item']: `**${NEW}** *(S · bug)* Why.\n`,
    [DONE + '/03-other.item']: '**Another bug.** *(S · bug)* x\n' }
  expect(await follows([dropped(NEW, 'Another bug.')], done)).toEqual(['queued', false, NEW.slice(0, -1)])
  expect(await follows([dropped(NEW, 'Another bug.'), ...ship(NEW)], done)).toEqual(['fixed in v1.152.2', true, NEW.slice(0, -1)])
  expect(await follows([dropped(NEW), ...ship(OLD)], done)).toEqual(['queued', false, NEW.slice(0, -1)])   // the old title no more
})

test('a drop and an item of another name written in the same moment, as inbox-apply pairs them', async () => {
  const at = new Date(2026, 9, 6, 21, 27).getTime()
  const done = { [DONE + '/remove-worktree-read.txt']: OLD.slice(0, -1), [DONE + '/08-fix-sent.item']: `**${NEW}** *(M · bug)* x`,
    [DONE + '/01-later.item']: '**Another bug.** *(S · bug)* x' }
  const mtimes = { [DONE + '/remove-worktree-read.txt']: at, [DONE + '/08-fix-sent.item']: at, [DONE + '/01-later.item']: at + 3600_000 }
  expect(await follows([dropped('Another bug.', NEW), ...ship(NEW)], done, mtimes)).toEqual(['fixed in v1.152.2', true, NEW.slice(0, -1)])
  expect(await follows([dropped('Another bug.'), ...ship('Another bug.')], done, mtimes)).toEqual(['dropped', true, undefined])   // not in that change
})

test('a drop alone is dropped and done; one never dropped, or dropped before it was taken, is followed as before', async () => {
  expect(await follows([dropped('Another bug.')])).toEqual(['dropped', true, undefined])
  expect(await follows([dropped('Another bug.'), `2026-10-06 21:40 [bugs] start: ${OLD}`])).toEqual(['building', false, undefined])
  expect(await follows(['2026-10-06 21:29 [bugs] WORK.md: queued dropped Something else; Another bug.', `2026-10-06 21:40 [bugs] start: ${OLD}`]))
    .toEqual(['building', false, undefined])
  expect(await follows([dropped('x').replace('21:29', '20:29')])).toEqual(['queued', false, undefined])
  expect(await follows([dropped(OLD)], { [DONE + '/remove-a.txt']: OLD.slice(0, -1), [DONE + '/01-a.item']: `**${OLD}**` }))
    .toEqual(['queued', false, undefined])                                                   // queued again as it was
})

test('a removal named like the item it drops: that old item is no new one; a short title start is enough', async () => {
  const done = { [DONE + '/remove-tell.txt']: OLD.slice(0, -1), [DONE + '/30-tell.item']: `**${OLD}** *(S · bug)* x` }
  expect(await follows([dropped('Another bug.')], done)).toEqual(['dropped', true, undefined])
  const again = { ...done, [DONE + '/02-tell-again.item']: `**${NEW}** *(S · bug)* x` }
  expect(await follows([dropped(NEW)], again)).toEqual(['queued', false, NEW.slice(0, -1)])
  const short = `2026-10-06 21:29 [bugs] WORK.md: queued dropped A long message; ${NEW}`
  expect(await follows([short], { ...again, [DONE + '/remove-tell.txt']: 'A long message' })).toEqual(['queued', false, NEW.slice(0, -1)])
})

test("the groom's removal comes with no item; a change not yet moved to done/ is read in the inbox", async () => {
  expect(await follows([dropped(NEW)], { [DONE + '/remove-groom-a-long.txt']: OLD.slice(0, -1), [DONE + '/02-x.item']: `**${NEW}**` }))
    .toEqual(['dropped', true, undefined])
  expect(await follows([dropped(NEW)], { [INBOX + '/remove-tmux-long.txt']: OLD.slice(0, -1), [INBOX + '/02-tmux-long.item']: `**${NEW}**` }))
    .toEqual(['queued', false, NEW.slice(0, -1)])
})

test('dropped twice: the record follows the last title', async () => {
  const LAST = 'Long messages reach the review whole.'
  const done = { [DONE + '/remove-a.txt']: OLD.slice(0, -1), [DONE + '/01-a.item']: `**${NEW}**`,
    [DONE + '/remove-b.txt']: NEW, [DONE + '/01-b.item']: `**${LAST}**` }
  const again = `2026-10-06 21:35 [bugs] WORK.md: queued dropped ${NEW}; ${LAST}`
  expect(await follows([dropped(NEW), again, ...ship(LAST)], done)).toEqual(['fixed in v1.152.2', true, LAST.slice(0, -1)])
})

// A made-up git on main: its commits (sha, seconds, subject, body) and the tags holding a commit
const git = (commits: string[][], tags: Record<string, string> = {}) => (argv: string[]) => {
  if (argv.includes('log')) return commits.map((c) => c.join('\x1f') + '\x1e').join('\n')
  if (argv.includes('tag')) return tags[argv[argv.indexOf('--contains') + 1]!] ?? ''
  return undefined
}
const secs = (iso: string) => String(new Date(iso).getTime() / 1000)
const MARKER = TOOLS + '/queue/migrated-bugs.txt'              // the bug folder is in use
const BUG = (title: string, more = '') => `**${title}** *(S · bug)* ${more}\n`
// <queued>: the texts of the item files in queue/bugs/ (default: the item's own); <marker>: the folder is in use
const land = async (title: string, commits: string[][], tags: Record<string, string> = {}, files: Record<string, string> = {},
  queued: string[] = [BUG(title)], id = 'a', marker = true) => {
  const e = [{ id, taken: TAKEN, outcome: outcome('bug', title) }]
  const items = Object.fromEntries(queued.map((text, i) => [TOOLS + '/queue/bugs/item-' + i + '.item', text]))
  const world = { [STORE]: JSON.stringify(e), ...(marker ? { [MARKER]: '' } : {}), ...items, ...files }
  const [rows] = await errors(fakeIo({ files: world, now: NOW, runs: git(commits, tags) }), STORE, [], INBOX)
  return [rows[0]!.status, rows[0]!.done]
}
const AFTER = secs('2026-10-07T12:00:00')

test('a bug landed by hand or from the cloud is fixed in the release holding it', async () => {
  const t = 'A running fix session gets the new words.'
  expect(await land(t, [['c1', AFTER, t]], { c1: 'v1.175.0\nv1.176.0' })).toEqual(['fixed in v1.175.0', true])
  expect(await land(t, [['c1', AFTER, t]])).toEqual(['fixed, not released yet', true])
  expect(await land(t, [['c1', secs('2026-10-01T12:00:00'), t]])).toEqual(['queued', false])       // before it was taken
  expect(await land(t, [['c3', AFTER, 'Another title.']])).toEqual(['queued', false])               // a title still in queue/bugs
})

// The maintainer, 2026-10-19: "are these always here?", on three bugs that ended under another title or by hand
const ID = '1247a2c96ec2'

test('a bug shipped under a new title is followed by its error record in the commit', async () => {
  const t = 'A conflict pass is refused `git merge-tree --write-tree`.'
  const shipped = ['c1', AFTER, 'A conflict pass may run its trial merge', `Error ${ID}: the trial merge was refused.`]
  expect(await land(t, [shipped], { c1: 'v1.174.6' }, {}, [BUG('Another bug.')], ID)).toEqual(['fixed in v1.174.6', true])
  const other = ['c1', AFTER, 'Another fix', 'Error 1247a2c96ec2f: not this one.']       // a longer id is another record
  expect(await land(t, [other], {}, {}, [BUG(t)], ID)).toEqual(['queued', false])
})

test('a queued bug gone from the item files with no commit is dropped', async () => {
  const t = 'A fix session reads its ticket whole when rtk shortens command output.'
  expect(await land(t, [], {}, {}, [BUG('Another bug.')])).toEqual(['dropped', true])
  expect(await land(t, [], {}, {}, [BUG(t)])).toEqual(['queued', false])
  expect(await land(t, [], {}, {}, [BUG('A fix session reads its ticket whole\n   when rtk shortens command output.')])).toEqual(['queued', false])
  expect(await land(t, [], {}, { [INBOX + '/03-error-a.item']: BUG(t) }, [])).toEqual(['queued', false])
  expect(await land(t, [], {}, {}, [BUG('Its new title.', `Error record: ${ID}.`)], ID)).toEqual(['queued', false])
  expect(await land(t, [], {}, {}, [], 'a', false)).toEqual(['queued', false])               // the folder not in use yet: no word
})

test('a queued bug held by a pair in dev/queue/bugs is not dropped', async () => {
  const t = 'A fix session reads its ticket whole when rtk shortens command output.'
  const json = JSON.stringify({ id: 'p', title: t, size: 'S', kind: 'bug', lane: 'bugs', content: ['items/p.md'] })
  const held = { [TOOLS + '/queue/bugs/p.json']: json, [TOOLS + '/queue/items/p.md']: 'Words of it.\n' }
  expect(await land(t, [], {}, held, [])).toEqual(['queued', false])
  expect(await land(t, [], {}, { [TOOLS + '/queue/parked/bugs/p.json']: json, [TOOLS + '/queue/items/p.md']: 'x\n' }, []))
    .toEqual(['queued', false])                                                    // a parked one too
  expect(await land(t, [], {}, { [TOOLS + '/queue/bugs/p.json']: json }, [])).toEqual(['queued', false])   // its .md missing: still its title
})

test('a tools-lane bug stays queued while its item is in queue/tools or queue/parked/tools', async () => {
  const t = 'A runner stop is an Errors row.'
  const item = BUG(t)
  expect(await land(t, [], {}, { [TOOLS + '/queue/tools/error-a.item']: item }, [])).toEqual(['queued', false])
  expect(await land(t, [], {}, { [TOOLS + '/queue/parked/tools/error-a.item']: item }, [])).toEqual(['queued', false])
  expect(await land(t, [], {}, {}, [])).toEqual(['dropped', true])
})

test('a runner error row has its lane, and its failing time before the taken time', async () => {
  const [rows] = await read([entry('runner-aaaaaaaaaaaa', { lane: 'tools', failingSince: '2026-10-06T20:30:00', source: 'Tests runner' }),
    entry('b', { failingSince: null })])
  expect(rows.map((r) => [r.lane, r.time, r.source])).toEqual([['tools', '20:30', 'Tests runner'], [undefined, '21:00', 'background reviews']])
})
