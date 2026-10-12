// The tools' Done, under their Queue in the Dev tools fold (the maintainer, 2026-10-12: "I don't see what was delivered
// by the dev tool runner"): today's items gone live, newest first, each its time, its title and its commit. A list like
// Released (lists.ts): 4 at a time from `top`, it scrolls once selected, its ▲ ▼ when it holds more. Nothing today: it
// says so
import type { BoardData } from '../model.ts'
import { LISTS, page } from '../lists.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { scrollButtons, type ListProps } from './QueueList.tsx'

export function ToolsDone({ data: d, width, top, selected, onScroll }: ListProps & { data: BoardData }) {
  const iw = inside(width)
  const all = LISTS.done.items(d)
  const { shown, scrolls, range } = page(all, top, LISTS.done.rows)
  const extra = all.length ? [all.length + ' today', range].filter(Boolean).join(' · ') : ''
  return (
    <BoardCard key="done" width={width} selected={selected}>
      <Eyebrow key="dn-h" width={iw} title="Done" extra={extra} buttons={scrolls ? scrollButtons('done', onScroll) : []} />
      {shown.length ? shown.map((x, k) => <Line key={'dn' + k} width={iw} segs={[{ t: x.time + '  ', d: true }, { t: x.title }]}
        right={[{ t: x.sha, c: 'inactive' }]} />)
        : <Line key="dn0" width={iw} segs={[{ t: 'Nothing done today.', d: true }]} />}
    </BoardCard>
  )
}
