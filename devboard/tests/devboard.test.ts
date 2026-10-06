import { expect, mock, test } from 'claude-code/testing'
import { board, gateWords, notes, notifications, noteTone, statusLine, WIDE } from '../hooks/words.js'
import { journeyCells, journeyShape, nowAt, PALETTES, paletteFor, usageCells } from '../hooks/paint.js'
import { buttonsWidth, segsWidth } from '../hooks/text.js'
import { boardRow, place, STEP_MS, wheel } from '../hooks/layout.js'
import { endQuestion } from '../hooks/words.js'
import { shimmerCells, usageShape, usageText } from '../hooks/paint.js'
import { DOWN } from '../hooks/gatebox.js'

// Nothing real runs: process.run answers with progress.py's JSON from these fixtures, HOME is a made-up folder
const HOME = '/Users/dev'
const TOOLS = HOME + '/Workspace/pr-watch-tools'

const pane = (columns: number) => ({
  plugin: 'devboard',
  component: 'Pane',
  requestId: 'devboard',
  viewport: { columns: columns + 4, rows: 60 },
  props: { title: 'Dev board', isFocused: false, bodyColumns: columns, placement: 'dock', scroll: { offset: 0, bodyRows: 55 }, view: {} },
}) as const

const WAITS = (detail, weight = 1) => ({ state: 'waits', value: '–', unit: '', detail, weight })
const stages = (build, check, push = WAITS('after the check'), release = WAITS('next patch, v1.72.4', 3)) => [
  { name: 'Build', weight: 30, ...build },
  { name: 'Check', weight: 1, ...check },
  { name: 'Push', ...push },
  { name: 'Release', ...release },
]
const BUILDING_FLIGHT = {
  item: "The tests never show a notification on the Mac's screen", commit: '', units: 1.03, replies: null, release_eta: '12:10',
  size: 'S', kind: 'bug', next: null,
  stages: stages({ state: 'running', value: '15', unit: 'of ~30 min', fraction: 0.5, detail: 'ready ~11:00' }, WAITS('seconds after the build')),
}
// Built, its scripts parse, pushed, and its release being cut, while the next item builds
const SHIPPING_FLIGHT = {
  ...BUILDING_FLIGHT, commit: '83201e2', units: 8.6, replies: 356, release_eta: '11:20',
  stages: stages({ state: 'done', value: '43', unit: 'min', detail: '10:32 – 11:15 · ready', weight: 43 },
    { state: 'done', value: '11:15', unit: '', detail: 'scripts parse', weight: 1 },
    { state: 'done', value: '11:16', unit: '', detail: 'to main', weight: 1 },
    { state: 'running', value: '2', unit: 'of ~4 min', fraction: 0.5, detail: 'v1.72.4 · being cut', weight: 4 }),
  next: { state: 'building', item: 'PR cards newest first, in every band, not by repo', minutes: 4, expected: 56 },
}
// The journey's own test: a done build, a long running check (an item's full suite, as before the tests job)
const JOURNEY = stages({ state: 'done', value: '43', unit: 'min', detail: 'ready', weight: 43 },
  { state: 'running', value: '10', unit: 'of ~38 min', fraction: 0.28, detail: 'the full suite', weight: 38 })

// The tests job (progress.py's tests_job): running, passed, failed with its bug items, idle, not running
const JOB = { state: 'idle', tag: 'v1.72.2', minutes: 38, expected: 38, fraction: null, ends: '', since: '', at: 'yesterday 23:59',
  result: 'passed', failed: [], queued: 0, flaky: 0, tests: 1094, rerunning: null, failing_now: 0, stopped: false, next: '' }
const JOB_RUNNING = { ...JOB, state: 'running', tag: 'v1.72.3', minutes: 10, fraction: 0.26, ends: '11:43', since: '11:05', at: '', result: null }
const JOB_FAILED = { ...JOB, state: 'failed', tag: 'v1.72.3', minutes: 41, at: '11:46', result: 'failed', queued: 1,
  failed: [{ test: 'test_native.Page.test_a_hidden_page_runs_nothing', error: 'AssertionError: never true', queued: true, already: false }] }
const JOB_OFF = { ...JOB, state: 'off' }

const RUNNING = {
  now: '10:41',
  released: [{ tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] }],
  settled: [],
  testing: null,
  rerunning: null,
  building: { item: "The tests never show a notification on the Mac's screen.", minutes: 15, seconds: 900, expected: 30, note: '', label: 'build', cost: 1.03, size: 'S', kind: 'bug' },
  suite_minutes: 35,
  waiting: null,
  inbox: ['An update says the app restarts'],
  runner: { running: true, last: '10:32 start: The tests never show a notification.', paused: null, stopped: null, stopping: false },
  failing: [],
  watchdog: { running: true, doctors: 1, doctors_max: 3, last: '00:37 left for the maintainer: no result line', since: [] },
  usage: { window: 5, window_resets: '15:20', week: 20, week_resets: 'Mon 12 08:00', calendar: 40, pace: '20 % behind', gate_points: 5, gate_open_from_used: 95, estimated: false },
  sessions: {
    runner: [{ label: 'build', pid: '99104', minutes: 15, cost: 1.03 }],
    other: [
      { name: 'pr-watch-64', folder: '~/Workspace/pr-watch', kind: 'interactive', state: 'busy', pid: '5181', minutes: 3 },
      { name: 'devboard', folder: '~/Workspace/pr-watch-tools', kind: 'background', state: 'blocked', pid: '', minutes: 24009 },
    ],
    elsewhere: 2,
  },
  queue: {
    next: [
      { n: 1, title: 'A push the channel\'s review reads counts as that head\'s review', size: 'S', kind: 'behaviour', building: false },
      { n: 2, title: 'PR cards newest first, in every band, not by repo', size: 'S', kind: 'feature', building: false },
      { n: 3, title: 'A failing test check gets a short pass', size: 'S', kind: 'bug', building: false },
    ],
    count: 52,
    parked: [],
    flaky: [{ time: '2026-10-04 22:25', commit: '6a23dd5', test: 'test_pages.Pages.test_my_prs_auto_rebase_switch' }],
  },
  releases: [
    { tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'], cost: 3.2 },
    { tag: 'v1.72.2', time: '23:59', when: 'yesterday 23:59', titles: ['A late read no longer puts back older cards'], cost: 2.88 },
  ],
  usual_build: 3.2,
  stuck: [],
  ship: null,
  flight: BUILDING_FLIGHT,
  tests_job: JOB,
  log: ['11:15 build session: READY 83201e2 The tests never show a notification', '00:37 watchdog: left for the maintainer: no result line'],
}
// The bug runner (progress.py's bugs): waiting for a bug; building one with the one before it being released; stopped
const BUGS_IDLE = { runner: { running: true, state: 'waiting', last: '01:00 no bugs queued: waiting for one', stopped: null, paused: null, stopping: false },
  building: null, ship: null, waiting: null, inbox: [], queue: { next: [], count: 0 }, flight: null, usual_build: 1.5 }
const BUG_ITEMS = Array.from({ length: 6 }, (_, i) => ({ n: i + 1, title: 'Bug number ' + (i + 1), size: 'S', kind: 'bug', building: i === 1 }))
const BUGS_BUILDING = { ...BUGS_IDLE,
  runner: { ...BUGS_IDLE.runner, state: 'building', last: '01:20 start: Bug number 2' },
  building: { item: 'Bug number 2.', minutes: 2, seconds: 130, expected: 15, note: '', label: 'build', cost: 0.4, size: 'S', kind: 'bug' },
  queue: { next: BUG_ITEMS, count: 6 }, inbox: ['A bug from the tests job.'],
  flight: { item: 'Bug number 1', commit: 'abcdef1', units: 1.1, replies: 40, release_eta: '01:24', size: 'S', kind: 'bug',
    stages: stages({ state: 'done', value: '15', unit: 'min', detail: '01:05 – 01:20 · ready', weight: 15 },
      { state: 'done', value: '01:20', unit: '', detail: 'scripts parse', weight: 1 },
      { state: 'done', value: '01:21', unit: '', detail: 'to main', weight: 1 },
      { state: 'running', value: '1', unit: 'of ~3 min', fraction: 0.4, detail: 'v1.72.5 · being cut', weight: 3 }),
    next: { state: 'building', item: 'Bug number 2', minutes: 2, expected: 15 } } }
const BUGS_STOPPED = { ...BUGS_IDLE, queue: { next: BUG_ITEMS.map((i) => ({ ...i, building: false })), count: 6 },
  runner: { ...BUGS_IDLE.runner, running: false, state: 'stopped', last: '01:40 stopping: the build session did not finish',
    stopped: { item: 'Bug number 2.', why: 'the build session did not finish', said: '', time: '01:40' } } }
RUNNING.bugs = BUGS_IDLE
const queueBuilding = (d) => ({ ...d, queue: { ...d.queue, next: d.queue.next.map((i, k) => ({ ...i, building: k === 0 })) } })

const SHIPPING = {
  ...RUNNING,
  flight: SHIPPING_FLIGHT,
  tests_job: JOB_RUNNING,
}
const FAILING = { ...SHIPPING, tests_job: JOB_FAILED }
const JOB_IDLE_FAILED = { ...SHIPPING, tests_job: { ...JOB_FAILED, state: 'idle' } }
const STOPPING = {
  ...SHIPPING,
  building: null,
  runner: { ...RUNNING.runner, stopping: true },
  flight: { ...SHIPPING_FLIGHT, next: { state: 'held', item: 'A push the channel\'s review reads counts as that head\'s review' } },
}
const STUCK = [
  { key: 'stopped:00:37:x', tone: 'error', what: 'runner stopped: the build session did not finish', since: '00:37', minutes: null },
  { key: 'bugs-off', tone: 'warning', what: '1 bug waits: the bug runner is not running', since: '', minutes: null },
]
const STOPPED = {
  ...RUNNING,
  stuck: STUCK,
  building: null,
  flight: null,
  sessions: { runner: [], other: [{ name: 'ORD-20', folder: '~/w', kind: 'interactive', state: 'idle', pid: '1', minutes: 5 }] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null, stopping: false,
    stopped: { item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish', said: "You've hit your weekly limit", time: '00:37' },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
  tests_job: JOB_OFF,
}

// The stubs every test needs; `answers` is what progress.py prints, read after read (the last one repeats)
function stubs(on, answers, opts: { ask?: string, fail?: string, theme?: string, still?: boolean, mv?: string, errors?: object[], submit?: string } = {}) {
  const calls = { runs: [] as string[][], status: [] as string[], registered: [] as string[], toasts: [] as string[], asked: [] as string[], blits: [] as string[],
    writes: [] as string[][], prompts: [] as string[] }
  on('prompt.submit', ($, e) => {
    if (opts.submit) throw new Error(opts.submit)
    calls.prompts.push(e.text)
    return { text: e.text }
  })
  on('fs.write', ($, e) => {
    calls.writes.push([e.path, e.text])
    return { value: undefined }
  })
  const clock = mock.clock(on)
  mock.env(on, { HOME })
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined }
  })
  on('config.list', () => ({ value: [{ key: 'theme', value: opts.theme || 'dark' }, ...(opts.still ? [{ key: 'prefersReducedMotion', value: true }] : [])] }))
  let n = 0
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    if (e.argv[0] === '/bin/kill') return { value: { exitCode: 0, stdout: '', stderr: '' } }
    if (String(e.argv[1]).endsWith('/errorwatch.py')) {
      const out = e.argv[2] === '--take' ? JSON.stringify(calls.runs.filter((a) => a[2] === '--take').length === 1 ? opts.errors || [] : []) : '1'
      return { value: { exitCode: 0, stdout: out, stderr: '' } }
    }
    if (e.argv[0] === '/bin/mv') return { value: { exitCode: opts.mv ? 1 : 0, stdout: '', stderr: opts.mv || '' } }
    if (opts.fail) return { value: { exitCode: 1, stdout: '', stderr: opts.fail } }
    const answer = typeof answers === 'function' ? answers(calls) : answers[Math.min(n++, answers.length - 1)]
    return { value: { exitCode: 0, stdout: JSON.stringify(answer), stderr: '' } }
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined }
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.blit', ($, e) => {
    calls.blits.push(e.key)
    return { value: {} }
  })
  on('ui.log', () => ({ value: undefined }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('ui.close', () => ({ value: undefined }))
  on('tool.call', ($, e) => {
    if (e.tool !== 'AskUserQuestion') return { result: '' }
    calls.asked.push(e.questions[0].question)
    return { result: { answers: { [e.questions[0].question]: opts.ask || 'Keep it running' } } }
  })
  return { calls, clock }
}

async function start($, cwd = HOME + '/Workspace/pr-watch', isInteractive = true) {
  await $.session.start({ surface: 'terminal', isInteractive, cwd })
}

async function opened($, columns = 80, surface: 'terminal' | 'desktop' = 'terminal') {
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  return $.ui.mount({ ...pane(columns), surface })
}

const has = async (ui, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
const find = (node, key) => (node.key === key ? node : (node.children || []).map((c) => find(c, key)).find(Boolean))
const colours = (b64: string) => {
  const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))
  const words = new Uint32Array(bytes.buffer)
  return Array.from({ length: words.length / 3 }, (_, i) => [String.fromCodePoint(words[i * 3]), words[i * 3 + 1]])
}
const hex = (c) => (c.r << 16) | (c.g << 8) | c.b

// Every line fits the width it was laid out for, every card and row fits its parent: nothing wraps
function fits(n, w) {
  if (n.k === 'line') {
    expect(n.w).toBeLessThan(w + 1)
    expect(segsWidth(n.segs) + buttonsWidth(n.buttons)).toBeLessThan(n.w + 1)
  } else if (n.k === 'card') {
    expect(n.width).toBeLessThan(w + 1)
    n.children.forEach((c) => fits(c, n.width - 4))
  } else if (n.k === 'row') {
    expect(n.children.reduce((s, c) => s + c.width, 0) + (n.children.length - 1) * (n.gap || 0)).toBeLessThan(w + 1)
    n.children.forEach((c) => fits(c, c.width))
  } else if (n.k === 'col') {
    n.children.forEach((c) => fits(c, n.width || w))
  } else if (n.k === 'paint') {
    expect(n.columns).toBeLessThan(w + 1)
  }
}

test('it starts only in an interactive session in pr-watch or pr-watch-tools', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($, HOME + '/Workspace/acme-orders')
  await start($, HOME + '/Workspace/pr-watch-dev')
  await start($, HOME + '/Workspace/pr-watch', false)
  expect(calls.registered).toEqual([])
  await start($, HOME + '/Workspace/pr-watch-tools/')
  expect(calls.registered).toEqual(['devboard'])
})

test('wide: In flight over the bug runner\'s, beside the Tests job over Usage; Next up beside Bugs; Released beside Waiting', () => {
  const b = board(SHIPPING, 140)
  expect(find(b, 'row-top').children.map((c) => [c.key, c.width])).toEqual([['main', 92], ['side', 47]])
  expect(find(b, 'main').children.map((c) => [c.key, c.width, !!c.grow])).toEqual([['flight', 92, false], ['bug-flight', 92, true]])
  expect(find(b, 'side').children.map((c) => [c.key, c.width, !!c.grow])).toEqual([['tests', 47, false], ['usage', 47, true]])
  expect(find(b, 'row-queues').children.map((c) => [c.key, c.width])).toEqual([['next', 69], ['bugs', 70]])
  expect(find(b, 'row-lists').children.map((c) => [c.key, c.width])).toEqual([['released', 69], ['waiting', 70]])
  expect(find(b, 'stages').children.map((c) => c.key)).toEqual(['st-Build', 'st-Check', 'st-Push', 'st-Release'])
  expect(WIDE).toBe(110)
})

test('narrow: one column, the same order, a stage per line and the calm week in one line', () => {
  const b = board(SHIPPING, 95)
  expect(find(b, 'row-top')).toBeUndefined()
  expect(b.children.filter((c) => c.k === 'card').map((c) => [c.key, c.width]))
    .toEqual([['flight', 95], ['bug-flight', 95], ['tests', 95], ['next', 95], ['bugs', 95], ['released', 95], ['waiting', 95], ['sessions', 95]])
  const flight = find(b, 'flight')
  const stage = (name) => find(flight, 'st-' + name).segs.filter((x) => !x.paint).map((x) => x.t).join('')
  expect(stage('Build')).toBe('✓ Build   43 min          10:32 – 11:15 · ready')
  expect(stage('Check')).toBe('✓ Check   11:15           scripts parse')
  expect(stage('Push')).toBe('✓ Push    11:16           to main')
  expect(stage('Release')).toBe(' Release 2 of ~4 min     v1.72.4 · being cut')   // its spinner is a Raster
  const week = find(b, 'usage')
  expect(week.k).toBe('line')
  expect(week.segs.find((x) => x.paint === 'bar').columns).toBe(95 - 8 - 61)
  expect(week.segs.filter((x) => !x.paint).map((x) => x.t).join('')).toBe('USAGE     20 %  on pace · 20 % behind · calendar 40 % · pause at 45 %')
})

test('narrow: the week in full when it runs ahead of the calendar or near the gate', () => {
  const ahead = { ...SHIPPING, usage: { ...SHIPPING.usage, week: 43, calendar: 40, pace: '3 % ahead' } }
  expect(find(board(ahead, 95), 'usage').k).toBe('card')
  const near = { ...SHIPPING, usage: { ...SHIPPING.usage, week: 40, calendar: 40, pace: 'on pace', gate_points: 2 } }   // gate at 42 %
  expect(find(board(near, 95), 'usage').k).toBe('card')
})

test('the board sits two columns in from each side, a line below the top and above the end', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 100)
  const pad = await ui.find({ key: 'pad' })
  expect([pad.props.marginX, pad.props.marginY]).toEqual([2, 1])
  expect((await ui.find({ key: 'w-flight' })).props.width).toBe(96)
  expect((await ui.find({ key: 'flight' })).props.width).toBe(96)
})

const LONG = { ...RUNNING, queue: { ...RUNNING.queue, count: 10,
  next: Array.from({ length: 10 }, (_, i) => ({ n: i + 1, title: 'Item ' + (i + 1), size: 'S', kind: 'bug', building: false })) } }
const texts = (node) => [...(node.segs || []).map((s) => s.t), ...(node.children || []).flatMap(texts)]

test('Next up holds the whole queue four at a time; ▲ ▼ move it, and stop at the ends', async ($, on) => {
  const top = find(board(LONG, 80, { queueTop: 0 }), 'next')
  expect(texts(top).join('|')).toMatch(/1–4 of 10/)
  expect(texts(find(board(LONG, 80, { queueTop: 4 }), 'next')).join('|')).toMatch(/5–8 of 10.*Item 5/)
  expect(texts(find(board(LONG, 80, { queueTop: 99 }), 'next')).join('|')).toMatch(/7–10 of 10.*Item 7/)
  expect(texts(find(board(RUNNING, 80, {}), 'next')).join('|')).toMatch(/52 in the queue/)
  stubs(on, [LONG])
  const ui = await opened($, 80)
  await ui.press({ key: 'q-down' })                                      // its ▲ ▼, drawn over its hit layer
  await has(ui, 'Item 5')
  await ui.press({ key: 'q-up' })
  await ui.press({ key: 'q-up' })
  await has(ui, 'Item 1')
})

// What the drawing says now in an element, as text
const drawn = async (ui, key) => [(await ui.find({ key })).text]
const click = (ui, key) => ui.pointer({ type: 'down', x: 1, y: 1, button: 'left', in: 'hit-' + key })

test('a click in a list selects it, highlighted; then its keys scroll it a row or a page; one list at a time', async ($, on) => {
  const both = { ...LONG, bugs: BUGS_BUILDING, releases: Array.from({ length: 8 }, (_, i) =>
    ({ tag: 'v1.72.' + (9 - i), time: '00:36', when: '00:36', titles: ['Release ' + i], cost: 1 })) }
  stubs(on, [both])
  const ui = await opened($, 140)
  const edge = async (key) => (await ui.find({ key })).props.borderColor
  expect(await edge('next')).toBeUndefined()
  await click(ui, 'next')
  expect(await edge('next')).toBe('#93a5ff')                                         // the board's blue
  expect((await ui.find({ key: 'next' })).props.backgroundColor).toBe(undefined)
  await ui.key({ key: 'down', in: 'hit-next' })
  expect((await drawn(ui, 'next')).join('|')).toMatch(/2–5 of 10.*Item 2/)
  await ui.key({ key: 'pagedown', in: 'hit-next' })
  await ui.key({ key: 'pagedown', in: 'hit-next' })
  expect((await drawn(ui, 'next')).join('|')).toMatch(/7–10 of 10.*Item 7/)          // stops at the bottom
  await click(ui, 'released')
  expect(await edge('released')).toBe('#93a5ff')
  expect(await edge('next')).toBeUndefined()                                         // one at a time
  await ui.key({ key: 'down', in: 'hit-released' })
  expect((await drawn(ui, 'released')).join('|')).toMatch(/2–4 of 8.*v1\.72\.8/)
  await ui.press({ key: 'show' })                                                    // a button lets it go
  expect(await edge('released')).toBeUndefined()
})

test('a click anywhere but the selected list lets it go: the background, a plain card, a line, another list', async ($, on) => {
  stubs(on, [{ ...LONG, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  const edge = async (key) => (await ui.find({ key })).props.borderColor
  for (const elsewhere of ['bg-root', 'bg-row-queues', 'flight', 'usage', 'tests', 'waiting', 'states', 'head', 'bg-board']) {
    await click(ui, 'next')
    expect(await edge('next')).toBe('#93a5ff')
    await click(ui, elsewhere)
    expect([elsewhere, await edge('next')]).toEqual([elsewhere, undefined])
  }
  await click(ui, 'next')
  await click(ui, 'next')                                                            // a second click keeps it
  expect(await edge('next')).toBe('#93a5ff')
  await click(ui, 'bugs')                                                            // another list takes it
  expect([await edge('next'), await edge('bugs')]).toEqual([undefined, '#93a5ff'])
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', in: 'gate-box' })     // the gate's box too
  expect(await edge('bugs')).toBeUndefined()
  await click(ui, 'next')
  await ui.press({ key: 'b-down' })                                                  // a list's ▲ ▼ select that list
  expect([await edge('next'), await edge('bugs')]).toEqual([undefined, '#93a5ff'])
})

test('every card and line has a hit layer over it; buttons and the gate box lie over the hit layers', async ($, on) => {
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  for (const key of ['flight', 'bug-flight', 'tests', 'usage', 'next', 'bugs', 'released', 'waiting', 'sessions', 'head', 'states']) {
    const kids = (await ui.find({ key: 'w-' + key })).children
    expect([key, kids[1].children[0].props.key]).toEqual([key, 'hit-' + key])
    expect(kids[1].props.position).toBe('absolute')
  }
  const head = (await ui.find({ key: 'w-head' })).children
  expect(head.at(-1).props).toMatchObject({ position: 'absolute', top: 0, left: 127 })   // Close: over its room in the line
  expect(head.at(-1).children[0].type).toBe('Button')
  expect((await ui.find({ key: 'w-usage' })).children.at(-1).children[0].props.key).toBe('gate-box')
  expect((await ui.find({ key: 'root' })).children[0].children[0].props.key).toBe('hit-bg-root')   // under all
})

test('with no list selected, a hit layer\'s arrow and page keys move the board: to a row marker', async ($, on) => {
  expect([boardRow('down', 0, 10, 41), boardRow('up', 0, 10, 41), boardRow('pagedown', 5, 10, 41), boardRow('end', 0, 10, 41),
    boardRow('home', 3, 10, 41), boardRow('down', 31, 10, 41), boardRow('x', 0, 10, 41)]).toEqual([1, null, 14, 31, 0, null, null])
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'row-1' })).props).toMatchObject({ position: 'absolute', top: 1, left: 0 })
})


test('the wheel over a list moves it a row a step, slowly; at its ends it stays the list\'s; elsewhere the pane scrolls', () => {
  const both = { ...LONG, bugs: { ...BUGS_BUILDING } }
  const laid = board(both, 80, { tops: { next: 0, bugs: 0 } })
  const box = place(laid, 'next')
  const pad = { x: 2, y: 1 }
  const over = { row: box.top + 3 + pad.y, column: box.left + 5 + pad.x }
  const lists = { next: { n: 10, rows: 4 }, bugs: { n: 6, rows: 4 }, released: { n: 2, rows: 3 } }
  const at = (tops, by, now = 1000, last = 0, sel = 'next') => wheel(laid, over, 0, pad, lists, tops, by, now, last, sel)
  expect(at({ next: 0 }, 1, 1000, 0, null)).toBe(null)                           // nothing selected: the pane scrolls
  expect(at({ next: 0 }, 1, 1000, 0, 'bugs')).toBe(null)                         // another list selected: the pane too
  expect(wheel(laid, undefined, 0, pad, lists, { next: 0 }, 1, 1000, 0, 'next')).toEqual({ key: 'next', to: 1 })   // an arrow
  expect(wheel(laid, undefined, 0, pad, lists, { next: 0 }, 20, 1000, 0, 'next')).toEqual({ key: 'next', to: 4 })  // a page
  expect(wheel(laid, undefined, 0, pad, lists, { next: 6 }, 1, 1000, 0, 'next')).toEqual({ key: 'next', to: 6 })   // its end
  expect(at({ next: 0 }, 1)).toEqual({ key: 'next', to: 1 })
  expect(at({ next: 0 }, 5)).toEqual({ key: 'next', to: 1 })                    // a crowd of ticks is still one row
  expect(at({ next: 3 }, -4)).toEqual({ key: 'next', to: 2 })
  expect(at({ next: 0 }, 1, 1000, 1000 - STEP_MS + 1)).toEqual({ key: 'next', to: 0 })   // too soon after the last move
  expect(at({ next: 0 }, -1)).toEqual({ key: 'next', to: 0 })                   // at the top: the list keeps the tick
  expect(at({ next: 6 }, 1)).toEqual({ key: 'next', to: 6 })                    // at the bottom too
  expect(wheel(laid, { ...over, row: over.row - 10 }, 10, pad, lists, { next: 0 }, 1, 1000, 0, 'next')).toEqual({ key: 'next', to: 1 })
  const bugs = place(laid, 'bugs')
  const overBugs = { row: bugs.top + 2 + pad.y, column: bugs.left + 3 + pad.x }
  expect(wheel(laid, overBugs, 0, pad, lists, { bugs: 0 }, 1, 1000, 0, 'bugs')).toEqual({ key: 'bugs', to: 1 })
  expect(wheel(laid, overBugs, 0, pad, { ...lists, bugs: { n: 3, rows: 4 } }, {}, 1, 1000, 0, 'bugs')).toBe(null)   // shown whole
  expect(wheel(laid, overBugs, 0, pad, lists, {}, 1, 1000, 0, 'next')).toBe(null)   // over Bugs while Next up is selected
  const flight = place(laid, 'flight')
  expect(wheel(laid, { row: flight.top + 1 + pad.y, column: flight.left + 3 + pad.x }, 0, pad, lists, {}, 1, 1000, 0, 'next')).toBe(null)
})

test('every line fits: 60, 80, 110 and 140 columns, every state, folds open and shut', () => {
  for (const cols of [60, 80, 95, 110, 140]) {
    for (const d of [RUNNING, SHIPPING, FAILING, JOB_IDLE_FAILED, STOPPING, STOPPED, { ...RUNNING, tests_job: null },
      { ...SHIPPING, bugs: BUGS_BUILDING }, { ...RUNNING, bugs: BUGS_STOPPED }, { ...RUNNING, bugs: null },
      { ...RUNNING, bugs: { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, running: false, state: 'off' } } },
      { ...RUNNING, tests_job: { ...JOB_RUNNING, rerunning: 2, next: 'v1.72.4' } }, { ...FAILING, tests_job: { ...JOB_FAILED,
        failed: Array.from({ length: 5 }, (_, i) => ({ test: 'test_x.A.test_a_very_long_name_that_goes_on_and_on_' + i, error: '', queued: true, already: false })) } }]) {
      for (const ui of [{}, { sessions: true, log: true }]) fits(board(d, cols, ui), cols)
    fits(board({ ...d, stuck: STUCK }, cols), cols)
    }
  }
})

test('the journey: one segment per stage by its weight, done full, the running one to its fraction, a now tick', () => {
  const shape = journeyShape(JOURNEY, 88)
  const lens = [0, 1, 2, 3].map((s) => shape.filter((c) => c.stage === s).length)
  expect(lens.reduce((a, b) => a + b, 0) + 3).toBe(88)
  expect(lens[0]).toBeGreaterThan(lens[1])                  // 43 against 38
  expect(lens[2]).toBeLessThan(lens[3])                     // 1 against 3
  expect(shape.filter((c) => c.stage === 0).every((c) => c.role === 'done')).toBe(true)
  const fill = shape.filter((c) => c.role === 'fill').length
  expect(fill).toBe(Math.round(0.28 * lens[1]))
  expect(nowAt(shape)).toBe(lens[0] + 1 + fill)
  expect(shape.filter((c) => c.stage >= 2).every((c) => c.role === 'track')).toBe(true)
})

test('the journey moves: frames change only the running fill, done stays still', () => {
  const p = PALETTES.dark
  const shape = journeyShape(JOURNEY, 88)
  const a = journeyCells(shape, p, 2)
  const b = journeyCells(shape, p, 6)
  const changed = a.map((c, i) => (c[1] && b[i][1] && hex(c[1]) !== hex(b[i][1]) ? shape[i].role : null)).filter(Boolean)
  expect(changed.length).toBeGreaterThan(0)
  expect(new Set(changed)).toEqual(new Set(['fill']))
  expect(a[nowAt(shape)].slice(0, 2)).toEqual(['┃', p.tick])
})

test('the Raster colours follow the theme: light and dark', async ($, on) => {
  expect(paletteFor('light')).toBe(PALETTES.light)
  expect(paletteFor('dark-daltonized')).toBe(PALETTES.dark)
  const u = RUNNING.usage
  expect(hex(usageCells(u, 40, PALETTES.dark)[0][1])).not.toBe(hex(usageCells(u, 40, PALETTES.light)[0][1]))
  stubs(on, [SHIPPING], { theme: 'light' })
  const ui = await opened($, 140)
  const journey = await ui.find({ key: 'journey' })
  expect(journey.type).toBe('Raster')
  const cells = colours(journey.props.cells)
  expect(cells[0]).toEqual(['━', hex(PALETTES.light.successLo)])                     // one row of ━ (BAR 'thin'), the marks on it
  expect(journey.props.rows).toBe(1)
  expect(cells.find((c) => c[0] === '┃')[1]).toBe(hex(PALETTES.light.tick))
  expect(cells.find((c) => c[0] === '┃')[1]).toBe(hex(PALETTES.light.tick))
})

test('/devboard reads progress.py --peek --json and draws the cards, in both apps', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING])
  await start($)
  expect(await $.command.run({ command: 'devboard', args: '' })).toEqual({})
  expect(calls.runs[0]).toEqual(['/usr/bin/python3', TOOLS + '/progress.py', '--peek', '--json'])
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(140), surface })
    for (const t of ['IN FLIGHT', 'TESTS JOB', 'USAGE THIS WEEK', 'WAITING ON THE SIDE', 'SESSIONS']) await has(ui, t)
    await has(ui, 'NEXT UP')
    await has(ui, 'RELEASED')
    await has(ui, '● ')
    await has(ui, "The tests never show a notification on the Mac's screen")
    await has(ui, ' 83201e2 ')
    await has(ui, '8.60 M units · 356 replies')
    await has(ui, 'release ~11:20')
    await has(ui, ' Build')
    await has(ui, '43')
    await has(ui, ' Check')
    await has(ui, 'scripts parse')
    await has(ui, ' of ~4 min')
    await has(ui, 'v1.72.4')
    await has(ui, ' Next build: ')
    await has(ui, ' v1.72.3')
    await has(ui, '  running')
    await has(ui, ' of ~38 min')
    await has(ui, 'ends ~11:43 · ~1094 tests')
    await has(ui, '20 %')
    await has(ui, 'on pace · 20 % behind')
    await has(ui, ' builds pause at 45 %')
    await has(ui, 'Mon 12 08:00')
    await has(ui, /^S · behaviour/)
    await has(ui, /^An update says the app/)
    const flight = await ui.find({ key: 'flight' })
    expect(flight.props.borderStyle).toBe('round')
    expect((await ui.find({ key: 'st-Release' })).props.borderColor).toBe('permission')
    expect((await ui.find({ key: 'spin-release' }))?.type).toBe(surface === 'terminal' ? 'Raster' : undefined)
    expect((await ui.find({ key: 'spin-job' }))?.type).toBe(surface === 'terminal' ? 'Raster' : undefined)
    expect((await ui.find({ key: 'tests' })).props.borderDimColor).toBe(true)
    await ui.unmount()
  }
  expect(calls.status.at(-1)).toBe('release █████───── 2/~4 min · tests v1.72.3 10/~38 min · week 20 %')
})

test('banners: red when the runner stopped, amber when it stops after this item, none when it runs', async ($, on) => {
  const red = find(board(STOPPED, 80), 'banner')
  expect([red.edge, red.bg]).toEqual(['error', undefined])
  expect(find(board(STOPPING, 80), 'banner').edge).toBe('warning')
  expect(find(board(SHIPPING, 80), 'banner')).toBeUndefined()
  expect(find(board(STOPPED, 80), 'b-f0')).toBeUndefined()            // its failed tests are in Stuck now
  expect(find(board(SHIPPING, 80), 'states')).toBeDefined()
  const { calls } = stubs(on, [STOPPED])
  const ui = await opened($)
  await has(ui, 'The runner stopped at 00:37.')
  await has(ui, 'the build session did not finish')
  await has(ui, "The tests never show a notification on the Mac's screen.")
  await has(ui, "You've hit your weekly limit")
  await has(ui, 'Nothing builds or ships now.')
  expect(calls.status.at(-1)).toBe("✕ runner stopped: The tests never show a notification on the M…, test_uninstall_from_settings")
})

test('stopping: the amber banner and the next build held', async ($, on) => {
  const { calls } = stubs(on, [STOPPING])
  const ui = await opened($, 140)
  await has(ui, 'The runner stops after this item.')
  await has(ui, ' runner: stopping')
  await has(ui, ' Next build held: ')
  expect(calls.status.at(-1)).toMatch(/^‖ stops after this item · release /)
})

test('the tests job: running with its minutes of the last full suite and a bar, the next tag waiting', () => {
  const card = find(board({ ...SHIPPING, tests_job: { ...JOB_RUNNING, next: 'v1.72.4' } }, 140), 'tests')
  expect(texts(card).filter((t) => t && t.trim()).join('|'))
    .toBe('TESTS JOB|  the full suite on each release| v1.72.3|  running|10| of ~38 min|ends ~11:43 · ~1094 tests|v1.72.4 waits')
  expect(find(card, 't-run').segs[0]).toMatchObject({ paint: 'spin', key: 'spin-job' })
  expect(find(card, 'job-bar').draw).toMatchObject({ kind: 'journey', live: true })
  const rerun = find(board({ ...SHIPPING, tests_job: { ...JOB_RUNNING, rerunning: 2 } }, 95), 't-x')
  expect(rerun.segs.map((x) => [x.t, x.c])).toEqual([['rerunning 2 failed tests alone', 'warning']])
  const failing = find(board({ ...SHIPPING, tests_job: { ...JOB_RUNNING, failing_now: 1 } }, 95), 't-x')
  expect(failing.segs.map((x) => [x.t, x.c])).toEqual([['1 failed so far, rerun later', 'error']])
})

test('the tests job: passed with how long and when; idle waits for the next release; not running in amber', () => {
  const passed = find(board({ ...RUNNING, tests_job: { ...JOB, state: 'passed', flaky: 2 } }, 95), 'tests')
  expect(texts(passed).filter((t) => t.trim()).join('|'))
    .toBe('TESTS JOB|  the full suite on each release|✓| v1.72.2 passed|38 min · yesterday 23:59|1094 tests · 2 flaky tests, in flaky.log')
  const idle = find(board(RUNNING, 95), 'tests')
  expect(texts(idle).slice(0, 4).join('|')).toBe('TESTS JOB|  waits for the next release|✓| v1.72.2 passed')
  const off = find(board(STOPPED, 95), 'tests')
  expect(off.edge).toBe('warning')
  expect(texts(off).filter((t) => t.trim()).slice(0, 5).join('|'))
    .toBe('TESTS JOB|  not running|New releases go untested.|run-queue.sh start| starts it.')
  const stopped = find(board({ ...RUNNING, tests_job: { ...JOB_OFF, result: null, stopped: true, tag: 'v1.72.3' } }, 95), 't-stop')
  expect(stopped.segs[0].t).toBe('It stopped during v1.72.3.')
  const none = find(board({ ...RUNNING, tests_job: { ...JOB, result: null, tag: '' } }, 95), 't-none')
  expect(none.segs[0].t).toBe('Nothing tested yet.')
})

test('a failed tests job run shows in red: its tests and the bug items queued, in the status line too', async ($, on) => {
  const { calls } = stubs(on, [FAILING])
  const ui = await opened($, 140)
  const failed = await ui.find({ type: 'Text', text: ' v1.72.3 failed' })
  expect(failed.props.color).toBe('error')
  expect((await ui.find({ type: 'Text', text: '1 failed → 1 bug item queued' })).props.color).toBe('error')
  await has(ui, '  test_a_hidden_page_runs_nothing')
  await has(ui, 'queued')
  await has(ui, '41 min · 11:46')
  expect(calls.status.at(-1)).toMatch(/· v1\.72\.3 tests failed · week 20 %$/)
  const already = { ...JOB_FAILED, queued: 0, failed: [{ ...JOB_FAILED.failed[0], queued: false, already: true },
    { test: 'test_x.A.test_b', error: '', queued: false, already: false }] }
  const card = find(board({ ...SHIPPING, tests_job: already }, 95), 'tests')
  expect(find(card, 't-r2').segs[0].t).toBe('2 failed → 1 bug item queued')
  expect(find(card, 't-f0').segs.at(-1).t).toBe('already queued')
})

test('Show opens the sessions in two groups with End on the runner\'s own, none of PR Watch\'s; Log opens the log', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
  await ui.press({ key: 'show' })
  for (const t of ['Runners', 'Your pr-watch sessions']) await has(ui, t)
  expect(await ui.find({ type: 'Text', text: 'PR Watch' })).toBeUndefined()
  await has(ui, /^\+ 2 other Claude sessions on this Mac$/)
  expect(await ui.find({ key: 'end-99104' })).toBeDefined()
  await has(ui, ' pr-watch-64')
  await has(ui, '  ~/Workspace/pr-watch')
  await has(ui, 'blocked · 2 w')
  expect((await ui.find({ key: 'dot-s-5181' })).type).toBe('Raster')
  await ui.press({ key: 'log' })
  await has(ui, 'RUNNER LOG')
  const ok = await ui.find({ type: 'Text', text: /^build session: READY/ })
  expect(ok.props.color).toBe('success')
})

test('End asks first; Keep it running ends nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($)
  await ui.press({ key: 'show' })
  await ui.press({ key: 'end-99104' })
  expect(calls.asked).toEqual(["End the runner's build session (pid 99104, 15 min in)? The runner stops; the watchdog starts a doctor session."])
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
})

test('End it reads again and ends only a session the runner still has', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { ask: 'End it' })
  const ui = await opened($)
  await ui.press({ key: 'show' })
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/kill')).toEqual([['/bin/kill', '99104']])
  expect(calls.toasts).toEqual(['Ended the build session (pid 99104).'])
})

test('End it on a session that ended meanwhile kills nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING, STOPPED], { ask: 'End it' })
  const ui = await opened($)
  await ui.press({ key: 'show' })
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
  expect(calls.toasts).toEqual(['The build session (pid 99104) had already ended.'])
})

test('reads: every 30 s closed, every 5 s open; motion by blit only while something runs and the pane is open', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING])
  await start($)
  await clock.advance(1000)
  expect(calls.runs.length).toBe(1)
  await clock.advance(29000)
  expect(calls.runs.length).toBe(2)
  expect(calls.blits).toEqual([])
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...pane(140), surface: 'terminal' })
  expect(calls.runs.length).toBe(3)
  await clock.advance(1000)
  expect(new Set(calls.blits)).toEqual(new Set(['journey', 'spin-release', 'job-bar', 'spin-job']))
  expect(calls.blits.filter((k) => k === 'journey').length).toBe(8)
  await clock.advance(4000)
  expect(calls.runs.length).toBe(4)
  await ui.press({ key: 'close' })
  await ui.unmount()
  const moved = calls.blits.length
  await clock.advance(5000)
  expect(calls.runs.length).toBe(4)
  expect(calls.blits.length).toBe(moved)
  await clock.advance(20000)
  expect(calls.runs.length).toBe(5)
})

test('nothing moves when nothing runs', async ($, on) => {
  const { calls, clock } = stubs(on, [STOPPED])
  await opened($, 140)
  await clock.advance(3000)
  expect(calls.blits).toEqual([])
})

test('a progress.py that fails says why, in the pane and the status line', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { fail: 'Traceback\nKeyError: x' })
  const ui = await opened($)
  await has(ui, '✕ could not read progress.py: exit 1: KeyError: x')
  expect(calls.status.at(-1)).toBe('could not read progress.py: exit 1: KeyError: x')
})

test('the status line says a pause by the gate, and a build as the pane does', () => {
  const paused = { ...RUNNING, runner: { ...RUNNING.runner, paused: { until: 'Tue 14:00', next_look: '11:02' } } }
  expect(statusLine(paused)).toBe('◐ paused by the usage gate until about Tue 14:00 · build █████───── 15/~30 min · release ~12:10 · week 20 %')
})

test('Stuck: one green line when calm; else a card, red first, each with its age', async ($, on) => {
  expect(find(board(SHIPPING, 95), 'stuck').segs.map((x) => x.t).join('')).toBe('✓ nothing stuck')
  const b = board({ ...SHIPPING, stuck: STUCK }, 95)
  const card = find(b, 'stuck')
  expect(card.edge).toBe('error')
  expect(b.children.findIndex((c) => c.key === 'stuck')).toBeLessThan(b.children.findIndex((c) => c.key === 'flight'))
  stubs(on, [{ ...SHIPPING, stuck: STUCK }])
  const ui = await opened($, 95)
  await has(ui, 'STUCK')
  await has(ui, 'runner stopped: the build session did not finish')
  await has(ui, '1 bug waits: the bug runner is not running')
})

test('cost: the build so far against the usual build, amber at twice it; each release its cost', () => {
  const meta = (d) => find(board(d, 140), 'f-meta').segs
  const usual = meta(RUNNING).find((x) => /usual/.test(x.t))
  expect(usual).toEqual({ t: '1.03 M of a usual 3.2 M', c: 'inactive' })
  const dear = { ...RUNNING, flight: { ...BUILDING_FLIGHT, units: 7.1 } }
  expect(meta(dear).find((x) => /usual/.test(x.t))).toEqual({ t: '7.10 M of a usual 3.2 M', c: 'warning' })
  const done = { ...SHIPPING, usual_build: 3.2 }
  expect(meta(done).filter((x) => /usual/.test(x.t)).map((x) => x.c)).toEqual(['warning'])     // 8.60 M is more than twice
  const rel = find(board(RUNNING, 140), 'r0').segs.at(-1)
  expect(rel).toEqual({ t: '3.20 M units', c: 'inactive' })
})

test('toasts: a stop, a failed test, a new release and a Stuck row, each once; releases before the session stay quiet', async ($, on) => {
  const later = { ...STOPPED, releases: [{ tag: 'v1.73.0', time: '11:58', when: '11:58', titles: ['The tests never show a notification'], cost: 8.6 }, ...STOPPED.releases] }
  const { calls, clock } = stubs(on, [STOPPED, STOPPED, STOPPED, later])   // read at 1 s, then every 30 s
  await start($)
  await clock.advance(30000)
  expect(calls.toasts).toEqual([
    'Runner stopped: the build session did not finish',
    'Test failed: test_uninstall_from_settings: AssertionError: 1 != 0 : its server stopped',
    'Stuck: 1 bug waits: the bug runner is not running',
  ])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(3)
  await clock.advance(30000)
  expect(calls.toasts.slice(3)).toEqual(['Released v1.73.0: The tests never show a notification'])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(4)
})

test('toasts come from the 30 s timer even while the pane is open, and say nothing new twice', async ($, on) => {
  const { calls, clock } = stubs(on, [FAILING])
  await opened($, 95)
  await clock.advance(5000)
  expect(calls.toasts).toEqual([])
  await clock.advance(25000)
  expect(calls.toasts).toEqual(['Tests failed on v1.72.3: test_a_hidden_page_runs_nothing → 1 bug item queued',
    "The tests never show a notification on the Mac's screen has cost 8.6 M, twice a usual build (3.2 M)"])   // its build ran at 2.7x
  expect(notes(FAILING).map((n) => n.key)).toEqual(['release:v1.72.3', 'tests-failed:v1.72.3', "costly:The tests never show a notification on the Mac's screen"])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(2)                                             // nothing new: no third
})

test('the bug runner: its own In flight, a stage a line, and its state in words', () => {
  const card = find(board({ ...SHIPPING, bugs: BUGS_BUILDING }, 140), 'bug-flight')
  const said = (key) => find(card, key).segs.filter((x) => !x.paint).map((x) => x.t).join('')
  expect(said('bf-h')).toBe('BUGS IN FLIGHT  building')
  expect(said('bf-title')).toBe('Bug number 1')
  expect(find(card, 'journey-bugs').draw.live).toBe(true)
  expect(said('st-bug-Check')).toBe('✓ Check   01:20           scripts parse')
  expect(find(card, 'st-bug-Release').segs[0]).toMatchObject({ paint: 'spin', key: 'spin-bug-release' })
  expect(said('bf-next')).toMatch(/^◐ Next bug: Bug number 2 +2 of ~15 min$/)
  const waiting = find(board(RUNNING, 95), 'bug-flight')
  expect(texts(waiting).join('|')).toBe('BUGS IN FLIGHT|  waiting for a bug|No bug in its list. It looks at main every 5 min.')
  const stopped = find(board({ ...RUNNING, bugs: BUGS_STOPPED }, 95), 'bug-flight')
  expect(stopped.edge).toBe('error')
  expect(texts(stopped).join('|')).toMatch(/stopped at 01:40\|why   \|the build session did not finish\|on    \|Bug number 2\.\|run-queue.sh start\| starts it again\./)
  const off = find(board({ ...RUNNING, bugs: { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, running: false, state: 'off' } } }, 95), 'bug-flight')
  expect(off.edge).toBe('warning')
  expect(find(board(RUNNING, 95), 'states').segs.map((x) => x.t).join('')).toMatch(/runner: running   ● bug runner: waiting for a bug   ● watchdog on/)
  expect(statusLine({ ...SHIPPING, bugs: BUGS_BUILDING })).toBe('release █████───── 2/~4 min · bug release 1/~3 min · tests v1.72.3 10/~38 min · week 20 %')
  expect(statusLine({ ...RUNNING, bugs: BUGS_STOPPED })).toMatch(/· ✕ bug runner stopped ·/)
})

test('Bugs beside Next up: its items, the one being built in the running blue with a light along it, no inbox line of its own', async ($, on) => {
  const list = find(board({ ...SHIPPING, bugs: BUGS_BUILDING }, 140), 'bugs')
  expect(texts(list).slice(0, 2).join('|')).toBe('BUGS|  1–4 of 6')
  expect(list.list).toBe(true)
  const row = find(list, 'bugs1')
  expect(row.segs[0]).toMatchObject({ t: ' 2  ', c: 'permission', b: true })
  expect(row.segs[1]).toMatchObject({ paint: 'shimmer', key: 'shine-bugs', columns: 12, draw: { kind: 'shimmer', text: 'Bug number 2', live: true } })
  expect(find(list, 'bugs-m0')).toBeFalsy()                                     // its inbox items are in the list (progress.py)
  expect(find(board(queueBuilding(RUNNING), 140), 'next0').segs[1]).toMatchObject({ paint: 'shimmer', key: 'shine-next' })   // Next up's too
  const p = PALETTES.dark
  expect(shimmerCells('Bug', p, 0).map((c) => hex(c[1]))).toEqual([hex(p.blue), hex(p.blue), hex(p.blue)])   // still: plain blue
  expect(shimmerCells('Bug number 2', p, 6).some((c) => hex(c[1]) !== hex(p.blue))).toBe(true)
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'shine-bugs' })).type).toBe('Raster')
  await ui.press({ key: 'b-down' })
  await has(ui, 'Bug number 5')
})

test('the light on the item being built moves only while the pane is open, and never with reduced motion', async ($, on) => {
  const moving = stubs(on, [queueBuilding({ ...SHIPPING, bugs: BUGS_BUILDING })])
  const ui = await opened($, 140)
  await moving.clock.advance(1000)
  expect(new Set(moving.calls.blits)).toEqual(new Set(['journey', 'spin-release', 'job-bar', 'spin-job', 'journey-bugs', 'spin-bug-release', 'shine-bugs', 'shine-next']))
  await ui.press({ key: 'close' })
  await ui.unmount()
  const seen = moving.calls.blits.length
  await moving.clock.advance(3000)
  expect(moving.calls.blits.length).toBe(seen)
})

test('reduced motion: nothing on the board moves', async ($, on) => {
  const still = stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }], { still: true })
  const ui = await opened($, 140)
  await still.clock.advance(2000)
  expect(still.calls.blits).toEqual([])
  expect((await ui.find({ key: 'shine-bugs' })).type).toBe('Raster')
})

test('a bug runner that stops: one toast, its Stuck row not told twice; End on its build says what follows', async ($, on) => {
  const d = { ...RUNNING, bugs: BUGS_STOPPED, stuck: [{ key: 'bugs-stopped:01:40:x', tone: 'error', what: 'bug runner stopped: the build session did not finish', since: '01:40', minutes: null }] }
  expect(notes(d).filter((n) => !n.quiet).map((n) => n.text)).toEqual(['Bug runner stopped: the build session did not finish'])
  expect(endQuestion({ label: 'build', pid: '9002', minutes: 2, lane: 'bugs' }))
    .toBe("End the bug runner's build session (pid 9002, 2 min in)? The bug runner stops; the watchdog does not start it again.")
  expect(endQuestion({ label: 'build', pid: '99104', minutes: 15, lane: '' })).toMatch(/^End the runner's build session/)
})

const GATE = TOOLS + '/gate.json'

test('the gate box: ▲ ▼, the arrow keys and typed digits change it, gate.json is written whole and the card follows', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'gate-box' })).type).toBe('Client')
  await has(ui, /ahead · off (from )?95 %/)
  await ui.key({ key: 'up', in: 'gate-box' })
  await has(ui, /ahead · off (from )?94 %/)                                        // at once
  expect(calls.writes).toEqual([])                                                  // the write a moment later
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', '{"points":6}']])
  expect(calls.runs.filter((a) => a[0] === '/bin/mv')).toEqual([['/bin/mv', '-f', GATE + '.tmp', GATE]])
  await has(ui, ' builds pause at 46 %')
  await has(ui, ' off from 94 %')
  await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
  await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.length).toBe(2)                                               // two presses, one write
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":4}'])
  for (const k of ['2', '0', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":20}'])
  await has(ui, /ahead · off (from )?80 %/)
  for (const k of ['9', '9', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":50}'])     // 50 at most
  expect(calls.status.at(-1)).toMatch(/week 20 %$/)
})

test('the gate box: ten fast presses end where they should, and a late read with the old gate never steps it back', async ($, on) => {
  // progress.py answers with gate.json as it is when the read runs: 50 until a write lands, then what was written
  const at = (points) => ({ ...RUNNING, usage: { ...RUNNING.usage, gate_points: points, calendar: 11 } })
  const onDisk = (calls) => (calls.writes.length ? JSON.parse(calls.writes.at(-1)[1]).points : 50)
  const { calls, clock } = stubs(on, (c) => at(onDisk(c)))
  const ui = await opened($, 140)
  const shown = async () => Number((await ui.find({ key: 'gate-box' })).props.props.points)
  const seen = []
  for (let i = 0; i < 10; i++) {
    await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
    if (i === 4) await $.command.run({ command: 'devboard', args: '' })            // a read mid-run: it says 50
    await clock.advance(50)
    seen.push(await shown())
  }
  expect(seen).toEqual([49, 48, 47, 46, 45, 44, 43, 42, 41, 40])                    // never a step back
  await has(ui, /ahead · off (from )?60 %/)
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', '{"points":40}']])                  // one write, the last value
  await clock.advance(5000)                                                          // a read after the write: 40
  expect(await shown()).toBe(40)
  await has(ui, /ahead · off (from )?60 %/)
})

test('the gate box: a write that fails says so, and the next read shows the gate as it is', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { mv: 'Permission denied' })
  const ui = await opened($, 140)
  await ui.key({ key: 'down', in: 'gate-box' })
  await has(ui, /ahead · off (from )?96 %/)                                                // at once, before the write
  await clock.advance(400)
  expect(calls.toasts).toEqual(['Could not save the gate: Permission denied'])
  await clock.advance(5000)                                                          // the next read: 5, as on disk
  await has(ui, /ahead · off (from )?95 %/)
})

test('the gate switch: off lets every build go, its mark and stretch gone, the number kept and still changeable', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...RUNNING, usage: { ...RUNNING.usage, gate_points: 22 } }])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', in: 'gate-box' })     // the switch
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":22,"on":false}'])
  await has(ui, 'gate off: builds never pause')
  await has(ui, /never pause/)                                                   // the row's words, as they fit at 140
  expect(gateWords({ gate_points: 22, gate_on: false }, 99)).toBe('builds never pause')
  await ui.key({ key: 'down', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":21,"on":false}'])
  await ui.key({ key: ' ', in: 'gate-box' })                                         // Space flips it back
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":21}'])
  const u = { ...RUNNING.usage, week: 20, calendar: 40, gate_points: 15, gate_on: false }
  expect(usageShape(u, 100).map((c) => c.role).filter((r) => /mark|off/.test(r))).toEqual([])   // no pause mark, no off stretch
  const legend = texts(find(board({ ...SHIPPING, usage: u }, 140), 'usage')).join('|')
  expect(legend).toMatch(/gate off: builds never pause/)
  expect(legend).not.toMatch(/builds pause at|off from/)
})

test('a pause point at or past the off point: no pause mark, and the legend and the Gate row say there is no pause', () => {
  const u = { ...RUNNING.usage, week: 20, calendar: 11, gate_points: 50 }          // pause 61 %, off from 50 %
  const roles = usageShape(u, 100).map((c) => c.role)
  expect(roles.includes('gatemark')).toBe(false)
  expect(roles[50]).toBe('offmark')
  const card = texts(find(board({ ...SHIPPING, usage: u }, 160), 'usage')).join('|')
  expect(card).toMatch(/┊\| no pause this week: the gate is off from 50 %/)
  expect(card).not.toMatch(/builds pause at/)
  expect(texts(find(board({ ...SHIPPING, usage: u }, 140), 'usage')).join('|')).toMatch(/┊\| no pause: the gate is off from 50 %/)
  expect(gateWords(u, 99)).toBe('ahead · no pause (off from 50 %)')
  expect(gateWords({ ...u, gate_points: 15 }, 99)).toBe('ahead · off from 85 %')   // 15 at calendar 11: as today
  expect(gateWords(u, 20)).toBe('ahead · no pause')                                     // the words give, the box stays
})

test('the Gate row fits its card at every width, the other rows untouched', () => {
  for (const cols of [60, 80, 95, 110, 115, 120, 140, 160]) {
    for (const g of [{ gate_points: 50, calendar: 11 }, { gate_points: 15 }, { gate_points: 22, gate_on: false }, { gate_points: 5 }]) {
      const d = { ...SHIPPING, usage: { ...SHIPPING.usage, ...g, week: 43, pace: '3 % ahead' } }   // the card, not the calm line
      const b = board(d, cols)
      const row = find(b, 'u-gate')
      expect([cols, segsWidth(row.segs)]).toEqual([cols, Math.min(segsWidth(row.segs), row.w)])
      expect(row.segs.some((x) => x.client)).toBe(true)                             // the box is always there
      const resets = find(b, 'u-resets')
      expect(resets.segs.map((x) => x.t).join('')).toMatch(/Mon 12 08:00$/)
    }
  }
})

test('the week bar: the off stretch from 100 - points to the end, its mark at its start, and its legend entry', () => {
  const u = { ...RUNNING.usage, week: 20, calendar: 40, gate_points: 15 }
  const roles = usageShape(u, 100).map((c) => c.role)
  expect(roles[85]).toBe('offmark')
  expect(roles.slice(86).every((r) => r === 'off')).toBe(true)
  expect(roles[55]).toBe('gatemark')
  expect(roles[40]).toBe('calendar')
  expect(roles.slice(0, 20).every((r) => r === 'used')).toBe(true)
  expect(usageText(u, 20).map((x) => x.t).join('')).toBe('━━━━━━━━┃━━┇━━━━━┊╌╌')
  const legend = texts(find(board({ ...SHIPPING, usage: u }, 140), 'usage')).join('|')
  expect(legend).toMatch(/┇\| builds pause at 55 %\|   \|┊\| off from 85 %/)
})

test('a build at twice its usual cost toasts once, for either runner', () => {
  const d = { runner: { running: true }, flight: { item: 'Big item.', units: 12 }, usual_build: 5,
    bugs: { flight: { item: 'Small bug.', units: 3 }, usual_build: 5 } }
  const costly = notes(d).filter((n) => n.key.startsWith('costly:'))
  expect(costly.map((n) => n.key)).toEqual(['costly:Big item.'])
  expect(costly[0].text).toBe('Big item. has cost 12.0 M, twice a usual build (5.0 M)')
  const both = notes({ ...d, bugs: { flight: { item: 'Big bug.', units: 11 }, usual_build: 5 } }).filter((n) => n.key.startsWith('costly:'))
  expect(both.map((n) => n.text)[1]).toMatch(/^Bug runner: Big bug\./)
})

test('notifications: folded to one line; open, newest first, coloured by kind, × on each and Mark all as seen', () => {
  const list = [{ key: 'release:v1.78.0', text: 'Released v1.78.0', at: 1000 }, { key: 'stopped:01:00:', text: 'Runner stopped: x', at: 3000 },
    { key: 'costly:Big', text: 'Big has cost 12.0 M', at: 2000 }]
  expect(notifications([], 120, true)).toEqual([])
  const folded = notifications(list, 120, false)[0]
  expect(folded.children.length).toBe(1)
  expect(folded.children[0].buttons.map((b) => b.label)).toEqual(['Show'])
  const open = notifications(list, 120, true)[0]
  expect(open.children[0].buttons.map((b) => b.label)).toEqual(['Hide', 'Mark all as seen'])
  const rows = open.children.slice(1)
  expect(rows.map((r) => r.segs.slice(1).map((x) => x.t).join(''))).toEqual(['● Runner stopped: x', '● Big has cost 12.0 M', '● Released v1.78.0'])
  expect(rows.map((r) => r.segs[2].c)).toEqual(['error', 'warning', 'success'])   // newest first, coloured by kind
  expect(rows[0].segs[0].t).toMatch(/^\d\d:\d\d  $/)
  expect(rows.map((r) => r.buttons[0].dismiss)).toEqual(['stopped:01:00:', 'costly:Big', 'release:v1.78.0'])
  expect([noteTone('stopped:x'), noteTone('costly:x'), noteTone('release:x'), noteTone('other')]).toEqual(['error', 'warning', 'success', 'permission'])
})

// Paused (run-queue.sh ready, 2026-10-06): by you (Pause, until Resume) or by the health check (no network, until green)
const BY_YOU = { ...SHIPPING, pause: { by: 'you', since: '17:42', waiting_for: [] } }
const NO_NET = { ...SHIPPING, pause: { by: 'network', since: '17:40', waiting_for: ['GitHub', "Claude's servers"] } }

test('paused: an amber banner says by whom and until when, the top button says Resume or Pause, the status line too', () => {
  for (const [d, button] of [[BY_YOU, 'Resume'], [NO_NET, 'Pause'], [SHIPPING, 'Pause']] as const) {
    expect(find(board(d, 80), 'head').buttons.map((b) => b.label)).toEqual([button, 'Close'])
  }
  const mine = find(board(BY_YOU, 80), 'banner')
  expect(mine.edge).toBe('warning')
  expect(texts(mine).join('')).toMatch(/^ ‖  Paused by you since 17:42\. No Claude session starts until Resume\.Tests and git/)
  const net = texts(find(board(NO_NET, 80), 'banner')).join('')
  expect(net).toMatch(/Paused: no network since 17:40\. Goes on when the health check is green\.Not answering: GitHub, Claude's servers\.Tests/)
  expect(net).toMatch(/a cut-off session goes on where it stopped\./)
  expect(statusLine(BY_YOU)).toMatch(/^‖ paused by you · /)
  expect(statusLine(NO_NET)).toMatch(/^‖ paused: no network · /)
  for (const cols of [80, 140]) fits(board(NO_NET, cols), cols)
})

test('Pause runs run-queue.sh pause and the banner shows at once', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING])
  const ui = await opened($)
  await ui.press({ key: 'pause' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause']])
  expect(calls.toasts).toEqual([])
})

test('Resume runs run-queue.sh resume', async ($, on) => {
  const { calls } = stubs(on, [BY_YOU])
  const ui = await opened($)
  await has(ui, /Paused by you since 17:42\./)
  await ui.press({ key: 'pause' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'resume']])
})

test('a planned restart is no mark: the states line says it restarts, no amber banner, no red', () => {
  const d = { ...SHIPPING, runner: { ...SHIPPING.runner, running: true, restarting: true, stopping: false, stopped: null } }
  expect(find(board(d, 80), 'banner')).toBeUndefined()
  expect(texts(find(board(d, 80), 'states')).join('')).toMatch(/runner: restarts after this item/)
})

test('a failed check that is no test is named on the tests job card', () => {
  const j = { ...JOB_RUNNING, state: 'idle', result: 'failed', minutes: 21, at: '19:05',
    failed: [{ test: 'check.no-personal-or-company-strings-in-tracked-files', error: '', queued: true, already: false }], queued: 1 }
  const card = find(board({ ...SHIPPING, tests_job: j }, 140), 'tests')
  expect(texts(card).join('|')).toMatch(/1 failed → 1 bug item queued\|  no-personal-or-company-strings/)
})

const WATCHED = { ...SHIPPING, sessions: { runner: [{ label: 'build', pid: '99104', minutes: 12, cost: 1.4, lane: '',
  steps: ['20:52 run    Time the look and its imports', '20:54 edit   tests/fakes/gh.py'] }], other: [], elsewhere: 0 } }

test('Watch: each In flight card opens its runner\'s session steps under it, read only; Hide folds them', () => {
  expect(find(board(WATCHED, 80), 'f-h').buttons.map((b) => b.label)).toEqual(['Watch'])
  const open = board(WATCHED, 80, { watch: true, watchBugs: true })
  expect(find(open, 'f-h').buttons.map((b) => b.label)).toEqual(['Hide'])
  expect(texts(find(open, 'w--h')).join('')).toMatch(/^── build session · 12 min · 1\.40 M units ─+$/)
  expect(texts(find(open, 'w--1')).join('')).toBe('20:54 edit   tests/fakes/gh.py')
  expect(texts(find(open, 'w-bugs-none')).join('')).toBe('No Claude session runs for it now.')
  expect(find(board(WATCHED, 80), 'w--h')).toBeUndefined()
  for (const cols of [80, 140]) fits(board(WATCHED, cols, { watch: true, watchBugs: true }), cols)
})

const ERR = { id: 'abc123', severity: 'warning', source: 'background reviews', message: 'Background review of x #1: a step was refused: git log',
  detail: 'git -C /w log --oneline -3', fixHint: 'The session went on without it.', link: 'https://example.test/pull/1', failingSince: '2026-10-06T17:52:29Z', count: 1 }

test('new PR Watch errors go to this session as a prompt of their own, then are acknowledged, only while the board is open', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING], { errors: [ERR] })
  await start($)
  await clock.advance(30000)
  expect(calls.runs.some((a) => String(a[1]).endsWith('/errorwatch.py'))).toBe(false)     // closed: nothing taken
  await $.command.run({ command: 'devboard', args: '' })
  await $.ui.mount({ ...pane(80), surface: 'terminal' })
  await clock.advance(30000)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toMatch(/^The dev board: PR Watch wrote 1 new error record \(now acknowledged in its Errors panel\)\./)
  expect(calls.prompts[0]).toMatch(/- \[warning\] background reviews: Background review of x #1: a step was refused: git log \(since 17:52 UTC, 1×\)\n  detail: git -C \/w log --oneline -3\n  fix hint: The session went on without it\.\n  link: https:\/\/example\.test\/pull\/1/)
  expect(calls.runs.filter((a) => a[2] === '--ack')).toEqual([['/usr/bin/python3', TOOLS + '/runner/errorwatch.py', '--ack', 'abc123']])
  expect(calls.toasts).toContain('Dev board: 1 new PR Watch error handed to this session.')
  await clock.advance(30000)
  expect(calls.prompts.length).toBe(1)                                                     // nothing new: nothing sent
})

test('a hand-over that fails acknowledges nothing and makes them new again', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING], { errors: [ERR], submit: 'the session is closing' })
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  await $.ui.mount({ ...pane(80), surface: 'terminal' })
  await clock.advance(30000)
  expect(calls.runs.filter((a) => a[2] === '--ack')).toEqual([])
  expect(calls.runs.filter((a) => a[2] === '--untake')).toEqual([['/usr/bin/python3', TOOLS + '/runner/errorwatch.py', '--untake', 'abc123']])
})
