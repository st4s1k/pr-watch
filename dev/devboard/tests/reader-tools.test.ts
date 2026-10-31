// The reader's dev tools (what /progress prints and the runner's gate reads): the queue folder's items with the item being
// built first, the item in flight with its stage and note from state/tools-flight.json, and the tools runner's state from its
// own queue.log lines and its process. The four stages, the minutes and the pause are the window's own (Rust:
// board-window/tests/toolsflight.rs). Nothing real is read: made-up item files, records and files.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Tools } from '../hooks/model.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { inboxItem } from '../hooks/reader/items.ts'
import { tools, toolsFlight, toolsQueue } from '../hooks/reader/tools.ts'
import { fakeIo, STATE } from './world.ts'

const TEXTS = ['**The item being built.** *(M · feature)* Text.\n   More text.\n', '**A small one.** *(S · polish)* Text.\n']
const FOUND = TEXTS.map((text) => ({ item: inboxItem(text)!, text }))      // the queue folder's two items
const FLIGHT = STATE + '/tools-flight.json'
const next = (q: Tools['queue']) => q.next.map((i) => [i.n, i.title, i.building])

test('the item being built is first and marked', () => {
  const q = toolsQueue(FOUND, { item: 'The item being built.', size: 'M', kind: 'feature', stage: 'check' })
  expect(next(q)).toEqual([[1, 'The item being built', true], [2, 'A small one', false]])
  expect(q.count).toBe(2)
})

test('once it waits to merge it is no queue item, wherever its file is', () => {
  expect(next(toolsQueue(FOUND, { item: 'The item being built', stage: 'merge' }))).toEqual([[1, 'A small one', false]])
})

test('nothing in flight: the queue as written', () => {
  const q = toolsQueue(FOUND, null)
  expect(q.next.map((i) => i.title)).toEqual(['The item being built', 'A small one'])
  expect(q.next[1]!.size).toBe('S')
  expect(toolsQueue([], null)).toEqual({ next: [], count: 0 })
})

test('a record with no item, or no file, is nothing in flight', async () => {
  const flightOf = async (files: Record<string, string>) => {
    const io = fakeIo({ files })
    return (await tools(io, filesOf(io), [], [])).flight
  }
  expect(await flightOf({})).toBeNull()
  expect(await flightOf({ [FLIGHT]: '{}' })).toBeNull()
  expect(toolsFlight(null)).toBeNull()
  expect(toolsFlight({ item: 'x.', stage: 'check', note: 'n', branch: 'b' })).toEqual({ item: 'x', stage: 'check', note: 'n' })
  expect(toolsFlight({ item: 'x.' })!.stage).toBe('build')                    // a record with no stage is at its build
})

test('done: no item in flight any more (it shows under Done)', async () => {
  const done = { item: 'x.', stage: 'done', since: '2026-10-07T09:00:00', at: { build: '2026-10-07T08:00:00', done: '2026-10-07T09:00:00' } }
  expect(toolsFlight(done)).toBeNull()
  const io = fakeIo({ files: { [FLIGHT]: JSON.stringify(done) } })
  expect((await tools(io, filesOf(io), [], [])).flight).toBeNull()
})

const proc = (pid: string, ppid: string, secs: number, command: string): Proc => ({ pid, ppid, secs, command })
const TABLE = [proc('7001', '1', 600, '/bin/bash /x/runner/tools-runner.sh loop')]
const NONE = [proc('1', '0', 600, '/sbin/launchd')]    // a table without it

// The tools runner's state, from its own lines ("[tools] " each), its process and the record of its item; <marks>:
// the files in state/ (.tools-idle, STOP-tools, .restart-pr-watch-tools-runner)
async function runnerOf(lines: string[], table = NONE, record?: Record<string, string>, marks: string[] = []) {
  const files: Record<string, string> = Object.fromEntries(marks.map((m) => [STATE + '/' + m, '']))
  if (record) files[FLIGHT] = JSON.stringify(record)
  const io = fakeIo({ files })
  const log = [...lines.map((l, i) => '2026-10-07 01:0' + i + ' [tools] ' + l), '2026-10-07 01:09 start: a feature']
  return (await tools(io, filesOf(io), log, table)).runner!
}

test('running, building, waiting, stopping, paused, restarting', async () => {
  const building = { item: 'An item.', stage: 'check', by: 'runner' }
  expect((await runnerOf(['started: x'], TABLE)).state).toBe('running')
  const b = await runnerOf(['started: x', 'start: An item.'], TABLE, building)
  expect([b.state, b.item]).toEqual(['building', 'An item'])
  expect((await runnerOf(['started: x'], TABLE, { ...building, by: 'hand' })).state).toBe('running')     // someone else's build
  const idle = ['.tools-idle']
  expect((await runnerOf(["the tools' queue is empty: waiting for an item"], TABLE, undefined, idle)).state).toBe('waiting')
  expect((await runnerOf(['paused by the usage gate; looking again in 30 min'], TABLE, undefined, idle)).state).toBe('paused')
  const stop = [...idle, 'STOP-tools']
  expect((await runnerOf(['start: x'], TABLE, undefined, stop)).state).toBe('stopping')
  expect((await runnerOf(['start: x'], TABLE, undefined, [...stop, '.restart-pr-watch-tools-runner'])).state).toBe('restarting')
})

test("paused by the usage gate: when its room comes, from its own note, never another runner's", async () => {
  const note = (room: string) => 'Build waits for room: the builds used 6.3 % today. Room about ' + room + '.'
  const log = [note('08:26'), '2026-10-20 03:25 [bugs] paused by the usage gate; looking again in 30 min',
    note('07:10'), '2026-10-20 03:25 paused by the usage gate; looking again in 30 min',
    note('06:59'), '2026-10-20 03:25 [tools] paused by the usage gate; looking again in 30 min']
  const io = fakeIo()
  const r = (await tools(io, filesOf(io), log, TABLE)).runner!
  expect([r.state, r.paused]).toEqual(['paused', { until: '06:59', next_look: '03:55' }])
  expect((await runnerOf(['started: x'], TABLE)).paused).toBeNull()
})

test('gone: off, or stopped with its reason', async () => {
  expect((await runnerOf([])).state).toBe('off')                                                       // never started
  const you = await runnerOf(['started: x', 'stopped (STOP-tools file)'])                              // stop-tools: the board says amber
  expect([you.state, you.stopped?.why]).toEqual(['stopped', 'stopped (STOP-tools file)'])
  const s = await runnerOf(['started: x', 'start: An item.', 'stopping: no worktree at y'])
  expect([s.state, s.stopped?.why, s.stopped?.item]).toEqual(['stopped', 'no worktree at y', 'An item.'])
  const gone = await runnerOf(['stopping: an old stop', 'started: x', 'start: An item.'])                // gone after a restart
  expect([gone.state, gone.stopped?.why]).toEqual(['stopped', 'it ended with no word of its own (last: start: An item.)'])
})
