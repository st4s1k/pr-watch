// A hit layer, a Client region register.js lays over each card and each line of the board, and under the board's
// background: plain boxes and text hear no click, a Client does. It draws nothing (what is under it shows through)
// and posts { down: true } when the pointer goes down on it, and { key } for each key while it has the keyboard (a
// click gives it that; Escape hands it back). register.js knows the card by the layer's key. Draws only: no $ here.
export default function Hit(props, surface) {
  const { Box } = surface.elements
  if (surface.state === undefined) {
    surface.setState({ ready: true })
    surface.onPointer((e) => {
      if (e.type === 'down' && (!e.button || e.button === 'left')) surface.post({ down: true })
    })
    surface.onKey((k) => surface.post({ key: k.key }))
  }
  return Box({ width: surface.columns || 1, height: surface.rows || 1 })
}
