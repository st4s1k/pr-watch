// The In flight cards' edges: pulsing green while their runner works (a Claude session of its own or a stage
// running), steady green with reduced motion, calm while waiting, grey while restarting, red only when really stopped.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { PALETTES, hex, mix } from '../hooks/palette.ts'
import { bugEdge, glow, runnerEdge, toolsEdge } from '../hooks/working.ts'
import { BUGS_BUILDING, BUGS_IDLE, BUGS_OFF, BUGS_STOPPED, RUNNING, SHIPPING, STOPPED, TOOLS_BUILDING, TOOLS_HELD } from './fixtures.ts'
import { board, edge, edgeOf, must, opened, stubs } from './kit.tsx'

const IDLE = { ...RUNNING, flight: null, sessions: { runner: [], other: [] } }
const BUG_SESSION = { label: 'build', pid: '7', minutes: 3, lane: 'bugs' }

test('the runner works: a build session, or a stage running (a push, a release, a check); else calm', () => {
  expect(runnerEdge(RUNNING)).toBe('pulse')                                        // its build session, Build running
  expect(runnerEdge({ ...SHIPPING, sessions: { runner: [], other: [] } })).toBe('pulse')   // a release being cut
  expect(runnerEdge({ ...RUNNING, sessions: { runner: [], other: [] }, flight: null, bugs: BUGS_BUILDING })).toBe('dim')
  expect(runnerEdge(IDLE)).toBe('dim')
  expect(runnerEdge({ ...IDLE, sessions: { runner: [{ ...BUG_SESSION, lane: '' }], other: [] } })).toBe('pulse')   // a fix or a doctor
  expect(runnerEdge({ ...IDLE, sessions: { runner: [BUG_SESSION], other: [] } })).toBe('dim')                       // another lane's
})

test('paused, a build is cut off and calm; a push or a release goes on and still works', () => {
  const paused = { ...RUNNING, sessions: { runner: [], other: [] }, pause: { by: 'you', since: '10:00', waiting_for: [] } }
  expect(runnerEdge(paused)).toBe('dim')
  expect(runnerEdge({ ...paused, flight: SHIPPING.flight })).toBe('pulse')
})

test("a runner paused on its own is calm, its build cut off, its release still works; the others' edges go on", () => {
  const none = { runner: [], other: [] }
  const building = { ...BUGS_BUILDING, flight: { ...BUGS_BUILDING.flight!, stages: RUNNING.flight!.stages } }
  const paused = { ...RUNNING, sessions: none, bugs: building, tools: TOOLS_BUILDING, lane_pauses: { bugs: '21:04', tools: '21:05' } }
  expect([runnerEdge(paused), bugEdge(paused), toolsEdge(paused)]).toEqual(['pulse', 'dim', 'dim'])
  expect(bugEdge({ ...paused, bugs: BUGS_BUILDING })).toBe('pulse')            // a release being cut finishes first
  expect(runnerEdge({ ...paused, lane_pauses: { queue: '21:04' } })).toBe('dim')
})

test('grey while it restarts, red only when it really stopped', () => {
  expect(runnerEdge({ ...IDLE, runner: { ...IDLE.runner, restarting: true } })).toBe('inactive')
  expect(runnerEdge({ ...RUNNING, runner: { ...RUNNING.runner, restarting: true } })).toBe('pulse')   // still on its item
  expect(runnerEdge(STOPPED)).toBe('error')
  expect(runnerEdge({ ...STOPPED, runner: { ...STOPPED.runner, restarting: true } })).toBe('inactive')
})

test('the bug runner and the tools the same: working, waiting, stopped, off, restarting, held', () => {
  expect(bugEdge({ ...RUNNING, bugs: BUGS_BUILDING })).toBe('pulse')
  expect(bugEdge({ ...RUNNING, bugs: BUGS_IDLE })).toBe('dim')
  expect(bugEdge({ ...RUNNING, bugs: BUGS_IDLE, sessions: { runner: [BUG_SESSION], other: [] } })).toBe('pulse')
  expect(bugEdge({ ...RUNNING, bugs: BUGS_STOPPED })).toBe('error')
  expect(bugEdge({ ...RUNNING, bugs: BUGS_OFF })).toBe('warning')
  expect(bugEdge({ ...RUNNING, bugs: { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, state: 'restarting' } } })).toBe('inactive')
  expect(toolsEdge({ ...RUNNING, tools: TOOLS_BUILDING })).toBe('pulse')
  expect(toolsEdge({ ...RUNNING, tools: TOOLS_HELD })).toBe('dim')
  expect(toolsEdge(RUNNING)).toBe('dim')
})

test('drawn: a working card\'s edge is green at its frame, a waiting one dim, a stopped one red', () => {
  const p = PALETTES.dark
  expect(must(board(SHIPPING, 140), 'flight').props?.borderColor).toBe(hex(p.success))           // frame 0: full green
  expect(edgeOf(must(board(IDLE, 140), 'flight'))).toBe('dim')
  expect(edgeOf(must(board(STOPPED, 140), 'flight'))).toBe('error')
  expect(edgeOf(must(board({ ...RUNNING, bugs: BUGS_STOPPED }, 140), 'bug-flight'))).toBe('error')
  expect(must(board({ ...RUNNING, tools: TOOLS_BUILDING }, 140, { tools: true }), 'tools-flight').props?.borderColor).toBe(hex(p.success))
  expect([0, 4, 8, 12, 16].map(glow)).toEqual([0, 0.5, 1, 0.5, 0])                                  // every 2 s
  expect(hex(mix(p.success, p.successLo, glow(8)))).toBe(hex(p.successLo))
})

test('the pane draws a pulsing edge again a few times a second, and only while the pane is open', async ($, on) => {
  const { clock } = stubs(on, [SHIPPING])
  const ui = await opened($, 140)
  const seen = new Set<unknown>()
  for (let i = 0; i < 6; i++) {
    seen.add(await edge(ui, 'flight'))
    await clock.advance(250)
  }
  expect(seen.size).toBeGreaterThan(2)
  expect([...seen].every((c) => /^#[0-9a-f]{6}$/.test(String(c)))).toBe(true)
})

test('with reduced motion the edge is steady green; nothing pulses where nothing works', async ($, on) => {
  const { clock } = stubs(on, [SHIPPING], { still: true })
  const ui = await opened($, 140)
  expect(await edge(ui, 'flight')).toBe('success')
  await clock.advance(1000)
  expect(await edge(ui, 'flight')).toBe('success')
})
