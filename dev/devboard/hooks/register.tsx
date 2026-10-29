// devboard: /devboard names this session pr-watch-dev and opens the dev board's window (run-queue.sh board-window,
// the Rust program in board-window/), with no Claude turn. The board itself is that window; nothing of it runs in
// Claude Code's process: no pane, no read loop, no toasts, no line under the prompt (the maintainer, 2026-10-29,
// quiz "Only /devboard"). Two hooks: session.start, which adds the command, and the command's run.
// Only in an interactive session opened in a pr-watch clone or a folder under it (places.ts); anywhere else (service
// repos, pr-watch's build folders, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
import type { On } from 'claude-code'
import { toolsOf } from './places.ts'
import { claimName } from './sessionname.ts'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

export function register(on: On) {
  let tools = ''                               // the clone's dev/, set once the session is in a clone (places.ts)

  on('session.start', async ($, e, next) => {
    // From where the session started, which a shell cd does not move: a reload of this module (each save) starts it
    // again, and from the folder a cd left it in the command was gone (2026-10-15: "devboard runs only in a pr-watch
    // clone" in the dev session itself). The folder it is in now, for a session that started outside the clone
    const kind = (path: string) => $.fs.stat(path).then((s) => s.kind, () => null)
    tools = !e.isInteractive ? ''
      : (await toolsOf(kind, await $.session.root().catch(() => ''))) || (await toolsOf(kind, e.cwd || ''))
    if (!tools) return next(e)
    try {
      await $.command.register({ name: 'devboard', description: "Open the dev board's window", immediate: true })
    } catch (err) {
      $.ui.log('devboard: /devboard not added: ' + message(err))
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!tools) return { text: 'devboard runs only in a pr-watch clone and its folders.' }
    if (!(await claimName($))) return {}       // another dev board's session keeps the name and you said No
    try {
      const r = await $.process.run(['/bin/bash', tools + '/run-queue.sh', 'board-window'], { cwd: tools, timeoutMs: 20000 })
      if (r.exitCode !== 0) $.ui.toast('The dev board did not open: ' + (r.stderr.trim() || 'exit ' + r.exitCode))
      else if (r.stdout.startsWith('open already')) $.ui.toast('The dev board is open already.')
    } catch (err) {
      $.ui.toast('The dev board did not open: ' + message(err))
    }
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })
}
