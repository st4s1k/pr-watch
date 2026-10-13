// The Sessions card scrolls as devboard's lists do (the maintainer, 2026-10-08: "there are too many sessions on screen
// add spoiler in the card and scrolling", then "yes, with the wheel too, like devboard"). ▲ ▼ select it and move it a
// page; "▸ N ended" unfolds the ended conversations. A click in it (its hit layer, hit.tsx) selects it, its edge blue:
// then the wheel over it moves it a session a step, no faster than one every STEP_MS, and the arrow and page keys a
// session or a page; at its ends it keeps them, so the pane does not scroll. A click elsewhere or another button lets
// it go, and so does Escape (the next one closes the pane). With it not selected, the pane scrolls as usual. A click
// anywhere off it lands on a hit layer too, the pane's own under everything (the maintainer: "clicking out of the card
// should deselect same as devboard"); a layer holding the keyboard then moves the pane with the scroll keys.
import type { EngineInterface, On } from 'claude-code'
import { FOLD_KEY, headClick } from './fold.ts'
import { board as layout, cardBox, height } from './lines.ts'
import type { BoardNode } from './rows/text.ts'
import { clampTop, scrolled, SHOWN } from './rows/sessions.ts'
import { board, PANE, sessionsView as sv, viewNow } from './state.ts'

export const STEP_MS = 90
const KEYS: Record<string, number> = { up: -1, down: 1, pageup: -SHOWN, pagedown: SHOWN }
const OURS = new Set(['hit-sessions', 'sess-up', 'sess-down'])     // the focus landing on these keeps the card selected

// What a wheel tick does to the card: its new first session, or null when the pane scrolls as usual (not selected, the
// wheel elsewhere, a list short enough to show whole). Over the card it moves a session a step, whatever the tick's
// size; an arrow (no pointer, `by` ±1) a session, a page key a page. `box` is the card in the pane's body, `offset` the
// pane's scroll when it was drawn, `now` and `last` the time now and of the last move. Pure.
export type Tick = {
  by: number; pointer?: { row: number; column: number }; box: { top: number; left: number; width: number; height: number } | null
  offset: number; n: number; top: number; now: number; last: number; selected: boolean
}
export function wheel(t: Tick): number | null {
  if (!t.selected || t.n <= SHOWN) return null
  const to = (step: number) => clampTop(t.top + step, t.n)
  if (!t.pointer) return to(Math.abs(t.by) > 1 ? Math.sign(t.by) * SHOWN : Math.sign(t.by))
  const row = t.offset + t.pointer.row
  const b = t.box
  if (!b || row < b.top || row >= b.top + b.height || t.pointer.column < b.left || t.pointer.column >= b.left + b.width) return null
  return t.now - t.last < STEP_MS || !t.by ? to(0) : to(Math.sign(t.by))
}

// The row the window goes to for a scroll key while the card does not take it: up and down a row, PageUp and PageDown a
// window less a row, Home and End the ends; null when it stays (another key, or already there). Pure.
export function boardRow(key: string, offset: number, bodyRows: number, total: number) {
  const last = Math.max(0, total - bodyRows)
  const step = ({ up: -1, down: 1, pageup: -(bodyRows - 1), pagedown: bodyRows - 1 } as Record<string, number>)[key]
  const to = key === 'home' ? 0 : key === 'end' ? last : step != null ? Math.max(0, Math.min(last, offset + step)) : null
  return to === null || to === offset ? null : to
}

const count = () => scrolled(board.data, viewNow().talk || {})
const laid = () => layout(board.data, sv.cols, board.opened, board.problem, viewNow())

async function select($: EngineInterface) {
  sv.selected = true
  sv.selectedAt = await $.clock.now()
  $.ui.invalidate('ui.render')
}

function letGo($: EngineInterface) {
  if (!sv.selected) return false
  sv.selected = false
  $.ui.invalidate('ui.render')
  return true
}

// Fold or open the card a click at row `y` of its layer is on (fold.ts); true when it was on a heading that folds
async function foldAt($: EngineInterface, nodes: BoardNode[], layer: string, y: number) {
  const to = headClick(nodes, layer, y, sv.offset)
  if (!to) return false
  board.fold = { ...board.fold, [to.key]: to.open }
  $.ui.invalidate('ui.render')
  try {
    await $.store.set(FOLD_KEY, board.fold)
  } catch {
    // kept until the next reload only
  }
  return true
}

function move($: EngineInterface, by: number) {
  sv.top = clampTop(clampTop(sv.top, count()) + by, count())
  $.ui.invalidate('ui.render')
}

export function registerScroll(on: On) {
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^sess-(up|down|ended)$/ }, async ($, e) => {
    if (e.element === 'sess-ended') {
      sv.showEnded = !sv.showEnded
      letGo($)
      $.ui.invalidate('ui.render')
    } else {
      await select($)
      move($, e.element === 'sess-up' ? -SHOWN : SHOWN)
    }
    return { element: e.element }
  })

  // A hit layer: a click on a card's heading folds or opens it (fold.ts), elsewhere on the card selects it, anywhere
  // else lets it go; a key moves the card while it is selected, else the pane, to a row marker (components/Pane.tsx)
  on('ui.message', { requestId: PANE, element: /^hit-/ }, async ($, e) => {
    const d = (e.data || {}) as { down?: boolean; y?: number; key?: string }
    if (d.down) {
      if (typeof d.y === 'number' && (await foldAt($, laid(), e.element || '', d.y))) letGo($)
      else if (e.element === 'hit-sessions') await select($)
      else letGo($)
    } else if (sv.selected && d.key && KEYS[d.key]) move($, KEYS[d.key]!)
    else if (d.key) {
      const to = boardRow(d.key, sv.offset, sv.bodyRows, height(laid()))
      if (to !== null) await $.ui.scroll({ in: PANE, to: { key: 'row-' + to }, block: 'start' }).catch(() => {})
    }
    return {}
  })

  // The focus ring moving anywhere else by the person (a click elsewhere, another button) lets it go
  on('ui.focus', { requestId: PANE }, async ($, e, next) => {
    if (sv.selected && e.origin && e.origin.kind === 'person' && !OURS.has(e.element || '') && (await $.clock.now()) - sv.selectedAt > 400) letGo($)
    return next(e)
  })

  // The pane's ✕ or Escape: the selected card lets go first; the next closes the pane
  on('ui.close', { id: PANE }, async ($, e, next) => {
    if (e.origin && e.origin.kind === 'person' && letGo($)) return { deny: 'the selected card let go first' }
    return next(e)
  })

  on('ui.scroll', { requestId: PANE }, async ($, e, next) => {
    if (!sv.selected) return next(e)
    const now = await $.clock.now()
    const top = clampTop(sv.top, count())
    const to = wheel({ by: e.by, pointer: e.pointer, box: cardBox(laid(), sv.cols, 'sessions'), offset: sv.offset, n: count(), top, now,
      last: sv.lastWheel, selected: sv.selected })
    if (to === null) return next(e)
    if (to !== top) {
      sv.top = to
      sv.lastWheel = now
      $.ui.invalidate('ui.render')
    }
    return {}
  })
}
