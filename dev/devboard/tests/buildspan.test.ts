// The In flight card's Build row: its own build's times, never an older build's (the maintainer's card, 2026-10-15:
// "Build 216 min · 03:19 – 06:55" on an item shipped by hand, the times of a build from the night before).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 15, 3, 10)
const SUBJECTS: Record<string, string> = {   // each commit's subject, as git says it
  c91d5a0: 'Move-out, part 1: tmux and Claude Code in core',
  '21c80ef': 'Move-out: the reference repos. Its story.',
  '95a305c': 'Move-out: the reference repos. Its story.',
  '4bcbd4f': 'The fixed item. Its story.',
  '956b6e7': 'The fixed item. Its story.',
}
const io = () => fakeIo({ now: NOW, runs: (argv: string[]) => (argv.includes('--format=%s') ? SUBJECTS[argv[argv.length - 1]!.slice(0, 7)] ?? '' : '') })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })

// The night before: an item built 03:19 – 06:55, then moved onto main (a new commit, the same subject) and shipped
const OLDER = [
  '2026-10-14 03:19 start: Move-out: the reference repos.',
  '2026-10-14 06:55   build session: READY 21c80eff00000000000000000000000000000000 Move-out: the reference repos. · 30.11 M units since 2026-10-14T00:19:00Z (900 replies)',
  '2026-10-14 06:55   95a305c parses (the tests job tests its release)',
  '2026-10-14 06:57   pushed 95a305c to main',
  '2026-10-14 07:02   released v1.172.2',
]

// The Build row: its value, unit and words
async function buildRow(log: string[]) {
  const s = await shipping(io(), log, '', null)
  const f = await flight(io(), log, input({ ship: s }))
  const b = f!.stages[0]!
  return [f!.item, b.value, b.unit, b.detail]
}

test('an item shipped by hand, its session cut off: Build says ready, with no times and no minutes', async () => {
  const log = [...OLDER,
    '2026-10-15 00:18 start: Move-out, part 1: tmux and Claude Code in core.',
    '2026-10-15 02:35   build session: no result line (see sessions/20261015-001844-build.txt) · 30.11 M units',
    '2026-10-15 03:04   c91d5a0 parses (the tests job tests its release)']
  expect(await buildRow(log)).toEqual(['Move-out, part 1: tmux and Claude Code in core', '✓', '', 'ready'])
})

test("another lane's READY and start are never taken: the tools runner's, the bug runner's", async () => {
  const log = [...OLDER,
    '2026-10-15 00:18 start: Move-out, part 1: tmux and Claude Code in core.',
    '2026-10-15 01:00 [tools] start: A tools item.',
    '2026-10-15 01:30 [tools]   build session: READY c91d5a0100000000000000000000000000000000 A tools item. · 1.00 M units',
    '2026-10-15 01:40 [bugs] start: A bug.',
    '2026-10-15 01:50 [bugs]   build session: READY c91d5a0200000000000000000000000000000000 A bug. · 1.00 M units',
    '2026-10-15 03:04   c91d5a0 parses (the tests job tests its release)']
  expect(await buildRow(log)).toEqual(['Move-out, part 1: tmux and Claude Code in core', '✓', '', 'ready'])
})

test("a runner's own READY gives its times: by its commit, after a move onto main, and after a fix session", async () => {
  expect(await buildRow(OLDER.slice(0, 3))).toEqual(['Move-out: the reference repos', '216', 'min', '03:19 – 06:55 · ready'])
  const fixed = [...OLDER,
    '2026-10-15 01:00 start: The fixed item.',
    '2026-10-15 01:40 [tools] start: A tools item.',
    '2026-10-15 01:45   build session: READY 4bcbd4f000000000000000000000000000000000 The fixed item. · 2.00 M units',
    '2026-10-15 01:45   4bcbd4f parses (the tests job tests its release)',
    '2026-10-15 01:45   4bcbd4f fails test_docs',
    '2026-10-15 01:47   fix session: READY 956b6e7000000000000000000000000000000000 fix · 0.10 M units',
    '2026-10-15 01:47   956b6e7 parses (the tests job tests its release)']
  expect(await buildRow(fixed)).toEqual(['The fixed item', '45', 'min', '01:00 – 01:45 · ready'])
})
