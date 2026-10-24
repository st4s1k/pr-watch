// A runner that stopped because its queue is empty finished: no red banner, no Stuck row, no red edge; its card says
// "Done at 21:36: the queue is empty." (the maintainer, 2026-10-23: "why is this red? is it something bad?")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { stuck } from '../hooks/reader/stuck.ts'
import { runnerEdge } from '../hooks/working.ts'
import { STOPPED } from './fixtures.ts'
import { board, find, must, said } from './kit.tsx'

const DONE: BoardData = { ...STOPPED, stuck: undefined, failing: [],
  runner: { ...STOPPED.runner, stopped: { why: 'the queue is empty: done', time: '21:36' } } }

test('a stop for an empty queue is a finish: no Stuck row, no red banner, no red edge', () => {
  expect(stuck(DONE).filter((r) => /stopped/.test(r.what))).toEqual([])
  expect(stuck(STOPPED).some((r) => /stopped/.test(r.what))).toBe(true)         // any other stop stays
  expect(find(board(DONE, 95), 'banner')).toBeUndefined()
  expect(runnerEdge(DONE)).toBe('dim')
  expect(runnerEdge(STOPPED)).toBe('error')
})

test('its card says Done at the time', () => {
  const text = said(must(board(DONE, 95), 'flight'))
  expect(text).toContain('Done at 21:36: the queue is empty.')
  expect(text).not.toMatch(/Stopped at/)
})
