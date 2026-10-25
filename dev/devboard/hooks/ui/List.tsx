// The one card every list on the board is drawn by (lists.ts: Queue, Bugs, the tools' Queue, Released, the tools'
// Done; the maintainer, 2026-10-12: "why different style lists", "should inherit same parent"). It owns the card, the
// title line, the paging and the empty line; a list gives only its items, how a row draws, its words and its status.
// The title line: the title and its status ("▸ QUEUE  1 building · next: …"), the rows dropdown ("4 ▾": 4, 6, 8, 10, all; its list opens over the card:
// Dropdown.tsx), then the ▲ ▼, only when the list holds more than it shows (the maintainer, 2026-10-12: "the parent
// component should display arrows conditionally when there are more items in the list than shown"; agreed,
// 2026-10-09: "QUEUE  1 building · 29 waiting          4 ▾  [ ▲ ] [ ▼ ]"). It shows that many from `top`, no blank
// rows; once a click selects it, its border blue, the wheel and the keys move it by them, and so do its ▲ ▼. Open, its
// lead stays on the title line, and a dim line under it says where it stands ("1–4 of 6"), when it holds more than it shows;
// a list with no lead says its words there. A click on its title's words folds
// it to its title line (Card.tsx, folds.ts): its status and its dropdown stay, its ▲ ▼ go
import type { RenderElement } from 'claude-code'
import { CHOICES, LISTS, page, rowsFor, type ListKey } from '../lists.ts'
import { width as textWidth, type Seg } from '../text.ts'
import { inside, type CardButton } from './Card.tsx'
import { Dropdown } from './Dropdown.tsx'
import { ListCard } from './layers.tsx'
import { Line } from './Line.tsx'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
// A list card's dropdown: the pick, and what a new one does
export type PickProps = { pick: string; onPick: (pick: string) => void }
// What a list gives: its items; a row's lines (`at` its place in the list, `k` its place on the card); its title's
// words, the first that fits, given where it stands ("1–4 of 6", while it holds more); its empty line; the rows it
// shows while its pick is none of the choices (Released's first: lists.ts)
export type ListOf<T> = ListProps & PickProps & {
  list: ListKey; title: string; items: T[]; empty: string; row: (item: T, at: number, k: number) => RenderElement | RenderElement[]
  words?: (range: string) => string[]; fill?: number
  status?: Seg[]                        // its title line's words while it is folded: what it holds, the next item
  lead?: Seg[]                          // its title line's words while it is open: what it holds (then the line under it says only where it stands)
  buttons?: CardButton[]                // its own, before its ▲ ▼ (a lane's Done: Mark all seen)
  hit?: (shown: T[]) => RenderElement   // a hit layer of its own over the rows shown (a queue's: QueueList.tsx), else the card's
}

// ▲ ▼ only while the card is open: a folded card shows no rows to scroll
const scrollButtons = (list: ListKey, onScroll: ListProps['onScroll']): CardButton[] =>
  [{ key: LISTS[list].up, label: '▲', onPress: () => onScroll(-1), openOnly: true }, { key: LISTS[list].down, label: '▼', onPress: () => onScroll(1), openOnly: true }]

export function List<T>({ list, title, items, empty, row, words = () => [], status, lead, buttons = [], fill, hit, width, top, selected, onScroll, pick, onPick }: ListOf<T>) {
  const iw = inside(width)
  const rows = rowsFor(pick, items.length, fill)
  const { from, shown, scrolls, range } = page(items, top, rows)
  const select = <Dropdown key={'rows-' + list} options={CHOICES.map((value) => ({ value }))} value={pick} none={String(rows)} onPick={onPick} />
  const options = lead?.length ? [range].filter(Boolean) : words(range)      // the lead is on the title line: only where it stands is left
  const about = options.find((t) => textWidth(t) <= iw) ?? options.at(-1)     // the first that fits, open: under the title
  return (
    <ListCard key={list} width={width} selected={selected} title={title} status={status} openStatus={lead} dropdown={select}
      buttons={[...buttons, ...(scrolls ? scrollButtons(list, onScroll) : [])]} layer={hit && shown.length ? hit(shown) : undefined}
      about={about ? <Line key={list + '-about'} width={iw} segs={[{ t: about, d: true }]} /> : undefined}>
      {shown.length ? shown.flatMap((x, k) => row(x, from + k, k)) : <Line key={list + '-empty'} width={iw} segs={[{ t: empty, d: true }]} />}
    </ListCard>
  )
}
