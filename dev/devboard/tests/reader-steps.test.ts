// A Claude session whose steps go on is no hang (reader/hang.ts, stuckstage.ts): its newest step from its
// <answer>.live lines (yesterday's when over 5 min later than now), each label's newest; on the In flight card a
// build 18 min old (usually 6) with a step 1 min ago is not stuck, one whose last step is 18 min old is; another
// lane's session does not count; a fix session's steps keep its Check from stuck, a build's do not. Made-up lines only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { lastStep, stepsBy } from '../hooks/reader/hang.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { at, fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const io = () => fakeIo({ now: NOW, runs: (argv) => (argv.includes('--format=%s') ? 'Fix the hang. Its story.' : '') })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })
const session = (label: string, steps: string[], lane = '') => ({ sessions: { runner: [{ label, lane, steps }] } })

test("a session's newest step: today's time, yesterday's when over 5 min later than now; none without a time", () => {
  const steps = ['11:40 start  build session', '11:58 agent  Review the diff', '  a wrapped line']
  expect(lastStep(steps, NOW)).toEqual(new Date(2026, 9, 7, 11, 58))
  expect(lastStep(['23:59 run    tests'], NOW)).toEqual(new Date(2026, 9, 6, 23, 59))
  expect(lastStep(['12:01 run    tests'], NOW)).toEqual(new Date(2026, 9, 7, 12, 1))   // written while it was read
  expect(lastStep(['no time here'], NOW)).toBeNull()
  expect(lastStep([], NOW)).toBeNull()
  const by = stepsBy([{ label: 'build', steps: ['11:50 read  a'] }, { label: 'build', steps: ['11:20 read  b'] },
    { label: 'fix', steps: [] }], NOW)
  expect([by.get('build'), by.get('fix'), by.get('triage')]).toEqual([new Date(2026, 9, 7, 11, 50), null, undefined])
})

// A build started at 11:42 (18 min ago), its usual 6 min
const BUILD: Building = { item: 'Fix the hang.', minutes: 18, seconds: 1080, note: '', label: 'build', cost: 1, expected: 6 }
const LOG = [at('11:42', 'start: Fix the hang.')]

test('a build 18 min old (usually 6) with a step 1 min ago is not stuck; its last step 18 min old, it is', async () => {
  const stuck = async (more: Partial<FlightInput>) => (await flight(io(), LOG, input({ building: BUILD, ...more })))?.stages[0]?.stuck
  expect(await stuck(session('build', ['11:42 start  build session', '11:59 agent  Review the diff']))).toBeUndefined()
  expect(await stuck(session('build', ['11:42 start  build session']))).toBe(true)
  expect(await stuck({})).toBe(true)                                              // no session seen
  expect(await stuck(session('build', ['11:59 agent  Review the diff'], 'bugs'))).toBe(true)   // the bug runner's
  expect(await stuck({ ...session('build', ['11:59 agent  Review the diff'], 'bugs'), lane: 'bugs' })).toBeUndefined()
})

test("a fix session's steps keep its Check from stuck; a build's beside it do not", async () => {
  const fixing = [at('07:50', 'start: Fix the hang.'), at('07:59', '  build session: READY 3cf1224abc Fix the hang.'),
    at('09:00', '  3cf1224 does not parse: a.py')]
  const s = await shipping(io(), fixing, '', null, { sha: '3cf1224abc', secs: 4 * 3600 })
  const check = async (label: string) => (await flight(io(), fixing, input({ ship: s, ...session(label, ['11:59 edit  a.py']) })))
    ?.stages[1]?.stuck
  expect(await check('fix')).toBeUndefined()
  expect(await check('build')).toBe(true)
})
