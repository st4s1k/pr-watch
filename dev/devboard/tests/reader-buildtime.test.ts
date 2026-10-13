// How long each queued item's build is expected to take: past builds of its size and kind, else of its size
// (reader/expected.ts minutesOf), else its runner's usual build; the item being built with how long it ran (the tools'
// one in its check: all of it); nothing for a runner with no build to go by.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { timed } from '../hooks/reader/buildtime.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'

const q = (title: string, building = false, size = 'S'): QueueItem => ({ n: 1, title, size, kind: 'bug', building })

test("each queue's items with their runner's usual build; the items being built with how long they ran", () => {
  const d = {
    building: { minutes: 12 }, queue: { next: [q('a', true), q('b')] },
    bugs: { building: { minutes: 5 }, queue: { next: [q('c', true)] } },
    tools: { queue: { next: [q('t', true)] }, flight: { stage: 'check' } },
  } as unknown as BoardData
  timed(d, { queue: 40, bugs: 20, tools: 30 })
  expect(d.queue!.next.map((i) => [i.minutes, i.ran])).toEqual([[40, 12], [40, undefined]])
  expect([d.bugs!.queue!.next[0]!.minutes, d.bugs!.queue!.next[0]!.ran]).toEqual([20, 5])
  expect(d.tools!.queue.next[0]!.ran).toBe(30)                              // in its check: its build is over
  const toolsBuilding = { ...d, tools: { queue: { next: [q('t', true)] }, flight: { stage: 'build' } },
    sessions: { runner: [{ label: 'build', pid: '1', minutes: 3, lane: 'tools', cost: 0.7 }], other: [] } } as unknown as BoardData
  timed(toolsBuilding, { queue: 40, bugs: 20, tools: 30 })
  expect(toolsBuilding.tools!.queue.next[0]!.ran).toBe(3)
  const none = { queue: { next: [q('a', true)] }, building: { minutes: 12 } } as unknown as BoardData
  timed(none, { queue: null, bugs: null, tools: null })
  expect([none.queue!.next[0]!.minutes, none.queue!.next[0]!.ran]).toEqual([undefined, undefined])   // it starts the others now
})

test('an item with past builds of its size takes their time, not its runner\'s usual build', () => {
  const d = { building: { minutes: 50 }, queue: { next: [q('m', true, 'M'), q('s')] } } as unknown as BoardData
  timed(d, { queue: 9, bugs: null, tools: null }, [{ units: 1, size: 'M', kind: 'feature', minutes: 47 }])
  expect(d.queue!.next.map((i) => [i.minutes, i.ran])).toEqual([[47, 50], [9, undefined]])
  const noUsual = { bugs: { queue: { next: [q('m', false, 'M')] } } } as unknown as BoardData
  timed(noUsual, { queue: null, bugs: null, tools: null }, [{ units: 1, size: 'M', kind: 'bug', minutes: 31 }])
  expect(noUsual.bugs!.queue!.next[0]!.minutes).toBe(31)                    // no usual build: its size's still counts
})
