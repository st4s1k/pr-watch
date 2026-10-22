// The Sessions card's own presses on your sessions and the ones elsewhere on this Mac (the maintainer, 2026-10-15:
// "expand that and see all session, inspect them, end them if eneded, or ask you to end them, clean-up", then "Yes,
// build it"). End on a row ("end-o-<pid>") asks first, as a runner's End does; Clean up on the title ("cleanup") asks
// once, naming each session it ends (cleanup.ts picks them). Both end a pid through run-queue.sh endsession, which ends it
// only while it is still that session: its process runs, its record names it, it started no later than the record.
// The blue › line ("away") folds and opens the sessions elsewhere, kept with the cards' folds (foldsio.ts). A press of
// any lets a selected list go (Line's own onPress); this hook then acts. The next read shows what happened.
import type { EngineInterface, On } from 'claude-code'
import { cleanable } from './cleanup.ts'
import { AWAY, keptWith } from './folds.ts'
import { FOLDS_KEY } from './foldsio.ts'
import type { OtherSession } from './model.ts'
import { cleanQuestion, endOtherQuestion } from './prompts.ts'
import { board, changedByPress, fold, PANE, paths, view } from './state.ts'

export const KEEP = 'Keep it running'
export const END = 'End it'
export const KEEP_ALL = 'Keep them'
export const END_ALL = 'End them'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// What the toast says of endsession's lines: how many ended, how many had already gone
function told(out: string, failed: string) {
  const lines = out.split('\n').filter(Boolean)
  const ended = lines.filter((l) => l.startsWith('ended ')).length
  const gone = lines.filter((l) => l.startsWith('gone ')).length
  return [ended ? 'Ended ' + ended + ' session' + (ended > 1 ? 's' : '') + '.' : '',
    gone ? gone + (gone > 1 ? ' were' : ' was') + ' no longer the session shown: left alone.' : '', failed ? 'Could not end: ' + failed : '']
    .filter(Boolean).join(' ') || 'Nothing ended.'
}

// run-queue.sh endsession for these sessions, then a toast and a fresh read
async function endThese($: EngineInterface, list: OtherSession[]) {
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, 'endsession', ...list.flatMap((o) => [o.pid, o.sid || ''])],
      { cwd: board.tools, timeoutMs: 20000 })
    $.ui.toast(told(r.stdout, r.exitCode === 0 ? '' : r.stderr.trim() || r.stdout.split('\n').filter((l) => l.startsWith('failed ')).join(' ')))
  } catch (err) {
    $.ui.toast('Could not end: ' + message(err))
  }
  changedByPress()
  $.ui.invalidate('ui.render')
}

async function ask($: EngineInterface, question: string, options: string[], header: string) {
  try {
    return await $.ui.ask(question, { options, header })
  } catch (err) {
    return ''                                   // dismissed
  }
}

async function endOne($: EngineInterface, pid: string) {
  const s = board.data?.sessions
  const o = [...(s?.other || []), ...(s?.away || [])].find((x) => x.pid === pid)
  if (!o?.sid) return
  if (o.sid === (await $.session.id())) return $.ui.toast('That is this session, the board\'s own.')
  if ((await ask($, endOtherQuestion(o), [KEEP, END], 'End session')) === END) await endThese($, [o])
}

async function cleanUp($: EngineInterface) {
  const list = cleanable(board.data?.sessions, await $.session.id())
  if (!list.length) return $.ui.toast('No idle session to clean up.')
  if ((await ask($, cleanQuestion(list), [KEEP_ALL, END_ALL], 'Clean up')) === END_ALL) await endThese($, list)
}

async function foldAway($: EngineInterface) {
  fold(AWAY)
  $.ui.invalidate('ui.render')
  try {
    await $.store.set(FOLDS_KEY, keptWith(await $.store.get(FOLDS_KEY), AWAY, view.folds))
  } catch (err) {
    // no store: kept until the next reload only
  }
}

export function registerSessions(on: On) {
  on('ui.press', { plugin: 'devboard', element: /^end-o-\d+$/ }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await endOne($, e.element.slice('end-o-'.length))
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'cleanup' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await cleanUp($)
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'away' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await foldAway($)
    return done
  })
}
