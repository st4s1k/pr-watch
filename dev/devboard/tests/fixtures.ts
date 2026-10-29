// progress.py's JSON for the tests: the runner building, shipping, failing, stopping, stopped, paused; the bug runner
// waiting, building, stopped; the tests job running, passed, failed, off; PR Watch's error records the runner
// triaged. Nothing real runs.
import type { ParkedRow } from '../hooks/reader/lanepark.ts'
import type { BoardData, Bugs, ErrorRow, Flight, Stage, StuckRow, TestsJob, Tools, ToolsDone, Usage, WeekSeries } from '../hooks/model.ts'

const WAITS = (detail: string, weight = 1): Stage => ({ name: '', state: 'waits', value: '–', unit: '', detail, weight })
const stages = (build: Partial<Stage>, check: Partial<Stage>, push: Partial<Stage> = WAITS('after the check'),
  release: Partial<Stage> = WAITS('next patch, v1.72.4', 3)): Stage[] => [
  { ...WAITS(''), weight: 30, ...build, name: 'Build' },
  { ...WAITS(''), weight: 1, ...check, name: 'Check' },
  { ...WAITS(''), ...push, name: 'Push' },
  { ...WAITS(''), ...release, name: 'Release' },
]

export const BUILDING_FLIGHT: Flight = {
  item: "The tests never show a notification on the Mac's screen", commit: '', units: 1.03, usual: 3.2, release_eta: '12:10',
  size: 'S', kind: 'bug', next: null,
  stages: stages({ state: 'running', value: '15', unit: 'of ~30 min', fraction: 0.5, detail: 'ready ~11:00' }, WAITS('seconds after the build')),
}
// Built, its scripts parse, pushed, and its release being cut, while the next item builds
export const SHIPPING_FLIGHT: Flight = {
  ...BUILDING_FLIGHT, commit: '83201e2', units: 8.6, release_eta: '11:20',
  stages: stages({ state: 'done', value: '43', unit: 'min', detail: '10:32 – 11:15 · ready', weight: 43 },
    { state: 'done', value: '11:15', unit: '', detail: 'scripts parse', weight: 1 },
    { state: 'done', value: '11:16', unit: '', detail: 'to main', weight: 1 },
    { state: 'running', value: '2', unit: 'of ~4 min', fraction: 0.5, detail: 'v1.72.4 · being cut', weight: 4 }),
  next: { state: 'building', item: 'PR cards newest first, in every band, not by repo', minutes: 4, expected: 56 },
}
// The journey's own test: a done build, a long running check (an item's full suite, as before the tests job)
export const JOURNEY = stages({ state: 'done', value: '43', unit: 'min', detail: 'ready', weight: 43 },
  { state: 'running', value: '10', unit: 'of ~38 min', fraction: 0.28, detail: 'the full suite', weight: 38 })

// The tests job (progress.py's tests_job): running, passed, failed with its bug items, idle, not running
export const JOB: TestsJob = { state: 'idle', tag: 'v1.72.2', minutes: 38, expected: 38, fraction: null, ends: '', at: 'yesterday 23:59',
  result: 'passed', failed: [], flaky: 0, tests: 1094, rerunning: null, failing_now: 0, stopped: false, next: '' }
export const JOB_RUNNING: TestsJob = { ...JOB, state: 'running', tag: 'v1.72.3', minutes: 10, fraction: 0.26, ends: '11:43', at: '', result: null }
export const JOB_FAILED: TestsJob = { ...JOB, state: 'failed', tag: 'v1.72.3', minutes: 41, at: '11:46', result: 'failed',
  failed: [{ test: 'test_native.Page.test_a_hidden_page_runs_nothing', error: 'AssertionError: never true', queued: true, already: false }] }
export const JOB_OFF: TestsJob = { ...JOB, state: 'off' }
// A release's changed files' tests (running: no full suite's estimate, no count yet), and the night's full suite
export const JOB_CHANGED: TestsJob = { ...JOB, state: 'passed', kind: 'changed', minutes: 4, tests: 212 }
export const JOB_CHANGED_RUNNING: TestsJob = { ...JOB_RUNNING, kind: 'changed', minutes: 2, expected: null, fraction: null, ends: '',
  tests: null }
export const JOB_NIGHTLY: TestsJob = { ...JOB, state: 'passed', kind: 'nightly' }

// The bug runner (progress.py's bugs): waiting for a bug; building one with the one before it being released; stopped
export const BUGS_IDLE: Bugs = {
  runner: { running: true, state: 'waiting', last: '01:00 no bugs queued: waiting for one', stopped: null, paused: null, stopping: false },
  queue: { next: [], count: 0 }, flight: null,
}
// The bug runner's list as progress.py gives it: the bug it builds first (Bug number 1 ships meanwhile)
export const BUG_ITEMS = Array.from({ length: 6 }, (_, i) => ({ n: i + 1, title: 'Bug number ' + (i + 2), size: 'S', kind: 'bug', building: i === 0 }))
export const BUGS_BUILDING: Bugs = {
  ...BUGS_IDLE,
  runner: { ...BUGS_IDLE.runner, state: 'building', last: '01:20 start: Bug number 2' },
  queue: { next: BUG_ITEMS, count: 6 },
  flight: { item: 'Bug number 1', commit: 'abcdef1', units: 1.1, release_eta: '01:24', size: 'S', kind: 'bug',
    stages: stages({ state: 'done', value: '15', unit: 'min', detail: '01:05 – 01:20 · ready', weight: 15 },
      { state: 'done', value: '01:20', unit: '', detail: 'scripts parse', weight: 1 },
      { state: 'done', value: '01:21', unit: '', detail: 'to main', weight: 1 },
      { state: 'running', value: '1', unit: 'of ~3 min', fraction: 0.4, detail: 'v1.72.5 · being cut', weight: 3 }),
    next: { state: 'building', item: 'Bug number 2', minutes: 2, expected: 15 } },
}
export const BUGS_STOPPED: Bugs = {
  ...BUGS_IDLE, queue: { next: BUG_ITEMS.map((i) => ({ ...i, building: false })), count: 6 },
  runner: { ...BUGS_IDLE.runner, running: false, state: 'stopped', last: '01:40 stopping: the build session did not finish',
    stopped: { item: 'Bug number 2.', why: 'the build session did not finish', said: '', time: '01:40' } },
}
export const BUGS_OFF: Bugs = { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, running: false, state: 'off' } }

// The tests runner (reader/building.ts's laneRunner on dev/queue/tests/): waiting for a failing test; one in its queue; building one
export const TESTS_IDLE: Bugs = { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, last: '01:00 no tests queued: waiting for one' } }
export const TEST_ITEMS = Array.from({ length: 3 }, (_, i) => ({ n: i + 1, title: 'test_x.A.test_' + 'abc'[i] + ' fails on v1.72.' + (i + 3) + '.',
  size: 'S', kind: 'bug', building: i === 0 }))
export const TESTS_QUEUED: Bugs = { ...TESTS_IDLE, runner: { ...TESTS_IDLE.runner, state: 'running', last: '11:00 start: x' },
  queue: { next: TEST_ITEMS.map((i) => ({ ...i, building: false })), count: 3 } }
export const TESTS_BUILDING: Bugs = { ...TESTS_IDLE, runner: { ...TESTS_IDLE.runner, state: 'building', last: '01:20 start: ' + TEST_ITEMS[0]!.title },
  queue: { next: TEST_ITEMS, count: 3 } }
export const TESTS_STOPPED: Bugs = { ...TESTS_QUEUED, runner: { ...TESTS_QUEUED.runner, running: false, state: 'stopped', last: '01:40 stopping: x',
  stopped: { item: 'test_x.A.test_a fails on v1.72.3.', why: 'the build session did not finish', said: '', time: '01:40' } } }

// The Rust runner (reader/building.ts's laneRunner on dev/queue/rust/): waiting for a Rust item; one in its queue
export const RUST_IDLE: Bugs = { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, last: '01:00 no Rust items queued: waiting for one' } }
export const RUST_ITEMS = Array.from({ length: 3 }, (_, i) => ({ n: i + 1, title: 'Rust piece ' + (i + 1), size: 'S', kind: 'behaviour', building: false }))
export const RUST_QUEUED: Bugs = { ...RUST_IDLE, runner: { ...RUST_IDLE.runner, state: 'running', last: '11:00 start: x' },
  queue: { next: RUST_ITEMS, count: 3 } }

export const RUNNING: BoardData = {
  now: '10:41',
  released: [{ tag: 'v1.72.3', when: '00:36', titles: ['The Review now card test passes every time'] }],
  testing: null,
  inbox: ['An update says the app restarts'],
  runner: { running: true, last: '10:32 start: The tests never show a notification.', paused: null, stopped: null, stopping: false },
  failing: [],
  watchdog: { running: true, doctors: 1, doctors_max: 3, last: '00:37 left for the maintainer: no result line' },
  usage: { window: 5, window_resets: '15:20', week: 20, week_resets: 'Mon 12 08:00', calendar: 40, pace: '20 % to spare', gate_points: 5,
    gate_back: '', gate_opens: 'Sun 20:00', gate_free: false, estimated: false },
  sessions: {
    runner: [{ label: 'build', pid: '99104', minutes: 15, cost: 1.03 }],
    other: [
      { name: 'pr-watch-64', folder: '~/code/pr-watch', state: 'busy', pid: '5181', minutes: 3 },
      { name: 'devboard', folder: '~/code/pr-watch/dev', state: 'blocked', pid: '', minutes: 24009 },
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
    flaky: [{ time: '2026-10-04 22:25', commit: '6a23dd5', test: 'test_pages.Pages.test_my_prs_auto_rebase_switch' }],
  },
  releases: [
    { tag: 'v1.72.3', when: '00:36', titles: ['The Review now card test passes every time'], cost: 3.2 },
    { tag: 'v1.72.2', when: 'yesterday 23:59', titles: ['A late read no longer puts back older cards'], cost: 2.88 },
  ],
  stuck: [],
  flight: BUILDING_FLIGHT,
  tests_job: JOB,
  log: ['11:15 build session: READY 83201e2 The tests never show a notification', '11:16 83201e2 fails test_docs',
    '00:37 watchdog: left for the maintainer: no result line'],
  bugs: BUGS_IDLE,
  testfix: TESTS_IDLE,
}

export const queueBuilding = (d: BoardData): BoardData =>
  ({ ...d, queue: { ...d.queue!, next: d.queue!.next.map((i, k) => ({ ...i, building: k === 0 })) } })

export const SHIPPING: BoardData = { ...RUNNING, flight: SHIPPING_FLIGHT, tests_job: JOB_RUNNING }
// An item built in parts: part 2 of 5 being built, part 1 shipped (reader/parts.ts)
export const IN_PARTS: BoardData = queueBuilding({
  ...RUNNING,
  flight: { ...BUILDING_FLIGHT, item: "One look across the app, part 2 of 5: the main page's rows, Reviewing now, the header row and the side column" },
  queue: { ...RUNNING.queue!, next: [{ n: 1, title: 'One look across the app: each section one surface, PRs as rows, slim switches', size: 'L',
    kind: 'polish', building: false, parts: { total: 5, shipped: 1 } }, ...RUNNING.queue!.next.map((i) => ({ ...i, n: i.n + 1 }))] },
})
export const FAILING: BoardData = { ...SHIPPING, tests_job: JOB_FAILED }
export const JOB_IDLE_FAILED: BoardData = { ...SHIPPING, tests_job: { ...JOB_FAILED, state: 'idle' } }
export const STOPPING: BoardData = {
  ...SHIPPING,
  runner: { ...RUNNING.runner, stopping: true },
  flight: { ...SHIPPING_FLIGHT, next: { state: 'held', item: 'A push the channel\'s review reads counts as that head\'s review' } },
}
export const STUCK: StuckRow[] = [
  { key: 'stopped:00:37:x', tone: 'error', what: 'runner stopped: the build session did not finish', since: '00:37', minutes: null },
  { key: 'bugs-off', tone: 'warning', what: '1 bug waits: the bug runner is not running', since: '', minutes: null },
]
export const STOPPED: BoardData = {
  ...RUNNING,
  stuck: STUCK,
  flight: null,
  sessions: { runner: [], other: [{ name: 'ABC-20', folder: '~/w', state: 'idle', pid: '1', minutes: 5 }] },
  runner: {
    running: false, last: '00:37 watchdog: left for the maintainer: no result line', paused: null, stopping: false,
    stopped: { item: "The tests never show a notification on the Mac's screen.", why: 'the build session did not finish',
      said: "You've hit your weekly limit", time: '00:37' },
  },
  failing: [{ test: 'test_pages.Pages.test_uninstall_from_settings', error: 'AssertionError: 1 != 0 : its server stopped' }],
  tests_job: JOB_OFF,
}

export const LONG: BoardData = { ...RUNNING, queue: { ...RUNNING.queue!, count: 10,
  next: Array.from({ length: 10 }, (_, i) => ({ n: i + 1, title: 'Item ' + (i + 1), size: 'S', kind: 'bug', building: false })) } }
export const releases = (n: number) => Array.from({ length: n }, (_, i) =>
  ({ tag: 'v1.72.' + (n + 1 - i), when: '00:36', titles: ['Release ' + i], cost: 1 }))
// 40 releases to scroll (no usage read yet)
export const FILLED: BoardData = { ...SHIPPING, bugs: BUGS_BUILDING, usage: null, releases: releases(40) }

// Paused (run-queue.sh ready, 2026-10-06): by you (Pause, until Resume) or by the health check (no network, until green)
export const BY_YOU: BoardData = { ...SHIPPING, pause: { by: 'you', since: '17:42', waiting_for: [] } }
export const NO_NET: BoardData = { ...SHIPPING, pause: { by: 'network', since: '17:40', waiting_for: ['GitHub', "Claude's servers"] } }

// Waiting at the usage gate: no build starts until there is room under the pause line for it
export const GATED: BoardData = { ...RUNNING, runner: { ...RUNNING.runner, paused: { until: 'Tue 14:00', next_look: '11:02' } } }

export const WATCHED: BoardData = { ...SHIPPING, sessions: { runner: [{ label: 'build', pid: '99104', minutes: 12, cost: 1.4, lane: '',
  steps: ['20:52 run    Time the look and its imports', '20:54 edit   tests/fakes/gh.py'] }], other: [], elsewhere: 0 } }

// The tools' own queue (dev/queue/tools/) and its item in flight (progress.py's tools): one being built, and one that waits to
// be merged into the live folder
const TOOL_ITEMS = Array.from({ length: 6 }, (_, i) => ({ n: i + 2, title: 'Tools item ' + (i + 2), size: 'S', kind: 'polish', building: false }))
const toolStages = (build: Partial<Stage>, check: Partial<Stage>, merge: Partial<Stage>): Stage[] => [
  { ...WAITS(''), weight: 6, ...build, name: 'Build' }, { ...WAITS('tests and the type check'), weight: 2, ...check, name: 'Check' },
  { ...WAITS('onto main, pushed'), ...merge, name: 'Merge' }, { ...WAITS("after the runners' restart"), name: 'Live' }]
export const TOOLS_BUILDING: Tools = {
  queue: { next: [{ n: 1, title: 'Tools card and Tools in flight on the dev board', size: 'M', kind: 'feature', building: true }, ...TOOL_ITEMS], count: 7 },
  flight: { item: 'Tools card and Tools in flight on the dev board', size: 'M', kind: 'feature', commit: '', next: null, stage: 'build',
    since: '00:14 · 12 min', note: 'the reader and the cards', branch: 'tools-batch1',
    stages: toolStages({ state: 'running', value: '12', unit: 'min', detail: 'the reader and the cards', fraction: 0.5 }, {}, {}) },
}
export const TOOLS_HELD: Tools = {
  queue: { next: TOOL_ITEMS.map((i, k) => ({ ...i, n: k + 1 })), count: 6 },
  flight: { ...TOOLS_BUILDING.flight!, stage: 'merge', since: '01:02 · 3 min', note: 'waits for the layout switch',
    stages: toolStages({ state: 'done', value: '40', unit: 'min', detail: 'built' }, { state: 'done', value: '8', unit: 'min', detail: 'passed' },
      { state: 'held', value: '–', detail: 'waits for the layout switch', fraction: 0 }) },
}

// The tools runner (progress.py's tools.runner): building the item in flight; stopped with its reason, two items parked
export const TOOLS_RUNNER: Tools = { ...TOOLS_BUILDING, runner: { running: true, state: 'building', last: '00:14 start: Tools card', item: TOOLS_BUILDING.flight!.item } }
export const TOOLS_STOPPED: Tools = { ...TOOLS_HELD, flight: null,
  runner: { running: false, state: 'stopped', last: '02:10 stopping: no worktree', stopped: { item: '', why: 'no worktree', said: '', time: '02:10' } } }

// What a lane has parked (reader/lanepark.ts), newest first: the runner's own parks with their why, one by you, one by
// hand with no file (it cannot be put back), more than a card shows
export const PARKED_ROWS: ParkedRow[] = [
  { title: 'Review cards fold their finished steps', day: '10-24 09:12', why: 'check failed twice', file: '/t/parked/review-cards.item' },
  { title: 'A late read never puts back older cards', day: '10-23 22:40', why: 'tests red after fix', file: '/t/parked/a-late-read.item' },
  { title: "The gate's box shows its number as typed", day: '10-22 16:05', why: 'parked by you', file: '/t/parked/the-gates-box.item' },
  { title: 'A question left by hand', day: '', why: 'Which way?' },
  { title: 'Older one', day: '10-21 08:00', why: 'a clash with main', file: '/t/parked/older-one.item' },
  { title: 'Oldest one', day: '10-20 08:00', why: 'the check failed', file: '/t/parked/oldest-one.item' },
]
export const PARKED = { queue: PARKED_ROWS, bugs: PARKED_ROWS, testfix: PARKED_ROWS, tools: PARKED_ROWS, rust: PARKED_ROWS }

// What the tools runner delivered today (reader/toolsdone.ts), newest first: one title long enough to be cut
export const TOOLS_DONE: ToolsDone[] = [
  { title: "The queues' pause line says when builds go on", time: '15:30', sha: 'fabd493' },
  { title: 'A runner that waits says what for, in queue.log and on its In flight card, instead of "Nothing builds or ships now"',
    time: '14:48', sha: '5f87349' },
  { title: 'The In flight bar is one unbroken bar', time: '13:57', sha: 'fe251d2' },
]

// Stopped by you (Stop, runner/ts/stop.ts, 2026-10-07): stopping now while a push finishes, after the current items, and
// everything ended; the runners' own stops are quiet then (hooks/reader/stop.ts)
export const STOPPING_NOW: BoardData = { ...SHIPPING, stop: { how: 'now', since: '18:02', waits: 'a push or release under way', ended: '' } }
export const STOPPING_AFTER: BoardData = { ...SHIPPING, bugs: BUGS_OFF, runner: { ...RUNNING.runner, running: false },
  stop: { how: 'after', since: '18:02', waits: 'the bug runner, the tests job, on their items', ended: '' } }
export const STOPPED_BY_YOU: BoardData = { ...STOPPED, stuck: [], failing: [], bugs: BUGS_OFF, runner: { ...STOPPED.runner, stopped: null },
  stop: { how: 'now', since: '18:02', waits: '', ended: '18:03' } }

// Runners paused by you on their own (each In flight card's Pause, state/PAUSED-<lane>): the bug runner and the tools
// runner mid-item, the feature runner on; the tools runner paused with nothing in flight
export const OWN_PAUSES: BoardData = { ...SHIPPING, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER, lane_pauses: { bugs: '21:04', tools: '21:05' } }
export const TOOLS_PAUSED_IDLE: BoardData = { ...RUNNING, tools: { ...TOOLS_HELD, flight: null }, lane_pauses: { queue: '20:30', tools: '21:05' } }

// Every state the board draws, for the checks that run over all of them
// Each runner's own use of the week (reader/shares.ts), 2 M units in 1 % of an estimated week: 31 %, 9 %, 4 %, others 6 %;
// each In flight card's build alone: 8.6 M of a usual 3.2 M (4.3 % of 1.6 %), a bug 1.2 M, a tools item 0.8 M of 0.6 M
export const WITH_SHARES: BoardData = { ...OWN_PAUSES, lane_pauses: {}, usage: { ...SHIPPING.usage!, week_unit: 2, estimated: true },
  shares: { runner: 62, bugs: 18, testfix: 0, tools: 8, rust: 0, others: 12 }, testfix: null, bugs: { ...BUGS_BUILDING, flight: { ...BUGS_BUILDING.flight!, units: 1.2 } },
  tools: { ...TOOLS_RUNNER, flight: { ...TOOLS_RUNNER.flight!, units: 0.8, usual: 0.6 } } }

// Both runners wait at the ship lock with nothing in flight (reader/lockwait.ts): the runner for the bug runner's
// release, the bug runner for the runner's queue change
export const LOCK = { holder: "the bug runner's release v1.154.3", then: 'pushes the queue change', since: '13:25' }
export const LOCK_WAITS: BoardData = { ...RUNNING, flight: null, runner: { ...RUNNING.runner, waits: LOCK },
  bugs: { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, state: 'running', waits: { ...LOCK, holder: "the runner's queue change" } } } }

// The builds' own budget (budget.ts): the maintainer's week on 2026-10-14 at 12:59 as mockups/usage-builds-budget drew
// it, 67 % used, the builds 36.2 %, PR Watch 8.1 %, their budget 60 %: the builds wait
export const BUDGET_WEEK: WeekSeries = { points: [[0, 0], [10, 36], [21, 47], [31.58, 67]], from: 0, opens: 92.86,
  builds: [[0, 0], [10, 25], [21, 28.4], [31.58, 36.2]], prwatch: [[0, 0], [10, 3], [21, 5], [31.58, 8.1]], days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'],
  start: '2026-10-12T07:59' }
// The pause line as it was before the curve: the calendar plus the points from the first instant (a start of 100 times the
// calendar's pace, a sharp corner). The tests that count on exact places on it spread it in; curve.test.ts has the curve.
export const FLAT = { gate_pause_start: 100, gate_corner: 0 }

export const BUDGET: BoardData = { ...SHIPPING, usage: { ...SHIPPING.usage!, week: 67, calendar: 32, pace: '35 % ahead', gate_points: 35,
  gate_budget: 60, gate_builds: 36.2, gate_held: true, gate_back: 'Fri 13:20', gate_opens: 'Sun 19:59', week_resets: 'Mon 19 07:59',
  series: BUDGET_WEEK } }

// What builds may use (gate.json "mode"), one fixture each beside BUDGET's: the whole week, a share kept for each work day
// left and a fixed one, the calendar, a budget, the rate, auto (daily) and auto's curve; the week's pace line read on Thu 15 Oct 17:00, the reset Mon 19 Oct
export const CHOICE_LINE = { from: '2026-10-12T07:59:00', to: '2026-10-19T07:59:00', now: '2026-10-15T17:00:00' }
const choice = (usage: Partial<Usage>): BoardData => ({ ...SHIPPING, usage: { ...SHIPPING.usage!, week: 80, calendar: 49, pace: '31 % ahead',
  gate_points: 40, gate_gap: 5, gate_keep_day: 8, gate_keep_set: 20, gate_rate: 5, gate_budget_set: 40, gate_auto_day: 7.6, pace_line: CHOICE_LINE, ...usage } })
export const CHOICES: BoardData[] = [choice({ gate_mode: 'whole', gate_on: false }),
  choice({ gate_mode: 'workdays', gate_on: false, gate_keep: 16 }),
  choice({ gate_mode: 'share', gate_on: false, gate_keep: 20 }),
  choice({ gate_mode: 'calendar', gate_on: true }), choice({ gate_mode: 'budget', gate_on: true, gate_budget: 40, gate_builds: 12 }),
  choice({ gate_mode: 'rate', gate_on: true, gate_rate_from: 20, gate_allowed: 2, gate_builds: 22.4 }),
  choice({ gate_mode: 'auto-daily', gate_on: true, gate_auto_rate: 1.2, gate_keep: 15.2, gate_rate_from: 20, gate_allowed: 2, gate_builds: 22.4 }),
  choice({ gate_mode: 'auto', gate_on: true, gate_builds: 12 })]

export const EVERY: BoardData[] = [RUNNING, SHIPPING, FAILING, JOB_IDLE_FAILED, STOPPING, STOPPED, { ...RUNNING, tests_job: null }, IN_PARTS,
  STOPPING_NOW, STOPPING_AFTER, STOPPED_BY_YOU,
  { ...SHIPPING, bugs: BUGS_BUILDING }, { ...RUNNING, bugs: BUGS_STOPPED }, { ...RUNNING, bugs: null }, { ...RUNNING, bugs: BUGS_OFF },
  { ...RUNNING, tools: TOOLS_BUILDING }, { ...SHIPPING, tools: TOOLS_HELD }, { ...SHIPPING, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER },
  { ...STOPPED, tools: TOOLS_STOPPED }, OWN_PAUSES, TOOLS_PAUSED_IDLE,
  { ...RUNNING, tools: { ...TOOLS_BUILDING, done: TOOLS_DONE } }, { ...SHIPPING, tools: { ...TOOLS_STOPPED, done: TOOLS_DONE } },
  { ...RUNNING, tests_job: { ...JOB_RUNNING, rerunning: 2, next: 'v1.72.4' } }, { ...FAILING, tests_job: { ...JOB_FAILED,
    failed: Array.from({ length: 5 }, (_, i) => ({ test: 'test_x.A.test_a_very_long_name_that_goes_on_and_on_' + i, error: '', queued: true, already: false })) } },
  FILLED, WITH_SHARES, LOCK_WAITS, BUDGET, ...CHOICES,
  { ...SHIPPING, tests_job: JOB_CHANGED_RUNNING }, { ...RUNNING, tests_job: JOB_CHANGED }, { ...RUNNING, tests_job: JOB_NIGHTLY },
  { ...FAILING, tests_job: { ...JOB_FAILED, kind: 'changed', tests: 212 } }]

// PR Watch's error records the runner's triage took (progress.py's errors), newest first: one being looked at, a
// bug it queued being built, a network drop, a bug fixed
const AT = '2026-10-06T21:14:00'
export const ERROR_ROWS: ErrorRow[] = [
  { id: 'e4', time: '21:40', severity: 'error', source: 'background reviews', message: 'Background review of x #2: the session ended with no answer',
    link: null, outcome: null, status: 'being looked at', done: false },
  { id: 'e3', time: '21:12', severity: 'warning', source: 'background reviews', message: 'Background review of x #1: a step was refused: git log',
    link: 'https://example.test/pull/1', status: 'building', done: false,
    outcome: { kind: 'bug', text: 'Background reviews may run git log.', title: 'Background reviews may run git log.', at: AT } },
  { id: 'e2', time: '20:58', severity: 'warning', source: 'GitHub', message: 'gh api: could not resolve host', link: null, status: 'done', done: true,
    outcome: { kind: 'network', text: 'GitHub did not answer for 2 min', title: null, at: AT } },
  { id: 'e1', time: '19:30', severity: 'critical', source: 'watcher', message: 'The watcher did not reload', link: null, status: 'fixed in v1.88.1',
    done: true, outcome: { kind: 'bug', text: 'A failed watcher reload is critical.', title: 'A failed watcher reload is critical.', at: AT } },
]
export const WITH_ERRORS: BoardData = { ...SHIPPING, errors: ERROR_ROWS,
  errors_counts: { handled_today: 3, in_progress: 2, done: 2, came_back: 0 } }
// One that came back after its fix shipped in v1.156.3, the item it queued again waiting in the Bugs list
export const BACK_ROW: ErrorRow = { id: 'e5', time: '21:50', severity: 'error', source: 'background reviews',
  message: 'Background review of x #3: a step was refused: git log', link: null, status: 'queued', done: false,
  outcome: { kind: 'back', text: 'Background reviews still run git log.', title: 'Background reviews still run git log.', at: AT,
    fix: 'Background reviews may run git log', fixedIn: 'v1.156.3', commit: 'abcdef1234' } }
export const WITH_BACK: BoardData = { ...SHIPPING, errors: [BACK_ROW, ...ERROR_ROWS],
  errors_counts: { handled_today: 4, in_progress: 3, done: 2, came_back: 1 } }
