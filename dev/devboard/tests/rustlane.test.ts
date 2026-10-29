// The Rust runner's lane (hooks/lanes.ts RUST_LANE; DECISIONS "PR Watch moves to Rust one piece at a time", part 2 of 4):
// its In flight, Queue, Done and Parked under the RUST heading, its turn in the forecast, its row in NOW. State only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { GROUPS } from '../hooks/lanegroups.ts'
import { RUST_LANE } from '../hooks/lanes.ts'
import { LISTS, turnLists } from '../hooks/lists.ts'
import { runnerRows } from '../hooks/runnerrows.ts'
import { RUNNING, RUST_ITEMS, RUST_QUEUED } from './fixtures.ts'

const done = [{ title: 'Rust piece 0', time: '10:00' }] as never
const parked = [{ title: 'Rust piece 9', why: 'x' }] as never
const WITH: BoardData = { ...RUNNING, rust: RUST_QUEUED, done: { rust: done }, parked: { rust: parked } } as BoardData

test('the Rust lane reads its queue, Done and Parked', () => {
  expect(LISTS.rust.items(WITH)).toEqual(RUST_ITEMS)
  expect(LISTS.rustDone.items(WITH)).toEqual(done)
  expect(LISTS.rustParked.items(WITH)).toEqual(parked)
  expect(GROUPS.find((g) => g.key === 'group-rust')?.lane).toBe(RUST_LANE)
})

test('the Rust runner takes its turn while it runs, none while paused by you', () => {
  expect(turnLists(WITH).rust).toEqual(RUST_ITEMS)
  expect(turnLists({ ...WITH, lane_pauses: { rust: '21:04' } }).rust).toEqual([])
})

test('NOW has a Rust runner row, paused by you says so', () => {
  expect(runnerRows(WITH).find((r) => r.key === 'rust')).toMatchObject({ name: 'Rust runner', lane: 'rust', word: 'running' })
  expect(runnerRows({ ...WITH, lane_pauses: { rust: '21:04' } }).find((r) => r.key === 'rust')?.word).toBe('paused by you')
})
