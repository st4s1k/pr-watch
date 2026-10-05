// devboard's board as plain text, borders and all, by the same layout code the pane uses (preview.txt is made with
// it): node preview.mjs <progress.py --json file> <columns> [sessions] [log] [only=<card key>] [select=<list>].
// Colours, tints and motion do not show; only= draws one card (tests, flight, usage, next, …) at the width the board
// gives it; select= draws a list as clicked (next, bugs, released), its border heavy where the pane tints it.
import { readFileSync } from 'node:fs'
import { board, statusLine } from './hooks/words.js'
import { journeyCells, usageCells, miniCells, thick, BAR, PALETTES } from './hooks/paint.js'
import { face } from './hooks/gatebox.js'
import { height } from './hooks/layout.js'

const [file, cols, ...flags] = process.argv.slice(2)
const d = JSON.parse(readFileSync(file, 'utf8'))
const W = Number(cols)
const len = (s) => [...s].length
const padTo = (s, w) => s + ' '.repeat(Math.max(0, w - len(s)))
const p = PALETTES.dark
// A bar as text, its rows as the Raster draws them (bars=one|two picks the style, else hooks/paint.js's BAR)
const STYLE = ((process.argv.find((a) => a.startsWith('bars=')) || '').slice(5)) || BAR
function paintRows(draw, columns) {
  if (draw.kind === 'shimmer') return [draw.text]
  const cells = draw.kind === 'journey' ? journeyCells(draw.shape, p, 0) : draw.kind === 'usage' ? usageCells(draw.usage, columns, p)
    : miniCells(draw.fraction, columns, p)
  return thick(cells, (draw.rows || 1) > 1 ? STYLE : 'one').map((row) => row.map((c) => c[0]).join(''))
}
const paintText = (draw, columns) => paintRows(draw, columns)[0]
// h: the height a card stretches to (a card in a row, or the growing last card of a column in a row)
function render(n, w, h = 0) {
  let out
  switch (n.k) {
    case 'line': {
      const box = (x) => Object.values(face(x.props.points, null, x.props.on)).join('')
      let s = n.segs.map((x) => (x.client ? box(x) : x.draw ? paintText(x.draw, x.columns) : x.paint ? (x.paint === 'spin' ? '⠋' : '●') : x.t)).join('')
      const b = (n.buttons || []).map((x) => '[ ' + x.label + ' ]')
      if (b.length) s = padTo(s, w - b.reduce((k, x) => k + len(x) + 1, 0)) + b.map((x) => ' ' + x).join('')
      out = [s]; break
    }
    case 'gap': out = ['']; break
    case 'paint': out = paintRows({ ...n.draw, rows: STYLE === 'two' ? n.draw.rows : 1 }, n.columns); break
    case 'col': {
      const rest = h ? h - n.children.slice(0, -1).reduce((a, c) => a + height(c), 0) : 0
      out = n.children.flatMap((c, i) => render(c, n.width || w, i === n.children.length - 1 && c.grow ? rest : 0)); break
    }
    case 'card': {
      const iw = n.width - 4
      const inner = n.children.flatMap((c) => render(c, iw))
      while (inner.length + 2 < h) inner.push('')
      const [tl, hz, tr, vt, bl, br] = n.selected ? [...'┏━┓┃┗┛'] : [...'╭─╮│╰╯']
      out = [tl + hz.repeat(n.width - 2) + tr, ...inner.map((l) => vt + ' ' + padTo(l, iw) + ' ' + vt), bl + hz.repeat(n.width - 2) + br]
      w = n.width; break
    }
    case 'row': {
      const widths = n.children.map((c) => c.width)
      const tall = Math.max(...n.children.map(height))
      const parts = n.children.map((c, i) => render(c, widths[i], c.k === 'card' || c.k === 'col' ? tall : 0))
      out = Array.from({ length: tall }, (_, r) => parts.map((x, i) => padTo(x[r] || '', widths[i])).join(' '.repeat(n.gap || 0)))
      break
    }
  }
  return out.map((l) => padTo(l, w))
}
const find = (n, key) => (n.key === key ? n : (n.children || []).map((c) => find(c, key)).find(Boolean))
const selected = (flags.find((f) => f.startsWith('select=')) || '').slice(7) || null
const laid = board(d, W, { sessions: flags.includes('sessions'), log: flags.includes('log'), selected })
const only = (flags.find((f) => f.startsWith('only=')) || '').slice(5)
const oneRow = (n) => { if (n.k === 'paint' && STYLE === 'one') n.rows = 1; (n.children || []).forEach(oneRow) }
oneRow(laid)
const node = only ? find(laid, only) : laid
const lines = render(node, node.width || W).map((l) => l.replace(/\s+$/, ''))
const widest = Math.max(...lines.map(len))
console.log(lines.join('\n'))
console.log(`-- ${W} columns, widest line ${widest}${widest > W ? '  TOO WIDE' : ''}`)
console.log('status: ' + statusLine(d))
