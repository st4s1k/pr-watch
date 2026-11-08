// After /settle the chat clears and sends "resume", inside Claude Code: no key is typed into a terminal, so a half
// typed message stays in the box (the maintainer, 2026-11-05: "Now, in tools"; dev/topics/done/settle-types-into-draft.md).
// `prw-dev settle stop` decides (it takes /settle's flag once and prints clear) and `settle resume` decides (it prints
// resume once per chat start, however many handlers ask: dev/topics/double-resume.md); this mod only does what they say.
// The one TypeScript file outside the board: DECISIONS "Rust for everything but UI" (2026-11-05 line) lets a mod be it.
import type { On } from 'claude-code'

const WAIT_MS = 500 // /clear is refused inside the hook itself; a moment later it runs

export function register(on: On) {
  let tools = '' // the clone's dev/ folder; empty: not an interactive chat, the mod does nothing
  let newest = '' // the session id of the latest start after a clear: an older start's wait gives way to it

  on('session.start', async ($, e, next) => {
    if (e.isInteractive) tools = `${await $.session.root()}/dev`
    if (e.isInteractive) {
      try {
        // Last: register throws on a taken name, and a throw would skip the rest of the start
        await $.command.register({ name: 'topics', description: 'List the topics in dev/topics; /topics open leaves out the settled ones', immediate: true })
      } catch {
        // the name is taken: no /topics, the mod still works
      }
    }
    return next(e)
  })

  // /topics: the list as one chat message, the text prw-dev prints (the maintainer, 2026-11-08: "gotta be a message in
  // chat, not gray multiple lines"; Claude reading it is accepted)
  on('command.run', { command: 'topics' }, async ($, e, next) => {
    if (!tools) return next(e)
    try {
      const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'topics', 'list', tools, ...(String(e.args ?? '').trim() === 'open' ? ['open'] : [])])
      return { text: out.stdout.trim() }
    } catch {
      return { text: 'topics: prw-dev is not built (run dev/setup.sh board)' }
    }
  })

  on('turn.complete', async ($, e, next) => {
    if (!tools || e.agentId || e.isAborted) return next(e) // a subagent's turn or an Esc is no reply's end
    try {
      const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'settle', 'stop', tools])
      if (out.stdout.trim() === 'clear') $.clock.after(WAIT_MS, () => $.command.run({ command: 'clear' }).catch(() => {}))
    } catch {
      // no program, no clear
    }
    return next(e)
  })

  on('classic.SessionStart', ($, e, next) => {
    if (tools && e.source === 'clear') {
      const id = e.session_id
      newest = id
      $.clock.after(WAIT_MS, async () => {
        if (newest !== id) return
        try {
          const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'settle', 'resume', tools, id])
          if (out.stdout.trim() === 'resume') await $.prompt.submit({ text: 'resume' })
        } catch {
          // no program, no resume
        }
      })
    }
    return next(e)
  })
}
