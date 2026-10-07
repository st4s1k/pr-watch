// The channels this session joined, opened or wrote to (the open-channel skill): spotted in the transcript at load and
// in its tool calls and prompts since (joins.ts decides), joined again by the rejoin button, or by themselves when the
// person turned auto-rejoin on. Stays until the pr-watch session says its channel-free release is out.
import type { EngineInterface, On } from 'claude-code'
import { add, due, fromToolCall, fromUserText, joinArgs, joinPrompt, scan, type Ref } from './joins.ts'
import type { Joined } from './model.ts'
import { board, channels, PANE, wire } from './state.ts'
import { message } from './text.ts'

const REJOIN_AGAIN_MS = 10 * 60 * 1000
const AUTO_KEY = 'autoRejoin'

const joinedNow = (): Joined[] => (board.data && board.data.ok ? board.data.joined || [] : [])

// A channel spotted: noted, and the board read again so it shows
function note(ref: Ref | null) {
  const change = ref ? add(channels.joined, ref) : { refs: channels.joined, changed: false }
  if (change.changed) channels.joined = change.refs
  return change.changed
}

// Ask the session to join a channel again: the open-channel skill reads the log, answers what waits, and watches.
// The prompt runs as its own turn once the session is idle; a refusal or an error is shown, never swallowed.
async function rejoin($: EngineInterface, c: Joined, why: string) {
  channels.rejoined = { ...channels.rejoined, [c.file]: await $.clock.now() }
  $.ui.toast('Rejoining ' + c.name + (why ? ' because ' + why : ''))
  $.ui.invalidate('ui.render')
  submitJoin($, c)
}

async function submitJoin($: EngineInterface, c: Joined) {
  let failed = ''
  try {
    // The skill's own command, as if typed: /open-channel join <name> <side>
    await $.command.run({ command: 'open-channel', args: joinArgs(c) })
    return
  } catch (err) {
    failed = message(err)
  }
  try {
    const r = await $.prompt.submit({ text: joinPrompt(c), asUser: true })
    failed = r && r.drop ? r.drop : ''
  } catch (err) {
    failed += '; ' + message(err)
  }
  if (!failed) return
  channels.rejoined = Object.fromEntries(Object.entries(channels.rejoined).filter(([f]) => f !== c.file))
  $.ui.toast('The rejoin of ' + c.name + ' did not start (' + failed + '). Press Rejoin to try again.')
  $.ui.invalidate('ui.render')
}

// By itself, when the person turned it on: every channel joined in this session that is still open and that nothing
// of this session watches; at most once per channel every REJOIN_AGAIN_MS. After each read of the board.
async function autoRejoin($: EngineInterface) {
  if (!channels.auto || !board.data || !board.data.ok) return
  const now = await $.clock.now()
  const watched = new Set(joinedNow().filter((c) => c.watching).map((c) => c.file))
  channels.rejoined = Object.fromEntries(Object.entries(channels.rejoined).filter(([f]) => !watched.has(f)))   // joined again: done
  for (const c of due(joinedNow(), channels.rejoined, now, REJOIN_AGAIN_MS)) await rejoin($, c, c.new.length ? 'a message waits for you' : 'nothing watches it')
}

// The Channels card's buttons, by key: rejoin-<name>, auto-rejoin
async function pressChannels($: EngineInterface, element: string) {
  if (element !== 'auto-rejoin') {
    const c = joinedNow().find((x) => 'rejoin-' + x.name === element)
    if (c) await rejoin($, c, '')
    return
  }
  channels.auto = !channels.auto
  try {
    await $.store.set(AUTO_KEY, channels.auto)
  } catch {
    // kept for this session only
  }
  $.ui.toast(channels.auto ? 'Auto-rejoin is on, so a joined channel that nothing watches is joined again.' : 'Auto-rejoin is off.')
  if (channels.auto) await autoRejoin($)
  $.ui.invalidate('ui.render')
}

export function registerChannels(on: On) {
  // Outermost (registered first): register.tsx's own start runs inside next and says whether this is a service repo
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    try {
      channels.auto = (await $.store.get(AUTO_KEY)) === true
    } catch {
      channels.auto = false
    }
    // The channels joined before this module loaded (a reload, /reload-plugins): from the transcript
    try {
      for (const ref of scan(await $.session.messages())) note(ref)
    } catch {
      // no transcript to read: the joins from now on still count
    }
    wire.afterRead.channels = () => autoRejoin($)
    return result
  })

  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^(rejoin-.+|auto-rejoin)$/ }, async ($, e) => {
    await pressChannels($, e.element)
    return { element: e.element }
  })

  // A join, an open or a write to a channel file in this session: note it, and read again once the call is done
  on('tool.call', async ($, e, next) => {
    if (!board.service) return next(e)
    const changed = note(fromToolCall(e.tool, e))
    const result = await next(e)
    if (changed) wire.refresh()
    return result
  })

  on('prompt.submit', async ($, e, next) => {
    if (board.service && note(fromUserText(e.text))) wire.refresh()
    return next(e)
  })
}
