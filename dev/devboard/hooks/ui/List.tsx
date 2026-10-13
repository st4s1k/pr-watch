// The one card every list on the board is drawn by (lists.ts: Queue, Bugs, the tools' Queue, Released, the tools'
// Done; the maintainer, 2026-10-12: "why different style lists", "should inherit same parent"). It owns the card, the
// title line, the paging and the empty line; a list gives only its items, how a row draws and its words. The title
// line: the title and its words, the rows dropdown ("4 ▾": 4, 6, 8, 10, all; its list opens over the card:
// Dropdown.tsx), then the ▲ ▼, only when the list holds more than it shows (the maintainer, 2026-10-12: "the parent
// component should display arrows conditionally when there are more items in the list than shown"; agreed,
// 2026-10-09: "QUEUE  1 building · 29 waiting          4 ▾  [ ▲ ] [ ▼ ]"). It shows that many from `top`, no blank
// rows; once a click selects it, its border blue, the wheel and the keys move it by them, and so do its ▲ ▼. A click on
// its title's words folds it to its title line (folds.ts): its words and its dropdown stay, its ▲ ▼ go
import type { RenderElement } from 'claude-code'
import { asNode, natural } from '../layout.ts'
import { CHOICES, LISTS, page, rowsFor, type ListKey } from '../lists.ts'
import { buttonsWidth, width as textWidth } from '../text.ts'
import { Eyebrow, inside, MARK_WIDTH, shut } from './Card.tsx'
import { drawing } from './context.ts'
import { Dropdown } from './Dropdown.tsx'
import { HitLayer, ListCard } from './layers.tsx'
import { Line, type Press } from './Line.tsx'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
// A list card's dropdown: the pick, and what a new one does
export type PickProps = { pick: string; onPick: (pick: string) => void }
// What a list gives: its items; a row's lines (`at` its place in the list, `k` its place on the card); its title's
// words, the first that fits, given where it stands ("1–4 of 6", while it holds more); its empty line; the rows it
// shows while its pick is none of the choices (Released's first: lists.ts)
export type ListOf<T> = ListProps & PickProps & {
  list: ListKey; title: string; items: T[]; empty: string; row: (item: T, at: number, k: number) => RenderElement | RenderElement[]
  words?: (range: string) => string[]; fill?: number
  hit?: (shown: T[]) => RenderElement   // a hit layer of its own over the rows shown (a queue's: QueueList.tsx), else the card's
}

const scrollButtons = (list: ListKey, onScroll: ListProps['onScroll']): Press[] =>
  [{ key: LISTS[list].up, label: '▲', onPress: () => onScroll(-1) }, { key: LISTS[list].down, label: '▼', onPress: () => onScroll(1) }]

// Its title line: the words (a hit layer over them: a click folds the card, folds.ts), the dropdown, two spaces, the ▲ ▼
function head(list: ListKey, title: string, words: string[], iw: number, select: RenderElement, buttons: Press[]) {
  const { Box, Button } = drawing().el
  const room = iw - natural(asNode(select)) - 1 - (buttons.length ? 1 + buttonsWidth(buttons.map((b) => b.label)) : 0)
  const extra = words.find((t) => MARK_WIDTH + textWidth(title + '  ' + t) <= room) ?? words.at(-1)
  return (
    <Box key={list + '-head'} flexDirection="row" columnGap={1}>
      <Box key={list + '-words'} flexDirection="column" width={room}>
        <Eyebrow key={list + '-h'} width={room} title={title} extra={extra} fold={list} />
        <HitLayer key={list + '-title'} />
      </Box>
      {select}
      {buttons.length ? <Box key={list + '-gap'} width={0} /> : null}
      {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
    </Box>
  )
}

export function List<T>({ list, title, items, empty, row, words = () => [], fill, hit, width, top, selected, onScroll, pick, onPick }: ListOf<T>) {
  const iw = inside(width)
  const rows = rowsFor(pick, items.length, fill)
  const { from, shown, scrolls, range } = page(items, top, rows)
  const select = <Dropdown key={'rows-' + list} options={CHOICES.map((value) => ({ value }))} value={pick} none={String(rows)} onPick={onPick} />
  return (
    <ListCard key={list} width={width} selected={selected} layer={hit && shown.length ? hit(shown) : undefined}
      head={head(list, title, words(range), iw, select, scrolls && !shut(list) ? scrollButtons(list, onScroll) : [])}>
      {shown.length ? shown.flatMap((x, k) => row(x, from + k, k)) : <Line key={list + '-empty'} width={iw} segs={[{ t: empty, d: true }]} />}
    </ListCard>
  )
}
