// A dropdown of the board's own, in place of Claude Code's Select (the maintainer, 2026-10-10: "that dropdown is
// horrendous ... allows click on the closed dropdown, but requires enter for selected option ... plus it expands the
// card, instead of being displayed over as a normal dropdown"). Shut, a plain button that says its pick: "effort: max
// ▾". A click opens its list over what lies below, so nothing moves: the pane draws the list last, over every hit
// layer (components/Pane.tsx). A click on an option picks it and shuts the list; a click anywhere else or Escape
// shuts it (dropdownio.ts, input.ts, state.ts); ↑ ↓ move between the options and Enter picks. Near the pane's bottom
// it opens upward (dropdown.ts). An absolute box covers only the cells its text draws, so each option is padded to
// the list's width, on a background: no line below shows through.
import { optionKey, type OpenList, type Option } from '../dropdown.ts'
import { pad, width as textWidth } from '../text.ts'
import { drawing } from './context.ts'

// `none`: what it says while its pick is none of its options (Released before a pick: the rows it fills, ui/List.tsx)
type Shut = { label?: string; options: Option[]; value: string; none?: string }
type DropdownProps = Shut & { key: string; onPick: (value: string) => void }

const named = (o: Option) => o.label ?? o.value

// What it says shut: "effort: default (xhigh) ▾" (its label, its pick's name, else `none`, else the first option's); ▴
// while open
export function face({ label, options, value, none }: Shut, open = false) {
  const on = options.find((o) => o.value === value)
  const name = on ? named(on) : none ?? (options[0] ? named(options[0]) : '')
  return (label ? label + ': ' : '') + name + (open ? ' ▴' : ' ▾')
}

// The list's width: its longest option, a mark before it and a space each side; never narrower than its face
const listWidth = (p: Shut) => Math.max(textWidth(face(p)), ...p.options.map((o) => textWidth(named(o)) + 4))

export function Dropdown(p: DropdownProps) {
  const { Button } = drawing().el
  const menus = drawing().dropdowns                    // absent: a part drawn on its own, nothing opens
  const open = menus?.open === p.key
  if (open && menus) menus.list = { id: p.key, options: p.options, value: p.value, width: listWidth(p), onPick: p.onPick }
  const ring = p.options.some((o) => o.value === p.value) ? p.value : p.options[0]?.value ?? p.value   // a pick none of them: the first
  return <Button key={p.key} plain label={face(p, open)} onPress={() => menus?.onOpen(p.key, ring)} />
}

// The open list: an option a row, the pick marked ✓, each a plain button as wide as the list
export function DropdownList({ list }: { list: OpenList }) {
  const { Box, Button } = drawing().el
  return (
    <Box key={list.id + '-list'} flexDirection="column" width={list.width} backgroundColor="subtle">
      {list.options.map((o) => <Button key={optionKey(list.id, o.value)} plain
        label={pad(' ' + (o.value === list.value ? '✓' : ' ') + ' ' + named(o), list.width)} onPress={() => list.onPick(o.value)} />)}
    </Box>
  )
}
