// The runners' session settings: a line each under the board's top, the model and the effort dropdowns (Claude Code's
// own list; default to max), workflows a button, "default" saying which; a pick shows at once and is written to
// state/sessions.json, the latest last; Watch says what a running session runs on.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Settings } from '../hooks/model.ts'
import { changed, options } from '../hooks/settings.ts'
import { RUNNING, WATCHED } from './fixtures.ts'
import type { Node } from '../hooks/layout.ts'
import { board, face, findAll, fits, must, opened, pick, said, stubs, TOOLS, type Calls, type Ui } from './kit.tsx'

const MODELS = ['default', 'opus', 'opus[1m]', 'sonnet']
const FILE = TOOLS + '/state/sessions.json'
// What a line's dropdowns and button say, as drawn shut ("model: default (Opus 5.5) ▾", "[ workflows off ]")
const faces = (tree: Node, line: string) => findAll(must(tree, line), 'Button').map(face)
const now = async (ui: Ui, part: string) => faces((await ui.drawn()) as unknown as Node, 'set-runner-line')[['model', 'effort', 'workflows'].indexOf(part)]
const written = (calls: Calls) => JSON.parse(calls.writes.filter(([p]) => p === FILE + '.tmp').at(-1)?.[1] || 'null') as Settings | null

test('a line each under the top: the runner\'s, the bug runner\'s and the tools runner\'s model and effort dropdowns, workflows a button', () => {
  const b = board(RUNNING, 140)
  expect(faces(b, 'set-runner-line')).toEqual(['model: default (not known yet) ▾', 'effort: default (not known yet) ▾', '[ workflows off ]'])
  expect(faces(b, 'set-bugs-line')).toEqual(['model: default (not known yet) ▾', 'effort: default (not known yet) ▾', '[ workflows off ]'])
  expect(faces(b, 'set-tools-line')).toEqual(['model: default (not known yet) ▾', 'effort: default (not known yet) ▾', '[ workflows off ]'])
  const wide = board(RUNNING, 200)                                          // room for the words whole
  expect(said(must(wide, 'set-runner-words'))).toMatch(/^runner +builds, fixes, rebases, doctors, triage run on/)
  expect(said(must(wide, 'set-tools-words'))).toMatch(/^tools runner  builds, fixes run on/)
  const tools = { ...RUNNING, settings: { tools: { model: 'opus', effort: 'max', workflows: true } }, default_model: { '': '', bugs: '', tools: 'Opus 5.5' } }
  expect(faces(board(tools, 140), 'set-tools-line')).toEqual(['model: opus ▾', 'effort: max ▾', '[ workflows on ]'])
  expect(faces(board(tools, 140), 'set-runner-line')[0]).toBe('model: default (not known yet) ▾')   // a read with no runner's: the default
  const set = { ...RUNNING, settings: { '': { model: 'opus[1m]', effort: 'max', workflows: true }, bugs: { model: 'default', effort: 'low', workflows: false } } }
  expect(faces(board(set, 140), 'set-runner-line')).toEqual(['model: opus[1m] ▾', 'effort: max ▾', '[ workflows on ]'])
  const known = { ...set, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5 1M' }, default_effort: { '': 'xhigh', bugs: 'high' } }
  expect(faces(board({ ...known, settings: { ...known.settings, bugs: { ...known.settings.bugs, effort: 'default' } } }, 140), 'set-bugs-line').slice(0, 2))
    .toEqual(['model: default (Opus 5.5 1M) ▾', 'effort: default (high) ▾'])   // which default, in words
  for (const cols of [60, 80, 95, 110, 140]) fits(board(known, cols), cols)
})

test('beside the dropdowns, what each runner\'s sessions are shows whole or not at all, the same on all three lines', () => {
  // the maintainer, 2026-10-14, of three lines each cut to "builds, fixes…": the words told nothing apart
  const known = { ...RUNNING, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5', tools: 'Opus 5.5' },
    default_effort: { '': 'xhigh', bugs: 'xhigh', tools: 'xhigh' } }
  const seen = new Set<boolean>()
  for (const cols of [95, 100, 110, 120, 130, 140, 160, 200]) {
    const b = board(known, cols)
    const words = ['runner', 'bugs', 'tools'].map((l) => said(must(b, 'set-' + l + '-words')).trim())
    expect(words.join(' | ')).not.toMatch(/…/)
    expect(new Set(words.map((w) => w.endsWith('run on'))).size).toBe(1)
    seen.add(words[0]!.endsWith('run on'))
  }
  expect([...seen].sort()).toEqual([false, true])                            // narrower the names alone, wider all of it
})

test('narrow: the labels go first, then the dropdowns take a line of their own', () => {
  const known = { ...RUNNING, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5' }, default_effort: { '': 'xhigh', bugs: 'xhigh' } }
  expect(faces(board(known, 95), 'set-runner-line')).toEqual(['model: default (Opus 5.5) ▾', 'effort: default (xhigh) ▾', '[ workflows off ]'])
  expect(faces(board(known, 80), 'set-runner-line').slice(0, 2)).toEqual(['default (Opus 5.5) ▾', 'default (xhigh) ▾'])
  const narrow = board(known, 60)
  expect(must(narrow, 'set-runner-controls')).toBeDefined()
  expect(said(must(narrow, 'set-runner-words'))).toMatch(/^runner +builds/)
})

test('the options: the model Claude Code\'s own list, the effort default to max, the one set kept; a pick sets it', () => {
  expect(options('model', MODELS, 'default', 'Opus 5.5')).toEqual([{ value: 'default', label: 'default (Opus 5.5)' }, { value: 'opus' },
    { value: 'opus[1m]' }, { value: 'sonnet' }])
  expect(options('model', MODELS, 'gone', '').map((o) => o.value)).toEqual(['gone', ...MODELS])     // no more in the list: kept first
  expect(options('model', [], 'opus', '').map((o) => o.value)).toEqual(['opus', 'default'])          // no list read yet
  expect(options('effort', MODELS, 'xhigh', 'xhigh')).toEqual([{ value: 'default', label: 'default (xhigh)' }, { value: 'low' },
    { value: 'medium' }, { value: 'high' }, { value: 'xhigh' }, { value: 'max' }])
  const s = { model: 'default', effort: 'default', workflows: false }
  expect([changed(s, 'model', 'sonnet').model, changed(s, 'effort', 'max').effort, changed(s, 'workflows').workflows]).toEqual(['sonnet', 'max', true])
})

test('a press shows at once; state/sessions.json is written whole after the last of a run of presses', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-model', 'opus')
  await pick(ui, 'set-runner-model', 'opus[1m]')
  expect(await now(ui, 'model')).toBe('model: opus[1m] ▾')
  expect(written(calls)).toBe(null)
  await ui.press({ key: 'set-bugs-workflows' })
  await pick(ui, 'set-tools-effort', 'high')                                            // the tools runner's own line
  await clock.advance(400)
  expect(written(calls)).toEqual({ '': { model: 'opus[1m]', effort: 'default', workflows: false }, bugs: { model: 'default', effort: 'default', workflows: true },
    tools: { model: 'default', effort: 'high', workflows: false } })
  expect(calls.writes.filter(([p]) => p === FILE + '.tmp')).toHaveLength(1)
  expect(calls.runs).toContainEqual(['/bin/mv', '-f', FILE + '.tmp', FILE])
})

test('a read that began before the write says the old settings: the board keeps the new ones', async ($, on) => {
  const { calls, clock } = stubs(on, (c) => (written(c) ? { ...RUNNING, settings: written(c)! } : RUNNING) as BoardData, { models: MODELS })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-effort', 'max')
  await clock.advance(5000)                                                             // reads ran meanwhile
  expect(await now(ui, 'effort')).toBe('effort: max ▾')
  await clock.advance(10000)
  expect(await now(ui, 'effort')).toBe('effort: max ▾')
  expect(written(calls)?.['']?.effort).toBe('max')
})

test('a write that fails says so, and the next read shows what is on disk', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS, mv: 'disk full' })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-effort', 'max')
  await clock.advance(400)
  expect(calls.toasts).toContain('Could not save the session settings: disk full')
  await clock.advance(6000)
  expect(await now(ui, 'effort')).toBe('effort: default (not known yet) ▾')
})

test('Watch says what the running session runs on', () => {
  const how = { ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, how: 'opus · xhigh · workflows on' }] } }
  expect(said(must(board(how, 140, { watch: true }), 'w--h'))).toBe('▾ WATCH · RUNNER  build session · opus · xhigh · workflows on · 12 min · 1.40 M units')
})
