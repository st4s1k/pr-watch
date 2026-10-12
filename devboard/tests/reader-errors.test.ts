// The board's Errors card from a made-up state/errors.json and queue.log lines (the board's part of test_errorwatch.py):
// how far a bug the triage queued got, which rows are finished, newest first with this Mac's times, and the counts.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { errors } from '../hooks/reader/errors.ts'
import { fakeIo, STATE } from './world.ts'

const STORE = STATE + '/errors.json'
const NOW = new Date(2026, 9, 6, 21, 0)
const TAKEN = '2026-10-06T21:00:00'
const TITLE = 'Background reviews may run git log.'

// A record as the runner's errors loop keeps it (runner/errorstore.py): taken at TAKEN, failing since 17:00 UTC
const entry = (id: string, more: Record<string, unknown> = {}) => ({ id, severity: 'warning', source: 'background reviews',
  message: 'record ' + id, detail: 'd', link: null, failingSince: '2026-10-06T17:00:00Z', taken: TAKEN, untaken: null, outcome: null, ...more })
// What the triage decided: its kind and words (a bug's or an already queued one's words are the item's title)
const outcome = (kind: string, text: string, at = TAKEN) =>
  ({ kind, text, title: ['bug', 'already', 'back'].includes(kind) ? text : null, at })

const read = (entries: object[], log: string[] = [], now = NOW) =>
  errors(fakeIo({ files: { [STORE]: JSON.stringify(entries) }, now }), STORE, log)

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
