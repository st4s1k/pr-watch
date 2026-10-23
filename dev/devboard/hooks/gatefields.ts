// The number boxes of the "Builds may use" row by their element's key: the field of the gate's value each sets and its
// range. gate-box is the choice's own number (gate.ts FIELD), gap-box the resume line's gap; the others are auto's and the
// calendar's curve numbers (curve.ts). Pure, no $.
import { FIELD, type Field, type GateValue } from './gate.ts'
import { snap, TOP } from './gatelimits.ts'

export { snap }

export type Box = { field: Field | 'gap'; max: number; low: number; step: number }

const CURVE: Record<string, { field: Field; max: number; low?: number; step?: number }> = {
  'start-box': { field: 'start', max: TOP }, 'under-box': { field: 'under', max: TOP },
  'pstart-box': { field: 'pauseStart', max: 10 }, 'corner-box': { field: 'corner', max: 1, step: 0.1 },
  'freeday-box': { field: 'freeDay', max: 7, low: 1 }, 'freehour-box': { field: 'freeHour', max: 23 } }

export const isBox = (element: string) => element === 'gate-box' || element === 'gap-box' || element in CURVE

// The box `element` sets, as the gate is now (`was`); null when it sets none (a choice with no number)
export function boxFor(element: string, was: GateValue): Box | null {
  if (element === 'gap-box') return { field: 'gap', max: was.points, low: 0, step: 1 }   // the gap box: up to the points
  const box: { field: Field; max: number; low?: number; step?: number } | null | undefined = element === 'gate-box' ? FIELD[was.mode] : CURVE[element]
  return box ? { field: box.field, max: box.max, low: box.low ?? 0, step: box.step ?? 1 } : null
}
