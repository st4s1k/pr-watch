// The tools' Done, under their Queue in the Dev tools fold (the maintainer, 2026-10-12: "I don't see what was delivered
// by the dev tool runner"): every item gone live since Mark all as seen was last pressed (2026-10-21: "can we have this
// not time erased, but a button"; never pressed: today's), newest first, each its time ("yesterday 23:50" for an earlier
// day), its title and its commit, on the one list card (ui/List.tsx). Mark all as seen, as on Notifications, while it is
// open and holds any. Nothing new: since when it was pressed ("Nothing new since 11:42."), or "Nothing done today."
import type { BoardData, ToolsDone as Item } from '../model.ts'
import { LISTS } from '../lists.ts'
import type { TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'

// Its title line while folded: "2 new · newest: <title> · 15:30"; none: "nothing new since 11:42"
export function doneStatus(all: Item[], seen = ''): TextSeg[] {
  const x = all[0]
  return x ? [{ t: all.length + ' new', c: 'success' }, { t: ' · newest: ' + x.title + ' · ' + x.time, d: true }]
    : [{ t: seen ? 'nothing new since ' + seen : 'nothing today', d: true }]
}

export function ToolsDone({ data: d, onSeen, ...card }: ListProps & PickProps & { data: BoardData; onSeen: () => void }) {
  const iw = inside(card.width)
  const all = LISTS.done.items(d)
  const seen = d.tools?.seen || ''
  const words = (range: string) => [all.length ? [all.length + ' new', range].filter(Boolean).join(' · ') : '']
  const row = (x: Item, _: number, k: number) =>
    <Line key={'dn' + k} width={iw} segs={[{ t: x.time + '  ', d: true }, { t: x.title }]} right={[{ t: x.sha, c: 'inactive' }]} />
  const buttons = all.length ? [{ key: 'dn-seen', label: 'Mark all as seen', onPress: onSeen, openOnly: true }] : []
  return <List list="done" title="Done" items={all} empty={seen ? 'Nothing new since ' + seen + '.' : 'Nothing done today.'} words={words}
    status={doneStatus(all, seen)} buttons={buttons} row={row} {...card} />
}
