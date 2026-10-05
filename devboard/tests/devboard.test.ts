import { expect, mock, test } from 'claude-code/testing'
import { board, statusLine } from '../hooks/words.js'
import { bar, progress, segsWidth } from '../hooks/text.js'

// Nothing real runs: process.run answers with progress.py's JSON from these fixtures, HOME is a made-up folder
const HOME = '/Users/dev'
const TOOLS = HOME + '/Workspace/pr-watch-tools'

const pane = (columns: number) => ({
  plugin: 'devboard',
  component: 'Pane',
  requestId: 'devboard',
  viewport: { columns: columns + 4, rows: 50 },
  props: {
    title: 'Dev board',
    isFocused: false,
    bodyColumns: columns,
    placement: 'dock',
    scroll: { offset: 0, bodyRows: 45 },
    view: {},
  },
}) as const

const RUNNING = {
  now: '10:41',
  released: [{ tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] }],
  settled: [],
  testing: null,
  rerunning: null,
  building: {
    item: "The tests never show a notification on the Mac's screen.", minutes: 15, seconds: 900, expected: 30,
    note: 'Tests pass and docs updated.', label: 'build', cost: 1.03, size: 'S', kind: 'bug',
  },
  suite_minutes: 35,
  waiting: null,
  inbox: [],
  runner: { running: true, last: '10:32 start: The tests never show a notification.', paused: null, stopped: null, stopping: false },
  failing: [],
  watchdog: { running: true, doctors: 1, doctors_max: 3, last: '00:37 left for the maintainer: no result line', since: [] },
  usage: {
    window: 2, window_resets: '15:20', week: 20, week_resets: 'Mon 12 08:00', calendar: 40, pace: '20 points behind',
    gate_points: 5, gate_open_from_used: 95, estimated: false,
  },
  sessions: {
    runner: [{ label: 'build', pid: '99104', minutes: 15, cost: 1.03 }],
    other: [
      { name: 'ORD-20', folder: '~/Workspace/acme-orders', kind: 'interactive', state: 'idle', pid: '18671', minutes: 5311 },
      { name: 'pr-watch-64', folder: '~/Workspace/pr-watch', kind: 'interactive', state: 'busy', pid: '5181', minutes: 3 },
    ],
    reviews: ['pr-watch-api-209:review'],
  },
  queue: {
    next: [
      { n: 1, title: 'A push the channel\'s review reads counts as that head\'s review', size: 'S', kind: 'behaviour', building: false },
      { n: 2, title: 'PR cards newest first, in every band, not by repo', size: 'S', kind: 'feature', building: false },
    ],
    count: 52,
    parked: ['Old item'],
    flaky: [{ time: '2026-10-04 22:25', commit: '6a23dd5', test: 'test_pages.Pages.test_my_prs_auto_rebase_switch' }],
  },
  releases: [
    { tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] },
    { tag: 'v1.72.2', time: '23:59', when: 'yesterday 23:59', titles: ['A late read no longer puts back older cards'] },
  ],
  ship: { commit: 'f592f48', title: 'The Review now card test passes every time', test: 'done', push: 'done', release: 'done', version: 'v1.72.3' },
  log: ['10:32 start: The tests never show a notification.', '00:37 watchdog: left for the maintainer: no result line'],
}

const at = (seconds: number, expected = 30) => ({ ...RUNNING, building: { ...RUNNING.building, seconds, minutes: Math.floor(seconds / 60), expected } })
const STOPPING = { ...RUNNING, runner: { ...RUNNING.runner, stopping: true } }

const STOPPED = {
  ...RUNNING,
  building: null,
  sessions: { runner: [], other: [], reviews: [] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null, stopping: false,
    stopped: {
      item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish',
      said: "You've hit your weekly limit", time: '00:37',
    },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
}

const TESTING = {
  ...RUNNING,
  testing: {
    commit: '342425d', title: 'The Review now card test passes every time', minutes: 17, seconds: 1050, expected: 2100,
    ends: '11:05', failed: [{ test: 'test_native.Page.test_a_hidden_page_runs_nothing', error: 'AssertionError: never true' }],
  },
  ship: { commit: '342425d', title: 'The Review now card test passes every time', test: 'running', push: 'waits', release: 'waits', version: '' },
}

// The stubs every test needs; `answers` is what progress.py prints, read after read (the last one repeats)
function stubs(on, answers, opts: { ask?: string, fail?: string } = {}) {
  const calls = { runs: [] as string[][], status: [] as string[], registered: [] as string[], toasts: [] as string[], asked: [] as string[], blits: 0 }
  const clock = mock.clock(on)
  mock.env(on, { HOME })
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined }
  })
  let n = 0
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    if (e.argv[0] === '/bin/kill') return { value: { exitCode: 0, stdout: '', stderr: '' } }
    if (opts.fail) return { value: { exitCode: 1, stdout: '', stderr: opts.fail } }
    const d = answers[Math.min(n++, answers.length - 1)]
    return { value: { exitCode: 0, stdout: JSON.stringify(d), stderr: '' } }
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined }
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.blit', () => {
    calls.blits += 1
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

test('it starts only in an interactive session in pr-watch or pr-watch-tools', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($, HOME + '/Workspace/acme-orders')
  await start($, HOME + '/Workspace/pr-watch-dev')
  await start($, HOME + '/Workspace/pr-watch', false)
  expect(calls.registered).toEqual([])
  await start($, HOME + '/Workspace/pr-watch-tools/')
  expect(calls.registered).toEqual(['devboard'])
})

test('/devboard reads progress.py --peek --json and draws every part, in both apps', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($)
  expect(await $.command.run({ command: 'devboard', args: '' })).toEqual({})
  expect(calls.runs[0]).toEqual(['/usr/bin/python3', TOOLS + '/progress.py', '--peek', '--json'])
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(80), surface })
    await has(ui, 'pr-watch dev')
    for (const name of ['RUNNER', 'WEEK', 'BUILDING', 'TESTING', 'RELEASED', 'INBOX', 'PARKED', 'FLAKY', 'SESSIONS']) {
      await has(ui, new RegExp('^' + name + ' +$'))
    }
    await has(ui, '● running')
    await has(ui, '● watchdog')
    await has(ui, ' · doctors 1 of 3 in 12 h')
    await has(ui, "The tests never show a notification on the Mac's screen.")
    await has(ui, 'S · bug · 1.03 M units so far')
    await has(ui, '  15 of ~30 min')
    await has(ui, 'Tests pass and docs updated.')
    await has(ui, '  next · ~35 min')
    await has(ui, '○ push')
    await has(ui, '○ release')
    await has(ui, 'nothing')
    await has(ui, 'v1.72.3')
    await has(ui, 'The Review now card test passes every time')
    await has(ui, /^A push the channel's review reads counts as that he…$/)
    await has(ui, 'S · behaviour')
    await has(ui, '  20 %')
    await has(ui, ' · 20 behind')
    await has(ui, /^calendar 40 % · 5 h 2 % till 15:20 · builds pause at 5 ahead/)
    await has(ui, 'runner 1')
    await has(ui, ' · busy 1 · idle 1 · PR Watch 1')
    expect(await ui.find({ key: 'show' })).toBeDefined()
    expect(await ui.find({ key: 'log' })).toBeDefined()
    expect(await ui.find({ key: 'end-99104' })).toBeUndefined()   // behind Show
    expect(await ui.find({ key: 'spin-build' })).toEqual(surface === 'terminal' ? expect.anything() : undefined)
    await ui.unmount()
  }
  expect(calls.status.at(-1)).toBe('build █████───── 15/~30 min · week 20 %')
})

test('the build bar: empty at 0, half way at half the expected time, capped at 95 % past it', () => {
  const fill = (d) => board(d, 80).find((r) => r.key === 'build-bar').segs.filter((s) => s.c && /^[█▏▎▍▌▋▊▉]+$/.test(s.t))
    .map((s) => s.t).join('')
  expect(fill(at(0))).toBe('')
  expect(fill(at(900))).toBe('█'.repeat(18))
  expect(fill(at(5400))).toBe('█'.repeat(34) + '▎')       // 95 % of 36 cells, never the 36th
  expect(progress(5400, 1800)).toBe(0.95)
  expect(bar(0.5, 4, 'success').map((s) => s.t).join('')).toBe('██──')
  const late = board(at(2400), 80).find((r) => r.key === 'build-bar').segs.at(-1)
  expect(late).toEqual({ t: '  40 of ~30 min', c: 'warning' })
})

test('the week bar shades what the calendar allows and is not used yet', () => {
  const week = board(RUNNING, 80).find((r) => r.key === 'week').segs.slice(1).map((s) => s.t).join('')
  expect(week.startsWith('███████▎' + '░'.repeat(6) + '─')).toBe(true)   // 20 % used, the calendar at 40 %: 36 cells
  const narrow = board(RUNNING, 60).find((r) => r.key === 'week').segs.slice(1, 3).map((s) => s.t).join('')
  expect([...narrow].length).toBe(24)
})

test('a runner told to stop says it stops after this item', async ($, on) => {
  const { calls } = stubs(on, [STOPPING])
  const ui = await opened($)
  await has(ui, '◐ stops after this item')
  expect(calls.status.at(-1)).toMatch(/^◐ stops after this item · build /)
})

test('a stopped runner is on top in red: its item, its failed test and first error line, its last words', async ($, on) => {
  const { calls } = stubs(on, [STOPPED])
  const ui = await opened($)
  const stopped = await ui.find({ type: 'Text', text: '✕ stopped' })
  expect(stopped.props.color).toBe('error')
  await has(ui, ' at 00:37')
  await has(ui, 'the build session did not finish')
  await has(ui, "The tests never show a notification on the Mac's screen.")
  await has(ui, /^✕ test_uninstall_from_settings: AssertionError: 1 != 0 : its ser…$/)
  await has(ui, "You've hit your weekly limit")
  await has(ui, '00:37 left for the maintainer: no result line')
  const rows = board(STOPPED, 80).map((r) => r.key)
  expect(rows.indexOf('runner')).toBeLessThan(rows.indexOf('week'))
  expect(calls.status.at(-1)).toBe("✕ runner stopped: The tests never show a notification on the M…, test_uninstall_from_settings")
})

test('a suite that runs has its own bar, its end and a failed test the moment it fails', async ($, on) => {
  const { calls } = stubs(on, [TESTING])
  const ui = await opened($)
  await has(ui, 'TESTING   ')
  await has(ui, ' 342425d')
  await has(ui, '  ends 11:05 · 17 of ~35 min')
  await has(ui, '✕ test_a_hidden_page_runs_nothing: AssertionError: never true')
  await has(ui, '  after 342425d · ~35 min')
  expect(await ui.find({ key: 'spin-test' })).toBeDefined()
  expect(calls.status.at(-1)).toBe('build █████───── 15/~30 min · test ends 11:05 · 1 failed · week 20 %')
})

test('every row fits the width it is given and nothing wraps: 60, 80 and 100 columns', async ($, on) => {
  for (const cols of [60, 80, 100]) {
    for (const d of [RUNNING, STOPPED, TESTING, STOPPING]) {
      for (const ui of [{}, { sessions: true, log: true }]) {
        for (const r of board(d, cols, ui)) {
          const buttons = (r.buttons || []).reduce((n, b) => n + b.label.length + 5, 0)
          expect(segsWidth(r.segs) + buttons).toBeLessThan(cols + 1)
        }
      }
    }
  }
  stubs(on, [RUNNING])
  const ui = await opened($, 60)
  await has(ui, /^The tests never show a notification on the Mac's …$/)
  expect(await ui.find({ type: 'Text', text: /\n/ })).toBeUndefined()
})

test('Show opens the sessions with End on the runner\'s own; Log opens the log', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($)
  await ui.press({ key: 'show' })
  expect(await ui.find({ key: 'end-99104' })).toBeDefined()
  await has(ui, /^ORD-20 +$/)
  await has(ui, 'pr-watch-api-209:review')
  await ui.press({ key: 'log' })
  await has(ui, '00:37 watchdog: left for the maintainer: no result line')
  await ui.press({ key: 'show' })
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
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

test('closed, the status line is read every 30 s; open, the pane every 5 s and the spinner turns', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  await start($)
  await clock.advance(1000)
  expect(calls.runs.length).toBe(1)
  await clock.advance(29000)
  expect(calls.runs.length).toBe(2)
  expect(calls.blits).toBe(0)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...pane(80), surface: 'terminal' })
  expect(calls.runs.length).toBe(3)
  await clock.advance(5000)
  expect(calls.runs.length).toBe(4)
  expect(calls.blits).toBeGreaterThan(40)
  await ui.press({ key: 'close' })
  await ui.unmount()
  const turned = calls.blits
  await clock.advance(5000)
  expect(calls.runs.length).toBe(4)
  expect(calls.blits).toBe(turned)
  await clock.advance(20000)
  expect(calls.runs.length).toBe(5)
})

test('a progress.py that fails says why, in the pane and the status line', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { fail: 'Traceback\nKeyError: x' })
  const ui = await opened($)
  await has(ui, '✕ could not read progress.py: exit 1: KeyError: x')
  expect(calls.status.at(-1)).toBe('could not read progress.py: exit 1: KeyError: x')
})

test('the status line says a pause by the gate', () => {
  const paused = { ...RUNNING, runner: { ...RUNNING.runner, paused: { until: 'Tue 14:00', next_look: '11:02' } } }
  expect(statusLine(paused)).toBe('◐ builds paused by the gate until about Tue 14:00')
})
