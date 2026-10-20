// A number box of the Usage card's "Builds may use" row, a Client region: the number (a choice's: the pause points, a
// share kept, a budget, a rate), its unit, then ▲ ▼, 0 to `max` (50 by default). Without `bare` it has a switch "[on]" /
// "[off]" before the number (off, it is grey and still changes; a click on the switch or Space flips it); the card uses
// the bare box only. A click on ▲ or ▼ changes the number a point; once clicked, up and down do too. The number is an
// edit field (the maintainer, 2026-10-15: "all controls that have arrows for incrementing/decrementing numbers should
// be editable <editable number only> % ^v"): a click on it, or a digit typed, starts an edit, the field underlined in
// blue with a block where the next digit goes; it takes digits only (and a "." where the box goes by tenths), three at most, Backspace takes one back; Enter,
// Tab, a click on the switch or the pointer leaving the box keeps it (within the box's range), Escape drops it; ▲ ▼ step
// from the typed number. Its own value is the truth while it is pressed: each press shows at once and posts the whole
// state ({ points, on }), the latest last; a redraw with older props (a read that started before the write) does not
// move it back until HOLD_MS after the last press. With `bare`, no switch (the maintainer, 2026-10-15, "Builds may use":
// each choice has its own number and the dropdown is the switch): the number starts at the first column, the box is BARE
// wide, Space does nothing, each press posts { points, on: true }. Every box has room for three digits, so the % and
// ▲ ▼ never move (the maintainer, 2026-10-14: "the controls don't move when I change value"). `unit` (the maintainer,
// 2026-10-20: "why is everything is percentages"): '%' by default, '×', '' none, 'day' the day's name ("Fri"), 'hour'
// the hour ("17:00"); the day and the hour fill the number's and the unit's room, an edit still types the number.
// Draws only.
import type { ClientKeyEvent, ClientPointerEvent, ClientSurface } from 'claude-code'
import { MAX, MIN, snap, TOP } from './gatelimits.ts'

export { MAX, MIN, TOP }
const SWITCH = 5                                       // "[on] " or "[off]"
// then " 15 % ▲▼ ": the % next to its number (the maintainer: "the percentage should be near the numbers, not after the
// arrows"), no box behind it ("I don't like ... the background box"); the number three digits wide
const WIDE = String(TOP).length
export const NUMBER = SWITCH + 1                       // the field's first column
export const UP = NUMBER + WIDE + 3                    // ▲'s column; ▼ the next
export const DOWN = UP + 1
export const WIDTH = DOWN + 2                          // the whole box, a space after ▼
export const BARE = WIDTH - NUMBER                     // a bare box: no switch
export const DAYS = ['', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']       // a day's number, 1 Monday to 7 Sunday
const HOLD_MS = 1500                                   // how long after a press the box keeps its own value
const ROOM = WIDE + 3                                  // the number and its unit: " 15 % ", "Fri   ", "17:00 "

// The number and its unit, ROOM wide; while typing, the unit only (a day or an hour none)
const unitOf = (unit: Unit) => ' ' + (unit === 'day' || unit === 'hour' ? ' ' : unit || ' ') + ' '
const faceOf = (n: number, unit: Unit) => (unit === 'day' ? (DAYS[n] || String(n)).padEnd(ROOM)
  : unit === 'hour' ? (String(n).padStart(2, '0') + ':00').padEnd(ROOM) : String(n).padStart(WIDE) + unitOf(unit))

type Value = { points: number; on: boolean }
export type Unit = '%' | '×' | '' | 'day' | 'hour'
type Props = Partial<Value> & { max?: number; bare?: boolean; unit?: Unit; step?: number }
type State = { own: Value | null; typed: string | null; quiet: number }   // own: the value pressed last, while it holds; typed: the edit

export default function GateBox(props: Props | null, surface: ClientSurface<State>) {
  const { Box, Text } = surface.elements
  const most = Math.min(TOP, Math.max(MIN, Math.round(Number(props?.max ?? MAX))))
  const step = props?.step ?? 1                          // 0.1 for the corner: ▲ ▼ and the typed number go by tenths, a "." is typed
  const clamp = (n: number) => snap(Math.max(MIN, Math.min(most, n)), step)
  const bare = !!props?.bare
  const unit: Unit = props?.unit ?? '%'
  const [number, up, down] = bare ? [0, UP - NUMBER, DOWN - NUMBER] : [NUMBER - 1, UP, DOWN]   // the columns: the field, ▲, ▼
  const given = { points: clamp(Number((props || {}).points) || 0), on: bare || (props || {}).on !== false }
  if (surface.state === undefined) {
    surface.setState({ own: null, typed: null, quiet: 0 })
    surface.every(250, () => {                              // after HOLD_MS with no press, the props are the truth again
      const s = surface.state
      if (s && s.own && (s.quiet += 250) >= HOLD_MS) surface.setState({ ...s, own: null, quiet: 0 })
    })
  }
  const state = surface.state || { own: null, typed: null, quiet: 0 }
  const keep = (next: Value) => {
    const value = { points: clamp(next.points), on: next.on }
    surface.setState({ own: value, typed: null, quiet: 0 })
    surface.post(value)
  }
  const now = () => surface.state || state
  const cur = () => now().own || given
  const base = () => (now().typed ? Number(now().typed) || 0 : cur().points)   // what ▲ ▼ step from: the typed number while typing
  const edit = (typed: string | null) => surface.setState({ ...now(), typed })
  const done = () => (now().typed ? keep({ ...cur(), points: base() }) : now().typed != null && edit(null))   // an empty edit keeps the old
  surface.onKey((k: ClientKeyEvent) => {
    const typed = now().typed
    if (k.key === 'up') keep({ ...cur(), points: base() + step })
    else if (k.key === 'down') keep({ ...cur(), points: base() - step })
    else if ((k.key === ' ' || k.key === 'space') && !bare) keep({ points: base(), on: !cur().on })
    else if (k.key === '.' && step < 1 && !(typed || '').includes('.')) edit((typed || '0') + '.')
    else if (/^[0-9]$/.test(k.key)) edit((typed || '').length < WIDE ? (typed || '') + k.key : typed)
    else if ((k.key === 'backspace' || k.key === 'delete') && typed != null) edit(typed.slice(0, -1))
    else if (k.key === 'return' || k.key === 'tab') done()
    else if (k.key === 'escape' || k.key === 'esc') edit(null)
  })
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'leave') return done()
    if (e.type !== 'down' || (e.button && e.button !== 'left')) return
    if (!bare && e.x < SWITCH - 1) keep({ points: base(), on: !cur().on })
    else if (e.x === up) keep({ ...cur(), points: base() + step })
    else if (e.x === down) keep({ ...cur(), points: base() - step })
    else if (e.x >= number && e.x < up - 1 && now().typed == null) edit('')
  })
  const shown = cur()
  const typed = now().typed
  const grey = !shown.on
  const arrow = (off: boolean) => (grey || off ? 'inactive' : 'permission')
  const field = typed == null ? [<Text bold={!grey} color={grey ? 'inactive' : undefined}>{faceOf(shown.points, unit)}</Text>]
    : [<Text color="permission" bold underline>{typed.padStart(typed.length < WIDE ? WIDE - 1 : WIDE)}</Text>,
      ...(typed.length < WIDE ? [<Text color="permission" inverse> </Text>] : []),   // the block: where the next digit goes
      <Text bold={!grey} color={grey ? 'inactive' : undefined}>{unitOf(unit)}</Text>]
  return (
    <Box flexDirection="row">
      {bare ? [] : [<Text color={shown.on ? 'success' : 'inactive'} bold={shown.on}>{shown.on ? '[on] ' : '[off]'}</Text>, <Text> </Text>]}
      {field}
      <Text color={arrow(shown.points >= most)}>▲</Text>
      <Text color={arrow(shown.points <= MIN)}>▼</Text>
      <Text> </Text>
    </Box>
  )
}
