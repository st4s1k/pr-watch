// /devboard full asks for the terminal's height, but Claude Code keeps the height a pane was last resized to by hand
// (~/.claude.json's pluginPanes.inlineRows, one for every pane), and that wins over any size asked: the board stayed 21
// rows tall and /devboard full seemed to do nothing (the maintainer, 2026-10-15: "command /devboard full doesn't do
// anything"). The board cannot undo it; it says so
import type { EngineInterface } from 'claude-code'

// What to say, for ~/.claude.json's text and the rows asked: '' when no smaller height is kept
export function keptNote(text: string, asked: number) {
  let rows: unknown
  try {
    rows = JSON.parse(text)?.pluginPanes?.inlineRows
  } catch (err) {
    return ''
  }
  if (typeof rows !== 'number' || rows <= 0 || rows >= asked) return ''
  return 'The board stays ' + rows + ' rows tall: Claude Code keeps the height a pane was last resized to. ' +
    'Resize the pane by hand to make it taller.'
}

export async function tellKeptHeight($: EngineInterface, asked: number) {
  try {
    const note = keptNote(String(await $.fs.read((await $.env.get('HOME')) + '/.claude.json')), asked)
    if (note) $.ui.toast(note)
  } catch (err) {
    // no file: no height kept
  }
}
