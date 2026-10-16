// The runners' session settings: a block each under the board's top, a plan line and a build line, each with the model
// and the effort dropdowns (Claude Code's own list; default, by size, low to max), the build line's workflows a button
// (the tools runner's cloud one too),
// "default" saying which; a pick shows at once and is written to state/sessions.json, the latest last; Watch says what
// a running session runs on.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Settings } from '../hooks/model.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { changed, options } from '../hooks/settings.ts'
import { RUNNING, WATCHED } from './fixtures.ts'
import type { Node } from '../hooks/layout.ts'
import { board, face, findAll, fits, must, opened, pick, said, stubs, TOOLS, type Calls, type Ui } from './kit.tsx'

const MODELS = ['default', 'opus', 'opus[1m]', 'sonnet']
const FILE = TOOLS + '/state/sessions.json'
// What a line's dropdowns and button say, as drawn shut ("model: default (Opus 5.5) ▾", "[ workflows off ]")
const faces = (tree: Node, line: string) => findAll(must(tree, line), 'Button').map(face)
const BY_SIZE = 'by size (S medium, else high)'
const now = async (ui: Ui, line: string) => faces((await ui.drawn()) as unknown as Node, 'set-runner-' + line + '-line')
const written = (calls: Calls) => JSON.parse(calls.writes.filter(([p]) => p === FILE + '.tmp').at(-1)?.[1] || 'null') as Settings | null

const lane = (plan: [string, string], build: [string, string], workflows = false, cloud = false) =>
  ({ plan: { model: plan[0], effort: plan[1] }, build: { model: build[0], effort: build[1] }, workflows, cloud })

test('two lines a runner under its name: plan on Opus, build on Sonnet, each by size; the build line has workflows', () => {
  const b = board(RUNNING, 140)
  for (const l of ['runner', 'bugs', 'tools']) {
    expect(faces(b, 'set-' + l + '-plan-line')).toEqual(['model: opus ▾', 'effort: ' + BY_SIZE + ' ▾'])
    expect(faces(b, 'set-' + l + '-build-line')).toEqual(['model: sonnet ▾', 'effort: ' + BY_SIZE + ' ▾', '[ workflows off ]',
      ...(l === 'tools' ? ['[ cloud off ]'] : [])])                                  // the app's runners: no cloud yet
  }
  expect(said(must(b, 'set-runner-words'))).toMatch(/^runner +builds, fixes, rebases, doctors, triage run on/)
  expect(said(must(b, 'set-tools-words'))).toMatch(/^tools runner  builds, fixes run on/)
  expect(said(must(b, 'set-runner-plan-name')).trim()).toBe('plan')
  expect(said(must(b, 'set-runner-build-name')).trim()).toBe('build')
  const tools = { ...RUNNING, settings: { tools: lane(['sonnet', 'max'], ['haiku', 'low'], true) } }
  expect(faces(board(tools, 140), 'set-tools-plan-line')).toEqual(['model: sonnet ▾', 'effort: max ▾'])
  expect(faces(board(tools, 140), 'set-tools-build-line')).toEqual(['model: haiku ▾', 'effort: low ▾', '[ workflows on ]', '[ cloud off ]'])
  const cloud = { ...RUNNING, settings: { tools: lane(['opus', 'high'], ['sonnet', 'high'], false, true) } }
  expect(faces(board(cloud, 140), 'set-tools-build-line').at(-1)).toBe('[ cloud on ]')
  for (const cols of [60, 80, 95, 110, 140]) fits(board(cloud, cols), cols)
  expect(faces(board(tools, 140), 'set-runner-build-line')[0]).toBe('model: sonnet ▾')   // a read with no runner's: the default
  const known = { ...RUNNING, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5 1M' }, default_effort: { '': 'xhigh', bugs: 'high' },
    settings: { bugs: lane(['default', 'default'], ['default', 'default']) } }
  expect(faces(board(known, 140), 'set-bugs-plan-line')).toEqual(['model: default (Opus 5.5 1M) ▾', 'effort: default (high) ▾'])   // which default
  expect(faces(board(known, 140), 'set-bugs-build-line').slice(0, 2)).toEqual(['model: default (Opus 5.5 1M) ▾', 'effort: default (high) ▾'])
  for (const cols of [60, 80, 95, 110, 140]) fits(board(known, cols), cols)
})

test('narrow: the labels go first, then the dropdowns take a line of their own', () => {
  const known = { ...RUNNING, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5' }, default_effort: { '': 'xhigh', bugs: 'xhigh' } }
  const plain = { ...known, settings: { '': lane(['default', 'default'], ['default', 'default']) } }
  expect(faces(board(plain, 140), 'set-runner-build-line')).toEqual(['model: default (Opus 5.5) ▾', 'effort: default (xhigh) ▾', '[ workflows off ]'])
  const labelless = faces(board(plain, 80), 'set-runner-build-line')
  expect(labelless.slice(0, 2)).toEqual(['default (Opus 5.5) ▾', 'default (xhigh) ▾'])
  const narrow = board(plain, 60)
  expect(must(narrow, 'set-runner-build-controls')).toBeDefined()
  expect(said(must(narrow, 'set-runner-words'))).toMatch(/^runner +builds/)
  expect(said(must(narrow, 'set-runner-build-name')).trim()).toBe('build')
})

test('the options: the model Claude Code\'s own list, the effort default, by size, low to max, the one set kept; a pick sets it', () => {
  expect(options('model', MODELS, 'default', 'Opus 5.5')).toEqual([{ value: 'default', label: 'default (Opus 5.5)' }, { value: 'opus' },
    { value: 'opus[1m]' }, { value: 'sonnet' }])
  expect(options('model', MODELS, 'gone', '').map((o) => o.value)).toEqual(['gone', ...MODELS])     // no more in the list: kept first
  expect(options('model', [], 'opus', '').map((o) => o.value)).toEqual(['opus', 'default'])          // no list read yet
  expect(options('effort', MODELS, 'by-size', 'xhigh')).toEqual([{ value: 'default', label: 'default (xhigh)' },
    { value: 'by-size', label: BY_SIZE }, { value: 'low' }, { value: 'medium' }, { value: 'high' }, { value: 'xhigh' }, { value: 'max' }])
  const s = DEFAULT
  expect(changed(s, 'plan.model', 'sonnet').plan).toEqual({ model: 'sonnet', effort: 'by-size' })
  expect(changed(s, 'plan.model', 'sonnet').build).toEqual(DEFAULT.build)                              // the other line stays
  expect(changed(s, 'build.effort', 'max').build).toEqual({ model: 'sonnet', effort: 'max' })
  expect(changed(s, 'build.model', 'opus').build.model).toBe('opus')
  expect(changed(s, 'plan.effort', 'low').plan.effort).toBe('low')
  expect(changed(s, 'workflows').workflows).toBe(true)
  expect(changed(s, 'cloud')).toEqual({ ...s, cloud: true })                                        // cloud alone
})

test('a press shows at once; state/sessions.json is written whole after the last of a run of presses', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-plan-model', 'sonnet')
  await pick(ui, 'set-runner-plan-model', 'opus[1m]')
  expect(await now(ui, 'plan')).toEqual(['model: opus[1m] ▾', 'effort: ' + BY_SIZE + ' ▾'])
  expect(written(calls)).toBe(null)
  await ui.press({ key: 'set-bugs-workflows' })
  await pick(ui, 'set-tools-build-effort', 'high')                                      // the tools runner's own build line
  await ui.press({ key: 'set-tools-cloud' })
  await clock.advance(400)
  expect(written(calls)).toEqual({ '': lane(['opus[1m]', 'by-size'], ['sonnet', 'by-size']),
    bugs: lane(['opus', 'by-size'], ['sonnet', 'by-size'], true), tools: lane(['opus', 'by-size'], ['sonnet', 'high'], false, true) })
  expect(calls.writes.filter(([p]) => p === FILE + '.tmp')).toHaveLength(1)
  expect(calls.runs).toContainEqual(['/bin/mv', '-f', FILE + '.tmp', FILE])
})

test('a read that began before the write says the old settings: the board keeps the new ones', async ($, on) => {
  const { calls, clock } = stubs(on, (c) => (written(c) ? { ...RUNNING, settings: written(c)! } : RUNNING) as BoardData, { models: MODELS })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-build-effort', 'max')
  await clock.advance(5000)                                                             // reads ran meanwhile
  expect((await now(ui, 'build'))[1]).toBe('effort: max ▾')
  await clock.advance(10000)
  expect((await now(ui, 'build'))[1]).toBe('effort: max ▾')
  expect(written(calls)?.['']?.build.effort).toBe('max')
})

test('a write that fails says so, and the next read shows what is on disk', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { models: MODELS, mv: 'disk full' })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-build-effort', 'max')
  await clock.advance(400)
  expect(calls.toasts).toContain('Could not save the session settings: disk full')
  await clock.advance(6000)
  expect((await now(ui, 'build'))[1]).toBe('effort: ' + BY_SIZE + ' ▾')
})

test('Watch names the stage: a plan session, a build session, a retry after the label', () => {
  const as = (label: string, how: string) => ({ ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, label, how }] } })
  expect(said(must(board(as('plan', 'plan · opus · high · workflows off'), 140, { watch: true }), 'w--h')))
    .toBe('▾ WATCH · RUNNER  plan session · opus · high · workflows off · 12 min · 1.40 M units')
  expect(said(must(board(as('build', 'build · sonnet · medium · workflows off'), 140, { watch: true }), 'w--h')))
    .toBe('▾ WATCH · RUNNER  build session · sonnet · medium · workflows off · 12 min · 1.40 M units')
  expect(said(must(board(as('build', 'retry · opus · high · workflows off'), 140, { watch: true }), 'w--h')))
    .toBe('▾ WATCH · RUNNER  build session · retry · opus · high · workflows off · 12 min · 1.40 M units')
})

test('Watch says what the running session runs on', () => {
  const how = { ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, how: 'opus · xhigh · workflows on' }] } }
  expect(said(must(board(how, 140, { watch: true }), 'w--h'))).toBe('▾ WATCH · RUNNER  build session · opus · xhigh · workflows on · 12 min · 1.40 M units')
})
