import { expect, mock, test } from 'claude-code/testing'
import { board, notes, statusLine, WIDE } from '../hooks/words.js'
import { journeyCells, journeyShape, nowAt, PALETTES, paletteFor, usageCells } from '../hooks/paint.js'
import { buttonsWidth, segsWidth } from '../hooks/text.js'
import { place, queueScroll } from '../hooks/layout.js'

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
    reviews: [
      { name: 'review accounts #159', kind: 'review', tmux: 'pr-watch-accounts-159', state: 'idle', detail: 'open for questions until 12:45',
        folder: '~/w/accounts-159', minutes: 15, unsent: '', quiet: 3 },
      { name: "PR Watch's review timer", kind: 'timer', tmux: 'pr-watch-timer', state: 'running', detail: '', folder: '', minutes: null, unsent: '', quiet: 1 },
    ],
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
  { key: 'channel:billing-72:1215:orders', tone: 'warning', what: 'channel billing-72: orders → review has no answer: fixed?', since: '12:15', minutes: 17 },
]
const STOPPED = {
  ...RUNNING,
  stuck: STUCK,
  building: null,
  flight: null,
  sessions: { runner: [], other: [{ name: 'ORD-20', folder: '~/w', kind: 'interactive', state: 'idle', pid: '1', minutes: 5 }], reviews: [] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null, stopping: false,
    stopped: { item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish', said: "You've hit your weekly limit", time: '00:37' },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
  tests_job: JOB_OFF,
}

// The stubs every test needs; `answers` is what progress.py prints, read after read (the last one repeats)
function stubs(on, answers, opts: { ask?: string, fail?: string, theme?: string } = {}) {
  const calls = { runs: [] as string[][], status: [] as string[], registered: [] as string[], toasts: [] as string[], asked: [] as string[], blits: [] as string[] }
  const clock = mock.clock(on)
  mock.env(on, { HOME })
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined }
  })
  on('config.list', () => ({ value: [{ key: 'theme', value: opts.theme || 'dark' }] }))
  let n = 0
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    if (e.argv[0] === '/bin/kill') return { value: { exitCode: 0, stdout: '', stderr: '' } }
    if (opts.fail) return { value: { exitCode: 1, stdout: '', stderr: opts.fail } }
    return { value: { exitCode: 0, stdout: JSON.stringify(answers[Math.min(n++, answers.length - 1)]), stderr: '' } }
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

test('wide: In flight beside the Tests job over Usage, then Next up, Released and Waiting in three columns', () => {
  const b = board(SHIPPING, 140)
  expect(find(b, 'row-top').children.map((c) => [c.key, c.width])).toEqual([['flight', 92], ['side', 47]])
  expect(find(b, 'side').children.map((c) => [c.key, c.width, !!c.grow])).toEqual([['tests', 47, false], ['usage', 47, true]])
  expect(find(b, 'row-lists').children.map((c) => [c.key, c.width])).toEqual([['next', 46], ['released', 46], ['waiting', 46]])
  expect(find(b, 'stages').children.map((c) => c.key)).toEqual(['st-Build', 'st-Check', 'st-Push', 'st-Release'])
  expect(WIDE).toBe(110)
})

test('narrow: one column, the same order, a stage per line and the calm week in one line', () => {
  const b = board(SHIPPING, 95)
  expect(find(b, 'row-top')).toBeUndefined()
  expect(b.children.filter((c) => c.k === 'card').map((c) => [c.key, c.width]))
    .toEqual([['flight', 95], ['tests', 95], ['next', 95], ['released', 95], ['waiting', 95], ['sessions', 95]])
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
  expect([pad.props.paddingX, pad.props.paddingY]).toEqual([2, 1])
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
  await ui.press({ key: 'q-down' })
  await has(ui, 'Item 5')
  await ui.press({ key: 'q-up' })
  await ui.press({ key: 'q-up' })
  await has(ui, 'Item 1')
})

test('a wheel tick over Next up moves the queue; anywhere else, or past an end, the pane scrolls', () => {
  const laid = board(LONG, 80, { queueTop: 0 })
  const box = place(laid, 'next')
  const pad = { x: 2, y: 1 }
  const over = { row: box.top + 3 + pad.y, column: box.left + 5 + pad.x }
  expect(queueScroll(laid, over, 0, pad, 0, 1, 10)).toBe(1)
  expect(queueScroll(laid, over, 0, pad, 0, -1, 10)).toBe(null)
  expect(queueScroll(laid, over, 0, pad, 6, 3, 10)).toBe(null)
  expect(queueScroll(laid, { ...over, row: over.row - 10 }, 10, pad, 0, 1, 10)).toBe(1)
  expect(queueScroll(laid, { row: box.top + box.height + pad.y + 1, column: over.column }, 0, pad, 0, 1, 10)).toBe(null)
  expect(queueScroll(laid, undefined, 0, pad, 0, 1, 10)).toBe(null)
  const wide = board(LONG, 140, { queueTop: 0 })
  const right = place(wide, 'released')
  expect(queueScroll(wide, { row: right.top + 3 + pad.y, column: right.left + 3 + pad.x }, 0, pad, 0, 1, 10)).toBe(null)
})

test('every line fits: 60, 80, 110 and 140 columns, every state, folds open and shut', () => {
  for (const cols of [60, 80, 95, 110, 140]) {
    for (const d of [RUNNING, SHIPPING, FAILING, JOB_IDLE_FAILED, STOPPING, STOPPED, { ...RUNNING, tests_job: null },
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
  expect(a[nowAt(shape)]).toEqual(['┃', p.tick])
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
  expect(cells[0]).toEqual(['━', hex(PALETTES.light.successLo)])
  expect(cells.find((c) => c[0] === '┃')[1]).toBe(hex(PALETTES.light.tick))
})

test('/devboard reads progress.py --peek --json and draws the cards, in both apps', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING])
  await start($)
  expect(await $.command.run({ command: 'devboard', args: '' })).toEqual({})
  expect(calls.runs[0]).toEqual(['/usr/bin/python3', TOOLS + '/progress.py', '--peek', '--json'])
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(140), surface })
    for (const t of ['IN FLIGHT', 'TESTS JOB', 'USAGE THIS WEEK', 'NEXT UP', 'RELEASED', 'WAITING ON THE SIDE', 'SESSIONS']) await has(ui, t)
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
    await has(ui, '● ')
    await has(ui, 'v1.72.3')
    await has(ui, 'S · behaviour')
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
  expect([red.edge, red.bg]).toEqual(['error', 'diffRemoved'])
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
  expect((await ui.find({ type: 'Text', text: '1 test → 1 bug item queued' })).props.color).toBe('error')
  await has(ui, '  test_a_hidden_page_runs_nothing')
  await has(ui, 'queued')
  await has(ui, '41 min · 11:46')
  expect(calls.status.at(-1)).toMatch(/· v1\.72\.3 tests failed · week 20 %$/)
  const already = { ...JOB_FAILED, queued: 0, failed: [{ ...JOB_FAILED.failed[0], queued: false, already: true },
    { test: 'test_x.A.test_b', error: '', queued: false, already: false }] }
  const card = find(board({ ...SHIPPING, tests_job: already }, 95), 'tests')
  expect(find(card, 't-r2').segs[0].t).toBe('2 tests → 1 bug item queued')
  expect(find(card, 't-f0').segs.at(-1).t).toBe('already queued')
})

test('Show opens the sessions in three groups with End on the runner\'s own; Log opens the log', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
  await ui.press({ key: 'show' })
  for (const t of ['Runner', 'PR Watch', 'Your pr-watch sessions']) await has(ui, t)
  await has(ui, /^\+ 2 other Claude sessions on this Mac$/)
  await has(ui, ' review accounts #159')
  await has(ui, '  open for questions until 12:45')
  await has(ui, " PR Watch's review timer")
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
  await has(ui, 'channel billing-72: orders → review has no answer: fixed?')
  await has(ui, 'since 12:15 · 17 min')
})

test('a PR Watch session with input typed and not sent shows it in amber', () => {
  const typed = { ...RUNNING, sessions: { ...RUNNING.sessions, reviews: [{ ...RUNNING.sessions.reviews[0], unsent: '[Pasted text #1]' }] } }
  const row = find(board(typed, 140, { sessions: true }), 'rv0-u')
  expect(row.segs.map((x) => [x.t, x.c])).toEqual([['  ✎ typed, not sent: ', 'warning'], ['[Pasted text #1]', 'warning']])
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
    'Stuck: channel billing-72: orders → review has no answer: fixed?',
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
  expect(calls.toasts).toEqual(['Tests failed on v1.72.3: test_a_hidden_page_runs_nothing → 1 bug item queued'])
  expect(notes(FAILING).map((n) => n.key)).toEqual(['release:v1.72.3', 'tests-failed:v1.72.3'])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(1)
})
