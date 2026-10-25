// The shared hit layer of the cut lines (components/rowhover.tsx), a Client region over a card's rows, as queuehit.tsx is a
// queue's: a lane's Done and Parked part, Released, and every plain card with a cut line (layers.tsx). A click posts
// { down: true, y } and each key { key } (input.ts selects the list, the keys move it); the pointer on a row posts
// { hoverAt: <title> } (the row then shows its whole text, a Parked one its [ Unpark ]), away { hoverAt: '' }; a click
// on a hovered row's last columns, when its text is kept, posts { unparkAt: <title> }. `skip`: the rows of the card
// scrolled above the window (scrolled.ts). Draws nothing: the rows show through.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'
import { CLICK } from './parkwords.ts'

// Each row shown, top down: its title, and whether it can be put back
export type HitRow = { title: string; unpark?: true; more?: true }   // `more`: a line after the first of an open title
type Props = { rows: HitRow[]; hover?: string; skip?: number }

export default function RowHit(props: Partial<Props> | null, surface: ClientSurface<object>) {
  const { Box } = surface.elements
  const rows = props?.rows || []
  const at = (y: number) => rows[y + (props?.skip || 0)]
  const show = (title: string) => {
    if ((props?.hover ?? '') !== title) surface.post({ hoverAt: title })
  }
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      const row = at(e.y)
      if (row?.unpark && !row.more && row.title === props?.hover && e.x >= (surface.columns || 0) - CLICK) return surface.post({ unparkAt: row.title })
      return surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show('')
    if (e.type === 'move' || e.type === 'enter') show(at(e.y)?.title ?? '')
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
