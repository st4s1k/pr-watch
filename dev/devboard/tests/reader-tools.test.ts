// The reader's dev tools: work.md's queue with the item being built first, the item in flight's four stages from
// state/tools-flight.json, the tools runner's state from its own queue.log lines and its process, and the plain line.
// Nothing real is read: made-up work.md texts, records and files.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Tools } from '../hooks/model.ts'
import { TOOLS_LANE } from '../hooks/lanes.ts'
import { isoMinutes, plusMinutes } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { doneOn, inList, stages, tools, toolsFlight, toolsQueue, waiting } from '../hooks/reader/tools.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)                // the made-up world's own time
const WORK = '# Tools queue\n\n## Queue (in order)\n\n1. **The item being built.** *(M · feature)* Text.\n   More text.\n'
  + '2. **A small one.** *(S · polish)* Text.\n\n## Done\n\n- **Done before.** *(S · bug)* abc1234.\n'
const FLIGHT = STATE + '/tools-flight.json'
const ago = (m: number) => isoMinutes(plusMinutes(NOW, -m)) + ':00'
const next = (q: Tools['queue']) => q.next.map((i) => [i.n, i.title, i.building])

test('the item being built is first and marked', () => {
  const q = toolsQueue(inList(WORK), { item: 'The item being built.', size: 'M', kind: 'feature', stage: 'check' })
  expect(next(q)).toEqual([[1, 'The item being built', true], [2, 'A small one', false]])
  expect(q.count).toBe(2)
})

test('once it waits to merge it is no queue item, wherever the file lists it', () => {
  expect(next(toolsQueue(inList(WORK), { item: 'The item being built', stage: 'merge' }))).toEqual([[1, 'A small one', false]])
})

test('nothing in flight: the queue as written, done items left out', () => {
  const q = toolsQueue(inList(WORK), null)
  expect(q.next.map((i) => i.title)).toEqual(['The item being built', 'A small one'])
  expect(q.next[1]!.size).toBe('S')
  expect(toolsQueue(inList('# no queue here\n'), null)).toEqual({ next: [], count: 0 })
})

test("the queue is the live file's: items queued after the build's branch was cut show; ones it moved to Done do not", () => {
  const branch = '## Queue (in order)\n\n1. **A small one.** *(S · polish)* Text.\n\n## Done\n\n- **The item being built.** *(M · feature)* abc.\n'
  expect(doneOn(branch)).toEqual(['The item being built'])
  const live = WORK.replace('\n\n## Done', '\n\n3. **Queued while it builds.** *(M · behaviour)* Text.\n\n## Done')
  expect(next(toolsQueue(inList(live), { item: 'Another one.', stage: 'build' }, doneOn(branch))))
    .toEqual([[1, 'Another one', true], [2, 'A small one', false], [3, 'Queued while it builds', false]])
})

test('building: Build runs with its minutes, the rest wait', () => {
  const s = stages(NOW, { item: 'x', stage: 'build', since: ago(12), note: 'the cards' })
  expect(s.map((x) => [x.name, x.state])).toEqual([['Build', 'running'], ['Check', 'waits'], ['Merge', 'waits'], ['Live', 'waits']])
  expect([s[0]!.value, s[0]!.unit, s[0]!.detail]).toEqual(['12', 'min', 'the cards'])
})

test('merge is held with its note, build and check done with how long each took', () => {
  const at = { build: ago(60), check: ago(20), merge: ago(5) }
  const s = stages(NOW, { item: 'x', stage: 'merge', since: at.merge, note: 'waits for the layout switch', at })
  expect(s.map((x) => [x.state, x.value, x.detail])).toEqual([['done', '40', 'built'], ['done', '15', 'passed'],
    ['held', '–', 'waits for the layout switch'], ['waits', '–', "after the runners' restart"]])
})

test('done: every stage done', () => {
  expect([...new Set(stages(NOW, { item: 'x', stage: 'done', since: ago(1) }).map((x) => x.state))]).toEqual(['done'])
})

test('a record with no item, or no file, is nothing in flight', async () => {
  const flightOf = async (files: Record<string, string>) => {
    const io = fakeIo({ files })
    return (await tools(io, filesOf(io), [], [])).flight
  }
  expect(await flightOf({})).toBeNull()
  expect(await flightOf({ [FLIGHT]: '{}' })).toBeNull()
  expect(toolsFlight(NOW, null)).toBeNull()
  const f = toolsFlight(NOW, { item: 'x.', stage: 'check', since: ago(3), branch: 'b', size: 'S', kind: 'polish' })!
  expect([f.item, f.branch, f.since.slice(-5)]).toEqual(['x', 'b', '3 min'])
  expect(f.by).toBe('runner')                                               // who builds it: the tools runner unless said
  expect(f.link).toBe('')
  const link = 'https://claude.ai/code/session_01abc'
  expect(toolsFlight(NOW, { item: 'x.', stage: 'build', since: ago(3), note: 'building in the cloud', link })!.link).toBe(link)
})

test('done: no item in flight any more, nor its clock (it shows under Done)', async () => {
  const done = { item: 'x.', stage: 'done', since: ago(176), at: { build: ago(240), live: ago(200), done: ago(176) } }
  expect(toolsFlight(NOW, done)).toBeNull()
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

test('parked items, and what each asks', async () => {
  const text = WORK.replace('## Done', '## Waiting for the maintainer\n\n- **Parked one.** *(S · bug)* Parked by the tools runner.\n\n## Done')
  expect(waiting(text)).toEqual(['Parked one'])
  expect(waiting(WORK)).toEqual([])
  const io = fakeIo({ files: { [TOOLS + '/work.md']: text } })
  const read = await tools(io, filesOf(io), [], NONE)
  expect(read.waiting).toEqual(['Parked one'])                                                     // the file at the tools root
  expect(read.questions).toEqual([{ title: 'Parked one.', question: 'Parked by the tools runner.', text: '*(S · bug)* Parked by the tools runner.' }])
})

test('a paused build stops its clock at the pause; Resume adds only the time since (held)', () => {
  const record = { item: 'x.', stage: 'build', since: ago(1440 + 22), branch: 'b' }
  const pausedAt = new Date(NOW.getTime() - 1440 * 60000)             // paused 22 min into the build, read a day later
  const f = toolsFlight(NOW, record, pausedAt)!
  expect([f.built, f.stages[0]!.value]).toEqual([22, '22'])
  expect(f.since.endsWith('22 min')).toBe(true)
  expect(toolsFlight(NOW, record)!.built).toBeUndefined()             // not paused: the wall clock
  const resumed = toolsFlight(NOW, { ...record, since: ago(1440 + 30), held: { build: 1440 * 60 } })!   // paused a day, back now
  expect(resumed.stages[0]!.value).toBe('30')
})

test('held at Merge or Live: since when, no running counter (the maintainer, 2026-10-20)', () => {
  const at = { build: ago(60), check: ago(20), merge: ago(5), live: ago(2) }
  for (const [stage, words] of [['merge', 'waits to merge since 11:55'], ['live', 'waits to go live since 11:58']] as const) {
    const f = toolsFlight(NOW, { item: 'x.', stage, since: at[stage], at })!
    expect(f.since).toBe(words.slice(-5))
    const status = TOOLS_LANE.read({ tools: { flight: f } } as BoardData)!.status!
    expect(status.map((x) => ('t' in x ? x.t : '')).join('').trim()).toBe(words)
  }
})

const WAITING = JSON.stringify({ item: 'x', stage: 'live', since: ago(21), note: 'waits: the clone has commits of its own not on GitHub' })
const live = async (note: string, code: number) => {
  const io = fakeIo({ files: { [FLIGHT]: WAITING.replace(/"note":"[^"]*"/, `"note":${JSON.stringify(note)}`) } })
  const run = io.run
  io.run = async (argv) => argv.includes('merge-base') ? { code, out: '', cut: false } : run(argv)
  return (await tools(io, filesOf(io), [], [])).flight!
}

test("live with a clone wait, the clone holds the build: it goes live at the runner's next look", async () => {
  const f = await live('waits: the clone has commits of its own not on GitHub', 0)
  expect(f.note).toBe('waits for the runner')
  expect(f.stages.find((s) => s.name === 'Live')!.detail).toBe("goes live at the runner's next look")
})

test('the clone does not hold it yet, or the runner wrote its own note: the note stays', async () => {
  expect((await live('waits: the clone has commits of its own not on GitHub', 1)).note).toContain('commits of its own')
  expect((await live("waits for the runners' restart", 0)).note).toBe("waits for the runners' restart")
})

// The status line while a fix session works on a failed check: since the failure, not the first check
const checking = (failed?: { what: string; at: string }): Record<string, unknown> => ({ item: 'It', stage: 'check', since: ago(88), at: { check: ago(88) }, ...(failed ? { failed } : {}) })
const statusOf = (record: Record<string, unknown>) => TOOLS_LANE.read({ tools: { flight: toolsFlight(NOW, record), queue: { next: [], count: 0 } } } as unknown as BoardData)!.status!.map((s) => s.t).join('')

test('a failed check with a fix session on it says when it failed and for how long', () => {
  expect(toolsFlight(NOW, checking({ what: 'tests', at: ago(72) }))?.failed).toEqual({ what: 'tests', time: '10:48', min: 72 })
  expect(statusOf(checking({ what: 'tests', at: ago(72) }))).toBe('Check failed 10:48 (tests) · a fix session fixes it · 1 h 12 m')
  expect(statusOf(checking({ what: 'type check', at: ago(9) }))).toBe('Check failed 11:51 (type check) · a fix session fixes it · 9 min')
})

test('no failure: the old "checking since" line; a failure outside Check is not shown', () => {
  expect(statusOf(checking())).toBe('checking since 10:32 · 88 min')
  expect(toolsFlight(NOW, { ...checking({ what: 'tests', at: ago(5) }), stage: 'merge' })!.failed).toBeUndefined()
})
