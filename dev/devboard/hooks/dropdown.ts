// The board's dropdowns (ui/Dropdown.tsx draws them): the keys of a dropdown's options and where its open list lies.
// Which one is open is state.ts's (openDropdown, shut). Pure, no $.
import { height, place, type Node } from './layout.ts'

// `note`: dim text after the name, in the open list only; `short`: what the shut face says in place of the name
export type Option = { value: string; label?: string; note?: string; short?: string }
// The list of the dropdown open now, as its face drew it: its options, its pick, how wide, what a pick does
export type OpenList = { id: string; options: Option[]; value: string; width: number; onPick: (value: string) => void }
// What the board's dropdowns draw with (ui/context.ts): which one is open, what a click on a face does, and the open
// one's list, set as its face draws (the pane draws it last, over everything: components/Pane.tsx); `room`: the
// board's width, no list is wider (absent: no limit)
export type Dropdowns = { open: string | null; onOpen: (id: string, value: string) => void; list: OpenList | null; room?: number }

export const optionKey = (id: string, value: string) => id + ':' + value
// The face or one of the options of the dropdown `id`
export const partOf = (id: string, element: string) => element === id || element.startsWith(id + ':')

// The pane's window: its first row in view, how many it shows, the rows above the board
export type Window = { offset: number; rows: number; pad: number }

// Where the open list lies on the board, `rows` tall and `width` wide: under its face; over it when the window has
// too little room below and enough above (near the pane's bottom), or more above than below; never past the board's
// right edge. Null when its face is not drawn
export function listAt(board: Node, cols: number, id: string, size: { rows: number; width: number }, win: Window) {
  const face = place(board, cols, id)
  if (!face) return null
  const row = face.top + win.pad                                         // the face's row in the pane
  const end = Math.min(win.offset + win.rows, height(board) + 2 * win.pad)   // the first row past the window
  const below = end - row - 1
  const above = row - win.offset
  const up = size.rows > below && (size.rows <= above || above > below)
  return { top: up ? face.top - size.rows : face.top + 1, left: Math.max(0, Math.min(face.left, cols - size.width)), up }
}
