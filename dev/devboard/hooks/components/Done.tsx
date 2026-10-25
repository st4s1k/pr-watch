// A lane's Done, under its Queue, in every lane (the maintainer, 2026-10-24: "every section with a queue should have in
// flight, queue, done (forever until mark all as seen)"): every item gone live since its Mark all seen was last pressed
// (never pressed: today's), newest first, each its day and time ("10-24 15:30"), its title and its commit, on the one
// list card (ui/List.tsx). Mark all seen on its title line, folded too. An empty Done is not drawn: the lane's heading
// says "0 done". The tools' items come from reader/toolsdone.ts, the app lanes' from reader/lanedone.ts.
import type { LaneDef } from '../lanes.ts'
import { LISTS } from '../lists.ts'
import type { BoardData, ToolsDone as Item } from '../model.ts'
import { width as textWidth } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import type { ParkedHitRow } from '../parkedhit.tsx'
import { hitLayer, openRow, titleLines } from './rowhover.tsx'

type DoneProps = ListProps & PickProps & { lane: LaneDef; data: BoardData; onSeen: () => void; hover?: string }

// How many are new, said since when: "4 since you last marked", never pressed "4 today"
export const doneWords = (n: number, seen: string) => n + (seen ? ' since you last marked' : ' today')

export function Done({ lane, data: d, onSeen, hover, ...card }: DoneProps) {
  const { list, lane: of } = lane.done
  const all = LISTS[list].items(d)
  if (!all.length) return null
  const iw = inside(card.width)
  const seen = (of === 'tools' ? d.tools?.seen : d.done_seen?.[of]) || ''
  const said = doneWords(all.length, seen)
  const short = LISTS[list].up.replace(/-up$/, '')        // its rows' keys: "dn0" for the tools', "qd0" for Features'
  const lead = (x: Item) => (x.day ?? x.time) + '  '
  const sonar = (x: Item) => (x.sonar ? 'Sonar: ' + x.sonar + '  ' : '')       // before its commit
  const lines = (x: Item) => titleLines(x.title, iw - textWidth(lead(x)) - textWidth(sonar(x)) - textWidth(x.sha) - 1, hover)
  const row = (x: Item, _: number, k: number) =>
    openRow(short + k, iw, [{ t: lead(x), d: true }], textWidth(lead(x)), lines(x), [{ t: sonar(x) + x.sha, c: 'inactive' }])
  const seenKey = of === 'tools' ? 'dn-seen' : list + '-seen'
  return <List list={list} title="Done" items={all} empty="" words={(range) => [[said, range].filter(Boolean).join(' · ')]}
    status={[{ t: said, c: 'success' }]} lead={[{ t: said, c: 'success' }]} buttons={[{ key: seenKey, label: 'Mark all seen', onPress: onSeen }]} row={row} {...card}
    hit={(shown) => hitLayer(list, shown.flatMap((x): ParkedHitRow[] => lines(x).map((_, m) => ({ title: x.title, ...(m ? { more: true as const } : {}) }))), hover)} />
}
