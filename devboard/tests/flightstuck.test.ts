// A stuck stage on both In flight cards (the maintainer, 2026-10-08: "why is in flight red?"): the stage amber with
// how long it runs, its usual time and the watchdog, the card's edge amber, never red; red stays for a runner that
// stopped; "Unstuck at …" for an hour after the watchdog; every line fits.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Flight } from '../hooks/model.ts'
import { BUGS_BUILDING, BUGS_STOPPED, RUNNING, SHIPPING_FLIGHT } from './fixtures.ts'
import { board, edgeOf, find, fits, must, runs, said } from './kit.tsx'

const WORDS = '(usually under 1 min) · the watchdog is on it'

// <f> with its Check stuck, Push and Release waiting
const stuck = (f: Flight): Flight => ({ ...f, stages: f.stages.map((x, i) => (i === 1
  ? { ...x, state: 'running', stuck: true, value: 'stuck', unit: '3 h 52 min', detail: WORDS } : i > 1 ? { ...x, state: 'waits' } : x)) })

test("a stuck Check is amber on the runner's In flight, a card or a line, and its edge amber", () => {
  const d: BoardData = { ...RUNNING, flight: stuck(SHIPPING_FLIGHT) }
  const narrow = must(board(d, 95), 'flight')
  expect(edgeOf(narrow)).toBe('warning')
  expect(said(must(narrow, 'st-Check'))).toMatch(/^◷ Check +stuck 3 h 52 min +\(usually under 1 min\) · the watchdog is on it$/)
  expect(new Set(runs(must(narrow, 'st-Check')).filter(([t]) => String(t).trim()).map(([, c]) => c))).toEqual(new Set(['warning']))
  const wide = must(board(d, 140), 'flight')                // wide: a line a stage, the words need a whole line
  expect(said(must(wide, 'st-Check'))).toBe(said(must(narrow, 'st-Check')))
  expect(said(must(must(board(RUNNING, 140), 'flight'), 'st-Build'))).toBe(' Build15 of ~30 minready ~11:00')   // else cards
})

test("the bug runner's stuck Check is amber; a bug runner that stopped stays red", () => {
  const d: BoardData = { ...RUNNING, bugs: { ...BUGS_BUILDING, flight: stuck(BUGS_BUILDING.flight!) } }
  const card = must(board(d, 95), 'bug-flight')
  expect(edgeOf(card)).toBe('warning')
  expect(said(must(card, 'st-bug-Check'))).toMatch(/^◷ Check +stuck 3 h 52 min/)
  expect(edgeOf(must(board({ ...RUNNING, bugs: BUGS_STOPPED }, 95), 'bug-flight'))).toBe('error')
})

test('for an hour after the watchdog: "Unstuck at 02:31 (Check ran 4 h)" on its runner\'s card', () => {
  const words = 'unstuck at 02:31 (Check ran 4 h)'
  const d: BoardData = { ...RUNNING, runner: { ...RUNNING.runner, unstuck: words },
    bugs: { ...BUGS_BUILDING, runner: { ...BUGS_BUILDING.runner, unstuck: words } } }
  expect(said(must(board(d, 95), 'f-unstuck'))).toBe('✓ Unstuck at 02:31 (Check ran 4 h)')
  expect(said(must(board(d, 95), 'bf-unstuck'))).toBe('✓ Unstuck at 02:31 (Check ran 4 h)')
  expect(find(board(RUNNING, 95), 'f-unstuck')).toBeUndefined()
})

test('a stuck stage and the unstuck line fit, 60 to 140 columns', () => {
  const words = 'unstuck at 02:31 (Check ran 4 h)'
  const d: BoardData = { ...RUNNING, flight: stuck(SHIPPING_FLIGHT), runner: { ...RUNNING.runner, unstuck: words },
    bugs: { ...BUGS_BUILDING, flight: stuck(BUGS_BUILDING.flight!), runner: { ...BUGS_BUILDING.runner, unstuck: words } } }
  for (const cols of [60, 80, 95, 109, 110, 120, 140]) fits(board(d, cols), cols)
})
