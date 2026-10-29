// Made-up samples and a made-up world for the flow watch (runner/ts/flow.ts, flowlook.ts): PR Watch's move log as
// lines (made-up keys ABC-101.., repo shop), the tables as `pr-watch-ctl.sh states --json` prints them, and a world
// with a clock that moves, the log and the tables as text, and what it told pr-watch-dev in a list.
import { isoSeconds } from '../../../devboard/hooks/reader/clock.ts'
import { controlWorld } from './controlkit.mjs'

export const NOW = 1_800_000_000                    // seconds since 1970: the watch's clock

// A log line's time, <minutes> before <now>
export const at = (minutes, now = NOW) => isoSeconds(new Date((now - minutes * 60) * 1000))

// A move line, <minutes> before <now>: "<time> <rest>"
export const line = (minutes, rest, now = NOW) => `${at(minutes, now)} ${rest}`

// What the app prints: the log's path, and each table's rows (not read), owners, labels, limits and expects
export const TABLES = JSON.stringify({
  log: '/state/state-machine.log',
  tables: [
    { name: 'step', rows: [], owners: {}, labels: {}, limits: { finishing: 120 }, expects: {} },
    { name: 'pr', rows: [], owners: { conflicts: ['you', 'you'] }, labels: { conflicts: 'Conflicts with main', merged: 'Merged' },
      limits: { conflicts: 3 }, expects: { merged: [['step', 'finishing', 10], ['pr', 'rebased', 3]] } },
    { name: 'pass', rows: [], owners: {}, labels: {}, limits: { waits: 5 }, expects: {} },
    { name: 'review', rows: [], owners: {}, labels: {}, limits: {}, expects: {} },
    { name: 'finding', rows: [], owners: {}, labels: {}, limits: {}, expects: {} },
  ],
})

// The tables of a ticket's merge: a merged PR expects its step and one of three Jira states
export const TICKET_TABLES = JSON.stringify({
  log: '/state/state-machine.log',
  tables: [
    { name: 'step', rows: [], owners: {}, labels: { finishing: 'Finishing' }, limits: {}, expects: {} },
    { name: 'jira', rows: [], owners: {}, labels: { merge: 'Merge' }, limits: {}, expects: {} },
    { name: 'pr', rows: [], owners: {}, labels: { Merged: 'Merged' }, limits: {},
      expects: { Merged: [['step', 'finishing', 10], ['jira', 'merge|story|asked', 10]] } },
  ],
})

// The tables with the truth column: the facts of GitHub or Jira each kept state allows (a few of the app's)
export const TRUTH_TABLES = (() => {
  const got = JSON.parse(TICKET_TABLES)
  const table = (name) => got.tables.find((t) => t.name === name)
  Object.assign(table('step'), { labels: { pr: 'PR open', finishing: 'Finishing' },
    truth: { pr: ['new', 'indeterminate'], finishing: ['indeterminate', 'done'] } })
  Object.assign(table('pr'), { labels: { 'In review': 'In review', Merged: 'Merged' },
    truth: { 'In review': ['open', 'conflicts', 'failing'], 'Waits for GitHub': ['open'], Merged: ['merged', 'gone'] } })
  return JSON.stringify(got)
})()

// The app's own files the truth signal reads, by name (made-up: repo shop, PR 108, ticket ABC-101), as they are at
// <now>: <prs>: the state myprs/states.json keeps shop#108 in (none: no PR kept); <mine>: the open PRs of mine in
// dashboard-cards.json; <merged>: shop#108 is in merged/read.json; <step>: the state tickets/states.json keeps
// ABC-101 in; <row>: its row in tickets/read.json; <age>: minutes since the cards and the rows were read
export function appFiles({ prs, mine = [], merged = false, step, row, age = 2 }, now = NOW) {
  const ago = (minutes) => new Date((now - minutes * 60) * 1000).toISOString()
  return {
    'dashboard-cards.json': JSON.stringify({ fetchedAt: ago(age), repos: { shop: { error: null, mine } } }),
    'merged/read.json': JSON.stringify(merged ? { 'shop#108': { number: 108, mergedAt: ago(30) } } : {}),
    'myprs/states.json': JSON.stringify({ pr: prs ? { 'shop#108': { state: prs, at: ago(60), version: 2 } } : {} }),
    'tickets/states.json': JSON.stringify({ step: step ? { 'ABC-101': { state: step, at: ago(60), version: 2 } } : {} }),
    'tickets/read.json': JSON.stringify({ at: ago(age), rows: row ? [{ key: 'ABC-101', ...row }] : [] }),
  }
}
export const OPEN_108 = { number: 108, mergeable: 'MERGEABLE', ci: { state: 'green' } }   // a card of dashboard-cards.json

// The ticket's checks saw the merge first: its step and Jira moves came before the PR's Merged line
export const STEP_FIRST = [
  line(40, 'pr shop#120: Waits for GitHub → Fixing by check v1'),
  line(14, 'jira ABC-105: none → story by check v1 · Its PR merged'),
  line(14, 'step ABC-105: pr → finishing by check v2'),
  line(13, 'step ABC-105: finishing → done by session v3'),
  line(12, 'would refuse pr shop#120: Fixing → Merged by check v4 · merged by kim · ABC-105'),
]
// A ticket's two PRs: the first merge waits for the other, the last one carries the expects
export const TWO_PRS = [
  line(30, 'pr shop#158: Waits for GitHub → Merged by check v1 · merged by kim · ABC-106 · waits for shop#118'),
  line(12, 'pr shop#118: Waits for GitHub → Merged by check v2 · merged by kim · ABC-106'),
]
// A ticket's second PR merges after its first moved the step to finishing (then done) and Jira to story
export const SECOND_PR = [
  line(120, 'jira ABC-107: pr → story by check v1 · Its PR merged'),
  line(120, 'step ABC-107: pr → finishing by check v2'),
  line(60, 'pr shop#130: Waits for GitHub → Merged by check v3 · merged by kim · ABC-107 · waits for shop#131'),
  line(40, 'step ABC-107: finishing → done by session v3'),
  line(12, 'pr shop#131: Waits for GitHub → Merged by check v4 · merged by kim · ABC-107'),
]

// A PR merged, its ticket's step refused a move to done and never at Finishing
export const MERGED_NO_FINISH = [
  line(12, 'pr shop#108: open → merged by github v4 · ABC-101'),
  line(11, 'refused step ABC-101: none → done by jira v1 · shop#108 merged'),
]
// A failing-check pass waits 30 min
export const PASS_WAITS = [line(30, 'pass shop#262:failing-check: queued → waits by watchdog v2')]
// A PR merged and the one above it conflicting, nobody rebased it
export const CONFLICT = [
  line(5, 'pr shop#109: open → merged by github v3'),
  line(5, 'pr shop#110: open → conflicts by github v2 · shop#109 merged'),
]
// A second pass on one head, no row for it
export const RECHECK = [line(20, 'would refuse review shop#110@abc123: ended → running by watchdog v5')]
// A finding settled, asked again
export const RESETTLE = [line(20, 'would refuse finding shop#111/f2: settled → asked by session v3')]
// The same tickets, every move with a row and in time
export const QUIET = [
  line(30, 'step ABC-101: none → started by jira v1'),
  line(20, 'pr shop#108: open → merged by github v2 · ABC-101'),
  line(19, 'pr shop#112: open → rebased by pr-watch v3 · shop#108 merged'),
  line(18, 'step ABC-101: started → finishing by jira v4 · shop#108 merged'),
  line(17, 'step ABC-101: finishing → done by jira v5'),
  line(5, 'pr shop#109: open → merged by github v6'),
  line(4, 'pr shop#110: open → rebased by pr-watch v7 · shop#109 merged'),
]

// <lines>: the log; <tables>: what the states command prints (null: it prints none); <tells>: what pr-watch-dev's
// session answers, one a message ({ status, why }, a function of the world, or none: sent)
// <files>: the app's state files by name (appFile); the queue's text is queueText, the bug items queued are bugs
export function flowWorld({ lines = [], tables = TABLES, tells = [], files = {} } = {}) {
  const w = controlWorld()
  return Object.assign(w, {
    appFiles: files, queueText: '', bugs: [],
    clock: NOW, logText: lines.map((l) => l + '\n').join(''), tablesText: tables, tells, told: [], reads: 0,
    seconds: () => w.clock,
    states: () => w.tablesText,
    appLog: () => {
      w.reads++
      return w.logText
    },
    appState: () => '/app',
    appFile: (name) => w.appFiles[name] ?? '',
    queued: () => w.queueText,
    clean: (text) => text,
    queueBug: (item) => {
      w.bugs.push(item)
      return { ok: true, said: 'queued' }
    },
    tell: (name, text) => {
      w.told.push({ name, text })
      const next = w.tells.shift() ?? { status: 'sent', why: '' }
      return typeof next === 'function' ? next(w) : next
    },
    later: (minutes) => {                           // the clock <minutes> on
      w.clock += minutes * 60
    },
    add: (...more) => {
      w.logText += more.map((l) => l + '\n').join('')
    },
    saved: () => JSON.parse(w.files.get('flow.json') ?? '{}'),
  })
}
