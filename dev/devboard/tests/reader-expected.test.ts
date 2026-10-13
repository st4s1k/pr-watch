// What a queued item is expected to cost: the middle of the last 10 builds of its size and kind, else of its size, else
// of all; each item of the three queues priced, in ≈ % of the 5-hour window too; the item being built with what it spent.
// How long it is expected to take: the same middle of their minutes, never of all (its runner's usual build then).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Built } from '../hooks/reader/buildcosts.ts'
import { expected, minutesOf, price } from '../hooks/reader/expected.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'

const built = (units: number, size: string, kind: string): Built => ({ units, size, kind })
const BUILDS = [built(9, 'M', 'feature'), built(1, 'S', 'bug'), built(3, 'S', 'bug'), built(2, 'S', 'feature'), built(5, 'L', 'docs')]

test('by its size and kind, else its size, else all; none with no build to go by', () => {
  expect(expected(BUILDS, 'S', 'bug')).toBe(2)                              // 1 and 3
  expect(expected(BUILDS, 'S', 'polish')).toBe(2)                           // all three S: 1, 3, 2
  expect(expected(BUILDS, 'XL', 'feature')).toBe(3)                         // all five: 9, 1, 3, 2, 5
  expect(expected(BUILDS, '', '')).toBe(3)                                  // no size: all
  expect(expected([], 'S', 'bug')).toBeNull()
})

test('how long by its size and kind, else its size; none when no build of its size, or none timed', () => {
  const timed = (minutes: number, size: string, kind: string): Built => ({ units: 1, size, kind, minutes })
  const all = [timed(60, 'M', 'feature'), timed(31, 'M', 'feature'), timed(8, 'S', 'bug'), timed(10, 'S', 'bug'), timed(22, 'M', 'docs')]
  expect(minutesOf(all, 'S', 'bug')).toBe(9)                                // 8 and 10
  expect(minutesOf(all, 'M', 'bug')).toBe(31)                               // no M bug: all three M, 60, 31, 22
  expect(minutesOf(all, 'L', 'feature')).toBeNull()                         // no L: its runner's usual build, not all
  expect(minutesOf(all, '', '')).toBeNull()
  expect(minutesOf(BUILDS, 'S', 'bug')).toBeNull()                          // kept before their minutes were
})

test('only the last 10 builds like it count', () => {
  const old = Array.from({ length: 5 }, () => built(100, 'S', 'bug'))
  const recent = Array.from({ length: 10 }, (_, i) => built(i + 1, 'S', 'bug'))
  expect(expected([...old, ...recent], 'S', 'bug')).toBe(5.5)
})

test("each queue's items priced, in ≈ % of the window when it is calibrated; the items being built with what they spent", () => {
  const q = (title: string, building = false): QueueItem => ({ n: 1, title, size: 'S', kind: 'bug', building })
  const d = {
    building: { cost: 0.5 }, queue: { next: [q('a', true), q('b')] },
    bugs: { building: { cost: 4 }, queue: { next: [q('c', true)] } },
    tools: { queue: { next: [q('t', true)] }, flight: { stage: 'check' } },
    usage: { window_unit: 0.4 },
  } as unknown as BoardData
  price(d, BUILDS)
  expect(d.queue!.next.map((i) => [i.cost, i.window_pct, i.spent])).toEqual([[2, 5, 0.5], [2, 5, undefined]])
  expect(d.bugs!.queue!.next[0]!.spent).toBe(4)                             // past its cost: kept as it is
  expect(d.tools!.queue.next[0]!.spent).toBe(2)                             // in its check: its build spent it all
  const toolsBuilding = { ...d, tools: { queue: { next: [q('t', true)] }, flight: { stage: 'build' } },
    sessions: { runner: [{ label: 'build', pid: '1', minutes: 3, lane: 'tools', cost: 0.7 }], other: [] } } as unknown as BoardData
  price(toolsBuilding, BUILDS)
  expect(toolsBuilding.tools!.queue.next[0]!.spent).toBe(0.7)
  const none = { queue: { next: [q('a')] }, usage: null } as unknown as BoardData
  price(none, [])
  expect(none.queue!.next[0]!.cost).toBeUndefined()
})
