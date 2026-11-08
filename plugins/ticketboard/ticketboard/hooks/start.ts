// Starting a ticket's workflow from the board, asked first (the maintainer, 2026-10-07: "what if I want to start working
// on a ticket, it should trigger the ticket workflow", then "I want a confirmation dialog in this case, so that I won't
// start a ticket workflow by accident on the wrong ticket"). Asked for: a Stories row with no branch yet, a key typed in
// the Stories view's box, a key given to /ticketboard whose story has no folder or no branch yet (the maintainer,
// 2026-10-09: "/ticketboard ABC-3940 doesn't ask me to start the workflow, just opens the board"). The pane asks, in
// place of the board, until a button answers (2026-10-09: "maybe make the dialog with choices in the ticketboard view?";
// rows/stories.ts draws it). Start names the session, shows the story ("Starting" until its export is saved), then runs
// /ticket-workflow start KEY, whose skill first checks what is already done; "Show the board only" shows it without the
// skill. Only the person's answer starts the skill: the skill opens the board, and the board never starts the skill by
// itself.
import type { EngineInterface, On } from 'claude-code'
import type { StoryRow } from './model.ts'
import { numberOf, remember, sessionName } from './rename.ts'
import { board, PANE, wire } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'
import { KEY } from './tool.ts'

const stories = () => (board.data && board.data.stories) || []

// A story not started here yet: no branch, and not the checked-out branch's. Its row, or its key given to /ticketboard,
// asks first; any other story opens at once. Pure.
export const unstarted = (list: readonly StoryRow[], key: string) => list.some((s) => s.key === key && !s.branches.length && !s.this)

// The pane asks about `key` until the person answers
function offer($: EngineInterface, key: string) {
  board.offer = key
  $.ui.invalidate('ui.render')
}

async function startWorkflow($: EngineInterface, key: string) {
  // First the session's name, then the skill (the maintainer, 2026-10-07: "the rename should go before ticket workflow
  // command, first thing"): both wait for an idle session, in order. With no story folder, the key until the number is read.
  const s = stories().find((x) => x.key === key)
  const name = sessionName((s && numberOf(s.title)) || key, board.data)
  if (name !== board.named) {
    board.named = name
    await remember($, name)
    await $.command.run({ command: 'rename', args: name }).catch((err) => $.ui.toast('/rename ' + name + ' did not run (' + message(err) + ').'))
  }
  if (s) await wire.pick(key)
  else {
    board.pinned = key
    board.starting = key
    board.known = true                         // the timers read on until the story folder is there
    board.view = 'board'
    $.ui.invalidate('ui.render')
    wire.refresh()                             // read now: "Starting" shows once the board has no story for the key
  }
  try {
    await $.command.run({ command: 'ticket-workflow', args: 'start ' + key })
  } catch (err) {
    $.ui.toast('The ticket-workflow skill did not start (' + message(err) + '). Type /ticket-workflow start ' + key + ' to start it.')
  }
}

export function registerStart(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, async () => {
      if (board.starting && board.pinned !== board.starting) board.starting = ''        // another story was picked meanwhile
      if (board.starting && board.data && board.data.ok && board.data.story.key === board.starting) {   // not the last story's
        board.starting = ''
        await wire.keepPick()
      }
    })
    return next(e)
  })

  // The answer: Cancel leaves the board as it was
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^offer-(cancel|show|start)$/ }, async ($, e) => {
    const key = board.offer
    board.offer = ''
    $.ui.invalidate('ui.render')
    if (key && e.element === 'offer-show') await wire.pick(key)
    if (key && e.element === 'offer-start') await startWorkflow($, key)
    return { element: e.element }
  })

  // A Stories row with no branch yet asks first; any other row is a pick (register.tsx)
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^pick-/ }, async ($, e, next) => {
    const key = e.element.slice(5)
    if (!unstarted(stories(), key)) return next(e)
    offer($, key)
    return { element: e.element }
  })

  on('ui.input', { plugin: 'ticketboard', requestId: PANE, element: /^start-key$/ }, async ($, e, next) => {
    if (e.kind !== 'submit') return next(e)
    const key = String(e.value || '').trim().toUpperCase()
    if (KEY.test(key)) offer($, key)
    else $.ui.toast('Type a ticket key, such as ABC-123.')
    return { element: e.element, value: e.value }
  })

  // The pane closed while it asked: nothing starts, and it does not ask again when it opens
  on('ui.close', { id: PANE }, async ($, e, next) => {
    board.offer = ''
    return next(e)
  })
}
