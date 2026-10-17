// The tools' Done, under their Queue in the Dev tools fold (the maintainer, 2026-10-12: "I don't see what was delivered
// by the dev tool runner"): today's items gone live, newest first, each its time, its title and its commit, on the one
// list card (ui/List.tsx). Nothing today: it says so
import type { BoardData, ToolsDone as Item } from '../model.ts'
import { LISTS } from '../lists.ts'
import type { TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'

// Its title line while folded: "2 today · newest: <title> · 15:30"
export function doneStatus(all: Item[]): TextSeg[] {
  const x = all[0]
  return x ? [{ t: all.length + ' today', c: 'success' }, { t: ' · newest: ' + x.title + ' · ' + x.time, d: true }] : [{ t: 'nothing today', d: true }]
}

export function ToolsDone({ data: d, ...card }: ListProps & PickProps & { data: BoardData }) {
  const iw = inside(card.width)
  const all = LISTS.done.items(d)
  const words = (range: string) => [all.length ? [all.length + ' today', range].filter(Boolean).join(' · ') : '']
  const row = (x: Item, _: number, k: number) =>
    <Line key={'dn' + k} width={iw} segs={[{ t: x.time + '  ', d: true }, { t: x.title }]} right={[{ t: x.sha, c: 'inactive' }]} />
  return <List list="done" title="Done" items={all} empty="Nothing done today." words={words} status={doneStatus(all)} row={row} {...card} />
}
