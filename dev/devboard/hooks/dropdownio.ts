// The board's dropdowns and the pane's presses and focus (ui/Dropdown.tsx draws them, state.ts says which is open).
// A click on a face opens its list and puts the focus ring on its pick, so ↑ ↓ move between the options and Enter
// picks; any other press shuts it (a pick, its face again, another button), and so does the ring moving off it (a
// click elsewhere, Tab or an arrow out of the list). A click on a hit layer shuts it too (input.ts), Escape as well
// (state.ts closes).
import type { On } from 'claude-code'
import { optionKey } from './dropdown.ts'
import { PANE, ringMoved, shut, view } from './state.ts'

export function registerDropdowns(on: On) {
  on('ui.press', { requestId: PANE }, async ($, e, next) => {
    const was = view.open
    const done = await next(e)                             // a face's press opens or shuts its list, an option's picks
    const now = view.open
    if (now && now !== was) $.ui.focus({ requestId: PANE, key: optionKey(now.id, now.value) }).catch(() => {})
    else shut()
    if (was || now) $.ui.invalidate('ui.render')
    return done
  })

  on('ui.focus', { requestId: PANE }, async ($, e, next) => {
    if (ringMoved(e.element, e.origin.kind === 'person')) $.ui.invalidate('ui.render')
    return next(e)
  })
}
