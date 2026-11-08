// Made-up samples and a made-up world for the flow watch (runner/ts/flow.ts, flowlook.ts): PR Watch's moves and
// tables as `prw state moves --json` and `prw tables --json` print them (made-up keys ABC-101.., repo shop), and a
// world with a clock that moves, the two reads, and what it told pr-watch-dev in a list.
import { controlWorld } from './controlkit.mjs'

export const NOW = 1_800_000_000                    // seconds since 1970: the watch's clock

// A move, <minutes> before <now>, as prw prints it
export const move = (minutes, tbl, key, from, to, { by = 'app', refused = false, why = '' } = {}, now = NOW) =>
  ({ id: 1, at: new Date((now - minutes * 60) * 1000).toISOString().replace('.000', ''), tbl, key, event: 'e', from, to, by,
    version: 1, refused, why })

export const MOVES = (moves) => ({ json: { version: 1, moves } })
const state = (id, word, owner, limit) => ({ id, word, owner, limit, end: false })

// What `prw tables --json` prints: a few tables with their states (made-up limits)
export const TABLES = {
  json: {
    version: 1, log: '/state/state-machine.log',
    tables: [
      { name: 'step', rows: [], states: [state('finishing', 'Finishing', 'session', 120)] },
      { name: 'pr', rows: [], states: [state('conflicts', 'Conflicts with main', 'you', 3), state('merged', 'Merged', 'none', null),
        state('in_review', 'In review', 'session', 10)] },
      { name: 'pass', rows: [], states: [state('waits', 'Waits', 'app', 5), state('queued', 'Queued', 'app', null), state('ended', 'Ended', 'none', null)] },
      { name: 'review', rows: [], states: [] },
    ],
  },
}

// A refused move
export const REFUSED = [move(20, 'review', 'shop#110@abc123', 'ended', 'running', { by: 'watchdog', refused: true })]
export const REFUSED_2 = [move(20, 'finding', 'shop#111/f2', 'settled', 'asked', { by: 'session', refused: true })]
export const MERGED_NO_FINISH = [
  move(12, 'pr', 'shop#108', 'open', 'merged', { by: 'github' }),
  move(11, 'step', 'ABC-101', 'none', 'done', { by: 'jira', refused: true, why: 'shop#108 merged' }),
]
// A failing-check pass waits 30 min
export const PASS_WAITS = [move(30, 'pass', 'shop#262:failing-check', 'queued', 'waits', { by: 'watchdog' })]
// A PR merged and the one above it conflicting, nobody rebased it
export const CONFLICT = [move(5, 'pr', 'shop#109', 'open', 'merged', { by: 'github' }),
  move(5, 'pr', 'shop#110', 'open', 'conflicts', { by: 'github', why: 'shop#109 merged' })]
// The same tickets, every move with a row and in time
export const QUIET = [
  move(30, 'step', 'ABC-101', 'none', 'started', { by: 'jira' }),
  move(20, 'pr', 'shop#108', 'open', 'merged', { by: 'github' }),
  move(19, 'pr', 'shop#112', 'open', 'rebased', { by: 'pr-watch' }),
  move(17, 'step', 'ABC-101', 'finishing', 'done', { by: 'jira' }),
  move(4, 'pr', 'shop#110', 'open', 'rebased', { by: 'pr-watch' }),
]

// <moves>: the moves prw gives; <tables>: what the tables read gives (a { json } or { failed }); <tells>: what
// pr-watch-dev's session answers, one a message ({ status, why }, a function of the world, or none: sent)
export function flowWorld({ moves = [], tables = TABLES, tells = [] } = {}) {
  const w = controlWorld()
  return Object.assign(w, {
    clock: NOW, manual: false, movesRead: MOVES(moves), tablesRead: tables, tells, told: [], sinces: [],
    seconds: () => w.clock,
    manualChecks: () => w.manual,
    tables: () => w.tablesRead,
    moves: (since) => {
      w.sinces.push(since)
      return w.movesRead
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
      w.movesRead = MOVES([...w.movesRead.json.moves, ...more])
    },
    saved: () => JSON.parse(w.files.get('flow.json') ?? '{}'),
  })
}
