// /devboard full says why the board stays short: Claude Code keeps the height a pane was last resized to (the
// maintainer, 2026-10-15: "command /devboard full doesn't do anything")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { keptNote } from '../hooks/keptsize.ts'

test('a kept height under the one asked is said; none, a taller one or an unreadable file says nothing', () => {
  const kept = (rows: unknown) => JSON.stringify({ pluginPanes: { asked: [], inlineRows: rows } })
  expect(keptNote(kept(21), 60)).toBe('The board stays 21 rows tall: Claude Code keeps the height a pane was last resized to. ' +
    'Resize the pane by hand to make it taller.')
  expect(keptNote(kept(60), 60)).toBe('')
  expect(keptNote(JSON.stringify({ pluginPanes: { asked: [] } }), 60)).toBe('')
  expect(keptNote(JSON.stringify({}), 60)).toBe('')
  expect(keptNote('{ half', 60)).toBe('')
})
