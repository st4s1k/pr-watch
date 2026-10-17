// devboard's board as plain text, borders and all, as the pane draws it (preview.txt is made with it):
//   node preview.mjs <a read, as progress.mjs --json prints it> <columns> [sessions] [log] [errors] [watch] [watchbugs] [tools] [folded]
//     [only=<card key>] [select=<list>]
//     [bars=one|two]
//     [suite=<a suite log file, as the tests job writes it>]
// Node cannot run the board's components (they are TSX), so the plugin draws the pane itself: a copy of it in a temp
// folder, with a test that mounts the pane for this JSON (tests/kit.tsx's stubs), run by `claude plugin test`; its
// drawing is then laid out here as text. Colours, tints and motion do not show; only= draws one card at the width the
// board gives it; select= draws a list as clicked (queue, bugs, tools, released), its border heavy where the pane tints
// it; suite= presses Log on the Tests job card and draws the suite log's own pane, read from that log; `folded` folds
// every card that is open at first, so each card shows its title line with its status.
// Bars are drawn as the pane draws them, one row of ━ with its marks (paint.ts); bars=two shows the look tried in 0.6.4,
// ▄ over ▀.
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { frame, height as layoutHeight, inFlow, isRow, natural, placeAll, textOf } from './hooks/layout.ts'
import { hex, PALETTES } from './hooks/palette.ts'

const [file, cols, ...flags] = process.argv.slice(2)
const W = Number(cols)
const flag = (name) => (flags.find((f) => f.startsWith(name + '=')) || '').slice(name.length + 1)
const STYLE = flag('bars') === 'two' ? 'two' : 'one'
const suite = flag('suite')

// The pane as the plugin draws it, through `claude plugin test` on a copy of the plugin
function drawPane(data) {
  const here = dirname(fileURLToPath(import.meta.url))
  const copy = mkdtempSync(join(tmpdir(), 'devboard-preview-'))
  const presses = flags.map((f) => ({ log: 'log', watch: 'watch', watchbugs: 'watch-bugs' })[f]).filter(Boolean)   // the cards their buttons open
  const titles = flags.map((f) => ({ sessions: 'sessions', errors: 'errors', tools: 'devtools-title' })[f]).filter(Boolean)   // the folds to open
  try {
    for (const part of ['.claude-plugin/plugin.json', 'hooks', 'types', 'tests/kit.tsx']) cpSync(join(here, part), join(copy, part), { recursive: true })
    mkdirSync(join(copy, 'tests'), { recursive: true })
    writeFileSync(join(copy, 'tests', 'preview.test.ts'), `import { test } from 'claude-code/testing'
import { FIRST_FOLDED, FOLDS } from '../hooks/folds.ts'
import { click, clickTitle, opened, pane, stubs } from './kit.tsx'
test('preview', async ($, on) => {
  const { calls } = stubs(on, [${JSON.stringify(data)}] as never, { suite: ${suite ? JSON.stringify(readFileSync(suite, 'utf8')) : 'undefined'} })
  const ui = await opened($, ${W + 4})
  for (const key of ${JSON.stringify(presses)}) await ui.press({ key })
  for (const key of ${JSON.stringify(titles)}) await clickTitle(ui, key)
  const own = ['queue', 'bugs', 'tools', 'released', 'done', 'devtools', 'runners', 'settings']   // their title words have a layer of their own
  if (${JSON.stringify(flags.includes('folded'))}) {
    for (const card of FOLDS.filter((c) => !FIRST_FOLDED.includes(c))) {
      const key = own.includes(card) ? card + '-title' : card
      if (await ui.find({ key: 'hit-' + key })) await clickTitle(ui, key)
    }
  }
  if (${JSON.stringify(flag('select'))}) await click(ui, ${JSON.stringify(flag('select'))})
  const gate: Record<string, unknown> = {}          // the boxes as they draw themselves
  for (const key of ['gate-box', 'resume-box']) if (await ui.find({ key })) gate[key] = await ui.drawn({ in: key })
  if (${JSON.stringify(!!suite)}) {
    await ui.press({ key: 't-log' })
    const log = await $.ui.mount({ ...pane(${W + 4}), requestId: 'suitelog', surface: 'terminal' } as never)
    console.log('PREVIEW ' + JSON.stringify({ tree: await log.drawn(), gate: null, status: calls.status.at(-1) }))
    return
  }
  console.log('PREVIEW ' + JSON.stringify({ tree: await ui.drawn(), gate, status: calls.status.at(-1) }))
})
`)
    const run = spawnSync('claude', ['plugin', 'test', copy], { encoding: 'utf8' })
    const out = (run.stdout || '') + (run.stderr || '')
    const line = out.split('\n').find((l) => l.startsWith('PREVIEW '))
    if (!line) throw new Error('the pane was not drawn:\n' + out)
    return JSON.parse(line.slice(8))
  } finally {
    rmSync(copy, { recursive: true, force: true })
  }
}

const len = (s) => [...s].length
const SELECTED = new Set(Object.values(PALETTES).map((p) => hex(p.blue)))   // a selected list's edge: drawn heavy
const padTo = (s, w) => s + ' '.repeat(Math.max(0, w - len(s)))
const kids = (n) => (n.children || []).filter((c) => typeof c !== 'string')
const absolute = (n) => kids(n).filter((c) => c.props?.position === 'absolute')

// A Raster's characters, row by row, as the pane draws them; bars=two draws a bar (not a spinner, a dot or a title) the
// 0.6.4 way: its body ▄ over a row of ▀ where it stands on a line of its own, the off stretch dashed, its marks kept
function rasterRows(n, onItsOwn) {
  const bytes = Buffer.from(n.props.cells, 'base64')
  const words = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.length / 4)
  const chars = Array.from({ length: words.length / 3 }, (_, i) => String.fromCodePoint(words[i * 3]))
  if (/^(spin|dot|shine)-/.test(n.props.key)) return [chars.join('')]
  if (STYLE !== 'two') return [chars.join('')]
  const glyph = (ch, i, row) => (ch === ' ' ? ' ' : '┃┊┇'.includes(ch) ? ch : ch === '╌' && i % 2 ? ' ' : row ? '▀' : '▄')
  return (STYLE === 'two' && onItsOwn ? [0, 1] : [0]).map((row) => chars.map((ch, i) => glyph(ch, i, row)).join(''))
}

// layout.ts's height, with the bars as tall as the preview draws them
function height(n, onItsOwn = true) {
  if (n.type === 'Raster') return rasterRows(n, onItsOwn).length
  if (n.type !== 'Box' || typeof n.props?.height === 'number') return layoutHeight(n)
  const hs = inFlow(n).map((c) => height(c, !isRow(n)))
  return (isRow(n) ? Math.max(0, ...hs) : hs.reduce((a, b) => a + b, 0)) + 2 * frame(n).y
}

// What lies over a block where it takes its own clicks (a button, a dropdown's face, the gate's and the resume line's
// boxes) put back into the room its line keeps for it, so it is drawn in place whatever the bars' height
function unlift(n, boxes) {
  kids(n).forEach((c) => unlift(c, boxes))
  const said = (b) => (b.props.plain ? b.props.label : '[ ' + b.props.label + ' ]')
  const over = absolute(n).map((a) => ({ a, inner: kids(a)[0] })).map(({ a, inner }) => ({ a,
    text: inner?.type === 'Button' ? said(inner) : boxes?.[inner?.props?.key] ? textOf(boxes[inner.props.key]) : '' }))
    .filter((o) => o.text)
  if (!over.length) return
  const placed = placeAll(n, n.props.width)
  for (const { a, text } of over) {
    const room = placed.filter((p) => p.top === a.props.top && p.left === a.props.left && p.node !== n && !inFlow(p.node).length).at(-1)
    if (room) Object.assign(room.node, { type: 'Text', props: {}, children: [text] })
  }
}

// The lines an element draws in `w` columns; `h`, the height a Box stretches to (beside a taller one, or growing into
// the end of its column)
function render(n, w, h = 0, onItsOwn = true) {
  if (n.type === 'Text') return [padTo(textOf(n), w)]
  if (n.type === 'Raster') return rasterRows(n, onItsOwn).map((l) => padTo(l, w))
  if (n.type === 'Button') return [padTo(n.props.plain ? n.props.label : '[ ' + n.props.label + ' ]', w)]   // a dropdown's face plain
  if (n.type !== 'Box') return [padTo('', w)]
  const own = typeof n.props?.width === 'number' ? n.props.width : w
  const x = frame(n).x
  const inner = own - 2 * x
  const room = Math.max(h, height(n)) - 2 * frame(n).y
  const body = isRow(n) ? renderRow(n, inner, room) : renderColumn(n, inner, room)
  while (body.length < room) body.push('')
  const [tl, hz, tr, vt, bl, br] = SELECTED.has(String(n.props.borderColor || '')) ? [...'┏━┓┃┗┛'] : [...'╭─╮│╰╯']
  const out = x ? [tl + hz.repeat(own - 2) + tr, ...body.map((l) => vt + ' ' + padTo(l, inner) + ' ' + vt), bl + hz.repeat(own - 2) + br] : body
  return out.map((l) => padTo(l, own))
}

function renderColumn(n, w, h) {
  const items = inFlow(n)
  const rest = h - items.slice(0, -1).reduce((a, c) => a + height(c), 0)
  return items.flatMap((c, i) => render(c, w, i === items.length - 1 && c.props?.flexGrow ? rest : 0))
}

function renderRow(n, w, h) {
  const items = inFlow(n)
  const gap = n.props?.columnGap || 0
  const fixed = items.reduce((a, c) => a + (c.props?.flexGrow ? 0 : natural(c)), 0) + gap * Math.max(0, items.length - 1)
  const widths = items.map((c) => (c.props?.flexGrow ? Math.max(0, w - fixed) : natural(c)))
  const parts = items.map((c, i) => render(c, widths[i], c.type === 'Box' ? h : 0, false))
  return Array.from({ length: Math.max(0, ...parts.map((p) => p.length)) }, (_, r) =>
    parts.map((p, i) => padTo(p[r] || '', widths[i])).join(' '.repeat(gap)))
}

const find = (n, key) => (n.props?.key === key ? n : kids(n).map((c) => find(c, key)).find(Boolean))
const { tree, gate, status } = drawPane(JSON.parse(readFileSync(file, 'utf8')))
unlift(tree, gate)
const only = flag('only')
const node = only ? find(tree, 'w-' + only) || find(tree, only) : find(tree, suite ? 'suite' : 'board')
const lines = render(node, node.props?.width || W).map((l) => l.replace(/\s+$/, ''))
const widest = Math.max(...lines.map(len))
console.log(lines.join('\n'))
console.log(`-- ${W} columns, widest line ${widest}${widest > W ? '  TOO WIDE' : ''}`)
console.log('status: ' + status)
