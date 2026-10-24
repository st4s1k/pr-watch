// Which card a click folds or opens (folds.ts): one on its top border or its title line. A hit layer posts the row it
// was clicked on, from its own top; with the pane scrolled, a card's layer starts at its first row in view
// (ui/scrolled.ts), so the card's row is that plus the rows above the window (the ticket board's session found it,
// 2026-10-10). A card's title line is its row 1, under its border. A list card's, a lane heading's, RUNNERS and SETTINGS title words have a
// layer of their own ("<card>-title"), and the one under all of them is "<card>-edge" (ui/layers.tsx). Buttons and the
// dropdown lie over the layers and take their own clicks. Pure, no $.
import { FOLDS } from './folds.ts'
import { inFlow, keyed, type Node } from './layout.ts'
import { LAYER } from './ui/layers.tsx'
import { scrolled } from './ui/scrolled.ts'

const TITLE = 1                   // a card's title line: its row under the top border

// The card a click on the layer `hit-<layer>` at its row `y` folds or opens, null for none: the board as drawn
// (`laid`), its first row in the pane's window `offset`
export function headAt(laid: Node, layer: string, y: number, offset: number): string | null {
  const card = layer.replace(/-(title|edge)$/, '')
  if (!FOLDS.includes(card)) return null
  if (layer === card + '-title') return card                             // its title words: one line
  const block = keyed(scrolled(laid, offset), 'w-' + card)
  const over = (block?.children || []).find((c): c is Node => typeof c !== 'string' && c.props?.key === LAYER + layer)
  const face = block ? inFlow(block).find((k) => k.props?.key === card) : undefined
  if (!over || !face?.props?.borderStyle) return null                    // a list's rows, or a line (Usage, Stuck)
  return y + Number(over.props?.top || 0) <= TITLE ? card : null
}
