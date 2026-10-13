// A hit layer: a Client region a card that scrolls lays over itself (components/Card.tsx), as devboard's do. Plain boxes
// and text hear no click, a Client does. It draws nothing (what is under it shows through) and posts { down: true, y }
// when the pointer goes down on it, y the row from the layer's top, and { key } for each key while it has the keyboard
// (a click gives it that; Escape hands it back). scroll.ts knows the card by the layer's key. Draws only.
import type { ClientSurface } from 'claude-code'

export default function Hit(_props: unknown, surface: ClientSurface<{ ready: true }>) {
  const { Box } = surface.elements
  if (surface.state === undefined) {
    surface.setState({ ready: true })
    surface.onPointer((e) => {
      if (e.type === 'down' && (!e.button || e.button === 'left')) surface.post({ down: true, y: e.y })
    })
    surface.onKey((k) => surface.post({ key: k.key }))
  }
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
