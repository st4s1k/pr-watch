// The item in flight: its check, push and release from the items' lines (passed, failed, retrying, the other runner's
// tag, nothing to release, parked), what pushes and releases usually take, the next release, the item built and not
// shipped yet, and the four stages with their times. Made-up lines and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { building, laneRunner } from '../hooks/reader/building.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { builtWaiting, medians, nextVersion, shipping } from '../hooks/reader/shipping.ts'
import { fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const BUILT = [
  '2026-10-07 11:00 start: The item. (while the item before is tested)',
  '2026-10-07 11:40   build session: READY abc1234def The item. · 4.20 M units since 2026-10-07T09:00:00Z (150 replies)',
]
const CHECKED = '2026-10-07 11:40   abc1234 parses (the tests job tests its release)'
const PUSHED = '2026-10-07 11:42   pushed abc1234 to main'
const RELEASED = '2026-10-07 11:47   released v1.80.0'

// git as the reader asks it: the subject, the tags (newest first, or containing a commit), the changelog
function git(opts: { contains?: string; added?: boolean; subject?: string; files?: string } = {}) {
  return (argv: string[]) => {
    if (argv.includes('--name-only')) return opts.files ?? 'bin/app.py\nWORK.md\n'
    if (argv.includes('--format=%s')) return opts.subject ?? 'The item. With its story.'
    if (argv.includes('--contains')) return opts.contains ?? ''
    if (argv.includes('--sort=-v:refname')) return 'v1.79.2\nv1.79.1\n'
    if (argv.some((a) => a.endsWith(':CHANGELOG.md'))) return '## Unreleased\n\n' + (opts.added ? '**Added**\n- x\n' : '**Fixed**\n- y\n') + '\n## v1.79.2\n'
    return ''
  }
}
const io = (opts: { contains?: string; added?: boolean; subject?: string; files?: string } = {}) => fakeIo({ now: NOW, runs: git(opts) })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })

test('checked, pushed and released: each stage done, with its version', async () => {
  const s = await shipping(io(), [...BUILT, CHECKED, PUSHED, RELEASED], '', null)
  expect(s).toMatchObject({ commit: 'abc1234', title: 'The item', check: 'done', push: 'done', release: 'done', version: 'v1.80.0', checked_at: '11:40' })
  expect(s?.pushed).toBe('abc1234')
})

test('the hash on main, for the board\'s commit link: none before the push; after a replay over main, the new one', async () => {
  const before = await shipping(io(), [...BUILT, CHECKED], '', null)
  expect(before?.pushed).toBeUndefined()
  expect((await flight(io(), [...BUILT, CHECKED], input({ ship: before })))?.pushed).toBeUndefined()
  const replayed = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 replayed over main: 9f1c2d3', '2026-10-07 11:42   pushed 9f1c2d3 to main']
  const after = await shipping(io(), replayed, '', null)
  expect(after?.pushed).toBe('9f1c2d3')
  expect(await flight(io(), replayed, input({ ship: after }))).toMatchObject({ commit: 'abc1234', pushed: '9f1c2d3' })
})

test('a check that fails, a push that waits for GitHub, a push main moved under', async () => {
  const bad = '2026-10-07 11:40   abc1234 does not parse: bin/a.py bin/b.py'
  expect((await shipping(io(), [...BUILT, bad], '', null))?.check).toBe('failed')
  const retry = '2026-10-07 11:41   push failed (GitHub not reachable): retrying'
  expect((await shipping(io(), [...BUILT, CHECKED, retry], '', null))?.push).toBe('running')
  const moved = '2026-10-07 11:41   main moved under the push: by hand'
  expect((await shipping(io(), [...BUILT, CHECKED, moved], '', null))?.push).toBe('failed')
})

test("a release the other runner's tag took, nothing to release, and a parked item", async () => {
  const taken = await shipping(io({ contains: 'v1.80.1\n' }), [...BUILT, CHECKED, PUSHED], '', null)
  expect([taken?.release, taken?.version]).toEqual(['done', 'v1.80.1'])
  const nothing = await shipping(io(), [...BUILT, CHECKED, PUSHED, '2026-10-07 11:43   nothing to release: no Unreleased section'], '', null)
  expect([nothing?.release, nothing?.later]).toEqual(['waits', true])
  const parked = await shipping(io(), [...BUILT, CHECKED, '2026-10-07 11:44   parked "The item": still failing'], '', null)
  expect(parked?.parked).toBe(true)
  expect(await shipping(io(), BUILT, '', null)).toBeNull()                   // nothing handed to its check yet
})

test('a commit that changed only WORK.md: nothing to release, the Release stage done, no release time', async () => {
  const NOTHING = '2026-10-07 11:43   nothing to release: no Unreleased section'
  const log = [...BUILT, CHECKED, PUSHED, NOTHING]
  const subject = 'Usage tab: already shipped in v1.217.0, its queue entry dropped'
  const said = await shipping(io({ subject, files: 'WORK.md\n' }), log, '', null)
  expect(said).toMatchObject({ release: 'done', nothing: true, shipped_in: 'v1.217.0' })
  const card = await flight(io({ subject, files: 'WORK.md\n' }), log, input({ ship: said }))
  expect(card?.release_eta).toBe('')
  expect(card?.stages[3]).toMatchObject({ state: 'done', detail: 'nothing to release · already shipped in v1.217.0' })
  const bare = await shipping(io({ files: 'WORK.md\n' }), log, '', null)
  const card2 = await flight(io({ files: 'WORK.md\n' }), log, input({ ship: bare }))
  expect(card2?.stages[3]).toMatchObject({ state: 'done', detail: 'nothing to release' })
  const app = await shipping(io(), log, '', null)                    // app files changed: ships with the next release
  const card3 = await flight(io(), log, input({ ship: app }))
  expect(card3?.stages[3]).toMatchObject({ state: 'waits', detail: 'with the next release' })
})

test('a release being cut runs; the next release is minor with an Added, else patch', async () => {
  const s = await shipping(io(), [...BUILT, CHECKED, PUSHED], '', { version: 'v1.80.0' })
  expect([s?.release, s?.version]).toEqual(['running', 'v1.80.0'])
  expect(await nextVersion(io({ added: true }), 'abc1234')).toEqual(['minor', 'v1.80.0'])
  expect(await nextVersion(io(), 'abc1234')).toEqual(['patch', 'v1.79.3'])
})

test('what pushes and releases usually take, at least 1 and 3 minutes', () => {
  expect(medians([...BUILT, CHECKED, PUSHED, RELEASED])).toEqual({ push: 2, release: 5 })
  expect(medians([])).toEqual({ push: 1, release: 3 })
})

test('built and not shipped yet: its READY after the last push, while nothing builds', () => {
  expect(builtWaiting([PUSHED, ...BUILT], null)).toBe('The item.')
  expect(builtWaiting([PUSHED, ...BUILT], { item: 'Next' })).toBeNull()
  expect(builtWaiting([...BUILT, PUSHED], null)).toBeNull()
  expect(builtWaiting([PUSHED, ...BUILT], null, 'abc1234')).toBeNull()      // the one under test is no waiting one
})

test('an item handed to its check: Build done with its times, Check passed, Push and Release waiting, and when', async () => {
  const log = [...BUILT, CHECKED]
  const s = await shipping(io(), log, '', null)
  const f = await flight(io(), log, input({ ship: s }))
  expect(f).toMatchObject({ item: 'The item', commit: 'abc1234', units: null, release_eta: '12:04' })
  expect(f?.stages.map((x) => [x.name, x.state, x.value, x.detail])).toEqual([
    ['Build', 'done', '40', '11:00 – 11:40 · ready'], ['Check', 'done', '11:40', 'scripts parse'],
    ['Push', 'waits', '–', 'after the check'], ['Release', 'waits', '–', 'next patch, v1.79.3']])
})

test('a failed check names its files, and a fix session working on it', async () => {
  const log = [...BUILT, '2026-10-07 11:40   abc1234 does not parse: bin/a.py tests/b.py']
  const s = await shipping(io(), log, '', null)
  const f = await flight(io(), log, input({ ship: s, sessions: { runner: [{ label: 'fix' }] } }))
  expect(f?.stages[1]).toMatchObject({ state: 'failed', detail: 'does not parse: a.py b.py · a fix session works on it' })
})

test('test_docs after the parse: its fail is the Check failing, a fix session on it; its pass says the docs pass', async () => {
  const failed = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 fails test_docs']
  const s = await shipping(io(), failed, '', null)
  expect(s?.check).toBe('failed')
  const f = await flight(io(), failed, input({ ship: s, sessions: { runner: [{ label: 'fix' }] } }))
  expect(f?.stages[1]).toMatchObject({ state: 'failed', detail: 'fails test_docs · a fix session works on it' })
  const passed = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 passes test_docs']
  const p = await shipping(io(), passed, '', null)
  expect([p?.check, p?.checked_at]).toEqual(['done', '11:41'])
  const g = await flight(io(), passed, input({ ship: p }))
  expect(g?.stages[1]).toMatchObject({ state: 'done', detail: 'scripts parse, docs pass' })
})

test('an item being built: Build runs with its minutes of the usual, the rest wait; the next one held while stopped', async () => {
  const b: Building = { item: 'The item.', minutes: 10, seconds: 600, note: '', label: 'build', cost: 1.5, expected: 30 }
  const f = await flight(io(), BUILT.slice(0, 1), input({ building: b }))
  expect(f?.stages.map((x) => [x.name, x.state, x.value, x.unit])).toEqual([
    ['Build', 'running', '10', 'of ~30 min'], ['Check', 'waits', '–', ''], ['Push', 'waits', '–', ''], ['Release', 'waits', '–', '']])
  expect([f?.units, f?.release_eta, f?.next]).toEqual([1.5, '12:24', null])
  const pushed = [...BUILT, CHECKED, PUSHED]                                 // its release still to come, the runner stopped
  const held = await flight(io(), pushed, input({ runner: { running: false }, queue: { next: [{ title: 'Next one' }] },
    ship: await shipping(io(), pushed, '', null) }))
  expect(held?.next).toEqual({ state: 'held', item: 'Next one' })
  const done = [...pushed, RELEASED]
  expect(await flight(io(), done, input({ ship: await shipping(io(), done, '', null) }))).toBeNull()   // shipped, nothing builds
  expect(await flight(io(), [], input({}))).toBeNull()
})

test('a plan session reads as the Build stage running with "planning", in both lanes', async () => {
  const loop = (pid: string, cmd: string) => ({ pid, ppid: '1', secs: 900, command: cmd })
  const table = [loop('9001', '/bin/bash /x/run-queue.sh loop'),
    { pid: '9002', ppid: '9001', secs: 600, command: 'claude -p You are the planner' },
    { pid: '9003', ppid: '9001', secs: 600, command: 'node cli.mjs live /x/a-plan.txt plan' }]
  const log = ['2026-10-22 02:33 [bugs] start: Test pages fail.', '2026-10-22 02:33 [bugs] session on the API credit (plan)']
  const mine = await laneRunner(io(), log.map((l) => l.replace('[bugs] ', '')), table, new Set(['9001', '9002', '9003']), [], [])
  expect(mine.runner.state).toBe('building')
  const f = await flight(io(), [], input({ building: mine.building, runner: { running: true } }))
  expect(f?.item).toBe('Test pages fail')
  expect(f?.stages[0]).toMatchObject({ name: 'Build', state: 'running', value: '10', unit: 'min', detail: 'planning · since 11:50' })
  const feature = await building(io(), ['2026-10-22 02:59 start: A feature.'], table, [], new Set(), false)
  expect(feature?.stage).toBe('plan')
  const build = [...table.slice(0, 2), { ...table[2]!, command: 'node cli.mjs live /x/a.txt build' }]
  expect((await building(io(), ['2026-10-22 02:59 start: A feature.'], build, [], new Set(['9001', '9002', '9003']), true))?.stage).toBe('build')
})

test('a ship that runs after the parse: Check runs, naming its step (cargo, the tests) until both pass', async () => {
  const run = { sha: 'abc1234def', secs: 1800 }
  const at = async (...more: string[]) => {
    const log = [...BUILT, CHECKED, ...more]
    const s = await shipping(io(), log, '', null, run)
    return { s, f: await flight(io(), log, input({ ship: s })) }
  }
  const cargo = await at('2026-10-07 11:41   abc1234 runs cargo')
  expect(cargo.s).toMatchObject({ check: 'running', step: 'cargo' })
  expect(cargo.f?.stages[1]).toMatchObject({ name: 'Check', state: 'running', step: 'cargo', detail: expect.stringContaining('cargo runs') })
  const tests = await at('2026-10-07 11:41   abc1234 runs cargo', '2026-10-07 11:42   abc1234 passes cargo', "2026-10-07 11:42   abc1234 runs its changed files' tests: a b")
  expect(tests.f?.stages[1]).toMatchObject({ state: 'running', step: 'tests', detail: expect.stringContaining("the changed files' tests run") })
  const between = await at('2026-10-07 11:41   abc1234 runs cargo', '2026-10-07 11:42   abc1234 passes cargo')
  expect(between.f?.stages[1]).toMatchObject({ state: 'running', step: '', detail: expect.stringContaining('checking') })
  const passed = await at('2026-10-07 11:41   abc1234 runs cargo', '2026-10-07 11:42   abc1234 passes cargo',
    "2026-10-07 11:43   abc1234 passes its changed files' tests (a b)")
  expect(passed.s?.check).toBe('done')
  expect(passed.f?.stages[1]).toMatchObject({ state: 'done' })
})

test('a ship that runs and wrote no line yet: Check names its scripts; a release being cut names its version', async () => {
  const s = await shipping(io(), BUILT, '', null, { sha: 'abc1234def', secs: 60 })
  const f = await flight(io(), BUILT, input({ ship: s }))
  expect(f?.stages[1]).toMatchObject({ state: 'running', step: 'scripts', detail: expect.stringContaining('scripts being parsed') })
  const log = [...BUILT, CHECKED, PUSHED]
  const rel = await shipping(io(), log, '', { version: 'v1.80.0' })
  const g = await flight(io(), log, input({ ship: rel, releasing: { version: 'v1.80.0', minutes: 1, seconds: 60 } }))
  expect(g?.stages[3]).toMatchObject({ state: 'running', step: 'v1.80.0' })
})

test('a ship that runs: test_docs passing does not end Check; a failed cargo is the Check failing', async () => {
  const run = { sha: 'abc1234def', secs: 1800 }
  const docs = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 passes test_docs', "2026-10-07 11:42   abc1234 runs its changed files' tests: a"]
  expect((await shipping(io(), docs, '', null, run))).toMatchObject({ check: 'running', step: 'tests' })
  expect((await shipping(io(), docs, '', null))?.check).toBe('done')          // no ship runs: it stopped short of a push
  const bad = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 runs cargo', '2026-10-07 11:42   abc1234 fails cargo: fmt']
  expect((await shipping(io(), bad, '', null, run))?.check).toBe('failed')
  const tests = [...BUILT, CHECKED, "2026-10-07 11:42   abc1234 fails its changed files' tests: a"]
  expect((await shipping(io(), tests, '', null, run))?.check).toBe('failed')
})
