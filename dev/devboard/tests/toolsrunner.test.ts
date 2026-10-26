// The tools runner on the board: its state on the states line, its own session settings line (settings.test.ts), its
// item "built by the tools runner" (or by hand), what it parked in the Tools heading, its sessions named; and
// the board's own version: a toast once it loads onto a newer one, said in the fold's line until the read after next.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { On } from 'claude-code'
import { endQuestion } from '../hooks/prompts.ts'
import { toolsEdge } from '../hooks/working.ts'
import { afterVersionRead, newer } from '../hooks/version.ts'
import { RUNNING, SHIPPING, TOOLS_BUILDING, TOOLS_HELD, TOOLS_RUNNER, TOOLS_STOPPED } from './fixtures.ts'
import { board, find, findAll, fits, must, nowSaid, opened, runs, said, start, stubs } from './kit.tsx'
import { inFlow, natural } from '../hooks/layout.ts'

const WITH = { ...RUNNING, tools: TOOLS_RUNNER }

// $.store, kept in a plain object the test reads
function store(on: On, kept: Record<string, unknown>) {
  on('store.get', ($, e) => ({ value: kept[e.key] }) as never)
  on('store.set', ($, e) => {
    kept[e.key] = e.value
    return { value: undefined } as never
  })
  return kept
}

test('NOW: the tools runner a line under the others, its word and its dot', () => {
  expect(['now-bugs', 'now-tools'].map((k) => nowSaid(board(WITH, 140), k))).toEqual(['● bug runner waiting for a bug', '● tools runner building'])
  const stopped = board({ ...RUNNING, tools: TOOLS_STOPPED }, 140)
  expect(nowSaid(stopped, 'now-tools')).toBe('● tools runner stopped')
  expect(runs(must(stopped, 'now-tools'))[0]).toEqual(['●', 'error'])
  const off = { ...TOOLS_STOPPED, runner: { ...TOOLS_STOPPED.runner!, state: 'off', stopped: null } }
  expect(nowSaid(board({ ...RUNNING, tools: off }, 140), 'now-tools')).toBe('● tools runner not running')
  expect(find(board(RUNNING, 140), 'now-tools')).toBeUndefined()                // a read from before it
  for (const cols of [60, 80, 95, 110, 140]) fits(board({ ...RUNNING, tools: TOOLS_STOPPED }, cols), cols)
})

test('its item says who builds it: the tools runner, or by hand', () => {
  expect(said(must(board(WITH, 140, { tools: true }), 'tf-word'))).toBe('work.md, built by the tools runner')
  const hand = { ...TOOLS_BUILDING, flight: { ...TOOLS_BUILDING.flight!, by: 'hand' } }
  expect(said(must(board({ ...RUNNING, tools: hand }, 140, { tools: true }), 'tf-word'))).toMatch(/built by hand$/)
})

test('the fold\'s line: what it parked, amber, before the count; a new version first, in green', () => {
  const parked = { tools: [{ title: 'One', day: '10-24 09:12', why: 'the check failed' }, { title: 'Two', day: '10-24 09:13', why: 'a clash' }] }
  const line = must(board({ ...SHIPPING, tools: TOOLS_STOPPED, parked }, 140), 'group-tools-h')
  expect(said(line)).toMatch(/^▸ TOOLS  stopped · 6 waiting · 0 done · 2 parked$/)
  expect(runs(line).find(([t]) => t === '2 parked')?.[1]).toBe('warning')
  const updated = must(board({ ...SHIPPING, tools: TOOLS_HELD }, 140, { updated: '1.6.0' }), 'group-tools-h')
  expect(said(updated)).toMatch(/^▸ TOOLS  devboard updated to 1\.6\.0 · waits to merge since /)
  expect(runs(updated).find(([t]) => t === 'devboard updated to 1.6.0')?.[1]).toBe('success')
  for (const cols of [60, 80, 140]) fits(board({ ...SHIPPING, tools: TOOLS_STOPPED }, cols, { updated: '1.6.0' }), cols)
})

test("a runner's row keeps one space before End: its name a link, its state pushed to the edge as on every line", () => {
  // the maintainer, 2026-10-13: "there's no space between" busy · 0 min and [ End ]
  const s = { label: 'build', pid: '4321', minutes: 3, lane: 'tools' }
  const b = board({ ...RUNNING, sessions: { runner: [s], other: [] } }, 140, { sessions: true })
  const room = Number(must(b, 'g-runner').props?.width)
  const text = inFlow(must(b, 's-4321'))[0]!
  expect(natural(text)).toBe(room - 8)                                      // " [ End ]" after it: a space, then the button
  expect(said(text)).toMatch(/ busy · 3 min$/)
})

test('its sessions: named on the Sessions card, End says what follows, its In flight edge pulses', () => {
  const s = { label: 'build', pid: '4321', minutes: 3, lane: 'tools' }
  expect(endQuestion(s)).toBe("End the tools runner's build session (pid 4321, 3 min in)? The tools runner parks the item under work.md's Waiting for the maintainer; its branch stays.")
  const d = { ...RUNNING, sessions: { runner: [s], other: [] }, tools: TOOLS_HELD }
  const b = board(d, 140, { sessions: true })
  expect(findAll(b, 'Button').find((n) => n.props?.key === 'open-4321')?.props?.label).toBe('tools build · pid 4321')   // its name opens it
  expect(said(must(b, 's-4321'))).toMatch(/ +busy · 3 min$/)
  expect(toolsEdge(d)).toBe('pulse')
  expect(toolsEdge({ ...d, sessions: { runner: [], other: [] } })).toBe('dim')
})

test('a version is newer by its numbers; the note lives until the read after the next', () => {
  expect([newer('1.6.0', '1.5.0'), newer('1.10.0', '1.9.3'), newer('1.6.0', '1.6.0'), newer('1.5.9', '1.6.0'), newer('1.6.0', undefined)])
    .toEqual([true, true, false, false, false])
  const first = afterVersionRead({ version: '1.6.0', reads: 0 })
  expect(first).toEqual({ version: '1.6.0', reads: 1 })
  expect(afterVersionRead(first)).toBe(null)
  expect(afterVersionRead(null)).toBe(null)
})

test('loaded onto a newer version: one toast, the store keeps it, the heading says it until the read after the next', async ($, on) => {
  const kept = store(on, { lastVersion: '1.5.0' })
  const { calls, clock } = stubs(on, [{ ...SHIPPING, tools: TOOLS_HELD }], { version: '1.6.0', ownStore: true })
  const ui = await opened($, 140)
  expect(calls.toasts).toEqual(['devboard updated to 1.6.0'])
  expect(kept.lastVersion).toBe('1.6.0')
  expect(said(await ui.find({ key: 'group-tools-h' }) as never)).toMatch(/devboard updated to 1\.6\.0/)   // /devboard's own read
  await clock.advance(1000)                                                    // the read after it
  expect(said(await ui.find({ key: 'group-tools-h' }) as never)).not.toMatch(/updated/)
  await start($)                                                               // a reload onto the same version
  expect(calls.toasts).toEqual(['devboard updated to 1.6.0'])
})

test('the first run ever, or the same version: no toast, the version noted', async ($, on) => {
  const kept = store(on, {})
  const { calls } = stubs(on, [RUNNING], { version: '1.6.0', ownStore: true })
  await start($)
  expect(calls.toasts).toEqual([])
  expect(kept.lastVersion).toBe('1.6.0')
  await start($)
  expect(calls.toasts).toEqual([])
})

test('the Sessions title counts the runners as busy', () => {
  // the maintainer, 2026-10-15: "also 0 busy", over two busy runners
  const runner = [{ label: 'build', pid: '4321', minutes: 3, lane: '' }, { label: 'build', pid: '4322', minutes: 120, lane: 'tools' }]
  const other = [{ name: 'pr-watch-dev', folder: '~/code/pr-watch', state: 'busy', pid: '500', minutes: 30 },
    { name: 'pr-watch-e0', folder: '~/code/pr-watch', state: 'idle', pid: '503', minutes: 90 }]
  expect(said(must(board({ ...RUNNING, sessions: { runner, other } }, 140), 'sessions-h'))).toMatch(/ 3 busy · 1 idle/)
  expect(said(must(board({ ...RUNNING, sessions: { runner, other: [] } }, 140), 'sessions-h'))).toMatch(/ 2 busy · 0 idle/)
})
