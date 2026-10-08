// The bug runner's In flight (tmux pr-watch-bugs): its state in words, then its item as In flight shows one, a stage
// a line; Watch opens its session's own card; Pause pauses the bug runner only. Its edge pulses green while the bug
// runner works (working.ts)
import type { BoardData, Tone } from '../model.ts'
import { pad, type Seg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { NOT_READ, startWith } from '../ui/segs.ts'
import { After, Journey, meta, OwnPause, pauseButton, StageLine, Unstuck } from './Flight.tsx'
import { bugEdge } from '../working.ts'

const BUG_STATE: Record<string, [string, Tone?]> = {
  building: ['building'], shipping: ['shipping'], running: ['running'], waiting: ['waiting for a bug'],
  paused: ['paused by the usage gate', 'warning'], stopping: ['stops after this bug', 'warning'],
  stopped: ['stopped', 'error'], off: ['not running', 'warning'], restarting: ['restarts after this bug'],
}
// The bug runner's state in words, and its tone where it is not a calm one
export const bugState = (state: string) => {
  const [word, tone] = BUG_STATE[state] || [state]
  return { word, tone }
}

type BugFlightProps = { data: BoardData; width: number; watching: boolean; onWatch: () => void; onPause: () => void }

export function BugFlight({ data: d, width, watching, onWatch, onPause }: BugFlightProps) {
  const iw = inside(width)
  const b = d.bugs
  const title = (extra: Seg[], buttons = true) => <Line key="bf-h" width={iw} segs={[{ t: 'BUGS IN FLIGHT', d: true, b: true }, ...extra]}
    buttons={buttons ? [pauseButton(d, 'bugs', onPause), { key: 'watch-bugs', label: watching ? 'Hide' : 'Watch', onPress: onWatch }]
      : undefined} />
  if (!b) {
    return (
      <BoardCard key="bug-flight" width={width}>
        {title([], false)}
        <Line key="bf-none" width={iw} segs={[NOT_READ]} />
      </BoardCard>
    )
  }
  const r = b.runner
  const { word, tone } = bugState(r.state)
  const s = r.stopped || {}
  const say = (key: string, name: string, segs: Seg[]) => <Line key={key} width={iw} segs={[{ t: pad(name, 6), c: 'inactive' }, ...segs]} />
  const stopped = r.state === 'stopped'
  const f = b.flight
  return (
    <BoardCard key="bug-flight" width={width} edge={bugEdge(d)}>
      {title([{ t: '  ' + word + (stopped && s.time ? ' at ' + s.time : ''), c: tone || 'inactive' }])}
      <OwnPause key="bf-paused" d={d} lane="bugs" width={iw} />
      {stopped && s.why ? say('bf-why', 'why', [{ t: s.why, c: 'error' }]) : null}
      {stopped && s.item ? say('bf-on', 'on', [{ t: s.item }]) : null}
      {stopped && s.said ? say('bf-said', 'said', [{ t: s.said, d: true }]) : null}
      {stopped || r.state === 'off'
        ? <Line key="bf-start" width={iw} segs={startWith(stopped ? 'Start it again' : 'Start it')} /> : null}
      {r.state === 'paused' && r.paused ? <Line key="bf-pause" width={iw} segs={[{ t: 'Looks again ' + r.paused.next_look + '.', c: 'inactive' }]} /> : null}
      {f ? [
        <Line key="bf-title" width={iw} segs={[{ t: f.item, b: true }]} />,
        <Line key="bf-meta" width={iw} segs={meta(f, b.usual_build)} />,
        <Journey key="journey-bugs" stages={f.stages} width={iw} />,
        ...f.stages.map((x) => <StageLine stage={x} width={iw} lane="bug-" />),
        <After key="bf-next" next={f.next} width={iw} noun="bug" />,
      ] : r.state === 'waiting' ? <Line key="bf-wait" width={iw} segs={[{ t: 'No bug queued. It looks at main every 5 min.', d: true }]} />
        : stopped || r.state === 'off' || (r.state === 'paused' && r.paused) ? null
          : <Line key="bf-none" width={iw} segs={[{ t: 'Nothing builds or ships now.', c: 'inactive' }]} />}
      <Unstuck key="bf-unstuck" words={r.unstuck} width={iw} />
    </BoardCard>
  )
}
