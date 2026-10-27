// The pane's drawing: the ui.render hook of the dev board's pane and its drawing context. The pane redraws on a new
// read; a redraw that only scrolled it keeps the board laid out (laid.ts).
import type { Elements, On } from 'claude-code'
import { Board } from './components/Board.tsx'
import { TakeOver } from './components/TakeOver.tsx'
import { PAD, Pane } from './components/Pane.tsx'
import { asking, keepThere, takeOver } from './sessionname.ts'
import { laidFor } from './laid.ts'
import { paletteFor } from './palette.ts'
import { board, look, openDropdown, PANE, view } from './state.ts'
import { drawWith, type Drawing } from './ui/context.ts'
import { actions } from './presses.ts'

export function registerPane(on: On) {
  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    look.surface = e.surface
    const cols = Math.max(40, e.props?.bodyColumns || e.viewport?.columns || 80)
    view.paneOffset = e.props?.scroll?.offset || 0
    view.bodyRows = e.props?.scroll?.bodyRows || view.bodyRows
    const context: Drawing = { el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal',
      palette: paletteFor(look.theme), frame: look.reducedMotion ? 0 : look.frame, moves: e.surface === 'terminal' && !look.reducedMotion,
      pictures: look.pictures, blocks: look.blocks, moving: [], pulsing: false, dropdowns: { open: view.open?.id ?? null, onOpen: openDropdown, list: null, room: cols - 2 * PAD.x }, folds: view.folds, hover: view.line }
    const width = cols - 2 * PAD.x
    const laid = laidFor(width, context, () => drawWith(context, () => asking.held ? <TakeOver held={asking.held} home={asking.home}
      data={board.data} problem={board.problem} width={width} on={{ yes: () => takeOver($), no: () => keepThere($) }} /> : <Board data={board.data} width={width} problem={board.problem}
      on={actions($)} view={{ toggles: view.toggles, tops: view.tops, selected: view.selected, picks: view.picks, previews: view.previews, hovers: view.hovers, asks: view.asks, notes: board.notes,
        chart: view.chart, day: view.day, dayHover: view.dayHover, updated: board.updated?.version }} />))   // a scroll alone keeps the board laid out (laid.ts)
    look.moving = laid.moving
    look.pulsing = laid.pulsing
    return drawWith(context, () => <Pane board={laid.board} width={cols} offset={view.paneOffset} list={laid.list}
      bodyRows={view.bodyRows} />)
  })
}
