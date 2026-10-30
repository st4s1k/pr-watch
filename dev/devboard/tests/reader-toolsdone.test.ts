// What the tools runner delivered since you last pressed Mark all seen: the `queue` branch's "done: <title> (<sha>)"
// and "part: <title> (<sha>)" commits, each at its commit's time, newest first; other commits and older ones left out.
// Never pressed: since midnight. Nothing real is read: made-up git log lines.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { hm, isoSeconds } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { tools } from '../hooks/reader/tools.ts'
import { laneFile } from '../hooks/reader/lanestate.ts'
import { doneSince, toolsDone } from '../hooks/reader/toolsdone.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 12, 16, 0)
const MIDNIGHT = new Date(2026, 9, 12)
const at = (day: number, h: number, m: number) => isoSeconds(new Date(2026, 9, day, h, m, 45))
const LOG = [
  at(12, 15, 30) + "\tdone: The queues' pause line says when builds go on. (fabd493)",
  at(12, 14, 48) + '\tqueue: groomed by the runner (the queue rule)',
  at(12, 14, 48) + '\tdone: A runner that waits says what for, in queue.log and on its In flight card. (5f87349)',
  at(12, 14, 40) + '\tA runner that waits says what for, in queue.log and on its In flight card.',   // the item's own commit
  at(12, 14, 10) + '\tdone: Mark done (by hand) items. (abc1234)',                         // " done (" in its title
  at(12, 13, 57) + '\tdone: The In flight bar is one unbroken bar. (fe251d2)',              // merged by hand: the same
  at(11, 23, 50) + "\tdone: Yesterday's item. (1234567)",
].join('\n')
const isLog = (argv: string[]) => argv[0] === 'git' && argv.includes('log')
const seenAt = (iso: string) => ({ [STATE + '/' + laneFile('tools')]: JSON.stringify({ doneSeen: iso + '\n' }) })

test('the done commits since a time, newest first, each its title, its time and its commit', () => {
  expect(doneSince(LOG, MIDNIGHT, NOW)).toEqual([
    { title: "The queues' pause line says when builds go on", time: '15:30', sha: 'fabd493' },
    { title: 'A runner that waits says what for, in queue.log and on its In flight card', time: '14:48', sha: '5f87349' },
    { title: 'Mark done (by hand) items', time: '14:10', sha: 'abc1234' },
    { title: 'The In flight bar is one unbroken bar', time: '13:57', sha: 'fe251d2' },
  ])
  expect(doneSince(LOG, new Date(2026, 9, 12, 14, 30), NOW).map((x) => x.sha)).toEqual(['fabd493', '5f87349'])
})

test('one from an earlier day says its day too, as Released does', () => {
  expect(doneSince(LOG, new Date(2026, 9, 11, 9, 0), NOW).at(-1)).toEqual({ title: "Yesterday's item", time: 'yesterday 23:50', sha: '1234567' })
})

test("a time with its zone, as git writes it, is said in the Mac's own", () => {
  expect(doneSince('2026-10-12T12:30:00+00:00\tdone: An item. (abc1234)', new Date(2026, 9, 11), NOW)[0]?.time)
    .toBe(hm(new Date(Date.UTC(2026, 9, 12, 12, 30))))
})

test('nothing since: none', () => {
  expect(doneSince('', MIDNIGHT, NOW)).toEqual([])
  expect(doneSince(LOG, new Date(2026, 9, 13), new Date(2026, 9, 13, 9, 0))).toEqual([])
})

test("never pressed: read from the queue branch in their live folder, since the day began", async () => {
  const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined) })
  expect(await toolsDone(io, filesOf(io))).toEqual({ done: expect.any(Array), last: expect.objectContaining({ sha: 'fabd493' }), seen: '' })
  expect((await toolsDone(io, filesOf(io))).done.map((x) => x.sha)).toEqual(['fabd493', '5f87349', 'abc1234', 'fe251d2'])
  expect(io.ran.find(isLog)).toEqual(['git', '-C', TOOLS, 'log', '--branches=queue', '--remotes=origin/queue',
    '--since=2026-10-12T00:00:00', '--format=%cI%x09%s', '--', ':(top)done/tools', ':(top)tools'])   // not the other lanes' done: commits
  expect((await tools(io, filesOf(io), [], [])).done?.map((x) => x.time)).toEqual(['15:30', '14:48', '14:10', '13:57'])
  const none = fakeIo({ now: NOW })                                          // git said nothing, or failed
  expect((await tools(none, filesOf(none), [], [])).done).toEqual([])
})

test('pressed today: only what went live after it; the last one today is kept for Last done', async () => {
  const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files: seenAt('2026-10-12T14:30:00') })
  const read = await toolsDone(io, filesOf(io))
  expect([read.done.map((x) => x.sha), read.last?.sha, read.seen]).toEqual([['fabd493', '5f87349'], 'fabd493', '14:30'])
  expect(io.ran.find(isLog)).toContain('--since=2026-10-12T00:00:00')     // the day's start: Last done still reads today's
  const after = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files: seenAt('2026-10-12T15:45:10') })
  const t = await tools(after, filesOf(after), [], [])
  expect([t.done, t.last?.title, t.seen]).toEqual([[], "The queues' pause line says when builds go on", '15:45'])
})

test('pressed on an earlier day: everything since, never time-erased at midnight', async () => {
  const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files: seenAt('2026-10-11T09:00:00') })
  const read = await toolsDone(io, filesOf(io))
  expect([read.done.map((x) => x.sha), read.seen]).toEqual([['fabd493', '5f87349', 'abc1234', 'fe251d2', '1234567'], 'yesterday 09:00'])
  expect(io.ran.find(isLog)).toContain('--since=2026-10-11T09:00:00')
})

test('an item merged that waits for the runners\' restart is not done yet: it shows once it went live', async () => {
  const doneWith = async (stage: string) => {
    const record = { item: "The queues' pause line says when builds go on.", stage, since: '2026-10-12T15:30:50' }
    const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files: { [STATE + '/tools-flight.json']: JSON.stringify(record) } })
    const t = await tools(io, filesOf(io), [], [])
    return [t.done?.map((x) => x.sha), t.last?.sha]
  }
  expect(await doneWith('live')).toEqual([['5f87349', 'abc1234', 'fe251d2'], '5f87349'])
  expect(await doneWith('done')).toEqual([['fabd493', '5f87349', 'abc1234', 'fe251d2'], 'fabd493'])
})

test("a part built lists in Done too, with its sha; the same sha twice shows once", () => {
  const log = [at(12, 19, 23) + '\tpart: A big item, part 2 (c0ffee1)', at(12, 15, 30) + '\tdone: Twice (fabd493)',
    at(12, 15, 29) + '\tdone: Twice (fabd493)', at(12, 10, 0) + '\tqueue: something else (aaaaaaa)'].join('\n')
  const io = fakeIo({ now: new Date(2026, 9, 12, 20, 0), runs: (argv) => (isLog(argv) ? log : undefined) })
  return toolsDone(io, filesOf(io)).then((read) => {
    expect(read.done.map((x) => [x.time, x.title, x.sha])).toEqual([['19:23', 'A big item, part 2', 'c0ffee1'], ['15:30', 'Twice', 'fabd493']])
  })
})

test("a done item's text is read from its file in done/<lane>, by its title; none without the file", async () => {
  const json = JSON.stringify({ id: 'p', title: 'Mark done (by hand) items.', size: 'S', kind: 'behaviour', lane: 'tools', content: ['items/p.md'] })
  const files = { [TOOLS + '/queue/done/tools/p.json']: json, [TOOLS + '/queue/items/p.md']: 'Why: words.\n' }
  const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files })
  const done = (await toolsDone(io, filesOf(io))).done
  expect(done.find((x) => x.sha === 'abc1234')?.md).toBe('Why: words.')
  expect(done.find((x) => x.sha === 'fe251d2')?.md).toBeUndefined()
})
