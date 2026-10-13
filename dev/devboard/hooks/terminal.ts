// Which terminal the board draws in, asked once per session: one that draws block glyphs with no seam and pictures
// gets block bars and the week as a chart (specs/board-ghostty.md); every other keeps the box-drawing bars. The
// maintainer, 2026-10-09: "but the question is what will happen in other terminal apps". Each session reads its own.
// A board reloaded mid-session (its files changed) starts its module over and sees no session start: it asks at its
// first draw (2026-10-14: "for some reason usage graph is gone")
import type { On } from 'claude-code'
import { look } from './state.ts'

// Tried by the maintainer on 2026-10-09: Ghostty draws ▄ and ▏ with no seam and shows pictures; IntelliJ's terminal
// and Terminal.app show seams between cells and rows and no pictures. kitty can join once tried
const PICTURE_TERMINALS = ['ghostty']

export const drawsPictures = (term: string | undefined) => PICTURE_TERMINALS.includes(term || '')

let asked = false                                     // this module asked: a reload starts it over
export const terminalAsked = () => asked

// Which terminal, by its TERM_PROGRAM: told as a session starts, or at the first draw of a board reloaded since
export function knowTerminal(term: string | undefined) {
  asked = true
  look.pictures = drawsPictures(term)
}

// Only a session that draws in a terminal asks; any other keeps today's look
export function registerTerminal(on: On) {
  on('session.start', { surface: 'terminal' }, async ($, e, next) => {
    knowTerminal(await $.env.get('TERM_PROGRAM'))
    return next(e)
  })
}
