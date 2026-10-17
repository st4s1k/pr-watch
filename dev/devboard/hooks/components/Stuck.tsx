// Stuck: what waits on nobody, each with its age, red rows first; one green line when nothing does
import type { StuckRow } from '../model.ts'
import { span, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'

const age = (x: StuckRow) => (x.since || x.minutes != null
  ? [{ t: (x.since ? 'since ' + x.since : '') + (x.minutes != null ? ' · ' + span(x.minutes) : ''), c: 'inactive' as const }] : undefined)

// Its title line while folded: how many, then the first (the red ones come first)
export function stuckStatus(rows: StuckRow[]): TextSeg[] {
  const first = rows[0]
  return [{ t: rows.length + (rows.length === 1 ? ' thing waits on nobody' : ' things wait on nobody'), d: true },
    ...(first ? [{ t: ' · ' + first.what, c: first.tone }] : [])]
}

export function Stuck({ rows, width }: { rows: StuckRow[]; width: number }) {
  if (!rows.length) return <BoardLine key="stuck" width={width} segs={[{ t: '✓ ', c: 'success', b: true }, { t: 'nothing stuck', c: 'success' }]} />
  const iw = inside(width)
  return (
    <BoardCard key="stuck" width={width} edge={rows.some((x) => x.tone === 'error') ? 'error' : 'warning'}
      title="Stuck" status={stuckStatus(rows)}>
      {rows.map((x, i) => <Line key={'stuck' + i} width={iw} right={age(x)}
        segs={[{ t: '● ', c: x.tone }, { t: x.what, ...(x.tone === 'error' ? { c: 'error' as const } : {}) }]} />)}
    </BoardCard>
  )
}
