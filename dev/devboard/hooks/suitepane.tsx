// The suite log in its own pane (the maintainer: "is there a way to see the suite log in devboard? as a popup if it is
// supported maybe?"; the API has no popup: a second pane that takes the keyboard is the closest): Log on a failed
// Tests job card opens "Suite log · vX.Y.Z" (register.tsx openSuiteLog: reader/suitelog.ts read once as it opens);
// Escape or Close closes it. This draws it; the pane scrolls the log with the wheel and the scroll keys.
import type { Elements, On } from 'claude-code'
import { SuiteLog } from './components/SuiteLog.tsx'
import { paletteFor } from './palette.ts'
import { board, look, SUITE } from './state.ts'
import { drawWith, type Drawing } from './ui/context.ts'

export function registerSuitePane(on: On) {
  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== SUITE) return next(e)
    const cols = Math.max(40, e.props?.bodyColumns || e.viewport?.columns || 80)
    const context: Drawing = { el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal',
      palette: paletteFor(look.theme), frame: 0, moves: false, moving: [], pulsing: false }
    const { Box } = context.el
    return drawWith(context, () => (
      <Box key="suite-root" flexDirection="column" marginX={2} marginY={1}>
        <SuiteLog log={board.suite} tag={board.suiteTag} width={cols - 4} onClose={() => $.ui.close({ id: SUITE })} />
      </Box>
    ))
  })
}
