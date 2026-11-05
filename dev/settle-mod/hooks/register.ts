// After /settle the chat clears and sends "resume", inside Claude Code: no key is typed into a terminal, so a half
// typed message stays in the box (the maintainer, 2026-11-05: "Now, in tools"; dev/topics/done/settle-types-into-draft.md).
// `prw-dev settle stop` decides (it takes /settle's flag once and prints clear); this mod only does what it says.
// The one TypeScript file outside the board: DECISIONS "Rust for everything but UI" (2026-11-05 line) lets a mod be it.
import type { On } from 'claude-code'

const WAIT_MS = 500 // /clear is refused inside the hook itself; a moment later it runs

export function register(on: On) {
  let tools = '' // the clone's dev/ folder; empty: not an interactive chat, the mod does nothing

  on('session.start', async ($, e, next) => {
    if (e.isInteractive) tools = `${await $.session.root()}/dev`
    return next(e)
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
    if (tools && e.source === 'clear') $.clock.after(WAIT_MS, () => $.prompt.submit({ text: 'resume' }).catch(() => {}))
    return next(e)
  })
}
