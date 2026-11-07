// run-queue.sh health [--json]: "am I healthy?" for the dev side, answered from the facts and no AI (the maintainer,
// 2026-10-28: "the dev board checks its own numbers"). Green, or one line per problem: what, since when, who must
// answer. Six rules, each a function of the facts, like flow.ts. Pure, no $: healthworld.mjs reads the facts.
import type { BoardData } from '../../devboard/hooks/model.ts'
import { hm, iso, plusMinutes, stamp, ymd } from '../../devboard/hooks/reader/clock.ts'
import { MAINTAINERS, said, STOP } from '../../devboard/hooks/reader/lanehang.ts'
import { ALL, held, OFF_WHY, WATCHDOG_KEY, type Holds } from '../../devboard/hooks/reader/holds.ts'
import { idOf, RUNNERS as LANE_RUNNERS, type LaneId } from '../../devboard/hooks/reader/lanetable.ts'
import { LANES, laneLines, leftToYou } from '../../devboard/hooks/reader/watchlanes.ts'
import { REFACTOR2 } from './builders.ts'
import { HEALTH, keyOf, WATCHDOG } from './control.ts'

export type Facts = {
  now: Date
  watchdogLook: Date | null                         // state/.watchdog-up's time: the watchdog's last look
  up: Set<string>                                   // the tmux sessions that run
  holds: Holds                                      // the holds (state/holds.json, and the old files still there)
  stopped: string                                   // the board's Stop (state/STOPPED), '' when none
  restarts: Set<string>                             // the tmux sessions whose restart waits (state/.restart-<tmux>)
  lines: string[]                                   // queue.log
  lastLook: Date | null                             // state/.progress-seen: when the maintainer last saw the board
  health: Record<string, unknown>                   // state/health.json
  logsDay: string                                   // state/.logs-day: the day of the last log cleanup, '' when none
  folders: Record<string, number>                   // the items waiting in dev/queue/<app|bugs|tests|tools>/
  builders: number                                  // the Refactor lane's builders: 1 or 2 (builders.ts)
  board: BoardData | string                         // the board's read (progress --peek --json), or why it failed
}
export type Problem = { rule: string; what: string; since: string; owner: string; line: string }

const problem = (rule: string, what: string, owner: string, since = ''): Problem =>
  ({ rule, what, since, owner, line: what + (since ? ` since ${since}` : '') + ` · ${owner}` })
const minutesSince = (f: Facts, at: Date) => (f.now.getTime() - at.getTime()) / 60000

// 1. The watchdog looked in the last 10 min (not when the maintainer turned it off or stopped everything)
export function watchdogLooks(f: Facts): Problem[] {
  if (f.stopped || f.holds.waiting[WATCHDOG_KEY] === OFF_WHY) return []
  if (!f.up.has(WATCHDOG)) return [problem('watchdog', 'watchdog: its tmux session is gone', 'dev session')]
  if (f.watchdogLook && minutesSince(f, f.watchdogLook) <= 10) return []
  return [problem('watchdog', 'watchdog: no look in 10 min', 'dev session', f.watchdogLook ? hm(f.watchdogLook) : '')]
}

// 2. Every lane that should run runs: a stop or a pause of the maintainer's is no problem
export function lanesRun(f: Facts): Problem[] {
  if (f.stopped) return []
  const own = laneLines(f.lines)
  return LANES.filter((l) => l.tmux !== REFACTOR2 || f.builders === 2).flatMap((l) => {   // builder 2 is no lane with one builder
    const mine = own[l.key] ?? []
    const last = mine.at(-1)
    const stopAt = mine.findLastIndex((x) => STOP.test(said(x)))   // its newest stop, though other lines came after it
    const yours = f.holds.waiting[keyOf(l.tmux)] === OFF_WHY || f.restarts.has(l.tmux) || (l.runner && held(f.holds, '', keyOf(l.tmux) as LaneId).held === 'stopped')
      || leftToYou(l, ALL in f.holds.paused, (lane) => idOf(lane) in f.holds.paused)
      || (l.runner && stopAt >= 0 && MAINTAINERS.test(said(mine[stopAt]!))
        && !mine.slice(stopAt).some((x) => said(x).startsWith('start: ')))   // not started again since
    if (f.up.has(l.tmux) || yours) return []
    const at = last ? stamp(last, f.now) : null
    return [problem('lane', `${l.name} is not running`, 'watchdog', at ? hm(at) : '')]
  })
}

// 3. Nothing "left for the maintainer", no item parked by the runner, since the maintainer last saw the board (else the last 2 h)
const LEFT = /(?:left for the maintainer|queue folder: \S+: .* → parked .* by the runner$)/
export function leftForYou(f: Facts): Problem[] {
  const from = f.lastLook ?? plusMinutes(f.now, -120)
  return f.lines.flatMap((line) => {
    const at = stamp(line, f.now)
    return at && at > from && LEFT.test(said(line)) ? [problem('left', said(line).slice(0, 120), 'maintainer', hm(at))] : []
  })
}

// 4. The board's numbers agree with the folders, the tmux sessions and the log, lane by lane
type Shown = { count?: number; running?: boolean; item?: string; flying?: boolean }   // flying: an item in flight, its file still in the folder
type Block = { queue?: { count?: number }; runner?: { running?: boolean } | null; building?: { item?: string } | null }
const laneOf = (b: Block | null | undefined): Shown | null =>
  b ? { count: b.queue?.count, running: b.runner?.running, item: b.building?.item } : null
const OF: { [id: string]: (d: BoardData) => Shown | null } = {   // each lane's block of the board's data, by its id
  app: laneOf,
  bugs: (d) => laneOf(d.bugs),
  tests: (d) => laneOf(d.testfix),
  refactor: (d) => laneOf(d.refactor),
  tools: (d) => d.tools ? { ...laneOf({ queue: d.tools.queue, runner: d.tools.runner,
    building: { item: d.tools.runner?.item } }), flying: !!d.tools.flight } : null,
}
const BOARD_LANES = LANE_RUNNERS.map((r) => ({ key: r.session, folder: r.folder, tmux: r.tmux, of: OF[r.id]! }))
function titleOf(start: string) {                 // a start line's title: no "(while the item before is tested)", no end dots or spaces
  const title = start.replace(/ \(while the item before is tested\)$/, '')
  let end = title.length
  while (end > 0 && '. '.includes(title[end - 1]!)) end--
  return title.slice(0, end)
}

export function boardAgrees(f: Facts): Problem[] {
  const board = f.board
  if (typeof board === 'string') return [problem('board', `the board's read failed: ${board}`, 'tools')]
  const own = laneLines(f.lines)
  return BOARD_LANES.flatMap((b) => {
    const name = LANES.find((l) => l.key === b.key)!.name
    const shown = b.of(board)
    if (!shown) return [problem('board', `board: ${name} is missing`, 'tools')]
    const wrong: string[] = []
    const there = f.up.has(b.tmux)
    const held = shown.flying && shown.count !== undefined && shown.count + 1 === f.folders[b.folder]   // past its check the board drops it, the folder keeps it until the push
    if (shown.count !== f.folders[b.folder] && !held) wrong.push(`shows ${shown.count} waiting, its folder holds ${f.folders[b.folder]}`)
    if (!!shown.running !== there && !f.restarts.has(b.tmux)) {   // a restart that waits counts as running
      wrong.push(`shows ${shown.running ? 'running' : 'not running'}, its tmux session is ${there ? 'running' : 'not running'}`)
    }
    const start = own[b.key]?.findLast((l) => said(l).startsWith('start: '))
    const last = start ? titleOf(said(start).slice(7)) : 'none'
    if (shown.item && titleOf(shown.item) !== last) {
      wrong.push(`shows building "${shown.item.slice(0, 60)}", the log's last start is "${last.slice(0, 60)}"`)
    }
    return wrong.map((w) => problem('board', `board: ${name} ${w}`, 'tools'))
  })
}

// 5. The runners' health check (state/health.json) is not red over 30 min
export function healthGreen(f: Facts): Problem[] {
  const h = f.health
  if (f.stopped) return []                            // the health loop ended with the rest
  if (typeof h.at !== 'string' || !h.at) return [problem('health', "runners' health check: health.json unreadable", 'watchdog')]
  const since = iso(h.red_since)
  if (h.green !== false || !since || minutesSince(f, since) <= 30) return []
  const failing = Array.isArray(h.failing) ? h.failing.join(', ') : ''
  return [problem('health', `runners' health check red since ${hm(since)}: ${failing}`, 'maintainer')]
}

// 6. The log cleanup ran today or yesterday (while the health loop runs; it does the cleanup)
export function logsClean(f: Facts): Problem[] {
  if (f.stopped || !f.up.has(HEALTH)) return []
  const day = new Date(f.now.getFullYear(), f.now.getMonth(), f.now.getDate() - 1)
  if (f.logsDay >= ymd(day)) return []
  return [problem('logs', f.logsDay ? `log cleanup stopped: last ran ${f.logsDay}` : 'log cleanup never ran: state/.logs-day is missing', 'tools')]
}

export const problems = (f: Facts): Problem[] => [watchdogLooks, lanesRun, leftForYou, boardAgrees, healthGreen, logsClean].flatMap((rule) => rule(f))

// The answer: its text (or JSON) and exit status, 0 green, 1 not
export function answer(f: Facts, json: boolean): { text: string; code: 0 | 1 } {
  const found = problems(f)
  const green = found.length === 0
  const text = json ? JSON.stringify({ green, problems: found }) : green ? 'dev: green' : found.map((p) => p.line).join('\n')
  return { text, code: green ? 0 : 1 }
}
