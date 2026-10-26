// A runner you stopped (its STOP file used up) says amber "stopped by you at 20:54" on its row, with its own Start; no Stuck
// row, no red (the maintainer, 2026-10-26: the bug runner's STUCK card said "stopped (STOP file)")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { runnerRows } from '../hooks/runnerrows.ts'
import { stuck } from '../hooks/reader/stuck.ts'
import { BUGS_OFF, SHIPPING } from './fixtures.ts'

const stopped = (why: string): BoardData => ({ ...SHIPPING, failing: [], bugs: { ...BUGS_OFF,
  runner: { ...BUGS_OFF.runner, state: 'stopped', stopped: { why, time: '20:54' } } } })

test('a stop you asked for: amber on its row, no Stuck row', () => {
  const d = stopped('stopped (STOP file)')
  expect(stuck(d).some((r) => /stopped/.test(r.what))).toBe(false)
  const row = runnerRows(d).find((r) => r.key === 'bugs')!
  expect(row).toMatchObject({ word: 'stopped by you at 20:54', dot: 'warning' })
})

test('any other stop stays red', () => {
  const d = stopped('no progress on x')
  expect(stuck(d).some((r) => /bug runner stopped/.test(r.what))).toBe(true)
  expect(runnerRows(d).find((r) => r.key === 'bugs')).toMatchObject({ word: 'stopped', dot: 'error' })
})
