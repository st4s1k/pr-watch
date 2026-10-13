// A lane (lanes.ts): its In flight card over its queue, as wide as each other, the same for every lane; narrow, its
// Watch card between them when open. The In flight card draws any lane's definition: its title, its runner's state
// beside it, Pause (that runner only) and Watch (where the lane has one); what its runner says (why it stopped, how to
// start it); then its item: its title, its kind, commit and cost, a "now" over its journey bar with a blank line above
// and under (the maintainer, 2026-10-12: "lack of spacing around"), and its stages in the lane's order, as cards where
// wide (none stuck) and as lines where narrow or with a stage stuck (its words need a whole line), what comes after
// it; nothing in flight, what the lane says then; under either, what it says there (the tools': "Last done"). A stuck
// stage is amber, "unstuck at …" for an hour after (reader/hang.ts). Its edge is the lane's: pulsing green while that
// runner works (working.ts)
import type { BoardData, RunnerSession } from '../model.ts'
import { journeyShape, nowAt } from '../journey.ts'
import type { LaneDef, Said } from '../lanes.ts'
import { filled } from '../stages.ts'
import { fitBefore } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Gap, Line, type Press } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import type { ListProps, PickProps } from '../ui/List.tsx'
import { drawing } from '../ui/context.ts'
import { NOT_READ } from '../ui/segs.ts'
import { After, Journey, meta, OwnPause, pauseButton, sessionButton, StageCard, StageLine, Unstuck } from './Flight.tsx'
import { LaneQueue } from './QueueList.tsx'
import { Watch } from './Watch.tsx'

type FlightProps = { lane: LaneDef; data: BoardData; width: number; wide: boolean; watching: boolean; onWatch: () => void; onPause: () => void
  onSession: (s: RunnerSession) => void }

// The "now" word over the bar: its middle letter over now's column (journey.ts nowAt), never past the card's edge
export const nowWord = (now: number, iw: number) => ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now'

const lines = (said: Said[], short: string, iw: number) =>
  said.map((s) => <Line key={short + '-' + s.key} width={iw} segs={s.end ? fitBefore(s.segs, s.end, iw) : s.segs} />)

export function LaneFlight({ lane, data: d, width, wide, onWatch, onPause, onSession }: FlightProps) {
  const iw = inside(width)
  const k = lane.keys.short
  const s = lane.read(d)
  const buttons: Press[] = [pauseButton(d, lane.pause, onPause), ...sessionButton(d, lane.pause, onSession),
    ...(lane.watch ? [{ key: 'watch' + (lane.watch.lane ? '-' + lane.watch.lane : ''), label: 'Watch', onPress: onWatch }] : [])]
  const head = <Eyebrow key={k + '-h'} width={iw} title={lane.title} extra={s?.word} tone={s?.tone} buttons={s ? buttons : undefined}
    fold={lane.keys.card} />
  if (!s) return <BoardCard key={lane.keys.card} width={width} edge={lane.edge(d)} head={head}><Line key={k + '-none'} width={iw} segs={[NOT_READ]} /></BoardCard>
  const f = s.flight
  const stages = f ? filled(lane.stages, f.stages) : []
  const now = f ? nowAt(journeyShape(stages, iw)) : null
  const cards = wide && !stages.some((x) => x.stuck)
  const n = stages.length
  const stageWidth = Math.floor((iw - (n - 1)) / Math.max(1, n))
  const { Box } = drawing().el
  return (
    <BoardCard key={lane.keys.card} width={width} edge={lane.edge(d)} head={head}>
      <OwnPause key={k + '-paused'} d={d} lane={lane.pause} width={iw} />
      {lines(s.notes || [], k, iw)}
      {f ? [
        <Line key={k + '-title'} width={iw} segs={[{ t: f.item, b: true }]} />,
        <Line key={k + '-meta'} width={iw} segs={[...meta(f, d.usage, s.web), ...(s.status || [])]} />,
        <Gap key={k + '-gap'} />,
        ...(now != null ? [<Line key={k + '-now'} width={iw} segs={[{ t: nowWord(now, iw), d: true }]} />] : []),
        <Journey key={lane.keys.journey} stages={stages} width={iw} />,
        <Gap key={k + '-gap2'} />,
        ...(cards ? [<Box key={k + '-stages'} flexDirection="row" columnGap={1}>
          {stages.map((x) => <StageCard stage={x} width={stageWidth} lane={lane.keys.stage} />)}</Box>]
          : stages.map((x) => <StageLine stage={x} width={iw} lane={lane.keys.stage} />)),
        <After key={k + '-next'} next={f.next} width={iw} noun={lane.noun} />,
      ] : lines(s.idle || [], k, iw)}
      {lines(s.foot || [], k, iw)}
      <Unstuck key={k + '-unstuck'} words={s.unstuck} width={iw} />
    </BoardCard>
  )
}

// A lane's place on the board: its In flight card, its Watch card under it when open and `watchHere` (narrow), its
// queue; `list` is its queue's scroll and dropdown, and its pause here under the pointer
export type LaneProps = FlightProps & { list: Omit<ListProps, 'width'> & PickProps & { preview?: string }; watchHere: boolean }
export function lane({ list, watchHere, ...p }: LaneProps) {
  const w = p.lane.watch
  return [
    <LaneFlight {...p} />,
    ...(w && watchHere && p.watching ? [<Watch sessions={p.data.sessions?.runner || []} lane={w.lane} width={p.width} />] : []),
    <LaneQueue lane={p.lane} data={p.data} width={p.width} {...list} />,
  ]
}
