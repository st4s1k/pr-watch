// devboard: /devboard opens the dev board's window (run-queue.sh board-window,
// the Rust program in board-window/), with no Claude turn. The board itself is that window; nothing of it runs in
// Claude Code's process: no pane, no read loop, no toasts, no line under the prompt (the maintainer, 2026-10-29,
// quiz "Only /devboard"). Two hooks: session.start, which adds the command, and the command's run.
// Only in an interactive session opened in a pr-watch clone or a folder under it (places.ts); anywhere else (service
// repos, pr-watch's build folders, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
import type { On } from 'claude-code'
import { toolsOf } from './places.ts'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The topic a path names: <tools>/topics/<name>.md, one level down
const topicOf = (tools: string, path: string) => {
  const m = path.startsWith(tools + '/topics/') ? /^[^/]+(?=\.md$)/.exec(path.slice(tools.length + 8)) : null
  return m ? m[0] : ''
}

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

  // Reading a topic file (<tools>/topics/<name>.md, not done/) names the chat after the topic (the item topic-files)
  on('tool.call', { tool: 'Read' }, ($, e, next) => {
    const name = tools && topicOf(tools, String((e as { file_path?: unknown }).file_path ?? ''))
    if (name) {
      $.clock.after(0, () => $.command.run({ command: 'rename', args: name })      // on the next tick, not inside the call
        .catch((err) => $.ui.log('devboard: the chat not named: ' + message(err))))
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!tools) return { text: 'devboard runs only in a pr-watch clone and its folders.' }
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
