// The drawing's context: the surface's elements and what a press runs, set once per drawing with
// drawWith(); components read it with drawing() and take no $ or event, so a test draws them with a table of its own.
// Drawing is synchronous, so one drawing never sees another's.
import type { Elements } from 'claude-code'
import type { Tone } from '../model.ts'
import type { Palette } from '../paint.ts'

export type Drawing = {
  el: Elements['terminal']
  terminal: boolean                         // Rasters draw only in the terminal; elsewhere the bar is text
  palette: Palette
  frame: number                             // the spinner frame the Rasters are painted at
  spinning: { key: string; tone: Tone }[]   // filled as the board draws: register.tsx repaints them with $.ui.blit
  onPress: (what: string) => Promise<void>  // a Button's press, by its `press` word (rows/text.ts); settles when done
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
  if (!current) throw new Error('ticketboard: a component drew outside drawWith()')
  return current
}
