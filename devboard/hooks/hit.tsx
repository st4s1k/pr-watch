// A hit layer: a Client region the board lays over each card and each line, and under each column and row of it
// (ui/layers.tsx; a queue's card has one over its rows and its title's words, and one under all of it). Plain boxes and text hear no click, a Client does. It draws nothing (what is under it shows
// through) and posts { down: true } when the pointer goes down on it, and { key } for each key while it has the
// keyboard (a click gives it that; Escape hands it back). input.ts knows the card by the layer's key. Draws only.
import type { ClientSurface } from 'claude-code'

export default function Hit(_props: unknown, surface: ClientSurface<{ ready: true }>) {
  const { Box } = surface.elements
  if (surface.state === undefined) {
    surface.setState({ ready: true })
    surface.onPointer((e) => {
      if (e.type === 'down' && (!e.button || e.button === 'left')) surface.post({ down: true })
    })
    surface.onKey((k) => surface.post({ key: k.key }))
  }
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
