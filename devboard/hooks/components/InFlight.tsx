// In flight: the item the runner works on, its journey (build, check, push, release) as a bar with a "now" over it,
// each stage as a card (wide) or a line (narrow), what comes after it; Watch opens its session's steps under it.
// Nothing in flight: the last release. Its edge pulses green while the runner works (working.ts)
import type { BoardData } from '../model.ts'
import { journeyShape, nowAt } from '../journey.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { drawing } from '../ui/context.ts'
import { runnerEdge } from '../working.ts'
import { After, Journey, meta, StageCard, StageLine } from './Flight.tsx'
import { watchLines } from './Watch.tsx'

type InFlightProps = { data: BoardData; width: number; wide: boolean; watching: boolean; onWatch: () => void; grow?: boolean }

export function InFlight({ data: d, width, wide, watching, onWatch, grow }: InFlightProps) {
  const iw = inside(width)
  const f = d.flight
  const head = <Eyebrow key="f-h" width={iw} title="In flight" buttons={[{ key: 'watch', label: watching ? 'Hide' : 'Watch', onPress: onWatch }]} />
  const watch = watching ? watchLines(d.sessions?.runner || [], '', iw) : null
  if (!f) {
    const last = (d.releases || [])[0]
    return (
      <BoardCard key="flight" width={width} grow={grow} edge={runnerEdge(d)}>
        {head}
        <Line key="f-none" width={iw} segs={[{ t: 'Nothing builds or ships now.', c: 'inactive' }]} />
        {last ? <Line key="f-last" width={iw} segs={[{ t: 'Last release ', d: true }, { t: last.tag, b: true }, { t: ' · ' + last.when, d: true }]} /> : null}
        {watch}
      </BoardCard>
    )
  }
  const now = nowAt(journeyShape(f.stages, iw))
  const stageWidth = Math.floor((iw - 3) / 4)
  const { Box } = drawing().el
  return (
    <BoardCard key="flight" width={width} grow={grow} edge={runnerEdge(d)}>
      {head}
      <Line key="f-title" width={iw} segs={[{ t: f.item, b: true }]} />
      <Line key="f-meta" width={iw} segs={meta(f, d.usual_build)} />
      {now != null ? <Line key="f-now" width={iw} segs={[{ t: ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now', d: true }]} /> : <Gap key="f-gap" />}
      <Journey key="journey" stages={f.stages} width={iw} />
      {wide ? <Gap key="f-gap2" /> : null}
      {wide ? <Box key="stages" flexDirection="row" columnGap={1}>{f.stages.map((x) => <StageCard stage={x} width={stageWidth} />)}</Box>
        : f.stages.map((x) => <StageLine stage={x} width={iw} />)}
      <After key="next" next={f.next} width={iw} noun="build" />
      {watch}
    </BoardCard>
  )
}
