// In flight: the item the runner works on, its journey (build, check, push, release) as a bar with a "now" over it,
// each stage as a card (wide) or a line (narrow, or with a stage stuck), what comes after it; Watch opens its
// session's own card; Pause pauses this runner only (Flight.tsx's pauseButton). Nothing in flight: the last release. A
// stuck stage is amber, "unstuck at …" for an hour after (reader/hang.ts). Its edge pulses green while the runner
// works, amber while a stage is stuck (working.ts)
import type { BoardData } from '../model.ts'
import { journeyShape, nowAt } from '../journey.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { drawing } from '../ui/context.ts'
import { runnerEdge } from '../working.ts'
import { After, Journey, meta, OwnPause, pauseButton, StageCard, StageLine, Unstuck } from './Flight.tsx'

type InFlightProps = { data: BoardData; width: number; wide: boolean; watching: boolean; onWatch: () => void; onPause: () => void }

export function InFlight({ data: d, width, wide, watching, onWatch, onPause }: InFlightProps) {
  const iw = inside(width)
  const f = d.flight
  const head = [<Eyebrow key="f-h" width={iw} title="In flight"
    buttons={[pauseButton(d, 'queue', onPause), { key: 'watch', label: watching ? 'Hide' : 'Watch', onPress: onWatch }]} />,
  <OwnPause key="f-paused" d={d} lane="queue" width={iw} />]
  if (!f) {
    const last = (d.releases || [])[0]
    return (
      <BoardCard key="flight" width={width} edge={runnerEdge(d)}>
        {head}
        <Line key="f-none" width={iw} segs={[{ t: 'Nothing builds or ships now.', c: 'inactive' }]} />
        {last ? <Line key="f-last" width={iw} segs={[{ t: 'Last release ', d: true }, { t: last.tag, b: true }, { t: ' · ' + last.when, d: true }]} /> : null}
        <Unstuck key="f-unstuck" words={d.runner.unstuck} width={iw} />
      </BoardCard>
    )
  }
  const now = nowAt(journeyShape(f.stages, iw))
  const cards = wide && !f.stages.some((x) => x.stuck)   // a stuck stage's words need a whole line
  const stageWidth = Math.floor((iw - 3) / 4)
  const { Box } = drawing().el
  return (
    <BoardCard key="flight" width={width} edge={runnerEdge(d)}>
      {head}
      <Line key="f-title" width={iw} segs={[{ t: f.item, b: true }]} />
      <Line key="f-meta" width={iw} segs={meta(f, d.usual_build)} />
      {now != null ? <Line key="f-now" width={iw} segs={[{ t: ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now', d: true }]} /> : <Gap key="f-gap" />}
      <Journey key="journey" stages={f.stages} width={iw} />
      {cards ? <Gap key="f-gap2" /> : null}
      {cards ? <Box key="stages" flexDirection="row" columnGap={1}>{f.stages.map((x) => <StageCard stage={x} width={stageWidth} />)}</Box>
        : f.stages.map((x) => <StageLine stage={x} width={iw} />)}
      <After key="next" next={f.next} width={iw} noun="build" />
      <Unstuck key="f-unstuck" words={d.runner.unstuck} width={iw} />
    </BoardCard>
  )
}
