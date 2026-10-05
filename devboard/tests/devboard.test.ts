import { expect, mock, test } from 'claude-code/testing'

// Nothing real runs: process.run answers with progress.py's JSON from these fixtures, HOME is a made-up folder
const HOME = '/Users/dev'
const TOOLS = HOME + '/Workspace/pr-watch-tools'

const PANE = {
  plugin: 'devboard',
  component: 'Pane',
  requestId: 'devboard',
  viewport: { columns: 100, rows: 40 },
  props: {
    title: 'Dev board',
    isFocused: false,
    bodyColumns: 80,
    placement: 'inline',
    scroll: { offset: 0, bodyRows: 30 },
    view: {},
  },
} as const

const RUNNING = {
  now: '10:41',
  released: [],
  settled: [],
  testing: {
    commit: '342425d', title: 'The Review now card test passes every time', minutes: 12, ends: '11:05',
    failed: [],
  },
  rerunning: null,
  building: {
    item: "The tests never show a notification on the Mac's screen.", minutes: 9,
    note: 'Tests pass and docs updated.', label: 'build', cost: 1.03,
  },
  waiting: null,
  inbox: ['Some new item.'],
  runner: { running: true, last: '10:32 start: The tests never show a notification.', paused: null, stopped: null },
  failing: [],
  watchdog: { running: true, doctors: 1, doctors_max: 3, last: '00:37 left for the maintainer: no result line', since: [] },
  usage: {
    window: 2, window_resets: '15:20', week: 7, week_resets: 'Mon 12 08:00', calendar: 9, pace: '2 points behind',
    gate_points: 5, gate_open_from_used: 95, estimated: false,
  },
  sessions: {
    runner: [{ label: 'build', pid: '99104', minutes: 9, cost: 1.03 }],
    other: [{ name: 'ORD-20', folder: '~/Workspace/acme-orders', kind: 'interactive', state: 'idle', pid: '18671', minutes: 5311 }],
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
  releases: [{ tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] }],
  log: ['10:32 start: The tests never show a notification.', '00:37 watchdog: left for the maintainer: no result line'],
}

const STOPPED = {
  ...RUNNING,
  testing: null,
  building: null,
  sessions: { runner: [], other: [], reviews: [] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null,
    stopped: {
      item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish',
      said: "You've hit your weekly limit", time: '00:37',
    },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
}

const FAILED_NOW = {
  ...RUNNING,
  testing: {
    ...RUNNING.testing,
    failed: [{ test: 'test_native.Page.test_a_hidden_page_runs_nothing', error: 'AssertionError: never true: sources.some' }],
  },
}

// The stubs every test needs; `answers` is what progress.py prints, read after read (the last one repeats)
function stubs(on, answers, opts: { cwd?: string, interactive?: boolean, ask?: string, fail?: string } = {}) {
  const calls = { runs: [] as string[][], status: [] as string[], registered: [] as string[], toasts: [] as string[], asked: [] as string[] }
  const clock = mock.clock(on)
  mock.env(on, { HOME })
  on('session.start', () => ({ cwd: opts.cwd || HOME + '/Workspace/pr-watch' }))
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

async function start($, opts: { cwd?: string, interactive?: boolean } = {}) {
  await $.session.start({ surface: 'terminal', isInteractive: opts.interactive ?? true, cwd: opts.cwd || HOME + '/Workspace/pr-watch' })
}

test('it starts only in an interactive session in pr-watch or pr-watch-tools', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($, { cwd: HOME + '/Workspace/acme-orders' })
  await start($, { cwd: HOME + '/Workspace/pr-watch-dev' })
  await start($, { cwd: HOME + '/Workspace/pr-watch', interactive: false })
  expect(calls.registered).toEqual([])
  await start($, { cwd: HOME + '/Workspace/pr-watch-tools/' })
  expect(calls.registered).toEqual(['devboard'])
})

test('/devboard opens the pane with every block, read from progress.py --peek --json', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($)
  const answer = await $.command.run({ command: 'devboard', args: '' })
  expect(answer).toEqual({})
  expect(calls.runs[0]).toEqual(['/usr/bin/python3', TOOLS + '/progress.py', '--peek', '--json'])

  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    for (const heading of ['Runner', 'Watchdog', 'Being built', 'Being tested', 'Sessions', 'Queue', 'Releases', 'Usage', 'Log · newest first']) {
      expect(await ui.find({ type: 'Text', text: heading })).toBeDefined()
    }
    expect(await ui.find({ type: 'Text', text: 'running' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'running · doctor sessions 1 of 3 in 12 h' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: "The tests never show a notification on the Mac's screen." })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: '9 min in · 1.03 M units' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'The Review now card test passes every time (342425d)' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: '12 min in · ends about 11:05' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'runner · build · pid 99104 · 9 min · 1.03 M units' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'ORD-20 · ~/Workspace/acme-orders · idle · 4 d' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'PR Watch reviews: pr-watch-api-209:review' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: "1. A push the channel's review reads counts as that head's review (S · behaviour)" })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: '52 in the queue' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'inbox: Some new item.' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'parked: Old item' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'flaky: test_my_prs_auto_rebase_switch (10-04 22:25, 6a23dd5)' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'v1.72.3 · 00:36 · The Review now card test passes every time' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: 'week 7 % · calendar 9 % · 2 points behind' })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /^gate: builds pause at 5 points ahead, never once 95 % / })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: '00:37 watchdog: left for the maintainer: no result line' })).toBeDefined()
    expect(await ui.find({ key: 'end-99104' })).toBeDefined()
    await ui.unmount()
  }
  expect(calls.status.at(-1)).toBe('building The tests never show a notification on the M… (9 min) · testing 342425d till 11:05 · week 7 %')
})

test('a stopped runner says on what and why, in the pane and the status line', async ($, on) => {
  const { calls } = stubs(on, [STOPPED])
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  expect(await ui.find({ type: 'Text', text: 'STOPPED at 00:37' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: "on: The tests never show a notification on the Mac's screen." })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: 'why: the build session did not finish' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: "its session said: You've hit your weekly limit" })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: 'runner · none' })).toBeDefined()
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
  expect(calls.status.at(-1)).toBe("runner stopped: The tests never show a notification on the Mac's …, test_uninstall_from_settings")
})

test('a test that fails in the running suite shows at once, with its first error line', async ($, on) => {
  const { calls } = stubs(on, [FAILED_NOW])
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' })
  expect(await ui.find({ type: 'Text', text: 'failed: test_native.Page.test_a_hidden_page_runs_nothing: AssertionError: never true: sources.some' })).toBeDefined()
  expect(calls.status.at(-1)).toMatch(/testing 342425d till 11:05 · 1 failed · week 7 %$/)
})

test('End asks first; Keep it running ends nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  await ui.press({ key: 'end-99104' })
  expect(calls.asked).toEqual(["End the runner's build session (pid 99104, 9 min in)? The runner stops; the watchdog starts a doctor session."])
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
})

test('End it reads again and ends only a session the runner still has', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { ask: 'End it' })
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/kill')).toEqual([['/bin/kill', '99104']])
  expect(calls.toasts).toEqual(['Ended the build session (pid 99104).'])
})

test('End it on a session that ended meanwhile kills nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING, STOPPED], { ask: 'End it' })
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
  expect(calls.toasts).toEqual(['The build session (pid 99104) had already ended.'])
})

test('closed, the status line is read every 30 s; open, the pane every 5 s', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  await start($)
  await clock.advance(1000)
  expect(calls.runs.length).toBe(1)
  await clock.advance(29000)
  expect(calls.runs.length).toBe(2)
  await $.command.run({ command: 'devboard', args: '' })
  expect(calls.runs.length).toBe(3)
  await clock.advance(5000)
  expect(calls.runs.length).toBe(4)
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  await ui.press({ key: 'close' })
  await ui.unmount()
  await clock.advance(5000)
  expect(calls.runs.length).toBe(4)
  await clock.advance(20000)
  expect(calls.runs.length).toBe(5)
})

test('a progress.py that fails says why, and keeps the last numbers', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { fail: 'Traceback\nKeyError: x' })
  await start($)
  await $.command.run({ command: 'devboard', args: '' })
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' })
  expect(await ui.find({ type: 'Text', text: 'could not read progress.py: exit 1: KeyError: x' })).toBeDefined()
  expect(calls.status.at(-1)).toBe('could not read progress.py: exit 1: KeyError: x')
})
