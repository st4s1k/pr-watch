// The pane's input: what its Clients post (a hit layer's click or key, the gate's box), the wheel, Escape and the
// focus ring. A click on a card's title line folds or opens the card (headclick.ts), kept for the next sessions
// (foldsio.ts). A click on a list (Queue, Bugs, Tools, Released) selects it; a click anywhere else, Escape or a button
// lets it go; a folded list is never selected; a click on a hit layer or the gate's box shuts an open dropdown too
// (dropdownio.ts the rest). A selected list takes the wheel over it and the arrow and page keys, never the pane; with
// none selected the keys move the board. The gate's box shows each press at once; gate.json is written GATE_MS after
// the last of a run. The gate's boxes set the number of the choice picked (gate.ts FIELD, the curves' in gatefields.ts: the work days' share, the
// share kept, the pause points, the budget, the rate); the calendar's second box the gap; the row's dropdown picks
// the choice (setGateMode).
import type { EngineInterface, On } from 'claude-code'
import { PAD, paneRows } from './components/Pane.tsx'
import { folded, keptWith } from './folds.ts'
import { FOLDS_KEY } from './foldsio.ts'
import { gate, GATE_MS, gateJson, gateNow, isMode, withGate, type GateValue } from './gate.ts'
import { boxFor, isBox, snap } from './gatefields.ts'
import { MIN } from './gatelimits.ts'
import { headAt } from './headclick.ts'
import { boardRow, wheel } from './layout.ts'
import { keepPicks } from './listsio.ts'
import { isDone, isParked, isQueue, listOf, type ListKey, type QueueKey } from './lists.ts'
import { askNow, buildNowHere } from './nowio.ts'
import { parkHere, unparkHere } from './parkio.ts'
import { board, changedByPress, clicked, closes, fold, letGo, moveList, PANE, paths, pickDay, shown, statusText, view, wheelTo } from './state.ts'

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
    void writeGate($)
  })
}

// What builds may use, picked on the "Builds may use" row's dropdown (components/BuildsMay.tsx): the mode changes, every
// number of every choice stays
export function setGateMode($: EngineInterface, mode: string) {
  const was = gateNow(board.data?.usage)
  if (board.data?.usage && isMode(mode) && mode !== was.mode) setGate($, { ...was, mode })
}

// One write at a time, the latest last, whole (a temp file, then a rename). A read of run-queue.sh progress that began before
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

// A queue's, a Done's, a Released's or a Parked part's row whose title is under the pointer (queuehit.tsx, rowhit.tsx), or none (''): the
// row drawn with the whole title, a Parked row with its [ Unpark ] too
function hoverHere($: EngineInterface, list: ListKey, title: string) {
  if ((view.hovers[list] ?? '') === title) return
  view.hovers = { ...view.hovers, [list]: title || undefined }
  $.ui.invalidate('ui.render')
}

// A plain card's cut line under the pointer (rowhit.tsx, layers.tsx), keyed in the card, or none (''): drawn whole. A leave
// that comes after the next card's enter is not this card's to take
function lineHere($: EngineInterface, card: string, line: string) {
  if (!line && view.line?.card !== card) return
  if (view.line?.card === card && view.line.line === line) return
  view.line = line ? { card, line } : undefined
  $.ui.invalidate('ui.render')
}

// The pointer on a day of the week chart (dayhit.tsx: the day's first hour in ms, -1 away): the chart lights it and gives its numbers
function dayHere($: EngineInterface, at: number) {
  const day = at < 0 ? null : at
  if (view.dayHover === day) return
  view.dayHover = day
  $.ui.invalidate('ui.render')
}

// A click on a day of the week chart: the Day view opens on it, kept for the next sessions (listsio.ts)
async function dayPicked($: EngineInterface, ms: number) {
  clicked(null, 0)
  pickDay(ms)
  $.ui.invalidate('ui.render')
  await keepPicks($)
}

type Posted = { down?: boolean; y?: unknown; key?: string; pauseAt?: unknown; previewAt?: unknown; hoverAt?: unknown; parkAt?: unknown
  unparkAt?: unknown; nowAt?: unknown; nowYes?: unknown; nowNo?: unknown; dayAt?: unknown; dayPick?: unknown }

async function hit($: EngineInterface, key: string, d: Posted) {
  if (key === 'week' && typeof d.dayAt === 'number') return dayHere($, d.dayAt)
  if (key === 'week' && typeof d.dayPick === 'number') return dayPicked($, d.dayPick)
  const list = listOf(key)
  if (typeof d.pauseAt === 'string' && list && isQueue(list)) return pauseHere($, list, d.pauseAt)
  if (typeof d.parkAt === 'string' && list && isQueue(list)) return parkHere($, list, d.parkAt)
  if (typeof d.nowAt === 'string' && list && isQueue(list)) return askNow($, list, d.nowAt)
  if (typeof d.nowNo === 'string' && list && isQueue(list)) return askNow($, list, '')
  if (typeof d.nowYes === 'string' && list && isQueue(list)) return buildNowHere($, list, d.nowYes)
  if (typeof d.unparkAt === 'string' && list && isParked(list)) return unparkHere($, list, d.unparkAt)
  if (typeof d.hoverAt === 'string' && list && (isParked(list) || isDone(list) || list === 'released')) return hoverHere($, list, d.hoverAt)
  if (typeof d.hoverAt === 'string' && list && isQueue(list)) {
    hoverHere($, list, d.hoverAt)
    if (typeof d.previewAt !== 'string') return
  }
  if (typeof d.previewAt === 'string' && list && isQueue(list)) return previewHere($, list, d.previewAt)
  if (typeof d.hoverAt === 'string' && !list) return lineHere($, key, d.hoverAt)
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
    const d = (e.data || {}) as Posted & { points?: unknown }
    if (/^hit-/.test(e.element)) {
      await hit($, e.element.slice(4), d)
      return {}
    }
    if (!isBox(e.element)) return next(e)
    if (clicked(null, 0)) $.ui.invalidate('ui.render')
    const u = board.data?.usage
    const was: GateValue = gateNow(u)
    const box = boxFor(e.element, was)
    const n = box ? snap(Number(d.points), box.step) : Number.NaN
    if (!box || !Number.isFinite(n) || n < Math.max(MIN, box.low) || n > box.max) return next(e)
    const want = { ...was, [box.field]: n }
    if (!u || JSON.stringify(want) !== JSON.stringify(was)) setGate($, want)
    return { props: { points: n, on: true, max: box.max, bare: true, ...(box.step === 1 ? {} : { step: box.step }) } }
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
