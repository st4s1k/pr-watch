// The usage gate's box on the Usage card, a Client region register.js draws: the points (how far ahead of the
// calendar the week may run before builds pause) with ▲ ▼ in the same tinted box, 0 to 50. A click on it gives it
// the keyboard: up and down change it a point, digits type a number that Enter keeps (Backspace takes one back); a
// click on ▲ or ▼ changes it a point. Each change posts { points } to register.js, which writes gate.json and
// answers with the new props. Draws only: no $ here.
export const MIN = 0
export const MAX = 50
export const WIDTH = 7                                 // " 15 ▲▼ ", one tinted box: ▲ at column 4, ▼ at 5
export const UP = 4
export const DOWN = 5
const clamp = (n) => Math.max(MIN, Math.min(MAX, n))

// What the box shows: the number (or what is being typed, a _ where the next digit goes) and its arrows
export function face(points, typed) {
  const number = typed != null ? (typed + (typed.length < 2 ? '_' : '')).padStart(2) : String(points).padStart(2)
  return { box: ' ' + number + ' ', arrows: '▲▼ ' }
}

export default function GateBox(props, surface) {
  const { Box, Text } = surface.elements
  const points = clamp(Math.round(Number((props || {}).points) || 0))
  const typed = surface.state ? surface.state.typed : null
  const keep = (n) => {
    if (surface.state && surface.state.typed != null) surface.setState({ typed: null })
    if (clamp(n) !== points) surface.post({ points: clamp(n) })
  }
  surface.onKey((k) => {
    const now = surface.state ? surface.state.typed : null
    const base = now ? Number(now) : points
    if (k.key === 'up') keep(base + 1)
    else if (k.key === 'down') keep(base - 1)
    else if (/^[0-9]$/.test(k.key)) surface.setState({ typed: ((now || '') + k.key).slice(-2) })
    else if ((k.key === 'backspace' || k.key === 'delete') && now != null) surface.setState({ typed: now.slice(0, -1) })
    else if (k.key === 'return' && now) keep(Number(now))
  })
  surface.onPointer((e) => {
    if (e.type !== 'down' || (e.button && e.button !== 'left')) return
    if (e.x === UP) keep(points + 1)
    else if (e.x === DOWN) keep(points - 1)
  })
  const { box } = face(points, typed)
  return Box({
    flexDirection: 'row',
    children: [
      Text({ backgroundColor: 'subtle', bold: true, ...(typed != null ? { color: 'permission' } : {}), children: [box] }),
      Text({ backgroundColor: 'subtle', color: points >= MAX ? 'inactive' : 'permission', children: ['▲'] }),
      Text({ backgroundColor: 'subtle', color: points <= MIN ? 'inactive' : 'permission', children: ['▼'] }),
      Text({ backgroundColor: 'subtle', children: [' '] }),
    ],
  })
}
