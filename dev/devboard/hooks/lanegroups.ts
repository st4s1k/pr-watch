// The lane headings (the maintainer, 2026-10-21: "group sections in cards by build, bug, test"): Features, Bugs, Tests
// and Tools, each over its In flight, its Queue, its Done and its Parked. What a heading says: its runner's state, what
// waits, what went live since its Mark all seen and what is parked ("● building · 3 waiting · 4 done · 3 parked", the
// last two 0 too); the Tests one also the last run of the tests job, where the Tests job card was ("last run v1.72.3 ·
// 2 failing · 1 queued"), then the SonarQube scan ("SonarQube: 3 new queued, 412 maintainability"), before its done; the
// Tools one what was built first. Pure, no $.
import { bugsWait } from './bugswait.ts'
import { byYou, finished } from './finished.ts'
import type { BoardData, Tone } from './model.ts'
import { BUILD_LANE, BUGS_LANE, STAGE_WORDS, TOOLS_LANE, type LaneDef } from './lanes.ts'
import { TESTS_LANE } from './lanes-tests.ts'
import { LISTS } from './lists.ts'
import { laneBy, type LaneId } from './reader/lanetable.ts'
import { heldByYou } from './reader/watchlanes.ts'
import type { TextSeg } from './text.ts'

export type Group = { key: string; title: string; lane: LaneDef }

const board = (id: LaneId) => laneBy('id', id)!.board!      // the lane's list title (lanetable.ts)

export const GROUPS: Group[] = [
  { key: 'group-features', title: board('app'), lane: BUILD_LANE },
  { key: 'group-bugs', title: board('bugs'), lane: BUGS_LANE },
  { key: 'group-tests', title: board('tests'), lane: TESTS_LANE },
  { key: 'group-tools', title: board('tools'), lane: TOOLS_LANE },
]

const word = (t: string, c: Tone): TextSeg[] => [{ t, c }]
const dot: TextSeg = { t: ' · ', c: 'inactive' }
const joined = (parts: TextSeg[][]) => parts.filter((p) => p.length).flatMap((p, i) => (i ? [dot, ...p] : p))

// A runner that does not work, by its words: stopped (red), not running (amber), paused by you (amber); none while it runs
function halted(d: BoardData, g: Group): TextSeg[] {
  const r = g.lane === BUILD_LANE ? d.runner : g.lane === BUGS_LANE ? d.bugs?.runner : g.lane === TESTS_LANE ? d.testfix?.runner : d.tools?.runner
  if (byYou(r?.stopped)) return word('stopped by you', 'warning')
  if (r?.stopped) return finished(r.stopped) ? word('done', 'inactive') : word('stopped', 'error')
  if (r && !r.running) return word('not running', 'warning')
  return heldByYou(d, g.lane.pause) ? word('paused', 'warning') : []
}

// The Tools': what was built, as the old Dev tools fold said it; "devboard updated to 1.6.0" first, after the board loaded
// a newer version, until the read after the next
function toolsWords(d: BoardData, g: Group, waiting: TextSeg[], done: TextSeg[], parked: TextSeg[], updated?: string): TextSeg[][] {
  const f = d.tools?.flight
  const stopped = halted(d, g)
  return [updated ? word('devboard updated to ' + updated, 'success') : [],
    stopped.length && f?.built == null ? stopped         // a paused build says its minutes
      : !f ? word('nothing builds', 'inactive')
      : f.built != null ? word('paused · ' + f.built + ' min built', 'warning')           // the clock stops while paused
      : [{ t: (STAGE_WORDS[f.stage] || f.stage) + (f.since ? ' since ' + f.since : '') }],
    waiting, done, parked]
}

// A heading's words: its runner's state, what waits, what the lane adds, then how many are done and parked, 0 too
export function headWords(g: Group, d: BoardData, updated?: string): TextSeg[] {
  const n = LISTS[g.lane.queue.list].items(d).filter((i) => !i.building).length
  const waiting = n ? word(n + ' waiting', 'inactive') : []
  const live = LISTS[g.lane.done.list].items(d).length
  const done = word(live + ' done', live ? 'success' : 'inactive')
  const held = LISTS[g.lane.parked.list].items(d).length
  const parked = word(held + ' parked', held ? 'warning' : 'inactive')
  if (g.lane === TOOLS_LANE) return joined(toolsWords(d, g, waiting, done, parked, updated))
  const stopped = halted(d, g)
  const testing = g.lane === TESTS_LANE && !stopped.length && !g.lane.read(d)?.flight && d.tests_job?.state === 'running' && !d.lane_pauses?.tests
  const bugs = g.lane === BUILD_LANE ? d.runner?.bugs_wait : 0                // the runner's own count: it starts nothing
  const state = stopped.length ? stopped : bugs ? word(bugsWait(bugs), 'warning')
    : g.lane.read(d)?.flight ? word('● building', 'success')
    : testing ? word('testing', 'inactive') : word('idle', 'inactive')    // the job's run and last result are in In flight
  return joined([state, waiting, done, parked])
}
