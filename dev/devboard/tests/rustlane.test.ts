// The Rust runner's lane (hooks/lanes.ts RUST_LANE; DECISIONS "PR Watch moves to Rust one piece at a time", part 2 of 4):
// its In flight, Queue, Done and Parked under the RUST heading, its turn in the forecast, its row in NOW. State only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { LISTS, turnLists } from '../hooks/lists.ts'
import { RUNNING, RUST_ITEMS, RUST_QUEUED } from './fixtures.ts'

const done = [{ title: 'Rust piece 0', time: '10:00' }] as never
const parked = [{ title: 'Rust piece 9', why: 'x' }] as never
const WITH: BoardData = { ...RUNNING, rust: RUST_QUEUED, done: { rust: done }, parked: { rust: parked } } as BoardData

test('the Rust runner takes its turn while it runs, none while paused by you', () => {
  expect(turnLists(WITH).rust).toEqual(RUST_ITEMS)
  expect(turnLists({ ...WITH, lane_pauses: { rust: '21:04' } }).rust).toEqual([])
})
