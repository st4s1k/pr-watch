// What the tools runner delivered today: the tools' main's own "work.md: <title> done (<sha>)" commits, each at its
// commit's time, newest first; other commits and other days left out. Nothing real is read: made-up git log lines.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { hm, isoSeconds } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { tools } from '../hooks/reader/tools.ts'
import { doneToday, toolsDone } from '../hooks/reader/toolsdone.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 12, 16, 0)
const at = (day: number, h: number, m: number) => isoSeconds(new Date(2026, 9, day, h, m, 45))
const LOG = [
  at(12, 15, 30) + "\twork.md: The queues' pause line says when builds go on. done (fabd493)",
  at(12, 14, 48) + '\twork.md: groomed by the runner (the queue rule)',
  at(12, 14, 48) + '\twork.md: A runner that waits says what for, in queue.log and on its In flight card. done (5f87349)',
  at(12, 14, 40) + '\tA runner that waits says what for, in queue.log and on its In flight card.',   // the item's own commit
  at(12, 14, 10) + '\twork.md: Mark done (by hand) items. done (abc1234)',                         // " done (" in its title
  at(12, 13, 57) + '\twork.md: The In flight bar is one unbroken bar. done (fe251d2)',              // merged by hand: the same
  at(11, 23, 50) + "\twork.md: Yesterday's item. done (1234567)",
].join('\n')
const isLog = (argv: string[]) => argv[0] === 'git' && argv.includes('log')

test("today's done commits, newest first, each its title, its time and its commit", () => {
  expect(doneToday(LOG, NOW)).toEqual([
    { title: "The queues' pause line says when builds go on", time: '15:30', sha: 'fabd493' },
    { title: 'A runner that waits says what for, in queue.log and on its In flight card', time: '14:48', sha: '5f87349' },
    { title: 'Mark done (by hand) items', time: '14:10', sha: 'abc1234' },
    { title: 'The In flight bar is one unbroken bar', time: '13:57', sha: 'fe251d2' },
  ])
})

test("a time with its zone, as git writes it, is said in the Mac's own", () => {
  expect(doneToday('2026-10-12T12:30:00+00:00\twork.md: An item. done (abc1234)', NOW)[0]?.time)
    .toBe(hm(new Date(Date.UTC(2026, 9, 12, 12, 30))))
})

test('nothing done today: none', () => {
  expect(doneToday('', NOW)).toEqual([])
  expect(doneToday(LOG, new Date(2026, 9, 13, 9, 0))).toEqual([])
})

test("read from the tools' main in their live folder, since the day began", async () => {
  const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined) })
  expect((await toolsDone(io)).map((x) => x.sha)).toEqual(['fabd493', '5f87349', 'abc1234', 'fe251d2'])
  expect(io.ran.find(isLog)).toEqual(['git', '-C', TOOLS, 'log', '--branches=main', '--remotes=origin/main',
    '--since=2026-10-12T00:00:00', '--format=%cI%x09%s'])
  expect((await tools(io, filesOf(io), [], [])).done?.map((x) => x.time)).toEqual(['15:30', '14:48', '14:10', '13:57'])
  const none = fakeIo({ now: NOW })                                          // git said nothing, or failed
  expect((await tools(none, filesOf(none), [], [])).done).toEqual([])
})

test('an item merged that waits for the runners\' restart is not done yet: it shows once it went live', async () => {
  const doneWith = async (stage: string) => {
    const record = { item: "The queues' pause line says when builds go on.", stage, since: '2026-10-12T15:30:50' }
    const io = fakeIo({ now: NOW, runs: (argv) => (isLog(argv) ? LOG : undefined), files: { [STATE + '/tools-flight.json']: JSON.stringify(record) } })
    return (await tools(io, filesOf(io), [], [])).done?.map((x) => x.sha)
  }
  expect(await doneWith('live')).toEqual(['5f87349', 'abc1234', 'fe251d2'])
  expect(await doneWith('done')).toEqual(['fabd493', '5f87349', 'abc1234', 'fe251d2'])
})
