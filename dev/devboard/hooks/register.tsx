// devboard: /devboard opens a pane with everything the pr-watch development flow runs: both runners and their items
// in flight, the tests job, the week's usage and its gate, the queue and the bugs, what shipped, what waits on the
// side, PR Watch's error records the runner triaged, and the sessions and the log; each card folds. Every number comes from
// the reader (reader/: the runners' files read in this session, no Python), read every 5 s while the pane is open;
// every 30 s while it is closed, for one line under the prompt and the toasts. /progress says the same read in words.
// components/ lays the board out, ui/ holds the pieces it is made of. The engine follows `$` past an import only into a function declaration.
// Here: session.start and the two commands. readloop.ts reads, toastsio.ts tells, presses.ts acts on the buttons, pane.tsx
// draws; input.ts holds the pane's clicks, keys and gate box,
// dropdownio.ts what opens and shuts a dropdown, motion.ts what moves, terminal.ts which terminal it draws in.
// Only in an interactive session opened in a pr-watch clone or a folder under it (places.ts); anywhere else (service repos, pr-watch's build folders, the runner's claude -p builds, PR Watch's review
// sessions) it does nothing.
import type { On } from 'claude-code'
import { registerInput } from './input.ts'
import { registerDropdowns } from './dropdownio.ts'
import { registerFolds } from './foldsio.ts'
import { registerSettings } from './settingsio.ts'
import { registerLists } from './listsio.ts'
import { registerVersion } from './version.ts'
import { claimName, registerSessionName } from './sessionname.ts'
import { registerSwitches } from './switches.ts'
import { registerMotion } from './motion.ts'
import { registerTerminal } from './terminal.ts'
import { progressText } from './boardread.ts'
import { registerSuitePane } from './suitepane.tsx'
import { forgetLaid } from './laid.ts'
import { registerSessions } from './sessionsio.ts'
import { board, PANE } from './state.ts'
import { toolsOf } from './places.ts'
import { given, ioOf, message, refresh, startReading } from './readloop.ts'
import { registerPane } from './pane.tsx'

const COMMANDS = [
  { name: 'devboard', description: 'Open the dev board: the item in flight, usage, queue, releases, sessions' },
  { name: 'progress', description: 'How the runners do: released, running now, what needs your answer, usage', argumentHint: '[--peek] [--all] [--since ISO]' },
]

export function register(on: On) {
  on('session.start', async ($, e, next) => {
    // From where the session started, which a shell cd does not move: a reload of this module (each save) starts it
    // again, and from the folder a cd left it in the board was gone (2026-10-15: "devboard runs only in a pr-watch
    // clone" in the dev session itself). The folder it is in now, for a session that started outside the clone
    const kind = (path: string) => $.fs.stat(path).then((s) => s.kind, () => null)
    const tools = !e.isInteractive ? ''
      : (await toolsOf(kind, await $.session.root().catch(() => ''))) || (await toolsOf(kind, e.cwd || ''))
    if (!tools) return next(e)
    board.tools = tools
    board.work = (await $.env.get('PR_WATCH_WORK')) || ''      // the work folders' place, when not beside the clone
    startReading($)                              // the read loop and its timers (readloop.ts)
    // Last: register throws on a taken name (/progress: the progress skill's, which the command.run hook answers anyway,
    // so no line for it: it showed at every start)
    for (const spec of COMMANDS) {
      try {
        await $.command.register({ ...spec, immediate: true })
      } catch (err) {
        if (spec.name !== 'progress') $.ui.log('devboard: /' + spec.name + ' not added: ' + message(err))
      }
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!board.tools) return { text: 'devboard runs only in a pr-watch clone and its folders.' }
    await claimName($)                         // the session's name, or the question in place of the board
    board.isOpen = true
    forgetLaid()                               // opened, it is laid out afresh
    void refresh($)                                 // not awaited: a slow first read must not hold the command past its budget
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 40 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  // /progress: the read in words (boardread.ts), no Claude turn; elsewhere it goes on to whatever else answers it
  on('command.run', { command: 'progress' }, async ($, e, next) =>
    (board.tools ? { text: await progressText(await ioOf($), await given($), e.args) } : next(e)))

  registerInput(on)
  registerDropdowns(on)
  registerSuitePane(on)
  registerSettings(on)
  registerLists(on)
  registerFolds(on)
  registerVersion(on)
  registerSessionName(on)
  registerSessions(on)
  registerSwitches(on)
  registerMotion(on)
  registerTerminal(on)

  registerPane(on)
}
