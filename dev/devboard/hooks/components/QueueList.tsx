// A lane's queue (lanes.ts: Queue, Bugs, the tools' Queue) on the one list card (ui/List.tsx): its counts in its title
// ("1 building · 29 waiting"), its items as rows. The item its runner builds now is its first row: a spinner, its
// title in the running blue with a light along it, "building"; the rest are numbered from 1. An item built in parts
// ends with them, grey: "5 parts · 1 shipped" (the maintainer, 2026-10-08: "how am I supposed to know 1 queue item is 5
// builds?"). An item's title opens its spec on ⌘Click, when it has one.
// Each queue draws a dim line over the first item the 5-hour window will not reach, the items under it dim, and one
// over the first the week will not reach, the items under it fainter (forecast.ts); the line where builds pause is
// yellow, as the pause in Usage's chart (the maintainer, 2026-10-13: "make the line saying builds pause here in the
// queues also yellow, to have a visual association of meaning"), its items faded all the same; each line is a row of
// the list, so it scrolls with them. Your "pause here" (the maintainer, 2026-10-13) is a dim ‖ at each row's end, lit
// under the pointer: under it, the line it makes shows over that row first ("I need a visual feedback to be sure where
// the split off will be"); a click sets it (register.tsx pauseAt), and its yellow line stands right before that item,
// with × to take it away. Not on the item being built: it has started
import { faintAt, type Cut } from '../forecast.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { LaneDef } from '../lanes.ts'
import { fileLink } from '../links.ts'
import { LISTS, queueCuts, type QueueKey } from '../lists.ts'
import { cut, pad, padStart, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import { kindSeg, spinner } from '../ui/segs.ts'

// onPauseAt: your "pause here" before that item, or none ('')
export type OnPauseAt = (list: QueueKey, title: string) => void
type QueueListProps = ListProps & PickProps & { list: QueueKey; title: string; items: QueueItem[]; empty: string; lines?: Cut[]
  onPauseAt?: OnPauseAt }

// Whose list: what its pause line says stops
const RUNNER: Record<QueueKey, string> = { queue: 'the runner', bugs: 'the bug runner', tools: 'the tools runner' }

// "‖ ── <words> ─────" across <iw>, yellow as the usage pause line
const pauseWords = (words: string, iw: number) => cut('‖ ── ' + words + ' ' + '─'.repeat(Math.max(0, iw)), iw)
// A row of the list: an item (its place in the queue) or a line
type Entry = { item: QueueItem; at: number } | { line: Cut }

// "1 building · 29 waiting", "29 waiting", "1 building"; none: nothing (the empty line says so)
export function counts(items: QueueItem[]) {
  const building = items.filter((i) => i.building).length
  const waiting = items.length - building
  return [building ? building + ' building' : '', waiting ? waiting + ' waiting' : ''].filter(Boolean).join(' · ')
}

const BUILDING = 'building'

// "S · bug"; "" for an item with no tag (the runner builds it all the same)
const tagWords = (i: QueueItem) => (i.size && i.kind ? i.size + ' · ' + i.kind : '')

// "5 parts · 1 shipped", "5 parts" before the first ships; "" for an item not built in parts
export const partsNote = (i: QueueItem) =>
  i.parts ? i.parts.total + ' parts' + (i.parts.shipped ? ' · ' + i.parts.shipped + ' shipped' : '') : ''

// How an item under a line looks: dim under the window's, dim grey (fainter) under the week's
const FADE: Record<Cut['faint'], Partial<TextSeg>> = { window: { d: true }, week: { d: true, c: 'inactive' } }

function itemLine(list: QueueKey, i: QueueItem, k: number, n: number, iw: number, kindW: number, faint: Cut['faint'] | null,
  at: number, onPauseAt?: OnPauseAt) {
  const fade = faint ? FADE[faint] : null
  const kindSegment: TextSeg = i.building ? { t: pad(BUILDING, kindW), c: 'permission' }
    : fade ? { t: pad(tagWords(i), kindW), ...fade } : { ...kindSeg(i.size, i.kind), t: pad(tagWords(i), kindW) }
  const note = partsNote(i)
  const right: TextSeg[] = note ? [{ t: note + '  ', d: true }, kindSegment] : [kindSegment]
  const lead: Seg[] = i.building ? [{ t: ' ' }, spinner('spin-' + list), { t: '  ' }] : [{ t: padStart(String(n), 2) + '  ', d: true }]
  const bar = onPauseAt && !i.building ? 2 : 0                      // " ‖": the "pause here"
  const text = cut(i.title, Math.max(1, iw - kindW - 2 - 4 - bar - (note ? textWidth(note) + 2 : 0)))
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } }
    : { t: i.title, href: fileLink(i.spec), ...fade }
  if (!bar) return <Line key={list + k} width={iw} segs={[...lead, name]} right={right} />
  const scope = 'pa-' + list + '-' + at                                // the ‖ and the line it shows: one hover group
  const { Box } = drawing().el
  return (
    <Box key={list + k} flexDirection="column" width={iw}>
      <Line key={list + k + '-i'} width={iw} segs={[...lead, name]} right={right}
        buttons={[{ key: 'pause-at-' + list + '-' + at, label: '‖', plain: true, scope, onPress: () => onPauseAt!(list, i.title) }]} />
      <Box key={scope + '-p'} position="absolute" top={0} left={0} width={iw - 2} display="none" hover={{ display: 'flex', scope }}>
        <Line key={scope + '-w'} width={iw - 2} segs={[{ t: pauseWords('pause here: ' + RUNNER[list] + ' stops before ' + n + ' · ' + i.title, iw - 2), c: 'warning' }]} />
      </Box>
    </Box>
  )
}

// "── window resets 03:50 · ≈ 6 % left ─────", "── the week runs out here · resets Mon 08:00 ─────": dim, the card's width;
// "── builds pause here · go on ≈ Tue 09:00 ─────" yellow (the warning colour, as Usage's ┇); too narrow, it drops its
// last parts
function cutLine(list: QueueKey, line: Cut, k: number, iw: number, onPauseAt?: OnPauseAt) {
  if (line.pause) {
    return <Line key={list + k} width={iw} segs={[{ t: pauseWords(line.words + ': ' + RUNNER[list] + ' stops before this item', iw - 4), c: 'warning' }]}
      buttons={onPauseAt ? [{ key: 'pause-at-x-' + list, label: '×', onPress: () => onPauseAt(list, '') }] : []} />
  }
  const parts = line.words.split(' · ')
  while (parts.length > 1 && textWidth('── ' + parts.join(' · ') + ' ─') > iw) parts.pop()
  const text = '── ' + parts.join(' · ') + ' '
  const look: Partial<TextSeg> = line.gate ? { c: 'warning' } : { d: true }
  return <Line key={list + k} width={iw} segs={[{ t: cut(text + '─'.repeat(Math.max(0, iw - textWidth(text))), iw), ...look }]} />
}

function QueueList({ list, title, items, lines = [], onPauseAt, ...card }: QueueListProps) {
  const iw = inside(card.width)
  const entries: Entry[] = items.map((item, at) => ({ item, at }))
  for (const c of [...lines].reverse()) entries.splice(c.at, 0, { line: c })   // the later first: places stay right
  let n = 0
  const numbers = items.map((i) => (i.building ? 0 : ++n))           // the item being built is not numbered
  const kindW = Math.max(0, ...items.map((i) => textWidth(i.building ? BUILDING : tagWords(i))))   // all: no jump as it scrolls
  return <List list={list} title={title} items={entries} words={() => [counts(items)]} {...card}
    row={(e, _, k) => 'line' in e ? cutLine(list, e.line, k, iw, onPauseAt)
      : itemLine(list, e.item, k, numbers[e.at] || 0, iw, kindW, faintAt(lines, e.at), e.at, onPauseAt)} />
}

// A lane's queue: its list, its title, what it says when empty
export function LaneQueue({ lane, data, ...list }: ListProps & PickProps & { lane: LaneDef; data: BoardData; onPauseAt?: OnPauseAt }) {
  const q = lane.queue
  return <QueueList list={q.list} title={q.title} items={LISTS[q.list].items(data)} empty={q.empty}
    lines={queueCuts(data)[q.list]} {...list} />
}
