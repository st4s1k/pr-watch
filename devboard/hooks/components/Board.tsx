// The board: every part in its place. Under its top line, the runners' session settings; under the banner, Stuck, Notifications and Errors across it. At WIDE columns
// and more, In flight over the bug runner's In flight, beside the Tests job over Usage (both columns end level); then
// Queue, Bugs and Tools side by side, then Released beside Waiting on the side, then Tools in flight and Sessions;
// narrower, one column in the same order. Every line fits its width (cut with …, never wrapped).
import type { BoardData, RunnerSession } from '../model.ts'
import type { ListKey } from '../lists.ts'
import type { Fold } from '../state.ts'
import type { Lane, Part } from '../settings.ts'
import type { Note } from '../toasts.ts'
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
import { Tools } from './Tools.tsx'
import { ToolsFlight } from './ToolsFlight.tsx'
import { calm, GateLine, Usage, UsageLine } from './Usage.tsx'
import { Waiting } from './Waiting.tsx'

export const WIDE = 110

// Which folds are open, each list's first row, the list a click selected, the notifications kept
export type BoardView = { folds: Record<Fold, boolean>; tops: Record<ListKey, number>; selected: ListKey | null; notes: Note[] }

// What the board's buttons do
export type BoardActions = {
  close: () => void
  pause: () => void
  toggle: (fold: Fold) => void
  dismiss: (key: string) => void          // a notification's key, or '*' for all of them
  clearError: (id: string) => void        // an error's id, or '*' for every finished one
  end: (s: RunnerSession) => void
  scroll: (list: ListKey, dir: -1 | 1) => void
  suiteLog: (tag: string) => void         // a release's suite log, in its own pane
  setting: (lane: Lane, part: Part) => void   // a runner's session setting moved on
}

export type BoardProps = { data: BoardData | null; width: number; view: BoardView; on: BoardActions; problem: string }
type Parts = BoardProps & { data: BoardData }

const list = (key: ListKey, { view, on }: Parts) =>
  ({ top: view.tops[key], selected: view.selected === key, onScroll: (dir: -1 | 1) => on.scroll(key, dir) })

const suiteLog = ({ data: d, on }: Parts) => () => d.tests_job && on.suiteLog(d.tests_job.tag)

function wideRows(p: Parts) {
  const { data: d, width: cols, view, on } = p
  const left = Math.floor(((cols - 1) * 2) / 3)
  const right = cols - 1 - left
  const half = Math.floor((cols - 1) / 2)
  const third = Math.floor((cols - 2) / 3)
  return [
    <Beside key="row-top" gap={1}>
      <Stack key="main" width={left}>
        <InFlight data={d} width={left} wide watching={view.folds.watch} onWatch={() => on.toggle('watch')} />
        <BugFlight data={d} width={left} watching={view.folds.watchBugs} onWatch={() => on.toggle('watchBugs')} grow />
      </Stack>
      <Stack key="side" width={right}>
        <TestsJob job={d.tests_job} width={right} onLog={suiteLog(p)} />
        <Usage usage={d.usage} width={right} grow />
      </Stack>
    </Beside>,
    <Beside key="row-queues" gap={1}>
      <Queue data={d} width={third} {...list('queue', p)} />
      <Bugs data={d} width={third} {...list('bugs', p)} />
      <Tools data={d} width={cols - 2 - 2 * third} {...list('tools', p)} />
    </Beside>,
    <Beside key="row-lists" gap={1}>
      <Released data={d} width={half} {...list('released', p)} />
      <Waiting data={d} width={cols - 1 - half} />
    </Beside>,
  ]
}

function narrowColumn(p: Parts) {
  const { data: d, width: cols, view, on } = p
  const u = d.usage
  return [
    <InFlight data={d} width={cols} wide={false} watching={view.folds.watch} onWatch={() => on.toggle('watch')} />,
    <BugFlight data={d} width={cols} watching={view.folds.watchBugs} onWatch={() => on.toggle('watchBugs')} />,
    <TestsJob job={d.tests_job} width={cols} onLog={suiteLog(p)} />,
    ...(u && calm(u) ? [<UsageLine usage={u} width={cols} />, <GateLine usage={u} width={cols} />] : [<Usage usage={u} width={cols} />]),
    <Queue data={d} width={cols} {...list('queue', p)} />,
    <Bugs data={d} width={cols} {...list('bugs', p)} />,
    <Tools data={d} width={cols} {...list('tools', p)} />,
    <Released data={d} width={cols} {...list('released', p)} />,
    <Waiting data={d} width={cols} />,
  ]
}

export function Board(p: BoardProps) {
  const { data: d, width: cols, view, on, problem } = p
  const top = [<Header data={d} width={cols} problem={problem} onPause={on.pause} onClose={on.close} />,
    problem ? <Problem width={cols} problem={problem} /> : null]
  if (!d) return <Stack key="board">{top}</Stack>
  const parts = { ...p, data: d }
  const wide = cols >= WIDE
  return (
    <Stack key="board">
      {top}
      <SessionSettings data={d} width={cols} onSet={on.setting} />
      <Banner data={d} width={cols} />
      <Stuck rows={d.stuck || []} width={cols} />
      <Notifications notes={view.notes} width={cols} open={view.folds.notify} onFold={() => on.toggle('notify')} onDismiss={on.dismiss} />
      <Errors rows={d.errors || []} counts={d.errors_counts} width={cols} open={view.folds.errors} onFold={() => on.toggle('errors')}
        onClear={on.clearError} />
      {wide ? wideRows(parts) : narrowColumn(parts)}
      <ToolsFlight data={d} width={cols} />
      <Sessions data={d} width={cols} wide={wide} open={view.folds.sessions} logOpen={view.folds.log}
        onShow={() => on.toggle('sessions')} onLog={() => on.toggle('log')} onEnd={on.end} />
      {view.folds.log ? <Log data={d} width={cols} /> : null}
    </Stack>
  )
}
