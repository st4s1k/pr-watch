// Starting a ticket's workflow from the board, asked first (the maintainer, 2026-10-07: "what if I want to start working
// on a ticket, it should trigger the ticket workflow", then "I want a confirmation dialog in this case, so that I won't
// start a ticket workflow by accident on the wrong ticket"). Asked for: a Stories row with no branch yet, a key typed in
// the Stories view's box, a key given to /ticketboard that has no story folder. Start names the session, shows the
// story ("Starting" until its export is saved), then runs /ticket-workflow start KEY, whose skill first checks what is
// already done; "Show the board only" shows it without the skill. Only the person's answer starts the skill: the skill
// opens the board, and the board never starts the skill by itself. The question waits on this file's timer, since a
// hook may not wait on a person.
import type { EngineInterface, On } from 'claude-code'
import type { StoryRow } from './model.ts'
import { sessionName } from './rename.ts'
import { board, PANE, wire } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'
import { KEY } from './tool.ts'

export const START = 'Start the workflow'
export const SHOW = 'Show the board only'
export const CANCEL = 'Cancel'

// The question for a key, and its answers, Start last so that a quick Enter never starts one; a key with no story
// folder has no board to show yet. Pure.
export function question(key: string, stories: readonly StoryRow[]): { text: string; options: string[] } {
  const s = stories.find((x) => x.key === key)
  return s
    ? { text: `Start the ticket workflow for ${key} (${s.title})?`, options: [CANCEL, SHOW, START] }
    : { text: `Start the ticket workflow for ${key}, which has no story folder yet?`, options: [CANCEL, START] }
}

const stories = () => (board.data && board.data.stories) || []

async function ask($: EngineInterface, key: string) {
  const q = question(key, stories())
  let answer = CANCEL
  try {
    answer = await $.ui.ask(q.text, { header: 'Ticket', options: q.options })
  } catch {
    return                                     // dismissed
  }
  if (answer === SHOW) return wire.pick(key)
  if (answer !== START) return
  // First the session's name, then the skill (the maintainer, 2026-10-07: "the rename should go before ticket workflow
  // command, first thing"): both wait for an idle session, in order. With no story folder, the key until the number is read.
  const s = stories().find((x) => x.key === key)
  const name = sessionName((s && /^([A-Z][A-Z0-9]*-\d+):/.exec(s.title)?.[1]) || key, board.data)
  if (name !== board.named) {
    board.named = name
    await $.command.run({ command: 'rename', args: name }).catch((err) => $.ui.toast('/rename ' + name + ' did not run (' + message(err) + ').'))
  }
  if (s) await wire.pick(key)
  else {
    board.pinned = key
    board.starting = key
    board.known = true                         // the timers read on until the story folder is there
    board.view = 'board'
    $.ui.invalidate('ui.render')
  }
  try {
    await $.command.run({ command: 'ticket-workflow', args: 'start ' + key })
  } catch (err) {
    $.ui.toast('The ticket-workflow skill did not start (' + message(err) + '). Type /ticket-workflow start ' + key + ' to start it.')
  }
}

export function registerStart(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    let asking = false
    $.clock.every(TICK_MS, async () => {
      if (board.starting && board.pinned !== board.starting) board.starting = ''        // another story was picked meanwhile
      if (board.starting && board.data && board.data.ok) {
        board.starting = ''
        await wire.keepPick()
      }
      if (!board.offer || asking) return
      const key = board.offer
      board.offer = ''
      asking = true
      await ask($, key).finally(() => { asking = false })
    })
    return next(e)
  })

  // A Stories row with no branch yet asks first; any other row is a pick (register.tsx)
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^pick-/ }, async ($, e, next) => {
    const s = stories().find((x) => x.key === e.element.slice(5))
    if (!s || s.branches.length || s.this) return next(e)
    board.offer = s.key
    return { element: e.element }
  })

  on('ui.input', { plugin: 'ticketboard', requestId: PANE, element: /^start-key$/ }, async ($, e, next) => {
    if (e.kind !== 'submit') return next(e)
    const key = String(e.value || '').trim().toUpperCase()
    if (KEY.test(key)) board.offer = key
    else $.ui.toast('Type a ticket key, such as ABC-123.')
    return { element: e.element, value: e.value }
  })
}
