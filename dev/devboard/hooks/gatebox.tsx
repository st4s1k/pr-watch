// The usage gate on the Usage card, a Client region: a switch "[on]" / "[off]" (gate.json's "on"; off, every build
// goes), then the points (how far ahead of the calendar the week may run before builds pause), their %, then ▲ ▼,
// 0 to 50; off, it is grey and still changes. A click on the switch or Space flips it; a click on ▲ or ▼ changes the
// points a point; once clicked, up and down do too. The number is an edit field (the maintainer, 2026-10-15: "all
// controls that have arrows for incrementing/decrementing numbers should be editable <editable number only> % ^v"): a
// click on it, or a digit typed, starts an edit, the field underlined in blue with a block where the next digit goes;
// it takes digits only, three at most, Backspace takes one back; Enter, Tab, a click on the switch or the pointer
// leaving the box keeps it (within the box's range), Escape drops it; ▲ ▼ step from the typed number. Its own value
// is the truth while it is pressed: each press shows at once and posts the whole state ({ points, on }), the latest
// last; a redraw with older props (a read that started before the write) does not move it back until HOLD_MS after
// the last press. The resume line's box is the same, its switch the resume line's, its number up to `max` (the pause
// points). In budget mode the gate's box holds the builds' budget, up to 100 (`max`). Every box has room for three
// digits, so the % and ▲ ▼ never move (the maintainer, 2026-10-14: "the controls don't move when I change value").
// Draws only.
import type { ClientKeyEvent, ClientPointerEvent, ClientSurface } from 'claude-code'

export const MIN = 0
export const MAX = 50
export const TOP = 100                                 // the most a `max` may say: the builds' budget's
const SWITCH = 5                                       // "[on] " or "[off]"
// then " 15 % ▲▼ ": the % next to its number (the maintainer: "the percentage should be near the numbers, not after the
// arrows"), no box behind it ("I don't like ... the background box"); the number three digits wide
const WIDE = String(TOP).length
export const NUMBER = SWITCH + 1                       // the field's first column
export const UP = NUMBER + WIDE + 3                    // ▲'s column; ▼ the next
export const DOWN = UP + 1
export const WIDTH = DOWN + 2                          // the whole box, a space after ▼
const HOLD_MS = 1500                                   // how long after a press the box keeps its own value

type Value = { points: number; on: boolean }
type Props = Partial<Value> & { max?: number }
type State = { own: Value | null; typed: string | null; quiet: number }   // own: the value pressed last, while it holds; typed: the edit

export default function GateBox(props: Props | null, surface: ClientSurface<State>) {
  const { Box, Text } = surface.elements
  const most = Math.min(TOP, Math.max(MIN, Math.round(Number(props?.max ?? MAX))))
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
  const keep = (next: Value) => {
    const value = { points: clamp(next.points), on: next.on }
    surface.setState({ own: value, typed: null, quiet: 0 })
    surface.post(value)
  }
  const now = () => surface.state || state
  const cur = () => now().own || given
  const base = () => (now().typed ? Number(now().typed) : cur().points)   // what ▲ ▼ step from: the typed number while typing
  const edit = (typed: string | null) => surface.setState({ ...now(), typed })
  const done = () => (now().typed ? keep({ ...cur(), points: base() }) : now().typed != null && edit(null))   // an empty edit keeps the old
  surface.onKey((k: ClientKeyEvent) => {
    const typed = now().typed
    if (k.key === 'up') keep({ ...cur(), points: base() + 1 })
    else if (k.key === 'down') keep({ ...cur(), points: base() - 1 })
    else if (k.key === ' ' || k.key === 'space') keep({ points: base(), on: !cur().on })
    else if (/^[0-9]$/.test(k.key)) edit((typed || '').length < WIDE ? (typed || '') + k.key : typed)
    else if ((k.key === 'backspace' || k.key === 'delete') && typed != null) edit(typed.slice(0, -1))
    else if (k.key === 'return' || k.key === 'tab') done()
    else if (k.key === 'escape' || k.key === 'esc') edit(null)
  })
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'leave') return done()
    if (e.type !== 'down' || (e.button && e.button !== 'left')) return
    if (e.x < SWITCH - 1) keep({ points: base(), on: !cur().on })
    else if (e.x === UP) keep({ ...cur(), points: base() + 1 })
    else if (e.x === DOWN) keep({ ...cur(), points: base() - 1 })
    else if (e.x >= NUMBER - 1 && e.x < UP - 1 && now().typed == null) edit('')
  })
  const shown = cur()
  const typed = now().typed
  const grey = !shown.on
  const arrow = (off: boolean) => (grey || off ? 'inactive' : 'permission')
  const field = typed == null ? [<Text bold={!grey} color={grey ? 'inactive' : undefined}>{String(shown.points).padStart(WIDE)}</Text>]
    : [<Text color="permission" bold underline>{typed.padStart(typed.length < WIDE ? WIDE - 1 : WIDE)}</Text>,
      ...(typed.length < WIDE ? [<Text color="permission" inverse> </Text>] : [])]   // the block: where the next digit goes
  return (
    <Box flexDirection="row">
      <Text color={shown.on ? 'success' : 'inactive'} bold={shown.on}>{shown.on ? '[on] ' : '[off]'}</Text>
      <Text> </Text>
      {field}
      <Text bold={!grey} color={grey ? 'inactive' : undefined}> % </Text>
      <Text color={arrow(shown.points >= most)}>▲</Text>
      <Text color={arrow(shown.points <= MIN)}>▼</Text>
      <Text> </Text>
    </Box>
  )
}
