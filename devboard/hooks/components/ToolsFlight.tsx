// Tools in flight: the tools item being built (state/tools-flight.json, which whoever builds writes at each stage with
// runner/tools-flight.py): its journey and its stages a line each: Build, Check (tests and the type check), Merge (into
// the live folder) and Live (the board after /reload-plugins, the runner after its next restart); Merge and Live wait
// for the maintainer; its edge pulses green while it is built or checked. Nothing in flight: one line
import type { BoardData } from '../model.ts'
import type { TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { kindSeg } from '../ui/segs.ts'
import { toolsEdge } from '../working.ts'
import { Journey, StageLine } from './Flight.tsx'

export function ToolsFlight({ data: d, width }: { data: BoardData; width: number }) {
  const f = d.tools?.flight
  if (!f) return <BoardLine key="tools-flight" width={width} segs={[{ t: 'TOOLS IN FLIGHT', d: true, b: true }, { t: '  nothing builds now', c: 'inactive' }]} />
  const iw = inside(width)
  const meta: TextSeg[] = [...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
    ...(f.branch ? [{ t: ' ' + f.branch + ' ', bg: 'subtle' as const }, { t: '   ' }] : []),
    ...(f.since ? [{ t: 'this stage since ' + f.since, c: 'inactive' as const }] : [])]
  return (
    <BoardCard key="tools-flight" width={width} edge={toolsEdge(d)}>
      <Eyebrow key="tf-h" width={iw} title="Tools in flight" extra="work.md, built by hand" />
      <Line key="tf-title" width={iw} segs={[{ t: f.item, b: true }]} />
      <Line key="tf-meta" width={iw} segs={meta} />
      <Journey key="journey-tools" stages={f.stages} width={iw} />
      {f.stages.map((x) => <StageLine stage={x} width={iw} lane="tools-" />)}
    </BoardCard>
  )
}
