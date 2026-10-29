// The runners' session settings: a block each under the board's top, a plan line and a build line, each with the model
// and the effort dropdowns (/model's five rows with version and line; default, by size, low to max), the build line's workflows a button,
// a source radio per runner (subscription, API credit or cloud),
// "default" saying which; a pick shows at once and is written to state/sessions.json, the latest last; Watch says what
// a running session runs on.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Settings, Source } from '../hooks/model.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { changed, inEffect, options, shown, type Lane, type Part } from '../hooks/settings.ts'
import { MODEL_ROWS } from '../hooks/models.ts'
import { RUNNING, WATCHED } from './fixtures.ts'
import { place, type Node } from '../hooks/layout.ts'
import { board, face, findAll, fits, must, opened, pick, runs, said, stubs, TOOLS, type Calls, type Ui } from './kit.tsx'

// What a line's dropdowns and button say, as drawn shut ("model: Default · Opus 5.5 ▾", "[ workflows off ]")
const faces = (tree: Node, line: string) => findAll(must(tree, line), 'Button').map(face)
const BY_SIZE = 'by size (S medium, else high)'
const now = async (ui: Ui, line: string) => faces((await ui.drawn()) as unknown as Node, 'set-runner-' + line + '-line')
const sets = (calls: Calls) => calls.runs.filter((a) => a[2] === 'set-setting')
// What the runs of run-queue.sh set-setting leave in the file, from the defaults (null: none ran)
const written = (calls: Calls): Settings | null => sets(calls).reduce<Settings | null>((all, a) => {
  const lane = (a[3] === 'runner' ? '' : a[3]) as Lane
  const now = all || shown(null)
  return { ...now, [lane]: changed(now[lane], a[4] as Part, a[5]) }
}, null)

const lane = (plan: [string, string], build: [string, string], workflows = false, source: Source = 'api') =>
  ({ plan: { model: plan[0], effort: plan[1] }, build: { model: build[0], effort: build[1] }, workflows, source })

test('each runner has its own box: its name on the top border, plan and build lines, a dotted rule, source and workflows rows', () => {
  const b = board(RUNNING, 140)
  const sizes = 'by size: S medium, else high ▾'
  for (const l of ['runner', 'bugs', 'tools']) {
    expect(faces(b, 'set-' + l + '-plan-line')).toEqual(['Opus 5.5 ▾', sizes])
    expect(faces(b, 'set-' + l + '-build-line')).toEqual(['Sonnet 5.5 ▾', sizes])
    expect(faces(b, 'set-' + l + '-workflows-line')).toEqual(['○ off'])
    expect(faces(b, 'set-' + l + '-source-line')).toEqual(['● subscription', '○ API credit', '○ cloud'])   // one filled
    expect(said(must(b, 'set-' + l + '-rule'))).toMatch(/^│ ┄+ │$/)
  }
  expect(said(must(b, 'set-runner-top'))).toMatch(/^╭─ Queue runner · builds · fixes · rebases · doctors · triage ─+╮$/)
  expect(said(must(b, 'set-tools-top'))).toMatch(/^╭─ Tools runner · builds · fixes ─+╮$/)
  for (const part of ['plan', 'build']) {
    const line = said(must(b, 'set-runner-' + part + '-line'))
    expect(line).toMatch(new RegExp('^│ ' + part + ' +model'))
    expect(line).toContain('effort')
  }
  const effort = (part: string) => said(must(b, 'set-runner-' + part + '-line')).indexOf('effort')
  expect(effort('plan')).toBe(effort('build'))                                  // the effort in one column
  for (const row of ['source', 'workflows']) expect(said(must(b, 'set-runner-' + row + '-line'))).toMatch(new RegExp('^(│ )+' + row + ' '))   // yellow label, its control after
  const left = (key: string) => place(b, 140, key)!.left
  expect(left('set-runner-source-subscription')).toBe(left('set-runner-workflows'))   // the radio and the switch in one column
  expect(() => must(b, 'set-heads')).toThrow()                                  // no column heads
  const tools = { ...RUNNING, settings: { tools: lane(['sonnet', 'max'], ['haiku', 'low'], true) } }
  expect(faces(board(tools, 140), 'set-tools-plan-line')).toEqual(['Sonnet 5.5 ▾', 'max ▾'])
  expect(faces(board(tools, 140), 'set-tools-build-line')).toEqual(['Haiku 5.5 ▾', 'low ▾'])
  expect(faces(board(tools, 140), 'set-tools-workflows-line')).toEqual(['● on'])
  const cloud = { ...RUNNING, cloud_on: true, settings: { tools: lane(['opus', 'high'], ['sonnet', 'high'], false, 'cloud') } }
  expect(faces(board(cloud, 140), 'set-tools-source-line')).toEqual(['○ subscription', '○ API credit', '● cloud'])
  for (const cols of [60, 80, 95, 110, 140]) fits(board(cloud, cols), cols)
  const known = { ...RUNNING, default_model: { '': 'Opus 5.5', bugs: 'Opus 5.5 1M' }, default_effort: { '': 'xhigh', bugs: 'high' },
    settings: { bugs: lane(['default', 'default'], ['default', 'default']) } }
  expect(faces(board(known, 140), 'set-bugs-plan-line')).toEqual(['Default · Opus 5.5 1M ▾', 'default (high) ▾'])   // which default
  for (const cols of [60, 80, 95, 110, 140]) fits(board(known, cols), cols)
})

test('the widest line of a box fits 80 columns, its sides included', () => {
  const b = board(RUNNING, 140)
  for (const key of ['set-runner-top', 'set-runner-rule', 'set-runner-plan-line', 'set-runner-build-line', 'set-runner-workflows-line']) {
    const n = must(b, key)
    const text = n.type === 'Box' ? findAll(n, 'Button').map(face).join('') + said(n) : said(n)
    expect(text.length).toBeLessThanOrEqual(80)
  }
})

test('narrow, 86 and 72 columns: a box per runner with its name in the border, model and effort on two lines in one column, nothing cut', () => {
  for (const cols of [86, 72]) {
    const b = board(RUNNING, cols)
    for (const l of ['runner', 'bugs', 'testfix', 'tools']) {
      expect(said(must(b, 'set-' + l + '-top'))).toMatch(/^╭─ \w+ runner · builds.*─╮$/)
      expect(said(must(b, 'set-' + l + '-top'))).not.toContain('…')
      expect(faces(b, 'set-' + l + '-build-model-line')).toEqual(['Sonnet 5.5 ▾'])
      expect(faces(b, 'set-' + l + '-build-effort-line')).toEqual(['by size: S medium, else high ▾'])
      const [m, e] = ['model', 'effort'].map((w) => said(must(b, 'set-' + l + '-build-' + w + '-line')))
      expect(m).toMatch(/^│ build +model/)
      expect(e).toMatch(/^│ +effort/)
      expect(place(b, cols, 'set-' + l + '-build-model')!.left).toBe(place(b, cols, 'set-' + l + '-build-effort')!.left)
      expect(said(must(b, 'set-' + l + '-rule'))).toMatch(/^│ ┄+ │$/)
      expect(faces(b, 'set-' + l + '-workflows-line')).toEqual(['○ off'])
    }
    expect(said(must(b, 'set-runner-top')).length).toBe(said(must(b, 'set-runner-rule')).length)
    fits(b, cols)
  }
})

test('the model list is /model\'s five in order, each with its version and line', () => {
  const rows = options('model', {}, 'default', 'Opus 5.5')
  expect(rows.map((o) => o.value)).toEqual(['default', 'opus', 'fable', 'sonnet', 'haiku'])
  expect(rows.map((o) => o.label)).toEqual(['Default (recommended)', 'Opus', 'Fable', 'Sonnet', 'Haiku'])
  expect(rows.map((o) => 'note' in o && o.note)).toEqual(MODEL_ROWS.map((r, i) => (i === 0 ? 'Opus 5.5' : r.version) + ' · ' + r.line))
  expect(rows[2]).toMatchObject({ note: 'Fable 5.1 · Most capable for your hardest and longest-running tasks', short: 'Fable 5.1' })
  expect(rows[0]).toMatchObject({ note: 'Opus 5.5 · Best for everyday, complex tasks', short: 'Default · Opus 5.5' })
  const read = options('model', { sonnet: { version: 'Sonnet 6' } }, 'sonnet', '')
  expect(read[3]).toMatchObject({ note: 'Sonnet 6 · Efficient for routine tasks', short: 'Sonnet 6' })   // a read wins
  expect(options('model', {}, 'default', 'Opus 5.5 1M')[0]).toMatchObject({ short: 'Default · Opus 5.5 1M' })
  const hand = options('model', {}, 'opus[1m]', '')
  expect(hand[0]).toEqual({ value: 'opus[1m]' })                                                   // a hand-set value shows as it is
  expect(hand.slice(1).map((o) => o.value)).toEqual(['default', 'opus', 'fable', 'sonnet', 'haiku'])
  expect(rows.map((o) => o.value)).not.toContain('best')
  expect(rows.map((o) => o.value)).not.toContain('opusplan')
})

test('the effort options: default, by size, low to max, the one set kept; a pick sets it', () => {
  expect(options('effort', {}, 'by-size', 'xhigh')).toEqual([{ value: 'default', label: 'default (xhigh)' },
    { value: 'by-size', label: BY_SIZE, short: 'by size: S medium, else high' }, { value: 'low' }, { value: 'medium' }, { value: 'high' }, { value: 'xhigh' }, { value: 'max' }])
  expect(options('effort', {}, 'gone', '').map((o) => o.value)[0]).toBe('gone')
  const s = DEFAULT
  expect(changed(s, 'plan.model', 'sonnet').plan).toEqual({ model: 'sonnet', effort: 'by-size' })
  expect(changed(s, 'plan.model', 'sonnet').build).toEqual(DEFAULT.build)                              // the other line stays
  expect(changed(s, 'build.effort', 'max').build).toEqual({ model: 'sonnet', effort: 'max' })
  expect(changed(s, 'build.model', 'opus').build.model).toBe('opus')
  expect(changed(s, 'plan.effort', 'low').plan.effort).toBe('low')
  expect(changed(s, 'workflows').workflows).toBe(true)
  expect(changed(s, 'source', 'cloud')).toEqual({ ...s, source: 'cloud' })                           // the source alone
  expect(changed(s, 'source', 'x')).toEqual(s)                                                       // not one of the three: nothing
  expect([inEffect('api', false, true), inEffect('cloud', true, false), inEffect('cloud', false, true), inEffect('subscription', false, false)])
    .toEqual(['subscription', 'subscription', 'cloud', 'subscription'])                              // a pick counts while its master is on
})

test('a press shows at once; state/sessions.json is written (run-queue.sh set-setting, one run per press) after the last of a run of presses', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-plan-model', 'sonnet')
  await pick(ui, 'set-runner-plan-model', 'fable')
  expect(await now(ui, 'plan')).toEqual(['Fable 5.1 ▾', 'by size: S medium, else high ▾'])
  expect(written(calls)).toBe(null)
  await ui.press({ key: 'set-bugs-workflows' })
  await pick(ui, 'set-tools-build-effort', 'high')                                      // the tools runner's own build line
  await ui.press({ key: 'set-tools-source-cloud' })
  await clock.advance(400)
  expect(written(calls)).toEqual({ '': lane(['fable', 'by-size'], ['sonnet', 'by-size']),
    bugs: lane(['opus', 'by-size'], ['sonnet', 'by-size'], true), testfix: lane(['opus', 'by-size'], ['sonnet', 'by-size']),
    tools: lane(['opus', 'by-size'], ['sonnet', 'high'], false, 'cloud'), rust: lane(['opus', 'by-size'], ['sonnet', 'by-size']) })
  expect(sets(calls).map((a) => a.slice(3))).toEqual([['runner', 'plan.model', 'sonnet'], ['runner', 'plan.model', 'fable'],
    ['bugs', 'workflows', 'true'], ['tools', 'build.effort', 'high'], ['tools', 'source', 'cloud']])   // each press, in order
})

test('the source is a radio: a press picks it and unpicks the others, on every runner; a switched-off master shows the pick dim', async ($, on) => {
  const { clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  const radio = async () => faces((await ui.drawn()) as unknown as Node, 'set-tools-source-line')
  expect(await radio()).toEqual(['● subscription', '○ API credit', '○ cloud'])
  await ui.press({ key: 'set-tools-source-cloud' })
  expect(await radio()).toEqual(['● subscription', '○ API credit', '○ cloud'])
  await ui.press({ key: 'set-tools-source-subscription' })
  expect(await radio()).toEqual(['● subscription', '○ API credit', '○ cloud'])
  expect(faces((await ui.drawn()) as unknown as Node, 'set-bugs-source-line')[1]).toBe('○ API credit')   // the others' picks wait for the master switch
  await clock.advance(400)
})

test('a pick whose master switch is off: the dot stays on subscription, a second line says it; master on: the dot on the pick, no line', () => {
  const picked = (extra: object, cols: number) => board({ ...RUNNING, ...extra, settings: { tools: lane(['opus', 'high'], ['sonnet', 'high'], false, 'cloud') } }, cols)
  const line = (b: Node) => said(must(b, 'set-tools-source-line'))
  expect(line(picked({ cloud_on: false }, 140))).toContain('● subscription')
  expect(line(picked({ cloud_on: false }, 140))).toContain('○ cloud')
  expect(line(picked({ cloud_on: false }, 140))).toContain('cloud is off for all: back to it when on')
  expect(line(picked({ cloud_on: true }, 140))).toContain('● cloud')
  expect(line(picked({ cloud_on: true }, 140))).not.toContain('off for all')
  const api = board({ ...RUNNING, api_credit: false }, 140)
  expect(said(must(api, 'set-bugs-source-line'))).toContain('● subscription')
  expect(said(must(api, 'set-bugs-source-line'))).toContain('○ API credit')
  expect(said(must(api, 'set-bugs-source-line'))).toContain('API credit is off for all: back to it when on')
  const on = board({ ...RUNNING, api_credit: true }, 140)
  expect(said(must(on, 'set-bugs-source-line'))).toContain('● API credit')
  expect(said(must(on, 'set-bugs-source-line'))).not.toContain('off for all')
  for (const cols of [60, 80, 95, 110, 140]) fits(picked({ cloud_on: false }, cols), cols)
})

test('a read that began before the write says the old settings: the board keeps the new ones', async ($, on) => {
  const { calls, clock } = stubs(on, (c) => (written(c) ? { ...RUNNING, settings: written(c)! } : RUNNING) as BoardData)
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-build-effort', 'max')
  await clock.advance(5000)                                                             // reads ran meanwhile
  expect((await now(ui, 'build'))[1]).toBe('max ▾')
  await clock.advance(10000)
  expect((await now(ui, 'build'))[1]).toBe('max ▾')
  expect(written(calls)?.['']?.build.effort).toBe('max')
})

test('a write that fails says so, and the next read shows what is on disk', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { mv: 'disk full' })
  const ui = await opened($, 140)
  await pick(ui, 'set-runner-build-effort', 'max')
  await clock.advance(400)
  expect(calls.toasts).toContain('Could not save the session settings: disk full')
  await clock.advance(6000)
  expect((await now(ui, 'build'))[1]).toBe('by size: S medium, else high ▾')
})

test('Watch names the stage: a plan session, a build session, a retry after the label', () => {
  const as = (label: string, how: string) => ({ ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, label, how }] } })
  expect(said(must(board(as('plan', 'plan · opus · high · workflows off'), 140, { watch: true }), 'w--about')))
    .toBe('plan session · opus · high · workflows off · 12 min · 1.40 M units')
  expect(said(must(board(as('build', 'build · sonnet · medium · workflows off'), 140, { watch: true }), 'w--about')))
    .toBe('build session · sonnet · medium · workflows off · 12 min · 1.40 M units')
  expect(said(must(board(as('build', 'retry · opus · high · workflows off'), 140, { watch: true }), 'w--about')))
    .toBe('build session · retry · opus · high · workflows off · 12 min · 1.40 M units')
})

test('Watch says what the running session runs on', () => {
  const how = { ...WATCHED, sessions: { ...WATCHED.sessions!, runner: [{ ...WATCHED.sessions!.runner[0]!, how: 'opus · xhigh · workflows on' }] } }
  expect(said(must(board(how, 140, { watch: true }), 'w--about'))).toBe('build session · opus · xhigh · workflows on · 12 min · 1.40 M units')
})

test('an empty row between the SETTINGS title and the first runner, wide and narrow', () => {
  // the maintainer, 2026-10-25: "some space above Queue runner or below Settings title, same thing"
  for (const [cols, first] of [[140, 'set-runner-top'], [80, 'set-runner-top']] as const) {
    const b = board(RUNNING, cols)
    const gap = place(b, cols, 'set-runner-gap')!
    expect([gap.height, place(b, cols, first)!.top]).toEqual([1, gap.top + 1])
  }
})

test('the note under the source radio starts with [i]; the box sides are as high as radio and note, the note wrapping inside the box', () => {
  for (const cols of [78, 120]) {
    const b = board({ ...RUNNING, api_credit: false }, cols)
    const note = findAll(must(b, 'set-bugs-source-line'), 'Box').filter((n) => String(n.props?.key).startsWith('set-bugs-source-note'))
    expect(note.length).toBeGreaterThan(0)
    expect(said(note[0]!).startsWith('[i] API credit is off')).toBe(true)
    expect(said(note[0]!)).toMatch(/^\[i\] /)
    for (const side of ['set-bugs-sourcel', 'set-bugs-sourcer']) {
      const bars = findAll(must(b, side), 'Text').map(said)
      expect(bars).toHaveLength(1 + note.length)                               // a │ for the radio row and for each note row
      expect(new Set(bars)).toEqual(new Set([side.endsWith('l') ? '│ ' : ' │']))
    }
    const inner = (cols >= 120 ? 76 : cols - 4) - 10
    for (const n of note) expect(said(n).length).toBeLessThanOrEqual(inner)
    expect(runs(note[0]).find(([t]) => t === '[i] ')?.[1]).toBe('permission')
  }
})
