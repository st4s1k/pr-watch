// A queue's hit layer (QueueList.tsx: Queue, Bugs, the tools' Queue), a Client region over its rows: as hit.tsx, a
// click posts { down: true, y } and each key { key } (input.ts selects the list, the keys move it); and its "pause here"
// (the maintainer, 2026-10-13: "when I hover over a number in the queue, a pause button appears and shows a preview of
// the line that splits the queue, and when I press it it places", "the same style as paused when you pause the in
// flight", "visible only on hover"): with the pointer on an item's number, the number turns into the amber ‖ of a
// Pause and the row shows the line it would make, "── pause here: the runner stops before 3 · <title> ──"; a click
// there posts { pauseAt: <title> }, or { pauseAt: '' } when that item holds it already; a click on a pause line's ‖ or
// × posts { pauseAt: '' }. Nothing drawn otherwise: the rows show through. Draws only.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'

// Each row shown, top down: an item (its number and title), the pause line, or another line (neither)
export type QueueRow = { item?: { n: number; title: string }; pause?: true }
type Props = { rows: QueueRow[]; runner: string; paused?: string }   // paused: the title its pause here is before
type State = { at: number | null }                     // the row whose number the pointer is on

export const NUMBERS = 4                               // " 3  ": the numbers column
export const CROSS = 3                                 // the pause line's " ×" at its end
const ROOM = 3                                         // " ‖ ": the Pause's chip

// "── pause here: the runner stops before 3 · <title> ─────", <w> columns, cut with … when longer
export function previewWords(runner: string, n: number, title: string, w: number) {
  const words = '── pause here: ' + runner + ' stops before ' + n + ' · ' + title + ' '
  const line = words + '─'.repeat(Math.max(0, w - [...words].length))
  return [...line].length > w ? [...line].slice(0, Math.max(0, w - 1)).join('') + '…' : line
}

export default function QueueHit(props: Partial<Props> | null, surface: ClientSurface<State>) {
  const { Box, Text } = surface.elements
  const rows = props?.rows || []
  const runner = props?.runner || 'the runner'
  if (surface.state === undefined) surface.setState({ at: null })
  const at = surface.state?.at ?? null
  const show = (next: number | null) => {
    if ((surface.state?.at ?? null) !== next) surface.setState({ at: next })
  }
  surface.onPointer((e: ClientPointerEvent) => {
    const row = rows[e.y]
    const onNumber = e.x < NUMBERS && !!row?.item
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      if (onNumber) return surface.post({ pauseAt: row!.item!.title === props?.paused ? '' : row!.item!.title })
      if (row?.pause && (e.x < NUMBERS || e.x >= (surface.columns || 1) - CROSS)) return surface.post({ pauseAt: '' })
      return surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show(null)
    if (e.type === 'move' || e.type === 'enter') show(onNumber ? e.y : null)
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  const w = surface.columns || 1
  const item = at !== null ? rows[at]?.item : undefined
  if (!item) return <Box width={w} height={surface.rows || 1} />
  return (
    <Box flexDirection="column" width={w} height={surface.rows || 1}>
      {at ? <Box height={at} /> : null}
      <Box flexDirection="row">
        <Text backgroundColor="warning" color="inverseText" bold> ‖ </Text>
        <Text color="warning">{' ' + previewWords(runner, item.n, item.title, w - ROOM - 1)}</Text>
      </Box>
    </Box>
  )
}
