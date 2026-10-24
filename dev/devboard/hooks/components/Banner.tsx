// The runner's state, when it is no plain run: amber when you stopped everything (Stop), red when it stopped, amber
// when it is paused (by you, or by the health check: no network), stops after this item or the gate holds it; else
// nothing. Each runner's state is the NOW card's (Now.tsx), right above it
import { finished } from '../finished.ts'
import { roomAbout } from '../gate.ts'
import type { BoardData } from '../model.ts'
import { pad, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { chip, startWith } from '../ui/segs.ts'

type BannerProps = { data: BoardData; width: number }

function Stopped({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const s = d.runner.stopped || {}
  const say = (key: string, name: string, segs: Seg[]) => <Line key={key} width={iw} segs={[{ t: pad(name, 6), c: 'inactive' }, ...segs]} />
  return (
    <BoardCard key="banner" width={width} edge="error">
      <Line key="b1" width={iw} segs={[chip('✕', 'error'), { t: ' ' }, { t: 'The runner stopped' + (s.time ? ' at ' + s.time : '') + '.', b: true },
        { t: ' ' }, ...startWith('Start it again')]} />
      {s.why ? say('b-why', 'why', [{ t: s.why, b: true }]) : null}
      {s.item ? say('b-on', 'on', [{ t: s.item }]) : null}
      {s.said ? say('b-said', 'said', [{ t: s.said }]) : null}
      {d.watchdog.last ? <Line key="b-wd" width={iw} segs={[{ t: d.watchdog.last, c: 'inactive' }]} /> : null}
    </BoardCard>
  )
}

// Stopped by you (Stop, runner/ts/stop.ts): amber, never red. While it stops, how and what it waits for; once
// everything ended, what Start does and what was kept
function ByYou({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const s = d.stop!
  const how = s.how === 'now' ? 'now' : 'after the current items'
  return (
    <BoardCard key="banner" width={width} edge="warning">
      {s.ended ? [
        <Line key="b1" width={iw} segs={[chip('■', 'warning'), { t: ' ' }, { t: 'Stopped by you at ' + s.ended + '.', c: 'warning', b: true },
          { t: ' Press ', c: 'inactive' }, { t: 'Start' }, { t: ' to go on.', c: 'inactive' }]} />,
        <Line key="b-start" width={iw} segs={[{ t: 'Start builds the interrupted items again from scratch.', c: 'inactive' }]} />,
        <Line key="b-kept" width={iw} segs={[{ t: 'Kept: the queues, the inbox, the logs, the branches of interrupted builds.', c: 'inactive' }]} />,
      ] : [
        <Line key="b1" width={iw} segs={[chip('■', 'warning'), { t: ' ' }, { t: 'Stopping ' + how + ' (pressed at ' + s.since + ').', c: 'warning', b: true },
          ...(s.waits ? [{ t: ' Waits for ', c: 'inactive' as const }, { t: s.waits }, { t: '.', c: 'inactive' as const }] : [])]} />,
      ]}
    </BoardCard>
  )
}

// run-queue.sh ready: no Claude session starts; tests and git steps go on
function Paused({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const p = d.pause!
  const mine = p.by === 'you'
  return (
    <BoardCard key="banner" width={width} edge="warning">
      <Line key="b1" width={iw} segs={[chip('‖', 'warning'), { t: ' ' },
        { t: (mine ? 'Paused by you' : 'Paused: no network') + (p.since ? ' since ' + p.since : '') + '.', c: 'warning', b: true },
        ...(mine ? [{ t: ' No Claude session starts until ', c: 'inactive' as const }, { t: 'Resume' }, { t: '.', c: 'inactive' as const }]
          : [{ t: ' Goes on when the health check is green.', c: 'inactive' as const }])]} />
      {p.waiting_for?.length ? <Line key="b-waits" width={iw} segs={[{ t: 'Not answering: ' + p.waiting_for.join(', ') + '.' }]} /> : null}
      <Line key="b2" width={iw} segs={[{ t: 'Tests and git steps go on; a cut-off session goes on where it stopped.', c: 'inactive' }]} />
    </BoardCard>
  )
}

// Waiting for room at the usage gate, or stopping after this item: what holds it
function held(d: BoardData): TextSeg[] | null {
  const r = d.runner
  if (r.paused) {
    return [chip('◐', 'warning'), { t: ' ' }, { t: 'Builds wait for room', c: 'warning', b: true },
      { t: roomAbout(r.paused) + ' · looks again ' + r.paused.next_look, c: 'inactive' }]
  }
  if (r.stopping) {
    return [chip('‖', 'warning'), { t: ' ' }, { t: 'The runner stops after this item.', c: 'warning', b: true },
      { t: ' ' }, ...startWith('Then start it')]
  }
  return null
}

export function Banner({ data: d, width }: BannerProps) {
  if (d.stop) return <ByYou data={d} width={width} />
  if (!d.runner.running) return finished(d.runner.stopped) ? null : <Stopped data={d} width={width} />
  if (d.pause) return <Paused data={d} width={width} />
  const amber = held(d)
  if (!amber) return null
  return (
    <BoardCard key="banner" width={width} edge="warning">
      <Line key="b1" width={inside(width)} segs={amber} />
    </BoardCard>
  )
}
