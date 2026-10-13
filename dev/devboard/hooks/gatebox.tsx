// The usage gate on the Usage card, a Client region: a switch "[on]" / "[off]" (gate.json's "on"; off, every build
// goes), then the points (how far ahead of the calendar the week may run before builds pause), their %, then ▲ ▼,
// 0 to 50; off, it is grey and still changes. A click on the switch or Space flips it; a click on ▲ or ▼ changes the
// points a point; once clicked, up and down do too, and digits type a number that Enter keeps (Backspace takes one
// back). Its own value is the truth while it is pressed: each press shows at once and posts the whole state
// ({ points, on }), the latest last; a redraw with older props (a read that started before the write) does not move
// it back until HOLD_MS after the last press. `bare`: the resume line's box, the number and its arrows alone, up to
// `max` (the pause points). Draws only.
import type { ClientKeyEvent, ClientPointerEvent, ClientSurface } from 'claude-code'

export const MIN = 0
export const MAX = 50
const SWITCH = 5                                       // "[on] " or "[off]"
export const WIDTH = SWITCH + 9                        // then " 15 % ▲▼ ": the % next to its number (the maintainer: "the
const UP = SWITCH + 6                                  // percentage should be near the numbers, not after the arrows"),
export const DOWN = SWITCH + 7                         // no box behind it ("I don't like ... the background box")
export const BARE_WIDTH = WIDTH - SWITCH                // the resume line's box: no switch
const HOLD_MS = 1500                                   // how long after a press the box keeps its own value

type Value = { points: number; on: boolean }
type Props = Partial<Value> & { bare?: boolean; max?: number }
type State = { own: Value | null; typed: string | null; quiet: number }   // own: the value pressed last, while it holds

// What the box shows: the switch, the number (or what is being typed, a _ where the next digit goes) and its arrows
function face(points: number, typed: string | null, on = true) {
  const number = typed != null ? (typed + (typed.length < 2 ? '_' : '')).padStart(2) : String(points).padStart(2)
  return { toggle: on ? '[on] ' : '[off]', box: ' ' + number + ' % ', arrows: '▲▼ ' }
}

export default function GateBox(props: Props | null, surface: ClientSurface<State>) {
  const { Box, Text } = surface.elements
  const bare = !!props?.bare
  const most = Math.min(MAX, Math.max(MIN, Math.round(Number(props?.max ?? MAX))))
  const clamp = (n: number) => Math.max(MIN, Math.min(most, n))
  const at = bare ? SWITCH : 0                         // where the number starts: the switch's columns gone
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
    else if ((k.key === ' ' || k.key === 'space') && !bare) keep({ ...cur, on: !cur.on })
    else if (/^[0-9]$/.test(k.key)) surface.setState({ ...s, typed: ((s.typed || '') + k.key).slice(-2) })
    else if ((k.key === 'backspace' || k.key === 'delete') && s.typed != null) surface.setState({ ...s, typed: s.typed.slice(0, -1) })
    else if (k.key === 'return' && s.typed) keep({ ...cur, points: Number(s.typed) })
  })
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type !== 'down' || (e.button && e.button !== 'left')) return
    const cur = (surface.state || state).own || given
    if (e.x < SWITCH - 1 && !bare) keep({ ...cur, on: !cur.on })
    else if (e.x === UP - at) keep({ ...cur, points: cur.points + 1 })
    else if (e.x === DOWN - at) keep({ ...cur, points: cur.points - 1 })
  })
  const { toggle, box } = face(now.points, state.typed, now.on)
  const grey = !now.on
  return (
    <Box flexDirection="row">
      {bare ? null : <Text color={now.on ? 'success' : 'inactive'} bold={now.on}>{toggle}</Text>}
      <Text bold={!grey} color={state.typed != null ? 'permission' : grey ? 'inactive' : undefined}>{box}</Text>
      <Text color={grey || now.points >= most ? 'inactive' : 'permission'}>▲</Text>
      <Text color={grey || now.points <= MIN ? 'inactive' : 'permission'}>▼</Text>
      <Text> </Text>
    </Box>
  )
}
