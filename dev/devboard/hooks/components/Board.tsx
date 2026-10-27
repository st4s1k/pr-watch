// The board: one column, every line fitting its width (cut with …, never wrapped). Under its top line, the RUNNERS card
// (each runner's state, their session settings, Pause and Stop), the banner, then Stuck, Notifications and Errors. Then
// the top group, with no heading (the maintainer, 2026-10-21: "there will be no shared heading and no log heading, cause
// it's on top, the first one"): Usage (a card, folded at first on a calm week), Waiting ("Waiting on the side"), Sessions,
// the log when opened, Released. Then the four lanes (lanegroups.ts), each under its heading: Features, Bugs, Tests,
// Tools, its In flight card over its queue, its Done and its Parked, its Watch card under the In flight card when open (the maintainer,
// 2026-10-09: "a main column with inflight, then queue below, then bugs in flight, then bugs queue"). A click on a
// heading or a card's title line folds it to that line (folds.ts; the drawing's folds, ui/context.ts).
import type { Chart } from '../dayview.ts'
import type { BoardData, Followed, RunnerSession } from '../model.ts'
import type { ListKey, Picks, Previews } from '../lists.ts'
import type { Toggle } from '../state.ts'
import type { Lane, Part } from '../settings.ts'
import type { Note } from '../toasts.ts'
import { roomOf } from '../dayroom.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { shut } from '../ui/Card.tsx'
import { Stack } from '../ui/layers.tsx'
import { GROUPS, headWords } from '../lanegroups.ts'
import type { LaneDef } from '../lanes.ts'
import { TESTS_LANE } from '../lanes-tests.ts'
import type { DoneLane } from '../reader/lanedone.ts'
import { Banner } from './Banner.tsx'
import { Done } from './Done.tsx'
import { Errors } from './Errors.tsx'
import { Header, Problem } from './Header.tsx'
import { lane } from './Lane.tsx'
import { Parked } from './Parked.tsx'
import { LaneGroup, testsButtons } from './LaneGroup.tsx'
import { Log } from './Log.tsx'
import { Notifications } from './Notifications.tsx'
import { Released } from './Released.tsx'
import { Runners } from './Runners.tsx'
import { Sessions } from './Sessions.tsx'
import { Stuck } from './Stuck.tsx'
import { CreditLine } from './Credit.tsx'
import { calm, Usage } from './Usage.tsx'
import { Waiting } from './Waiting.tsx'

export const WIDE = 110

// What its buttons opened (the log, each Watch card), each list's first row, the list a click selected, how many items
// each list card shows, the Usage card's chart (the week or the day) and the day open, the notifications kept, Claude Code's own model
// list (/config's model row), for the runners' model dropdowns, the version the board just updated to, and each queue's
// pause here and the item whose title is under the pointer
export type BoardView = { toggles: Record<Toggle, boolean>; tops: Record<ListKey, number>; selected: ListKey | null; picks: Picks; notes: Note[]
  chart: Chart; day?: number | null; dayHover?: number | null; updated?: string; previews?: Previews; hovers?: Previews; asks?: Previews }

// What the board's buttons do
export type BoardActions = {
  pause: () => void                       // the RUNNERS card's Pause, each In flight card's, the Tests job's (switches.ts runs it)
  stop: () => void                        // asks how first (switches.ts)
  start: () => void
  credit: () => void                      // the SETTINGS card's API credit switch (switches.ts: api-credit on|off)
  cloud: () => void                       // its cloud switch (switches.ts: cloud on|off)
  startTests: () => void                  // the Tests job card's Start, when it does not run (switches.ts: start-tests)
  toggle: (what: Toggle) => void          // Sessions' Log, each In flight card's Watch
  dismiss: (key: string) => void          // a notification's key, or '*' for all of them
  doneSeen: (lane: DoneLane) => void      // a lane's Done: Mark all seen
  clearError: (id: string) => void        // an error's id, or '*' for every finished one
  end: (s: RunnerSession) => void
  session: (s: Followed) => void          // a session followed in a window of its own (register.tsx openSession)
  sessions: () => void                    // Sessions' End on your sessions, Clean up and its › line (sessionsio.ts acts)
  scroll: (list: ListKey, dir: -1 | 1) => void
  rows: (list: ListKey, pick: string) => void    // a list card's dropdown: how many items it shows
  chart: (pick: Chart) => void            // the Usage card's dropdown: the week or the day
  day: (ms: number | null) => void        // a day picked on the week chart or by ‹ ›: its first hour in ms; none: back to the week
  gateMode: (mode: string) => void        // the gate row's dropdown: the pause line or the builds' budget (input.ts)
  suiteLog: (tag: string) => void         // a release's suite log, in its own pane
  setting: (lane: Lane, part: Part, value?: string) => void   // a runner's model or effort picked, workflows switched
}

export type BoardProps = { data: BoardData | null; width: number; view: BoardView; on: BoardActions; problem: string }
type Parts = BoardProps & { data: BoardData }

// A list card's: its scroll, and its dropdown's pick
const list = (key: ListKey, { view, on }: Parts) => ({ top: view.tops[key], selected: view.selected === key,
  onScroll: (dir: -1 | 1) => on.scroll(key, dir), pick: view.picks[key], onPick: (pick: string) => on.rows(key, pick) })

// The Usage card's: its chart's pick, and the day open or under the pointer
const usage = ({ view, on }: Parts) => ({ chart: view.chart, onChart: on.chart, onGateMode: on.gateMode,
  day: { day: view.day ?? null, hover: view.dayHover ?? null, onDay: on.day } })

const suiteLog = ({ data: d, on }: Parts) => () => d.tests_job && on.suiteLog(d.tests_job.tag)

// A lane in its place, `width` wide: its In flight card, its Watch under it when open, its queue
function placed(l: LaneDef, p: Parts, width: number) {
  const watch = l.watch?.toggle
  return lane({ lane: l, data: p.data, width, wide: width >= WIDE, watching: !!watch && p.view.toggles[watch], onWatch: () => watch && p.on.toggle(watch),
    onPause: p.on.pause, onSession: p.on.session, list: { ...list(l.queue.list, p), preview: p.view.previews?.[l.queue.list], hover: p.view.hovers?.[l.queue.list], asking: p.view.asks?.[l.queue.list] }, watchHere: true })
}

// A lane under its heading, its Done then its Parked last (none while empty); the Tests' heading has the tests job's Start, Pause and Log
function lanes(p: Parts) {
  const { data: d, width: cols, on } = p
  return GROUPS.flatMap((g) => {
    const buttons = g.lane === TESTS_LANE ? testsButtons(d, on.pause, on.startTests, suiteLog(p)) : []
    const done = (w: number) => Done({ lane: g.lane, data: d, width: w, ...list(g.lane.done.list, p), hover: p.view.hovers?.[g.lane.done.list], onSeen: () => on.doneSeen(g.lane.done.lane) })
    const parked = (w: number) => Parked({ lane: g.lane, data: d, width: w, ...list(g.lane.parked.list, p), hover: p.view.hovers?.[g.lane.parked.list] })
    const body = (w: number) => [...placed(g.lane, p, w), done(w), parked(w)].filter((x) => x != null)
    return [...(g === GROUPS[0] ? [<Line key="lanes-rule" width={cols} segs={[{ t: '── ' }, { t: 'QUEUES', b: true }, { t: ' ' + '─'.repeat(cols - 10) }]} />] : []),   // the one rule between the general cards and the lanes
      <LaneGroup key={g.key} title={g.title} status={headWords(g, d, p.view.updated)} buttons={buttons} width={cols} body={body} />]
  })
}

export function Board(p: BoardProps) {
  const { data: d, width: cols, view, on, problem } = p
  const top = [<Header data={d} width={cols} problem={problem} />,
    problem ? <Problem width={cols} problem={problem} /> : null]
  if (!d) return <Stack key="board">{top}</Stack>
  const parts = { ...p, data: d }
  const u = d.usage
  return (
    <Stack key="board">
      {top}
      <Runners data={d} width={cols} on={on} />
      <Banner data={d} width={cols} />
      <Stuck rows={d.stuck || []} width={cols} />
      <Notifications notes={view.notes} width={cols} onDismiss={on.dismiss} />
      <Errors rows={d.errors || []} counts={d.errors_counts} width={cols} onClear={on.clearError} />
      <Usage usage={u} width={cols} room={roomOf(d)} credit={{ on: !!d.api_credit, c: d.credit }} {...usage(parts)} />
      {u && calm(u) && shut('usage-calm') ? <CreditLine usage={u} credit={d.credit} on={!!d.api_credit} width={cols} /> : null}
      <Waiting data={d} width={cols} />
      <Sessions data={d} width={cols} wide={cols >= WIDE} onLog={() => on.toggle('log')} onEnd={on.end} onOpen={on.session} onPress={on.sessions} />
      {view.toggles.log ? <Log data={d} width={cols} /> : null}
      <Released data={d} width={cols} {...list('released', parts)} hover={p.view.hovers?.released} />
      {lanes(parts)}
    </Stack>
  )
}
