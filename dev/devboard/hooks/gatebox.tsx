// The usage gate on the Usage card, a Client region: a switch "[on]" / "[off]" (gate.json's "on"; off, every build
// goes), then the points (how far ahead of the calendar the week may run before builds pause), their %, then ▲ ▼,
// 0 to 50; off, it is grey and still changes. A click on the switch or Space flips it; a click on ▲ or ▼ changes the
// points a point; once clicked, up and down do too, and digits type a number that Enter keeps (Backspace takes one
// back). Its own value is the truth while it is pressed: each press shows at once and posts the whole state
// ({ points, on }), the latest last; a redraw with older props (a read that started before the write) does not move
// it back until HOLD_MS after the last press. The resume line's box is the same, its switch the resume line's, its
// number up to `max` (the pause points). In budget mode the gate's box holds the builds' budget, up to 100 (`max`): its
// number then three digits wide, the box a column wider (widthOf). Draws only.
import type { ClientKeyEvent, ClientPointerEvent, ClientSurface } from 'claude-code'

export const MIN = 0
export const MAX = 50
export const TOP = 100                                 // the most a `max` may say: the builds' budget's
const SWITCH = 5                                       // "[on] " or "[off]"
// then " 15 % ▲▼ ": the % next to its number (the maintainer: "the percentage should be near the numbers, not after the
// arrows"), no box behind it ("I don't like ... the background box"); the number as wide as `max`'s
const digits = (most: number) => String(most).length
export const widthOf = (most: number) => SWITCH + digits(most) + 7
export const WIDTH = widthOf(MAX)
const upOf = (most: number) => SWITCH + digits(most) + 4
export const DOWN = upOf(MAX) + 1                     // ▼'s column in a box up to MAX
const HOLD_MS = 1500                                   // how long after a press the box keeps its own value

type Value = { points: number; on: boolean }
type Props = Partial<Value> & { max?: number }
type State = { own: Value | null; typed: string | null; quiet: number }   // own: the value pressed last, while it holds

// What the box shows: the switch, the number (or what is being typed, a _ where the next digit goes), `wide` digits,
// and its arrows
function face(points: number, typed: string | null, on = true, wide = 2) {
  const number = typed != null ? (typed + (typed.length < wide ? '_' : '')).padStart(wide) : String(points).padStart(wide)
  return { toggle: on ? '[on] ' : '[off]', box: ' ' + number + ' % ', arrows: '▲▼ ' }
}

export default function GateBox(props: Props | null, surface: ClientSurface<State>) {
  const { Box, Text } = surface.elements
  const most = Math.min(TOP, Math.max(MIN, Math.round(Number(props?.max ?? MAX))))
  const wide = digits(Math.max(MAX, most))
  const clamp = (n: number) => Math.max(MIN, Math.min(most, n))
  const given = { points: clamp(Math.round(Number((props || {}).points) || 0)), on: (props || {}).on !== false }
  if (surface.state === undefined) {
    surface.setState({ own: null, typed: null, quiet: 0 })
    surface.every(250, () => {                              // after HOLD_MS with no press, the props are the truth again
      const s = surface.state
      if (s && s.own && (s.quiet += 250) >= HOLD_MS) surface.setState({ ...s, own: null, quiet: 0 })
    })
  }
  const state = surface.state || { own: null, typed: null, quiet: 0 }
  const now = state.own || given
  const keep = (next: Value) => {
    const value = { points: clamp(next.points), on: next.on }
    surface.setState({ own: value, typed: null, quiet: 0 })
    surface.post(value)
  }
  surface.onKey((k: ClientKeyEvent) => {
    const s = surface.state || state
    const cur = s.own || given
    const base = s.typed ? Number(s.typed) : cur.points
    if (k.key === 'up') keep({ ...cur, points: base + 1 })
    else if (k.key === 'down') keep({ ...cur, points: base - 1 })
    else if (k.key === ' ' || k.key === 'space') keep({ ...cur, on: !cur.on })
    else if (/^[0-9]$/.test(k.key)) surface.setState({ ...s, typed: ((s.typed || '') + k.key).slice(-wide) })
    else if ((k.key === 'backspace' || k.key === 'delete') && s.typed != null) surface.setState({ ...s, typed: s.typed.slice(0, -1) })
    else if (k.key === 'return' && s.typed) keep({ ...cur, points: Number(s.typed) })
  })
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type !== 'down' || (e.button && e.button !== 'left')) return
    const cur = (surface.state || state).own || given
    if (e.x < SWITCH - 1) keep({ ...cur, on: !cur.on })
    else if (e.x === upOf(Math.max(MAX, most))) keep({ ...cur, points: cur.points + 1 })
    else if (e.x === upOf(Math.max(MAX, most)) + 1) keep({ ...cur, points: cur.points - 1 })
  })
  const { toggle, box } = face(now.points, state.typed, now.on, wide)
  const grey = !now.on
  return (
    <Box flexDirection="row">
      <Text color={now.on ? 'success' : 'inactive'} bold={now.on}>{toggle}</Text>
      <Text bold={!grey} color={state.typed != null ? 'permission' : grey ? 'inactive' : undefined}>{box}</Text>
      <Text color={grey || now.points >= most ? 'inactive' : 'permission'}>▲</Text>
      <Text color={grey || now.points <= MIN ? 'inactive' : 'permission'}>▼</Text>
      <Text> </Text>
    </Box>
  )
}
