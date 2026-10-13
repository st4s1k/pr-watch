// Which terminal the board draws in, asked once per session: one that draws block glyphs with no seam and pictures
// gets block bars and the week as a chart (specs/board-ghostty.md); every other keeps the box-drawing bars. The
// maintainer, 2026-10-09: "but the question is what will happen in other terminal apps". Each session reads its own:
// its TERM_PROGRAM, else, for the block bars only, Ghostty's own GHOSTTY_RESOURCES_DIR. A session Claude Code's daemon
// runs (claude bg-spare) keeps that and not TERM_PROGRAM, and there Claude Code shows a picture's words, not the
// picture: block bars, the week as one row (the maintainer, 2026-10-14: "for some reason usage graph is gone")
import type { On } from 'claude-code'
import { look } from './state.ts'

// Tried by the maintainer on 2026-10-09: Ghostty draws ▄ and ▏ with no seam and shows pictures; IntelliJ's terminal
// and Terminal.app show seams between cells and rows and no pictures. kitty can join once tried
const PICTURE_TERMINALS = ['ghostty']

// Pictures: its TERM_PROGRAM, as Claude Code itself goes by
export const drawsPictures = (term: string | undefined) => PICTURE_TERMINALS.includes(term || '')
// Block bars: the same, else Ghostty's own variable; another terminal's TERM_PROGRAM wins (tmux in Ghostty says tmux)
export const drawsBlocks = (term: string | undefined, ghostty?: string) => (term ? drawsPictures(term) : !!ghostty)

// Only a session that draws in a terminal asks; any other keeps today's look
export function registerTerminal(on: On) {
  on('session.start', { surface: 'terminal' }, async ($, e, next) => {
    const term = await $.env.get('TERM_PROGRAM')
    look.pictures = drawsPictures(term)
    look.blocks = drawsBlocks(term, await $.env.get('GHOSTTY_RESOURCES_DIR'))
    return next(e)
  })
}
