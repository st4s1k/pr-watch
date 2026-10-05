import { expect, mock, test } from 'claude-code/testing'
import { board, statusLine, WIDE } from '../hooks/words.js'
import { journeyCells, journeyShape, nowAt, PALETTES, paletteFor, usageCells } from '../hooks/paint.js'
import { buttonsWidth, segsWidth } from '../hooks/text.js'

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

const stages = (build, tests, push = 'waits', release = 'waits') => [
  { name: 'Build', weight: 30, ...build },
  { name: 'Tests', weight: 35, ...tests },
  { name: 'Push', state: push, value: '–', unit: '', detail: 'after the tests pass', weight: 1 },
  { name: 'Release', state: release, value: '–', unit: '', detail: 'next patch, v1.72.4', weight: 3 },
]
const BUILDING_FLIGHT = {
  item: "The tests never show a notification on the Mac's screen", commit: '', units: 1.03, replies: null, release_eta: '12:10',
  size: 'S', kind: 'bug', next: null,
  stages: stages({ state: 'running', value: '15', unit: 'of ~30 min', fraction: 0.5, detail: 'ready ~11:00' },
    { state: 'waits', value: '–', unit: '', detail: '~35 min after the build' }),
}
const TESTING_FLIGHT = {
  ...BUILDING_FLIGHT, commit: '83201e2', units: 8.6, replies: 356, release_eta: '11:58',
  stages: stages({ state: 'done', value: '43', unit: 'min', detail: '10:32 – 11:15 · ready', weight: 43 },
    { state: 'running', value: '10', unit: 'of ~38 min', fraction: 0.28, failed: 0, detail: 'ends 11:53 · none failed · ~1094 tests', weight: 38 }),
  next: { state: 'building', item: 'PR cards newest first, in every band, not by repo', minutes: 4, expected: 56 },
}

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
  usage: { window: 5, window_resets: '15:20', week: 20, week_resets: 'Mon 12 08:00', calendar: 40, pace: '20 points behind', gate_points: 5, gate_open_from_used: 95, estimated: false },
  sessions: {
    runner: [{ label: 'build', pid: '99104', minutes: 15, cost: 1.03 }],
    other: [
      { name: 'ORD-20', folder: '~/Workspace/acme-orders', kind: 'interactive', state: 'idle', pid: '18671', minutes: 5311 },
      { name: 'pr-watch-64', folder: '~/Workspace/pr-watch', kind: 'interactive', state: 'busy', pid: '5181', minutes: 3 },
      { name: 'API-4158', folder: '~/Workspace/acme-trading', kind: 'background', state: 'blocked', pid: '', minutes: 24009 },
    ],
    reviews: ['pr-watch-api-209:review'],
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
    { tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] },
    { tag: 'v1.72.2', time: '23:59', when: 'yesterday 23:59', titles: ['A late read no longer puts back older cards'] },
  ],
  ship: null,
  flight: BUILDING_FLIGHT,
  log: ['11:15 build session: READY 83201e2 The tests never show a notification', '00:37 watchdog: left for the maintainer: no result line'],
}
const TESTING = {
  ...RUNNING,
  testing: { commit: '83201e2', title: "The tests never show a notification on the Mac's screen", minutes: 10, seconds: 640, expected: 2280, ends: '11:53', failed: [] },
  flight: TESTING_FLIGHT,
}
const FAILING = {
  ...TESTING,
  flight: { ...TESTING_FLIGHT, stages: TESTING_FLIGHT.stages.map((x) => (x.name === 'Tests' ? { ...x, failed: 1, detail: 'ends 11:53 · 1 failed · ~1094 tests' } : x)) },
  testing: { ...TESTING.testing, failed: [{ test: 'test_native.Page.test_a_hidden_page_runs_nothing', error: 'AssertionError: never true' }] },
}
const STOPPING = {
  ...TESTING,
  building: null,
  runner: { ...RUNNING.runner, stopping: true },
  flight: { ...TESTING_FLIGHT, next: { state: 'held', item: 'A push the channel\'s review reads counts as that head\'s review' } },
}
const STOPPED = {
  ...RUNNING,
  building: null,
  flight: null,
  sessions: { runner: [], other: [{ name: 'ORD-20', folder: '~/w', kind: 'interactive', state: 'idle', pid: '1', minutes: 5 }], reviews: [] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null, stopping: false,
    stopped: { item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish', said: "You've hit your weekly limit", time: '00:37' },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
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

test('wide: In flight beside Usage, then Next up, Released and Waiting in three columns', () => {
  const b = board(TESTING, 140)
  expect(find(b, 'row-top').children.map((c) => [c.key, c.width])).toEqual([['flight', 92], ['usage', 47]])
  expect(find(b, 'row-lists').children.map((c) => [c.key, c.width])).toEqual([['next', 46], ['released', 46], ['waiting', 46]])
  expect(find(b, 'stages').children.map((c) => c.key)).toEqual(['st-Build', 'st-Tests', 'st-Push', 'st-Release'])
  expect(WIDE).toBe(110)
})

test('narrow: one column, the same order, the stages two by two', () => {
  const b = board(TESTING, 60)
  expect(find(b, 'row-top')).toBeUndefined()
  expect(b.children.filter((c) => c.k === 'card').map((c) => [c.key, c.width]))
    .toEqual([['flight', 60], ['usage', 60], ['next', 60], ['released', 60], ['waiting', 60], ['sessions', 60]])
  expect(find(b, 'stages1').children.map((c) => c.key)).toEqual(['st-Build', 'st-Tests'])
})

test('every line fits: 60, 80, 110 and 140 columns, every state, folds open and shut', () => {
  for (const cols of [60, 80, 110, 140]) {
    for (const d of [RUNNING, TESTING, FAILING, STOPPING, STOPPED]) {
      for (const ui of [{}, { sessions: true, log: true }]) fits(board(d, cols, ui), cols)
    }
  }
})

test('the journey: one segment per stage by its weight, done full, the running one to its fraction, a now tick', () => {
  const shape = journeyShape(TESTING_FLIGHT.stages, 88)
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
  const shape = journeyShape(TESTING_FLIGHT.stages, 88)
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
  stubs(on, [TESTING], { theme: 'light' })
  const ui = await opened($, 140)
  const journey = await ui.find({ key: 'journey' })
  expect(journey.type).toBe('Raster')
  const cells = colours(journey.props.cells)
  expect(cells[0]).toEqual(['━', hex(PALETTES.light.successLo)])
  expect(cells.find((c) => c[0] === '┃')[1]).toBe(hex(PALETTES.light.tick))
})

test('/devboard reads progress.py --peek --json and draws the cards, in both apps', async ($, on) => {
  const { calls } = stubs(on, [TESTING])
  await start($)
  expect(await $.command.run({ command: 'devboard', args: '' })).toEqual({})
  expect(calls.runs[0]).toEqual(['/usr/bin/python3', TOOLS + '/progress.py', '--peek', '--json'])
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(140), surface })
    for (const t of ['IN FLIGHT', 'USAGE THIS WEEK', 'NEXT UP', 'RELEASED', 'WAITING ON THE SIDE', 'SESSIONS']) await has(ui, t)
    await has(ui, "The tests never show a notification on the Mac's screen")
    await has(ui, ' 83201e2 ')
    await has(ui, '8.60 M units · 356 replies')
    await has(ui, 'release ~11:58')
    await has(ui, ' Build')
    await has(ui, '43')
    await has(ui, ' of ~38 min')
    await has(ui, 'ends 11:53')
    await has(ui, ' Next build: ')
    await has(ui, '20 %')
    await has(ui, 'on pace · 20 behind')
    await has(ui, ' builds pause at 45 %')
    await has(ui, 'Mon 12 08:00')
    await has(ui, '● ')
    await has(ui, 'v1.72.3')
    await has(ui, 'S · behaviour')
    await has(ui, /^An update says the app/)
    const flight = await ui.find({ key: 'flight' })
    expect(flight.props.borderStyle).toBe('round')
    expect((await ui.find({ key: 'st-Tests' })).props.borderColor).toBe('permission')
    expect((await ui.find({ key: 'spin-tests' }))?.type).toBe(surface === 'terminal' ? 'Raster' : undefined)
    await ui.unmount()
  }
  expect(calls.status.at(-1)).toBe('tests ██▊─────── 10/~38 min · release ~11:58 · week 20 %')
})

test('banners: red when the runner stopped, amber when it stops after this item, none when it runs', async ($, on) => {
  const red = find(board(STOPPED, 80), 'banner')
  expect([red.edge, red.bg]).toEqual(['error', 'diffRemoved'])
  expect(find(board(STOPPING, 80), 'banner').edge).toBe('warning')
  expect(find(board(TESTING, 80), 'banner')).toBeUndefined()
  expect(find(board(TESTING, 80), 'states')).toBeDefined()
  const { calls } = stubs(on, [STOPPED])
  const ui = await opened($)
  await has(ui, 'The runner stopped at 00:37.')
  await has(ui, 'the build session did not finish')
  await has(ui, "The tests never show a notification on the Mac's screen.")
  await has(ui, /^✕ test_uninstall_from_settings: AssertionError/)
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
  expect(calls.status.at(-1)).toMatch(/^‖ stops after this item · tests /)
})

test('a failed test shows at once, in red, in its stage', async ($, on) => {
  const { calls } = stubs(on, [FAILING])
  const ui = await opened($, 140)
  const failed = await ui.find({ type: 'Text', text: /1 failed/ })
  expect(failed.props.color).toBe('error')
  expect(calls.status.at(-1)).toMatch(/· 1 failed · release ~11:58/)
})

test('Show opens the sessions in three groups with End on the runner\'s own; Log opens the log', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
  await ui.press({ key: 'show' })
  for (const t of ['Runner', 'PR Watch reviews', 'Your Claude sessions']) await has(ui, t)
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
  const { calls, clock } = stubs(on, [TESTING])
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
  expect(new Set(calls.blits)).toEqual(new Set(['journey', 'spin-tests']))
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
