// A queue's hit layer (QueueList.tsx: Queue, Bugs, the tools' Queue), a Client region over its rows: as hit.tsx, a
// click posts { down: true, y } and each key { key } (input.ts selects the list, the keys move it); and its "pause here"
// (the maintainer, 2026-10-13: "when I hover over a number in the queue, a pause button appears and shows a preview of
// the line that splits the queue, and when I press it it places", "visible only on hover"): with the pointer on an
// item's number it posts { previewAt: <title> }, and the queue draws the line it would make as a row of its own right
// before that item (2026-10-14: "insert the preview as a new row in the queue, visually, so that it doesn't overlap
// with a real queue item"); the pointer on that row keeps it, elsewhere posts { previewAt: '' }. A click on the
// number or on that row posts { pauseAt: <title> }. The item a pause stands before already gets no row ("maybe don't
// show the preview for the line that already has been placed"); on that pause line's ‖ it posts its own title, and the
// line reads "✕ Remove pause" ("just change the shape of the pause icon inside the button to X and text Remove
// pause"): a click there posts { pauseAt: '' }. With the pointer on an item's title it posts { hoverAt: <title> } (the
// maintainer, 2026-10-19: "I want to see the full text on hover for an item in the queue"): the queue draws that row
// with its whole title, one row here per line it takes, and the pointer anywhere on them keeps it. That row ends with
// [ Park ] (the maintainer, 2026-10-24: "park on hover from queue"): a click on its last columns posts { parkAt: <title> }.
// The item being built (`building`) opens the same, but has no pause here and no [ Park ]: it has started.
// Draws nothing: the rows show through.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'
import { BOTH_CLICK, CLICK, NO, NOW_CLICK, YES } from './parkwords.ts'

// Each row shown, top down: an item (its number and title), the pause line, the pause here under the pointer (the
// title it stands before), or another line (none of them); `more`: a line after an item's first, its title drawn whole; `building`: the item the runner builds now
export type QueueRow = { item?: { n: number; title: string }; more?: true; pause?: true; preview?: string; building?: true
  next?: true; ask?: { yes: number; no: number } }   // next: asked for with Build now; ask: the question is on the row, [ Yes ] and [ No ] from those columns
// paused: the title its pause here is before; hover: the item drawn whole; skip: its rows scrolled above the window (scrolled.ts)
type Props = { rows: QueueRow[]; paused?: string; preview?: string; hover?: string; asking?: string; skip?: number }

export const NUMBERS = 4                               // " 3  ": the numbers column

export default function QueueHit(props: Partial<Props> | null, surface: ClientSurface<object>) {
  const { Box } = surface.elements
  const rows = props?.rows || []
  const at = (y: number) => rows[y + (props?.skip || 0)]
  // The title a pause here would stand before, with the pointer on row `y` at column `x`: the row's own, on the pause
  // here's row; the item's, on its number, unless a pause stands before it already; that pause's, on its ‖
  const wanted = (x: number, y: number) => {
    const row = at(y)
    if (row?.preview) return row.preview
    if (x >= NUMBERS || row?.more) return ''
    if (row?.pause) return props?.paused || ''
    return row?.item && !row.building && row.item.title !== props?.paused ? row.item.title : ''
  }
  // The item whose title is under the pointer: on its title, or anywhere on its lines after the first
  const hovered = (x: number, y: number) => {
    const row = at(y)
    return row?.item && (row.more || x >= NUMBERS) ? row.item.title : ''
  }
  const show = (title: string, hover: string) => {
    const moved = { ...((props?.preview ?? '') !== title ? { previewAt: title } : {}), ...((props?.hover ?? '') !== hover ? { hoverAt: hover } : {}) }
    if (Object.keys(moved).length) surface.post(moved)
  }
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      const row = at(e.y)
      const cols = surface.columns || 0
      if (row?.ask && row.item) {                                   // the question on the row: [ Yes ], [ No ], else nothing
        if (e.x >= row.ask.yes && e.x < row.ask.yes + YES.length) return surface.post({ nowYes: row.item.title })
        if (e.x >= row.ask.no && e.x < row.ask.no + NO.length) return surface.post({ nowNo: '' })
        return
      }
      const here = row?.item && !row.more && !row.building && row.item.title === props?.hover
      if (here && !row!.next && e.x >= cols - NOW_CLICK) return surface.post({ nowAt: row!.item!.title })
      if (here && e.x >= cols - (row!.next ? CLICK : BOTH_CLICK)) return surface.post({ parkAt: row!.item!.title })
      const title = wanted(e.x, e.y)
      if (title) return surface.post({ pauseAt: title === props?.paused ? '' : title })
      return surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show('', '')
    if (e.type === 'move' || e.type === 'enter') show(wanted(e.x, e.y), hovered(e.x, e.y))
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
