// The board: every part in its place. Under its top line, the runners' session settings; under the banner, Stuck,
// Notifications and Errors across it. At WIDE columns and more, the left column: In flight, Queue under it, Bugs in
// flight, Bugs under it, each queue under its own In flight card (the maintainer, 2026-10-09: "can you put build
// queue under the build in flight and bug queue under bug in flight"), each queue as tall as what it shows (the
// maintainer, 2026-10-09, picks how many from its dropdown). Beside it the Tests job over Usage over Released, each
// column ending at its own height (no card stretches to the other's: the maintainer, "usage occupies so much empty
// space"); Released shows as many releases as reach the left column's bottom, never fewer than 3 (fit.ts; the
// maintainer, 2026-10-09: "there's also some extra space here ... below usage, above bugs queue"). Under them Watch
// across the full width (both open: side by side); then Waiting ("Waiting on the side") alone across the full width,
// then Sessions and the log, and at the very bottom the tools in one fold.
// Narrower, one column: In flight, Queue, Bugs in flight, Bugs (each Watch under its In flight card), then the Tests
// job, Usage, Released and Waiting. Every line fits its width (cut with …, never wrapped).
import type { BoardData, RunnerSession } from '../model.ts'
import type { ListKey, Picks, QueueKey } from '../lists.ts'
import type { Fold } from '../state.ts'
import type { Lane, Part } from '../settings.ts'
import type { Note } from '../toasts.ts'
import { releasedRows } from '../fit.ts'
import { asNode } from '../layout.ts'
import { Beside, Stack } from '../ui/layers.tsx'
import { Banner } from './Banner.tsx'
import { BugFlight } from './BugFlight.tsx'
import { Bugs } from './Bugs.tsx'
import { Errors } from './Errors.tsx'
import { Header, Problem } from './Header.tsx'
import { InFlight } from './InFlight.tsx'
import { Log } from './Log.tsx'
import { Notifications } from './Notifications.tsx'
import { Queue } from './Queue.tsx'
import { Released } from './Released.tsx'
import { SessionSettings } from './SessionSettings.tsx'
import { Sessions } from './Sessions.tsx'
import { Stuck } from './Stuck.tsx'
import { TestsJob } from './TestsJob.tsx'
import { ToolsFold } from './ToolsFold.tsx'
import { calm, GateLine, Usage, UsageLine } from './Usage.tsx'
import { Waiting } from './Waiting.tsx'
import { Watch } from './Watch.tsx'

export const WIDE = 110

// Which folds are open, each list's first row, the list a click selected, how many items each queue card shows, the
// notifications kept, Claude Code's own model list (/config's model row), for the runners' model dropdowns, and the
// version the board just updated to
export type BoardView = { folds: Record<Fold, boolean>; tops: Record<ListKey, number>; selected: ListKey | null; picks: Picks; notes: Note[]
  models: string[]; updated?: string }

// What the board's buttons do
export type BoardActions = {
  pause: () => void                       // the top line's Pause and each In flight card's (switches.ts runs it)
  stop: () => void                        // asks how first (switches.ts)
  start: () => void
  toggle: (fold: Fold) => void
  dismiss: (key: string) => void          // a notification's key, or '*' for all of them
  clearError: (id: string) => void        // an error's id, or '*' for every finished one
  end: (s: RunnerSession) => void
  scroll: (list: ListKey, dir: -1 | 1) => void
  rows: (list: QueueKey, pick: string) => void   // a queue card's dropdown: how many items it shows
  suiteLog: (tag: string) => void         // a release's suite log, in its own pane
  setting: (lane: Lane, part: Part, value?: string) => void   // a runner's model or effort picked, workflows switched
}

export type BoardProps = { data: BoardData | null; width: number; view: BoardView; on: BoardActions; problem: string }
type Parts = BoardProps & { data: BoardData }

const list = (key: ListKey, { view, on }: Parts) =>
  ({ top: view.tops[key], selected: view.selected === key, onScroll: (dir: -1 | 1) => on.scroll(key, dir) })

// A queue card's: its list's, and its dropdown's pick
const queue = (key: QueueKey, p: Parts) => ({ ...list(key, p), pick: p.view.picks[key], onPick: (pick: string) => p.on.rows(key, pick) })

const suiteLog = ({ data: d, on }: Parts) => () => d.tests_job && on.suiteLog(d.tests_job.tag)

// The Watch cards open: wide, across the full width, both side by side
function watchRow({ data: d, width: cols, view }: Parts) {
  const sessions = d.sessions?.runner || []
  const open = (['', 'bugs'] as const).filter((lane) => view.folds[lane ? 'watchBugs' : 'watch'])
  if (open.length < 2) return open.map((lane) => <Watch sessions={sessions} lane={lane} width={cols} />)
  const half = Math.floor((cols - 1) / 2)
  return [<Beside key="row-watch" gap={1}>
    <Watch sessions={sessions} lane="" width={half} />
    <Watch sessions={sessions} lane="bugs" width={cols - 1 - half} />
  </Beside>]
}

function wideRows(p: Parts) {
  const { data: d, width: cols, view, on } = p
  const left = Math.floor(((cols - 1) * 2) / 3)
  const right = cols - 1 - left
  const main = (
    <Stack key="main" width={left}>
      <InFlight data={d} width={left} wide watching={view.folds.watch} onWatch={() => on.toggle('watch')} onPause={on.pause} />
      <Queue data={d} width={left} {...queue('queue', p)} />
      <BugFlight data={d} width={left} watching={view.folds.watchBugs} onWatch={() => on.toggle('watchBugs')} onPause={on.pause} />
      <Bugs data={d} width={left} {...queue('bugs', p)} />
    </Stack>
  )
  const above = [<TestsJob job={d.tests_job} width={right} onLog={suiteLog(p)} />, <Usage usage={d.usage} width={right} />]
  return [
    <Beside key="row-top" gap={1}>
      {main}
      <Stack key="side" width={right}>
        {above}
        <Released data={d} width={right} rows={releasedRows(asNode(main), above.map(asNode))} {...list('released', p)} />
      </Stack>
    </Beside>,
    ...watchRow(p),
    <Waiting data={d} width={cols} />,
  ]
}

function narrowColumn(p: Parts) {
  const { data: d, width: cols, view, on } = p
  const u = d.usage
  return [
    <InFlight data={d} width={cols} wide={false} watching={view.folds.watch} onWatch={() => on.toggle('watch')} onPause={on.pause} />,
    ...(view.folds.watch ? [<Watch sessions={d.sessions?.runner || []} lane="" width={cols} />] : []),
    <Queue data={d} width={cols} {...queue('queue', p)} />,
    <BugFlight data={d} width={cols} watching={view.folds.watchBugs} onWatch={() => on.toggle('watchBugs')} onPause={on.pause} />,
    ...(view.folds.watchBugs ? [<Watch sessions={d.sessions?.runner || []} lane="bugs" width={cols} />] : []),
    <Bugs data={d} width={cols} {...queue('bugs', p)} />,
    <TestsJob job={d.tests_job} width={cols} onLog={suiteLog(p)} />,
    ...(u && calm(u) ? [<UsageLine usage={u} width={cols} />, <GateLine usage={u} width={cols} />] : [<Usage usage={u} width={cols} />]),
    <Released data={d} width={cols} {...list('released', p)} />,
    <Waiting data={d} width={cols} />,
  ]
}

export function Board(p: BoardProps) {
  const { data: d, width: cols, view, on, problem } = p
  const top = [<Header data={d} width={cols} problem={problem} on={on} />,
    problem ? <Problem width={cols} problem={problem} /> : null]
  if (!d) return <Stack key="board">{top}</Stack>
  const parts = { ...p, data: d }
  const wide = cols >= WIDE
  return (
    <Stack key="board">
      {top}
      <SessionSettings data={d} width={cols} models={view.models} onSet={on.setting} />
      <Banner data={d} width={cols} />
      <Stuck rows={d.stuck || []} width={cols} />
      <Notifications notes={view.notes} width={cols} open={view.folds.notify} onFold={() => on.toggle('notify')} onDismiss={on.dismiss} />
      <Errors rows={d.errors || []} counts={d.errors_counts} width={cols} open={view.folds.errors} onFold={() => on.toggle('errors')}
        onClear={on.clearError} />
      {wide ? wideRows(parts) : narrowColumn(parts)}
      <Sessions data={d} width={cols} wide={wide} open={view.folds.sessions} logOpen={view.folds.log}
        onShow={() => on.toggle('sessions')} onLog={() => on.toggle('log')} onEnd={on.end} />
      {view.folds.log ? <Log data={d} width={cols} /> : null}
      <ToolsFold data={d} width={cols} wide={wide} open={view.folds.tools} onFold={() => on.toggle('tools')} list={queue('tools', parts)}
        updated={view.updated} onPause={on.pause} />
    </Stack>
  )
}
