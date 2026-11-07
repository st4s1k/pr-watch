// The lanes table (reader/lanetable.ts): each lane once, every runner with every name, a lane found by any name.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { FOLDERS, LANE_ROWS, laneBy, RUNNERS } from '../hooks/reader/lanetable.ts'

test('each lane is named once', () => {
  const ids = LANE_ROWS.map((r) => r.id)
  expect(new Set(ids).size).toBe(ids.length)
})

test('each runner has a folder, a tmux session, a state, a session, an env name and a tag', () => {
  for (const r of RUNNERS) {
    for (const c of ['folder', 'tmux', 'state', 'session', 'env', 'tag'] as const) expect(r[c] === null).toBe(false)
  }
})

test('a lane is found by any of its names', () => {
  expect(laneBy('env', '')?.id).toBe('app')
  expect(laneBy('state', 'tests')?.id).toBe('suite')
  expect(laneBy('folder', 'tests')?.id).toBe('tests')
  expect(laneBy('folder', 'nothing')).toBeUndefined()
})

test('the queue folders come in table order', () => {
  expect(FOLDERS.map((r) => r.folder)).toEqual(['app', 'bugs', 'tests', 'tools', 'refactor'])
})
