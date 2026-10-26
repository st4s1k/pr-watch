// A lane is a card like the board's others (components/LaneGroup.tsx; the maintainer, 2026-10-25): its words on its title
// line, its buttons at the right end, and between them always a gap; words that do not fit drop whole parts from the end,
// never a cut word. The Tests heading is every lane's: the tests job's words are in its In flight.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { fitted } from '../hooks/components/LaneGroup.tsx'
import { headWords, GROUPS } from '../hooks/lanegroups.ts'
import { FAILING, SHIPPING, STOPPED } from './fixtures.ts'
import { board, must, said } from './kit.tsx'

const part = (t: string) => [{ t }]
const status = [part('stopped'), part('2 waiting'), part('0 done'), part('0 parked')]
  .flatMap((p, i) => (i ? [{ t: ' · ', d: true }, ...p] : p))
const text = (segs: { t: string }[]) => segs.map((s) => s.t).join('')

test('words that do not fit drop whole parts from the end, never a cut word', () => {
  expect(text(fitted('Tests', status, 80))).toBe('stopped · 2 waiting · 0 done · 0 parked')
  expect(text(fitted('Tests', status, 32))).toBe('stopped · 2 waiting')       // the title line is 2 + 5 + 2 + 28 = 37 > 32: the last parts go
  expect(text(fitted('Tests', status, 20))).toBe('stopped')
  for (const room of [12, 20, 28, 36, 44]) expect(text(fitted('Tests', status, room))).not.toMatch(/…| ·$/)
})

test('the Tests heading at 78 columns: no last run, whole, one gap before [ Pause ]', () => {
  const b = board(FAILING, 78)
  const line = said(must(b, 'group-tests-h'))
  expect(line).not.toMatch(/last run|failing/i)
  expect(line).toMatch(/^▾ TESTS  [a-z]+ · .*parked$/)
  expect(line.length).toBeLessThanOrEqual(74 - 18 - 1)                                  // the 74 inside, [ Pause ] [ Log ] 18, one gap
  expect(line).not.toContain('…')
})

// The feature runner waits for the Bugs queue (the maintainer, 2026-10-26: "no release and new feature untill bug queue
// is empty"): the runner's own count (state/.queue-bugs-wait) is on the Features heading; the board counts nothing
test('the Features heading says the runner waits for Bugs, by its own count; the other headings never do', () => {
  const waiting = { ...SHIPPING, runner: { ...SHIPPING.runner, bugs_wait: 8 } }
  expect(text(headWords(GROUPS[0]!, waiting))).toMatch(/^waits: 8 bugs queued · /)
  expect(text(headWords(GROUPS[0]!, SHIPPING))).not.toMatch(/bugs queued/)
  for (const g of GROUPS.slice(1)) expect(text(headWords(g, waiting))).not.toMatch(/bugs queued/)
  const stopped = { ...STOPPED, runner: { ...STOPPED.runner, bugs_wait: 8 } }
  expect(text(headWords(GROUPS[0]!, stopped))).not.toMatch(/bugs queued/)         // a runner that does not run says that
})
