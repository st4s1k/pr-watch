// The board: every part in its place. Under its top line, the RUNNERS card (each runner's state, their session
// settings, Pause and Stop); under it the banner, then Stuck, Notifications and Errors across it. At WIDE columns and
// more, the left column: the runner's lane, then the bug runner's (lanes.ts), each its In flight card over its queue
// (the maintainer, 2026-10-09: "a main column with inflight, then queue below, then bugs in flight, then bugs queue"),
// each queue as tall as what it shows (picked from its dropdown). Beside it the Tests job over Usage over Released,
// each column ending at its own height (no card stretches to the other's: the maintainer, "usage occupies so much empty
// space"); Released shows as many releases as reach the left column's bottom, never fewer than 3, until one is picked
// from its dropdown (fit.ts; the maintainer, 2026-10-09: "there's also some extra space here ... below usage, above
// bugs queue"). Under them Watch across the full width (both open: side by side); then Waiting ("Waiting on the side")
// alone across the full width, then Sessions and the log, and at the very bottom the tools in one fold. Narrower, one
// column: the same two lanes (each Watch under its In flight card), then the Tests job, Usage, Released and Waiting.
// Every line fits its width (cut with …, never wrapped). A click on a card's title line folds the card to that line
// (folds.ts; the drawing's folds, ui/context.ts).
import type { Chart } from '../dayview.ts'
import type { BoardData, Followed, RunnerSession } from '../model.ts'
import type { ListKey, Picks, Previews } from '../lists.ts'
import type { Toggle } from '../state.ts'
import type { Lane, Part } from '../settings.ts'
import type { Note } from '../toasts.ts'
import { roomOf } from '../dayroom.ts'
import { releasedRows } from '../fit.ts'
import { asNode } from '../layout.ts'
import { Beside, Stack } from '../ui/layers.tsx'
import { MAIN_LANES, type LaneDef } from '../lanes.ts'
import { Banner } from './Banner.tsx'
import { Errors } from './Errors.tsx'
import { Header, Problem } from './Header.tsx'
import { lane } from './Lane.tsx'
import { Log } from './Log.tsx'
import { Notifications } from './Notifications.tsx'
import { Released } from './Released.tsx'
import { Runners } from './Runners.tsx'
import { Sessions } from './Sessions.tsx'
import { Stuck } from './Stuck.tsx'
import { TestsJob } from './TestsJob.tsx'
import { ToolsFold } from './ToolsFold.tsx'
import { calm, GateLine, Usage, UsageLine } from './Usage.tsx'
import { Waiting } from './Waiting.tsx'
import { Watch } from './Watch.tsx'

export const WIDE = 110

// What its buttons opened (the log, each Watch card), each list's first row, the list a click selected, how many items
// each list card shows, the Usage card's chart (the week or the day), the notifications kept, Claude Code's own model
// list (/config's model row), for the runners' model dropdowns, the version the board just updated to, and each queue's
// pause here and the item whose title is under the pointer
export type BoardView = { toggles: Record<Toggle, boolean>; tops: Record<ListKey, number>; selected: ListKey | null; picks: Picks; notes: Note[]
  chart: Chart; updated?: string; previews?: Previews; hovers?: Previews }

// What the board's buttons do
export type BoardActions = {
  pause: () => void                       // the RUNNERS card's Pause, each In flight card's, the Tests job's (switches.ts runs it)
  stop: () => void                        // asks how first (switches.ts)
  start: () => void
  startTests: () => void                  // the Tests job card's Start, when it does not run (switches.ts: start-tests)
  toggle: (what: Toggle) => void          // Sessions' Log, each In flight card's Watch
  dismiss: (key: string) => void          // a notification's key, or '*' for all of them
  doneSeen: () => void                    // the tools' Done: Mark all as seen
  clearError: (id: string) => void        // an error's id, or '*' for every finished one
  end: (s: RunnerSession) => void
  session: (s: Followed) => void          // a session followed in a window of its own (register.tsx openSession)
  sessions: () => void                    // Sessions' End on your sessions, Clean up and its › line (sessionsio.ts acts)
  scroll: (list: ListKey, dir: -1 | 1) => void
  rows: (list: ListKey, pick: string) => void    // a list card's dropdown: how many items it shows
  chart: (pick: Chart) => void            // the Usage card's dropdown: the week or the day
  gateMode: (mode: string) => void        // the gate row's dropdown: the pause line or the builds' budget (input.ts)
  suiteLog: (tag: string) => void         // a release's suite log, in its own pane
  setting: (lane: Lane, part: Part, value?: string) => void   // a runner's model or effort picked, workflows switched
}

export type BoardProps = { data: BoardData | null; width: number; view: BoardView; on: BoardActions; problem: string }
type Parts = BoardProps & { data: BoardData }

// A list card's: its scroll, and its dropdown's pick
const list = (key: ListKey, { view, on }: Parts) => ({ top: view.tops[key], selected: view.selected === key,
  onScroll: (dir: -1 | 1) => on.scroll(key, dir), pick: view.picks[key], onPick: (pick: string) => on.rows(key, pick) })

// The Usage card's: its chart's pick
const usage = ({ view, on }: Parts) => ({ chart: view.chart, onChart: on.chart, onGateMode: on.gateMode })

const suiteLog = ({ data: d, on }: Parts) => () => d.tests_job && on.suiteLog(d.tests_job.tag)

// A lane in its place, `width` wide: its In flight card, its Watch under it when narrow, its queue
function placed(l: LaneDef, p: Parts, width: number, wide: boolean) {
  const watch = l.watch?.toggle
  return lane({ lane: l, data: p.data, width, wide, watching: !!watch && p.view.toggles[watch], onWatch: () => watch && p.on.toggle(watch),
    onPause: p.on.pause, onSession: p.on.session, list: { ...list(l.queue.list, p), preview: p.view.previews?.[l.queue.list], hover: p.view.hovers?.[l.queue.list] }, watchHere: !wide })
}

// The Watch cards open: wide, across the full width, side by side (the last takes what the others leave)
function watchRow({ data: d, width: cols, view }: Parts) {
  const sessions = d.sessions?.runner || []
  const open = MAIN_LANES.flatMap((l) => (l.watch && view.toggles[l.watch.toggle] ? [l.watch.lane] : []))
  if (open.length < 2) return open.map((w) => <Watch sessions={sessions} lane={w} width={cols} />)
  const each = Math.floor((cols - (open.length - 1)) / open.length)
  return [<Beside key="row-watch" gap={1}>
    {open.map((w, i) => <Watch sessions={sessions} lane={w} width={i < open.length - 1 ? each : cols - (open.length - 1) * (each + 1)} />)}
  </Beside>]
}

function wideRows(p: Parts) {
  const { data: d, width: cols } = p
  const left = Math.floor(((cols - 1) * 2) / 3)
  const right = cols - 1 - left
  const main = <Stack key="main" width={left}>{MAIN_LANES.flatMap((l) => placed(l, p, left, true))}</Stack>
  const above = [<TestsJob data={d} width={right} onLog={suiteLog(p)} onPause={p.on.pause} onStart={p.on.startTests} />, <Usage usage={d.usage} width={right} room={roomOf(d)} {...usage(p)} />]
  return [
    <Beside key="row-top" gap={1}>
      {main}
      <Stack key="side" width={right}>
        {above}
        <Released data={d} width={right} fill={releasedRows(asNode(main), above.map(asNode))} {...list('released', p)} />
      </Stack>
    </Beside>,
    ...watchRow(p),
    <Waiting data={d} width={cols} />,
  ]
}

function narrowColumn(p: Parts) {
  const { data: d, width: cols } = p
  const u = d.usage
  return [
    ...MAIN_LANES.flatMap((l) => placed(l, p, cols, false)),
    <TestsJob data={d} width={cols} onLog={suiteLog(p)} onPause={p.on.pause} onStart={p.on.startTests} />,
    ...(u && calm(u) ? [<UsageLine usage={u} width={cols} />, <GateLine usage={u} width={cols} onGateMode={p.on.gateMode} />] : [<Usage usage={u} width={cols} room={roomOf(d)} {...usage(p)} />]),
    <Released data={d} width={cols} {...list('released', p)} />,
    <Waiting data={d} width={cols} />,
  ]
}

export function Board(p: BoardProps) {
  const { data: d, width: cols, view, on, problem } = p
  const top = [<Header data={d} width={cols} problem={problem} />,
    problem ? <Problem width={cols} problem={problem} /> : null]
  if (!d) return <Stack key="board">{top}</Stack>
  const parts = { ...p, data: d }
  const wide = cols >= WIDE
  return (
    <Stack key="board">
      {top}
      <Runners data={d} width={cols} on={on} />
      <Banner data={d} width={cols} />
      <Stuck rows={d.stuck || []} width={cols} />
      <Notifications notes={view.notes} width={cols} onDismiss={on.dismiss} />
      <Errors rows={d.errors || []} counts={d.errors_counts} width={cols} onClear={on.clearError} />
      {wide ? wideRows(parts) : narrowColumn(parts)}
      <Sessions data={d} width={cols} wide={wide} onLog={() => on.toggle('log')} onEnd={on.end} onOpen={on.session} onPress={on.sessions} />
      {view.toggles.log ? <Log data={d} width={cols} /> : null}
      <ToolsFold data={d} width={cols} updated={view.updated} lane={(l, width) => placed(l, parts, width, wide)} done={{ ...list('done', parts), onSeen: on.doneSeen }} />
    </Stack>
  )
}
