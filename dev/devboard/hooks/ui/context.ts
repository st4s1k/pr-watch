// The drawing's context: what every piece of the board draws with, set once per drawing. Components read it with
// drawing() rather than pass it down through every part. Drawing is synchronous (JSX calls each component as it is
// built), so one drawing never sees another's.
import type { Elements } from 'claude-code'
import type { Dropdowns } from '../dropdown.ts'
import type { Folded } from '../folds.ts'
import { keyed, type Node } from '../layout.ts'
import type { Draw } from '../paint.ts'
import type { Palette } from '../palette.ts'

// What a drawing animates: repainted with $.ui.blit, frame by frame, while the pane is open
export type Moving = { key: string; draw: Draw; columns: number }

// Of what moves, what `tree` draws: a folded card makes its parts, and draws its title line alone
export const drawn = (moving: Moving[], tree: Node) => moving.filter((m) => keyed(tree, m.key))

export type Drawing = {
  // The surface's element constructors. Every surface's table has every name: one it cannot draw (a Raster on the
  // Desktop app, a Client in VS Code) draws an empty fragment there
  el: Elements['terminal']
  terminal: boolean                   // Rasters draw only in the terminal; elsewhere bars are text
  pictures?: boolean                  // the terminal draws pictures (terminal.ts: Ghostty)
  blocks?: boolean                    // and block bars (Ghostty, also where Claude Code draws no pictures)
  palette: Palette
  frame: number                       // the motion frame the Rasters are painted at (0 with reduced motion)
  moves: boolean                      // motion is drawn: the terminal, without /config's reduced motion
  moving: Moving[]                    // filled as the board draws
  pulsing: boolean                    // a card's border pulses: the pane is drawn again a few times a second
  dropdowns?: Dropdowns               // which dropdown is open, its list as its face drew it (absent: none opens)
  hover?: { card: string; line: string }   // the cut line under the pointer, drawn whole (rowhit.tsx)
  folds?: Folded                      // the cards folded, as a click on their title line left them (folds.ts; absent: as at first)
}

let current: Drawing | null = null

export function drawWith<T>(context: Drawing, draw: () => T): T {
  current = context
  try {
    return draw()
  } finally {
    current = null
  }
}

export function drawing(): Drawing {
  if (!current) throw new Error('devboard: a component drew outside drawWith()')
  return current
}
