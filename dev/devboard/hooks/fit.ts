// How many rows each list shows. Pure, no $.
import { height, keyed, type Node } from './layout.ts'
import { LISTS, type ListKey, type Rows } from './lists.ts'

// The rows of the lists, read from their cards' rows as drawn (ui/List.tsx): what their scroll moves within. Fewer
// items than room show whole, so their count is as good as the room's. A list not drawn (its lane's heading folded)
// is left out
export function drawnRows(laid: Node): Rows {
  const out: Rows = {}
  for (const list of Object.keys(LISTS) as ListKey[]) {
    const rows = keyed(laid, list + '-rows')
    if (rows) out[list] = Math.ceil(height(rows) / (LISTS[list].lines || 1))
  }
  return out
}
