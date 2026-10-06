// Released: what shipped, newest first, three at a time from `top` (a list like Next up: it scrolls once selected);
// the new ones since you last looked in green, each with what it cost
import type { BoardData } from '../model.ts'
import { clampTop, LISTS } from '../lists.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { units } from '../ui/segs.ts'
import { scrollButtons, type ListProps } from './QueueList.tsx'

export function Released({ data: d, width, top, selected, onScroll }: ListProps & { data: BoardData }) {
  const iw = inside(width)
  const rows = LISTS.released.rows
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const all = LISTS.released.items(d)
  const from = clampTop(top, all.length, rows)
  const shown = all.slice(from, from + rows)
  const scrolls = all.length > rows
  const extra = [fresh.size ? fresh.size + ' new since you last looked' : '',
    scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + all.length : ''].filter(Boolean).join(' · ')
  return (
    <BoardCard key="released" width={width} selected={selected}>
      <Eyebrow key="rel-h" width={iw} title="Released" extra={extra} buttons={scrolls ? scrollButtons('released', onScroll) : undefined} />
      {shown.length ? shown.flatMap((x, k) => {
        const i = from + k
        return [
          <Line key={'r' + k} width={iw} right={x.cost != null ? [{ t: units(x.cost), c: 'inactive' }] : undefined}
            segs={[{ t: i ? '○ ' : '● ', c: 'success' }, { t: x.tag, b: true, ...(fresh.has(x.tag) ? { c: 'success' as const } : {}) }, { t: '  ' + x.when, d: true }]} />,
          <Line key={'r' + k + 't'} width={iw} segs={[{ t: i === all.length - 1 ? '  ' : '│ ', d: true }, { t: x.titles.join('; ') }]} />,
        ]
      }) : <Line key="r0" width={iw} segs={[{ t: 'Nothing released yet.', d: true }]} />}
    </BoardCard>
  )
}
