// The pane's input: what its Clients post (a hit layer's click or key, the gate's box), the wheel, Escape and the
// focus ring. A click on a card's title line folds or opens the card (headclick.ts), kept for the next sessions
// (foldsio.ts). A click on a list (Queue, Bugs, Tools, Released) selects it; a click anywhere else, Escape or a button
// lets it go; a folded list is never selected; a click on a hit layer or the gate's box shuts an open dropdown too
// (dropdownio.ts the rest). A selected list takes the wheel over it and the arrow and page keys, never the pane; with
// none selected the keys move the board. The gate's box shows each press at once; gate.json is written GATE_MS after
// the last of a run. In budget mode the gate's box sets the builds' budget, 0 to 100 %; the gate row's dropdown picks
// the mode (setGateMode).
import type { EngineInterface, On } from 'claude-code'
import { PAD, paneRows } from './components/Pane.tsx'
import { folded, keptWith } from './folds.ts'
import { FOLDS_KEY } from './foldsio.ts'
import { BUDGET, gate, GATE_MS, gateJson, gateNow, withGate, type GateValue } from './gate.ts'
import { MAX, MIN, TOP } from './gatebox.tsx'
import { headAt } from './headclick.ts'
import { boardRow, wheel } from './layout.ts'
import { isQueue, listOf, type QueueKey } from './lists.ts'
import { board, changedByPress, clicked, closes, fold, letGo, moveList, PANE, paths, shown, statusText, view, wheelTo } from './state.ts'

const ROW: Record<string, number> = { up: -1, down: 1 }
const PAGE: Record<string, number> = { pageup: -1, pagedown: 1 }

// Shows the box's gate at once, and writes it a moment after the last press
function setGate($: EngineInterface, want: GateValue) {
  gate.want = want
  gate.seq += 1
  gate.settling = true
  board.data = withGate(board.data, want)
  changedByPress()
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
  if (gate.timer) gate.timer.cancel()
  gate.timer = $.clock.after(GATE_MS, () => {
    gate.timer = null
    gate.settling = false
    $.ui.invalidate('ui.render')                       // the charts draw the new gate now, the write still to come
    writeGate($)
  })
}

// The gate's mode, picked on its row's dropdown (Usage.tsx): the builds' budget (BUDGET to start; the maintainer,
// 2026-10-14: "A", 40 %) or the pause line, every other number kept
export function setGateMode($: EngineInterface, mode: string) {
  const was = gateNow(board.data?.usage)
  const budget = mode === 'budget' ? was.budget ?? BUDGET : null
  if (board.data?.usage && budget !== was.budget) setGate($, { ...was, budget })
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
  })().finally(() => {
    gate.writing = null
    $.ui.invalidate('ui.render')
  })
  return gate.writing
}

// A scroll key while no list holds the keys: the window goes to a row marker (components/Pane.tsx)
function scrollBoard($: EngineInterface, key: string) {
  const to = boardRow(key, view.paneOffset, view.bodyRows, view.laid ? paneRows(view.laid) : 0)
  if (to !== null) $.ui.scroll({ in: PANE, to: { key: 'row-' + to }, block: 'start' }).catch(() => {})
}

// A click on a card's title line, at row `y` of the layer `key`: the card folds or opens (an open dropdown shuts, a
// selected list lets go); false when it is not one
async function foldAt($: EngineInterface, key: string, y: unknown) {
  const card = view.laid && typeof y === 'number' ? headAt(view.laid, key, y, view.paneOffset - PAD.y) : null
  if (!card) return false
  clicked(null, 0)
  fold(card)
  $.ui.invalidate('ui.render')
  try {                                               // kept for the next sessions (foldsio.ts reads it): this card only,
    await $.store.set(FOLDS_KEY, keptWith(await $.store.get(FOLDS_KEY), card, view.folds))   // another session's kept
  } catch (err) {
    // no store: kept until the next reload only
  }
  return true
}

// A hit layer posted: a click on a card's title line folds it; else it shuts an open dropdown, and selects its list (a
// folded one never) or lets the selected one go; a key moves the selected list, else the board
// A queue's "pause here" (queuehit.tsx: a click on an item's number or its pause here's row, or on its pause line's ×):
// run-queue.sh pause-at <list> <title> (runner/ts/pauseat.ts), that runner pausing before the item; '' takes it away.
// Shown at once; a read that ran across it is dropped (changedByPress)
async function pauseHere($: EngineInterface, list: QueueKey, title: string) {
  if (board.data) board.data = { ...board.data, pause_at: { ...board.data.pause_at, [list]: title || undefined } }
  view.previews = { ...view.previews, [list]: undefined }
  changedByPress()
  $.ui.invalidate('ui.render')
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, 'pause-at', list, ...(title ? [title] : [])],
      { cwd: board.tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || r.stdout.trim() || 'exit ' + r.exitCode)
  } catch (err) {
    $.ui.toast('Could not set the pause here: ' + (err instanceof Error ? err.message : String(err)))
  }
}

// A queue's pause here under the pointer (queuehit.tsx), or none (''): a row of its own right before that item
function previewHere($: EngineInterface, list: QueueKey, title: string) {
  if ((view.previews[list] ?? '') === title) return
  view.previews = { ...view.previews, [list]: title || undefined }
  $.ui.invalidate('ui.render')
}

// A queue's item whose title is under the pointer (queuehit.tsx), or none (''): its row drawn with the whole title
function hoverHere($: EngineInterface, list: QueueKey, title: string) {
  if ((view.hovers[list] ?? '') === title) return
  view.hovers = { ...view.hovers, [list]: title || undefined }
  $.ui.invalidate('ui.render')
}

type Posted = { down?: boolean; y?: unknown; key?: string; pauseAt?: unknown; previewAt?: unknown; hoverAt?: unknown }

async function hit($: EngineInterface, key: string, d: Posted) {
  const list = listOf(key)
  if (typeof d.pauseAt === 'string' && list && isQueue(list)) return pauseHere($, list, d.pauseAt)
  if (typeof d.hoverAt === 'string' && list && isQueue(list)) {
    hoverHere($, list, d.hoverAt)
    if (typeof d.previewAt !== 'string') return
  }
  if (typeof d.previewAt === 'string' && list && isQueue(list)) return previewHere($, list, d.previewAt)
  if (d.down) {
    if (await foldAt($, key, d.y)) return
    if (clicked(list && !folded(view.folds, list) ? list : null, await $.clock.now())) $.ui.invalidate('ui.render')
  } else if (d.key) {
    const row = ROW[d.key]
    const page = PAGE[d.key]
    if (view.selected && (row || page)) {
      moveList(view.selected, row || (page || 0) * shown()[view.selected].rows)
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
    const d = (e.data || {}) as Posted & { points?: unknown; on?: unknown }
    if (/^hit-/.test(e.element)) {
      await hit($, e.element.slice(4), d)
      return {}
    }
    if (e.element !== 'gate-box' && e.element !== 'resume-box' && e.element !== 'keep-box') return next(e)
    if (clicked(null, 0)) $.ui.invalidate('ui.render')
    const u = board.data?.usage
    const was: GateValue = gateNow(u)
    const budget = e.element === 'gate-box' && was.budget != null       // budget mode: the gate's box sets the budget
    const n = Math.round(Number(d.points))
    if (!Number.isFinite(n) || n < MIN || n > (budget ? TOP : MAX)) return next(e)
    // the gate's box sets the points and the gate's switch, the gap kept; the resume line's box sets the gap under
    // them and its own switch; the keep box the share kept for your own work and its switch, in both modes
    if (e.element === 'keep-box') {
      const kept = { ...was, keep: n, keepOn: d.on !== false }
      if (!u || JSON.stringify(kept) !== JSON.stringify(was)) setGate($, kept)
      return { props: { points: kept.keep, on: kept.keepOn } }
    }
    const want = budget ? { ...was, budget: n, on: d.on !== false } : e.element === 'gate-box' ? { ...was, points: n, on: d.on !== false }
      : { ...was, gap: Math.min(n, was.points), resume: d.on !== false }
    if (!u || JSON.stringify(want) !== JSON.stringify(was)) setGate($, want)
    return { props: budget ? { points: want.budget, on: want.on, max: TOP } : e.element === 'gate-box' ? { points: want.points, on: want.on }
      : { points: want.gap, on: want.resume, max: want.points } }
  })

  // The pane's ✕ or Escape: an open dropdown shuts first, then a selected list lets go; the next closes the pane
  // (state.ts closes). (A close hook answers { deny } or next: an empty answer is skipped, and the pane closes)
  on('ui.close', async ($, e, next) => {
    if (closes(e.id, e.origin?.kind === 'person')) {
      if (e.id === PANE) $.ui.status(statusText())    // closed: the line stays only where the session's name keeps it
      return next(e)
    }
    $.ui.invalidate('ui.render')
    return { deny: 'the selected list let go first' }
  })

  // Once a list is selected, the wheel over it moves it a row (no faster than one every STEP_MS); otherwise, or
  // elsewhere, the pane scrolls as usual
  on('ui.scroll', async ($, e, next) => {
    if (e.requestId !== PANE || !view.laid || !view.selected) return next(e)
    const now = await $.clock.now()
    const to = wheel({ board: view.laid, cols: view.laidCols, pointer: e.pointer, offset: view.paneOffset, pad: PAD, lists: shown(),
      tops: view.tops, by: e.by, now, last: view.lastWheel, selected: view.selected })
    if (to === null) return next(e)
    if (wheelTo(to.key, to.to, now)) $.ui.invalidate('ui.render')
    return {}
  })
}
