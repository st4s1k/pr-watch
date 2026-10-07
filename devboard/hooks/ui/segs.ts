// Segments several parts of the board use. Pure, no $.
import type { Tone } from '../model.ts'
import type { PaintSeg, TextSeg } from '../text.ts'

// A small solid box: ‖ ✕ ◐
export const chip = (t: string, tone: Tone): TextSeg => ({ t: ' ' + t + ' ', bg: tone, c: 'inverseText', b: true })

// An item's size and kind, coloured by kind
const KIND_COLOR: Record<string, Tone> = { bug: 'error', behaviour: 'permission', feature: 'success', docs: 'inactive' }
export const kindSeg = (size: string, kind: string): TextSeg => {
  const c = KIND_COLOR[kind]
  return { t: size + ' · ' + kind, ...(c ? { c } : { d: true }) }
}

// A spinner (a running stage) and a busy session's dot: painted, one column
export const spinner = (key: string): PaintSeg => ({ key, draw: { kind: 'spin' }, columns: 1 })
export const busyDot = (key: string): PaintSeg => ({ key, draw: { kind: 'dot', color: 'success' }, columns: 1 })

export const units = (m: number) => (m >= 10 ? m.toFixed(1) : m.toFixed(2)) + ' M units'

// A card the read has nothing for yet, and how to start a runner that is not running ("Start it again", "Then start
// it"): said once, the same on each card
export const NOT_READ: TextSeg = { t: 'Not read yet.', d: true }
export const startWith = (lead: string): TextSeg[] => [{ t: lead + ' with ', c: 'inactive' }, { t: 'run-queue.sh start' }, { t: '.', c: 'inactive' }]
