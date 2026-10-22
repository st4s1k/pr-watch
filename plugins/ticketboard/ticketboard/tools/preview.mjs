// tools/preview.mjs: the board's pane on the fixture (made-up data) as one HTML page on stdout, for PR Watch's pictures
// (docs/development/make-screenshots.sh shoots it: the Extras row's preview, dashboard/img/ticketboard-preview.png).
//   node tools/preview.mjs [columns]       default 80 columns; the story, next, subtasks, branches and acceptance cards
import { allRows, board } from '../hooks/lines.ts'
import BOARD from '../tests/fixture/board.js'

const columns = Number(process.argv[2]) || 80
const ROWS = 26                                   // the cards above the Jira card
const COLOUR = { blue: '#7aa2ff', green: '#5fd38d', amber: '#e5b567', red: '#f07178', magenta: '#c792ea', cyan: '#5ccfe6' }
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

const span = (seg) => {
  if ('btn' in seg) return `<span class="d">${esc(seg.btn.label)}</span>`
  if ('paint' in seg) return seg.alt.map(span).join('')
  if (!('t' in seg)) return ''
  const style = [seg.c && COLOUR[seg.c] ? `color:${COLOUR[seg.c]}` : '', seg.b ? 'font-weight:700' : ''].filter(Boolean).join(';')
  return `<span${seg.d ? ' class="d"' : ''}${style ? ` style="${style}"` : ''}>${esc(seg.t)}</span>`
}

const rows = allRows(board(BOARD, columns, [])).slice(0, ROWS)
process.stdout.write(`<!doctype html><meta charset="utf-8"><style>
body { margin: 0; padding: 18px 20px; background: #16181b; color: #d6d9de; width: ${columns}ch; }
pre { margin: 0; font: 13px/1.45 ui-monospace, "SF Mono", Menlo, monospace; white-space: pre; }
.d { color: #7d8590; }
</style><pre>${rows.map((row) => row.segs.map(span).join('')).join('\n')}</pre>`)
