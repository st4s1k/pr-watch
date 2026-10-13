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
// pause"): a click there posts { pauseAt: '' }. Draws nothing: the rows show through.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'

// Each row shown, top down: an item (its number and title), the pause line, the pause here under the pointer (the
// title it stands before), or another line (none of them)
export type QueueRow = { item?: { n: number; title: string }; pause?: true; preview?: string }
type Props = { rows: QueueRow[]; paused?: string; preview?: string }   // paused: the title its pause here is before

export const NUMBERS = 4                               // " 3  ": the numbers column

export default function QueueHit(props: Partial<Props> | null, surface: ClientSurface<object>) {
  const { Box } = surface.elements
  const rows = props?.rows || []
  // The title a pause here would stand before, with the pointer on row `y` at column `x`: the row's own, on the pause
  // here's row; the item's, on its number, unless a pause stands before it already; that pause's, on its ‖
  const wanted = (x: number, y: number) => {
    const row = rows[y]
    if (row?.preview) return row.preview
    if (x >= NUMBERS) return ''
    if (row?.pause) return props?.paused || ''
    return row?.item && row.item.title !== props?.paused ? row.item.title : ''
  }
  const show = (title: string) => {
    if ((props?.preview ?? '') !== title) surface.post({ previewAt: title })
  }
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      const title = wanted(e.x, e.y)
      if (title) return surface.post({ pauseAt: title === props?.paused ? '' : title })
      return surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show('')
    if (e.type === 'move' || e.type === 'enter') show(wanted(e.x, e.y))
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
