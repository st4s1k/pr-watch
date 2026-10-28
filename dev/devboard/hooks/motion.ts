// The board's motion (the light along a running stage and the item being built, spinners, a busy session's dot),
// repainted with $.ui.blit at about 8 frames a second, only while something moves and the pane is open, and never with
// /config's reduced motion on; and the pane drawn again 4 times a second while an In flight card's border pulses (a
// border is no Raster: it moves only when the pane is drawn again). Only where the board runs (register.tsx sets it).
import type { EngineInterface, On, Timer } from 'claude-code'
import { drawCells, encode } from './paint.ts'
import { paletteFor } from './palette.ts'
import { board, look, PANE } from './state.ts'

const FRAME_MS = 125
const PULSE_EVERY = 2                          // frames between two drawings of a pulsing border: 4 a second

// One frame: only what moves is repainted, and the pane while a border pulses
async function tick($: EngineInterface) {
  if (!board.isOpen || look.surface !== 'terminal' || look.reducedMotion || (!look.moving.length && !look.pulsing)) return
  look.frame += 1
  if (look.pulsing && look.frame % PULSE_EVERY === 0) $.ui.invalidate('ui.render')
  const palette = paletteFor(look.theme)
  for (const m of look.moving) {
    if (m.draw.kind === 'dot' && look.frame % 4) continue           // a busy dot changes twice a second
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: m.columns, rows: 1, cells: encode(drawCells(m.draw, m.columns, palette, look.frame, look.blocks)) })
    } catch (err) {
      look.moving = look.moving.filter((x) => x.key !== m.key)      // not mounted any more: the next drawing says again
    }
  }
}

let frames: Timer | null = null                // the frame timer: one, whatever starts it and however often

// One frame timer, whatever starts it: a session start again (a reload, an enable) stops the old one first
export function registerMotion(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) {
      frames?.cancel()
      frames = $.clock.every(FRAME_MS, () => tick($))
    }
    return out
  })
}
