// The runners' session settings: a line each under the board's top, each part a button that moves it on (the model
// through Claude Code's own list, the effort low to max, workflows on and off), shown at once and written to
// state/sessions.json, the latest last; Watch says what a running session runs on.
import { expect, test } from 'claude-code/testing'
import type { BoardData, Settings } from '../hooks/model.ts'
import { moved } from '../hooks/settings.ts'
import { RUNNING, WATCHED } from './fixtures.ts'
import type { Node } from '../hooks/layout.ts'
import { board, fits, labels, must, opened, said, stubs, TOOLS, type Calls, type Ui } from './kit.tsx'

const MODELS = ['default', 'opus', 'opus[1m]', 'sonnet']
const FILE = TOOLS + '/state/sessions.json'
// What a line's buttons say on the pane as drawn
const now = async (ui: Ui, part: string) => labels((await ui.drawn()) as unknown as Node, 'set-runner-line')[['model', 'effort', 'workflows'].indexOf(part)]
const written = (calls: Calls) => JSON.parse(calls.writes.filter(([p]) => p === FILE + '.tmp').at(-1)?.[1] || 'null') as Settings | null

test('a line each under the top: the runner\'s and the bug runner\'s model, effort and workflows, each a button', () => {
  const b = board(RUNNING, 140)
  expect(labels(b, 'set-runner-line')).toEqual(['default (not known yet)', 'xhigh', 'workflows off'])
  expect(labels(b, 'set-bugs-line')).toEqual(['default (not known yet)', 'xhigh', 'workflows off'])
  expect(said(must(b, 'set-runner-line'))).toMatch(/^runner +builds, fixes, rebases, doctors, triage run on/)
  const set = { ...RUNNING, settings: { '': { model: 'opus[1m]', effort: 'max', workflows: true }, bugs: { model: 'default', effort: 'low', workflows: false } } }
  expect(labels(board(set, 95), 'set-runner-line')).toEqual(['opus[1m]', 'max', 'workflows on'])
  expect(labels(board(set, 95), 'set-bugs-line')).toEqual(['default (not known yet)', 'low', 'workflows off'])
  const known = { ...set, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5 1M' } }
  expect(labels(board(known, 95), 'set-bugs-line')[0]).toBe('default (Opus 5.5 1M)')   // which default, in words
  expect(labels(board(known, 95), 'set-runner-line')[0]).toBe('opus[1m]')
  for (const cols of [60, 80, 140]) fits(board(known, cols), cols)
})

test('each part moves on: the model through the list, the effort low to max and round, workflows on and off', () => {
  const s = { model: 'default', effort: 'xhigh', workflows: false }
  expect(moved(s, 'model', MODELS).model).toBe('opus')
  expect(moved({ ...s, model: 'sonnet' }, 'model', MODELS).model).toBe('default')
  expect(moved({ ...s, model: 'gone' }, 'model', MODELS).model).toBe('default')         // no more in the list: its first
  expect(moved(s, 'model', []).model).toBe('default')                                   // no list read: it stays
  expect([moved(s, 'effort', MODELS).effort, moved({ ...s, effort: 'max' }, 'effort', MODELS).effort]).toEqual(['max', 'low'])
  expect(moved(s, 'workflows', MODELS).workflows).toBe(true)
})

test('a press shows at once; state/sessions.json is written whole after the last of a run of presses', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS })
  const ui = await opened($, 140)
  await ui.press({ key: 'set-runner-model' })
  await ui.press({ key: 'set-runner-model' })
  expect(await now(ui, 'model')).toBe('opus[1m]')
  expect(written(calls)).toBe(null)
  await ui.press({ key: 'set-bugs-workflows' })
  await clock.advance(400)
  expect(written(calls)).toEqual({ '': { model: 'opus[1m]', effort: 'xhigh', workflows: false }, bugs: { model: 'default', effort: 'xhigh', workflows: true } })
  expect(calls.writes.filter(([p]) => p === FILE + '.tmp')).toHaveLength(1)
  expect(calls.runs).toContainEqual(['/bin/mv', '-f', FILE + '.tmp', FILE])
})

test('a read that began before the write says the old settings: the board keeps the new ones', async ($, on) => {
  const { calls, clock } = stubs(on, (c) => (written(c) ? { ...RUNNING, settings: written(c)! } : RUNNING) as BoardData, { models: MODELS })
  const ui = await opened($, 140)
  await ui.press({ key: 'set-runner-effort' })
  await clock.advance(5000)                                                             // reads ran meanwhile
  expect(await now(ui, 'effort')).toBe('max')
  await clock.advance(10000)
  expect(await now(ui, 'effort')).toBe('max')
  expect(written(calls)?.['']?.effort).toBe('max')
})

test('a write that fails says so, and the next read shows what is on disk', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS, mv: 'disk full' })
  const ui = await opened($, 140)
  await ui.press({ key: 'set-runner-effort' })
  await clock.advance(400)
  expect(calls.toasts).toContain('Could not save the session settings: disk full')
  await clock.advance(6000)
  expect(await now(ui, 'effort')).toBe('xhigh')
})

test('Watch says what the running session runs on', () => {
  const how = { ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, how: 'opus · xhigh · workflows on' }] } }
  expect(said(must(board(how, 140, { watch: true }), 'w--h'))).toBe('WATCH · RUNNER  build session · opus · xhigh · workflows on · 12 min · 1.40 M units')
})
