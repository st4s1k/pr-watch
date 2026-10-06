// The pane's input: what its Clients post (a hit layer's click or key, the gate's box), the wheel, Escape and the
// focus ring. A click on a list (Queue, Bugs, Tools, Released) selects it; a click anywhere else, Escape or a button lets
// it go. A selected list takes the wheel over it and the arrow and page keys, never the pane; with none selected the
// keys move the board. The gate's box shows each press at once; gate.json is written GATE_MS after the last of a run.
import type { EngineInterface, On } from 'claude-code'
import { PAD, paneRows } from './components/Pane.tsx'
import { gate, GATE_MS, gateJson, withGate, type GateValue } from './gate.ts'
import { MAX, MIN } from './gatebox.tsx'
import { boardRow, wheel } from './layout.ts'
import { isList, lengths, LISTS } from './lists.ts'
import { board, letGo, moveList, PANE, paths, select, statusText, view, wheelTo } from './state.ts'

const ROW: Record<string, number> = { up: -1, down: 1 }
const PAGE: Record<string, number> = { pageup: -1, pagedown: 1 }

// Shows the box's gate at once, and writes it a moment after the last press
function setGate($: EngineInterface, want: GateValue) {
  gate.want = want
  gate.seq += 1
  board.data = withGate(board.data, want)
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
  if (gate.timer) gate.timer.cancel()
  gate.timer = $.clock.after(GATE_MS, () => {
    gate.timer = null
    writeGate($)
  })
}

// One write at a time, the latest last, whole (a temp file, then a rename). A read of progress.py that began before
// the last write landed never puts the older gate back (gate.ts afterRead)
async function writeGate($: EngineInterface) {
  if (gate.writing) return gate.writing                // the write after it takes the latest
  gate.writing = (async () => {
    while (gate.written < gate.seq && gate.want) {
      const seq = gate.seq
      const path = board.tools + paths.gate
      try {
        await $.fs.write(path + '.tmp', gateJson(gate.want))
        const r = await $.process.run(['/bin/mv', '-f', path + '.tmp', path], { timeoutMs: 10000 })
        if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
        gate.written = seq
      } catch (err) {
        $.ui.toast('Could not save the gate: ' + (err instanceof Error ? err.message : String(err)))
        gate.want = null                               // the next read shows the gate as it is
        gate.written = gate.seq
      }
    }
  })().finally(() => { gate.writing = null })
  return gate.writing
}

// A scroll key while no list holds the keys: the window goes to a row marker (components/Pane.tsx)
function scrollBoard($: EngineInterface, key: string) {
  const to = boardRow(key, view.paneOffset, view.bodyRows, view.laid ? paneRows(view.laid) : 0)
  if (to !== null) $.ui.scroll({ in: PANE, to: { key: 'row-' + to }, block: 'start' }).catch(() => {})
}

// A hit layer posted: a click selects its list or lets the selected one go; a key moves the selected list, else the board
async function hit($: EngineInterface, key: string, d: { down?: boolean; key?: string }) {
  if (d.down) {
    if (isList(key) ? select(key, await $.clock.now()) : letGo()) $.ui.invalidate('ui.render')
  } else if (d.key) {
    const row = ROW[d.key]
    const page = PAGE[d.key]
    if (view.selected && (row || page)) {
      moveList(view.selected, row || (page || 0) * LISTS[view.selected].rows)
      $.ui.invalidate('ui.render')
    } else scrollBoard($, d.key)
  }
}

export function registerInput(on: On) {
  // A click elsewhere in the pane (the focus ring moves) lets the selected list go
  on('ui.focus', async ($, e, next) => {
    if (e.requestId === PANE && view.selected && e.origin && e.origin.kind === 'person' && (await $.clock.now()) - view.selectedAt > 400) {
      if (letGo()) $.ui.invalidate('ui.render')
    }
    return next(e)
  })

  on('ui.message', async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    const d = (e.data || {}) as { down?: boolean; key?: string; points?: unknown; on?: unknown }
    if (/^hit-/.test(e.element)) {
      await hit($, e.element.slice(4), d)
      return {}
    }
    if (e.element !== 'gate-box') return next(e)
    if (letGo()) $.ui.invalidate('ui.render')
    const points = Math.round(Number(d.points))
    if (!Number.isFinite(points) || points < MIN || points > MAX) return next(e)
    const want = { points, on: d.on !== false }
    const u = board.data?.usage
    if (!u || u.gate_points !== want.points || (u.gate_on !== false) !== want.on) setGate($, want)
    return { props: want }
  })

  // Escape while the pane has the keyboard lets a selected list go first; the next Escape closes the pane. (A close
  // hook answers { deny } or next: an empty answer is skipped, and the pane closes)
  on('ui.close', async ($, e, next) => {
    if (e.id === PANE && e.origin && e.origin.kind === 'person' && letGo()) {
      $.ui.invalidate('ui.render')
      return { deny: 'the selected list let go first' }
    }
    if (e.id === PANE) board.isOpen = false
    return next(e)
  })

  // Once a list is selected, the wheel over it moves it a row (no faster than one every STEP_MS); otherwise, or
  // elsewhere, the pane scrolls as usual
  on('ui.scroll', async ($, e, next) => {
    if (e.requestId !== PANE || !view.laid || !view.selected) return next(e)
    const now = await $.clock.now()
    const to = wheel({ board: view.laid, cols: view.laidCols, pointer: e.pointer, offset: view.paneOffset, pad: PAD, lists: lengths(board.data),
      tops: view.tops, by: e.by, now, last: view.lastWheel, selected: view.selected })
    if (to === null) return next(e)
    if (wheelTo(to.key, to.to, now)) $.ui.invalidate('ui.render')
    return {}
  })
}
