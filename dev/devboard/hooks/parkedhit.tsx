// A lane's Parked part's hit layer (components/Parked.tsx), a Client region over its rows, as queuehit.tsx is a queue's:
// a click posts { down: true, y } and each key { key } (input.ts selects the list, the keys move it); the pointer on a
// row posts { hoverAt: <title> } (the row then shows its [ Unpark ]), away { hoverAt: '' }; a click on a hovered row's
// last columns, when its text is kept, posts { unparkAt: <title> }. Draws nothing: the rows show through.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'
import { CLICK } from './parkwords.ts'

// Each row shown, top down: its title, and whether it can be put back
export type ParkedHitRow = { title: string; unpark?: true }
type Props = { rows: ParkedHitRow[]; hover?: string }

export default function ParkedHit(props: Partial<Props> | null, surface: ClientSurface<object>) {
  const { Box } = surface.elements
  const rows = props?.rows || []
  const show = (title: string) => {
    if ((props?.hover ?? '') !== title) surface.post({ hoverAt: title })
  }
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      const row = rows[e.y]
      if (row?.unpark && row.title === props?.hover && e.x >= (surface.columns || 0) - CLICK) return surface.post({ unparkAt: row.title })
      return surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show('')
    if (e.type === 'move' || e.type === 'enter') show(rows[e.y]?.title ?? '')
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
