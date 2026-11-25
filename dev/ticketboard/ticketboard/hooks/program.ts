// The program `ticketboard` (crates/ticketboard, linked as ~/.local/bin/ticketboard) does every read of the board: the
// hooks ask it and hold no rule. A call is `ticketboard <word> <folder> [<ask>]`, the ask one JSON argument. The engine
// starts it itself with no shell between, since the program takes its parent as this Claude Code session. Exit 0: its
// answer is one JSON line. Any other exit: its first line on stderr says why.
// Handed to state.ts from a session.start of its own (registered before register.tsx's, so it is there for the probe).
import type { On } from 'claude-code'
import { wire } from './state.ts'

const LIMIT_MS: Record<string, number> = {
  board: 60000, jira: 60000, probe: 30000,
  'jira-probe': 120000,                  // the save of the story's exports is in this call, and had 120 s on its own
  name: 5000,                             // a prompt never waits longer for its name
  peer: 5000,                             // a delivery waits no longer than this to be told whose it is
}

export function registerProgram(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    wire.call = async (word, folder, ask) => {
      const home = (await $.env.get('HOME')) || ''
      const argv = [home + '/.local/bin/ticketboard', word, folder, ...(ask === undefined ? [] : [JSON.stringify(ask)])]
      const r = await $.process.run(argv, { timeoutMs: LIMIT_MS[word] ?? 30000 })
      if (r.exitCode !== 0) throw new Error(r.stderr.trim().split('\n')[0] || 'it exited ' + r.exitCode)
      return JSON.parse(r.stdout)
    }
    return next(e)
  })
}
