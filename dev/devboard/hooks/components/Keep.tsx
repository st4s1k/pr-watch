// The keep row on the Usage card, in both of the gate's modes (the maintainer, 2026-10-15: "keep an eye on the usage, I
// want at least 20% left for my own use"): its mark red as the charts' keep line, its box (gatebox.tsx: the share kept
// for your own work and its switch), "keep", then where builds stop: "┇ [on]   20 % ▲▼  keep   builds stop at 80 % of
// the week", "· they wait now" in red once the week is past it; off, "builds may use the whole week". usage.py makes a
// build wait there before every other rule (gate.ts keepOf).
import { KEPT, keepLine, keepOf, usedOf } from '../gate.ts'
import { WIDTH } from '../gatebox.tsx'
import type { Usage } from '../model.ts'
import type { ElementSeg, TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { gateRow } from './GateRows.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// The keep's switch and share, a Client of its own, the gate's box; KEPT before gate.json has a share
function keepBox(u: Usage): ElementSeg {
  const { Client } = drawing().el
  return { element: <Client key="keep-box" module="../gatebox.tsx" props={{ points: u.gate_keep ?? KEPT, on: keepOf(u) != null }}
    width={WIDTH} />, columns: WIDTH }
}

// The keep's row (GateRows.tsx), in a card `w` wide
export function keepRows(u: Usage, w: number) {
  const line = keepLine(u)
  const words: TextSeg[] = line == null ? [grey('builds may use the whole week')]
    : [grey('builds stop at ' + line + ' % of the week'), ...(usedOf(u) > line ? [grey(' · '), { t: 'they wait now', c: 'error' as const }] : [])]
  return gateRow('u-keep', w, { t: '┇ ', c: line != null ? 'error' : 'inactive' }, keepBox(u), grey('keep'),
    [{ key: 'u-keep-words', segs: words }])
}
