// A dropdown of the board's own, in place of Claude Code's Select (the maintainer, 2026-10-10: "that dropdown is
// horrendous ... allows click on the closed dropdown, but requires enter for selected option ... plus it expands the
// card, instead of being displayed over as a normal dropdown"). Shut, a plain button that says its pick: "effort: max
// ▾". A click opens its list over what lies below, so nothing moves: the pane draws the list last, over every hit
// layer (components/Pane.tsx). A click on an option picks it and shuts the list; a click anywhere else or Escape
// shuts it (dropdownio.ts, input.ts, state.ts); ↑ ↓ move between the options and Enter picks. Near the pane's bottom
// it opens upward (dropdown.ts). An absolute box covers only the cells its text draws, so each option is padded to
// the list's width, on a background: no line below shows through.
import { optionKey, type OpenList, type Option } from '../dropdown.ts'
import { cut, pad, width as textWidth } from '../text.ts'
import { drawing } from './context.ts'

// `none`: what it says while its pick is none of its options (Released before a pick: the rows it fills, ui/List.tsx)
type Shut = { label?: string; options: Option[]; value: string; none?: string }
type DropdownProps = Shut & { key: string; onPick: (value: string) => void }

const named = (o: Option) => o.label ?? o.value
const longestName = (options: Option[]) => Math.max(...options.map((o) => textWidth(named(o))))
const noted = (o: Option) => (o.note ? 3 + textWidth(o.note) : 0)     // the note's room: a gap, then the note

// What it says shut: "effort: default (xhigh) ▾" (its label, its pick's name, else `none`, else the first option's); ▴
// while open
export function face({ label, options, value, none }: Shut, open = false) {
  const on = options.find((o) => o.value === value)
  const name = on ? on.short ?? named(on) : none ?? (options[0] ? named(options[0]) : '')
  return (label ? label + ': ' : '') + name + (open ? ' ▴' : ' ▾')
}

// The list's width: its longest option and note, a mark before it and a space each side; never wider than the board
// (`room`: a note too long is cut with …), never narrower than its face
const listWidth = (p: Shut, room = Infinity) => Math.max(textWidth(face(p)),
  Math.min(room, longestName(p.options) + Math.max(...p.options.map(noted)) + 4))

export function Dropdown(p: DropdownProps) {
  const { Button } = drawing().el
  const menus = drawing().dropdowns                    // absent: a part drawn on its own, nothing opens
  const open = menus?.open === p.key
  if (open && menus) menus.list = { id: p.key, options: p.options, value: p.value, width: listWidth(p, menus.room), onPick: p.onPick }
  const ring = p.options.some((o) => o.value === p.value) ? p.value : p.options[0]?.value ?? p.value   // a pick none of them: the first
  return <Button key={p.key} plain label={face(p, open)} onPress={() => menus?.onOpen(p.key, ring)} />
}

// The open list: an option a row, the pick marked ✓, each a plain button as wide as the list; a note after the name is
// dim, the names padded to the longest so the notes line up
export function DropdownList({ list }: { list: OpenList }) {
  const { Box, Button, Text } = drawing().el
  const longest = longestName(list.options)
  const row = (o: Option) => {
    const key = optionKey(list.id, o.value)
    const head = ' ' + (o.value === list.value ? '✓' : ' ') + ' ' + pad(named(o), longest)
    if (!o.note) return <Button key={key} plain label={pad(head.trimEnd(), list.width)} onPress={() => list.onPick(o.value)} />
    const note = pad(cut('   ' + o.note, list.width - textWidth(head) - 1), list.width - textWidth(head))
    return <Button key={key} plain label={head + note} onPress={() => list.onPick(o.value)}>{head}<Text dimColor>{note}</Text></Button>
  }
  return (
    <Box key={list.id + '-list'} flexDirection="column" width={list.width} backgroundColor="subtle">
      {list.options.map(row)}
    </Box>
  )
}
