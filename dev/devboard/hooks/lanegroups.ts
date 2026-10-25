// The lane headings (the maintainer, 2026-10-21: "group sections in cards by build, bug, test"): Features, Bugs, Tests
// and Tools, each over its In flight, its Queue, its Done and its Parked. What a heading says: its runner's state, what
// waits, what went live since its Mark all seen and what is parked ("● building · 3 waiting · 4 done · 3 parked", the
// last two 0 too); the Tests one also the last run of the tests job, where the Tests job card was ("last run v1.72.3 ·
// 2 failing · 1 queued"), then the SonarQube scan ("SonarQube: 3 new queued, 412 maintainability"), before its done; the
// Tools one what was built first. Pure, no $.
import { finished } from './finished.ts'
import type { BoardData, TestsJob, Tone } from './model.ts'
import { BUILD_LANE, BUGS_LANE, STAGE_WORDS, TOOLS_LANE, type LaneDef } from './lanes.ts'
import { TESTS_LANE } from './lanes-tests.ts'
import { LISTS } from './lists.ts'
import { heldByYou } from './reader/watchlanes.ts'
import type { TextSeg } from './text.ts'

export type Group = { key: string; title: string; lane: LaneDef }

export const GROUPS: Group[] = [
  { key: 'group-features', title: 'Features', lane: BUILD_LANE },
  { key: 'group-bugs', title: 'Bugs', lane: BUGS_LANE },
  { key: 'group-tests', title: 'Tests', lane: TESTS_LANE },
  { key: 'group-tools', title: 'Tools', lane: TOOLS_LANE },
]

const word = (t: string, c: Tone): TextSeg[] => [{ t, c }]
const dot: TextSeg = { t: ' · ', c: 'inactive' }
const joined = (parts: TextSeg[][]) => parts.filter((p) => p.length).flatMap((p, i) => (i ? [dot, ...p] : p))

// A runner that does not work, by its words: stopped (red), not running (amber), paused by you (amber); none while it runs
function halted(d: BoardData, g: Group): TextSeg[] {
  const r = g.lane === BUILD_LANE ? d.runner : g.lane === BUGS_LANE ? d.bugs?.runner : g.lane === TESTS_LANE ? d.testfix?.runner : d.tools?.runner
  if (r?.stopped) return finished(r.stopped) ? word('done', 'inactive') : word('stopped', 'error')
  if (r && !r.running) return word('not running', 'warning')
  return heldByYou(d, g.lane.pause) ? word('paused', 'warning') : []
}

// The tests job's last run, after the count: failed, "last run v1.72.3 · 2 failing · 1 queued"; passed, "last run
// v1.72.2 · passed"; running, "testing v1.72.3 · 10 of ~38 min"; not running or paused, amber; no job, nothing
function testsRun(d: BoardData): TextSeg[][] {
  const j: TestsJob | null | undefined = d.tests_job
  if (!j) return []
  if (j.state === 'off') return [word('not running', 'warning')]
  if (j.state === 'paused' || d.lane_pauses?.tests) return [word('job paused', 'warning')]
  if (j.state === 'running') {
    const took = j.minutes != null ? ' · ' + j.minutes + (j.expected ? ' of ~' + j.expected + ' min' : ' min') : ''
    return [[{ t: 'testing ' + j.tag + took, c: 'inactive' }]]
  }
  const last: TextSeg = { t: 'last run ' + j.tag, c: 'inactive' }
  if (j.result === 'passed') return [[last], word('passed', 'success')]
  if (j.result !== 'failed') return []
  const n = j.failed.length
  const queued = j.failed.filter((f) => f.queued || f.already).length
  return [[last], word(n ? n + ' failing' : 'failed', 'error'), ...(n ? [word(queued + ' queued', 'inactive')] : [])]
}

// The SonarQube scan after the last run (runner/ts/sonar.ts), "SonarQube: 3 new queued, 412 maintainability"; amber when
// it was skipped or failed; no scan yet, nothing
function sonarWords(d: BoardData): TextSeg[][] {
  const line = d.tests_job?.sonar
  if (!line) return []
  return [word('SonarQube: ' + line, /^(skipped|scan failed)/.test(line) ? 'warning' : 'inactive')]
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
  const state = stopped.length ? stopped : g.lane.read(d)?.flight ? word('● building', 'success')
    : testing ? word('testing ' + d.tests_job!.tag, 'inactive') : word('idle', 'inactive')    // the job's run, not "idle": its minutes are in In flight
  const run = g.lane === TESTS_LANE && !testing ? testsRun(d) : []
  return joined([state, waiting, ...run, ...(g.lane === TESTS_LANE ? sonarWords(d) : []), done, parked])
}
