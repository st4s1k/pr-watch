// After /settle the chat clears and sends "resume", inside Claude Code: no key is typed into a terminal, so a half
// typed message stays in the box (the maintainer, 2026-11-05: "Now, in tools"; ~/.pr-watch-dev/topics/done/settle-types-into-draft.md).
// `prw-dev settle stop` decides (it takes /settle's flag once and prints clear; it also prints settle for a settled
// topic, at each reply end while it stays settled (not at the end of its own /settle turn) and in the dev chat only, and the mod then runs /settle (a command: the host refuses a prompt that starts with /): it adds no rule of its own) and `settle resume` decides (it prints
// resume once per clear of the dev chat, by the grant its start hook leaves, however many handlers ask:
// ~/.pr-watch-dev/topics/double-resume.md, resume-missing.md); this mod only does what they say. The host may queue
// its /clear behind a turn that began meanwhile: until a clear starts the mod asks for no second one, a clear start
// cancels the waits from before it, and "resume" goes only to a chat that began no turn since (settle-clear-kept.md).
// The one TypeScript file outside the board: DECISIONS "Rust for everything but UI" (2026-11-05 line) lets a mod be it.
// A worker task (prw-dev worker, workertab.rs): a peer's message whose first line is `worker: effort=<level>` is taken
// before Claude reads it; the tab runs /clear, then /effort, then gets the rest as a fresh chat's first message. A busy
// tab does so after its turn, as /clear waits for it. /effort also saves the level as that model's default.
import type { On, Timer } from 'claude-code'

const WAIT_MS = 500 // /clear is refused inside the hook itself; a moment later it runs

export function register(on: On) {
  let tools = '' // the clone's dev/ folder; empty: not an interactive chat, the mod does nothing
  let start = '' // the session's title and transcript from its start: settle stop tells the dev chat by them
  let newest = '' // the session id of the latest start after a clear: an older start's wait gives way to it
  const waiting: string[] = [] // the worker tasks not yet sent, by the name prw-dev keeps each under
  let clearing = false // a /clear for the first of them is on its way, or its task is being sent
  let pending = false // a /clear that settle stop asked for has not started yet (the host may queue it behind a turn)
  let turns = 0 // the prompts submitted and the turns begun: a resume is sent only to a chat that got none since its clear
  let settling = false // the mod's /settle turn is running: its end asks for no second /settle
  let timers: Timer[] = [] // the /clear and /settle waits of the reply ends: a clear that starts first cancels them

  on('session.start', async ($, e, next) => {
    if (e.isInteractive) tools = `${await $.session.root()}/dev`
    if (e.isInteractive) {
      try {
        // Last: register throws on a taken name, and a throw would skip the rest of the start
        await $.command.register({ name: 'topics', description: 'List the topics in ~/.pr-watch-dev/topics; /topics open leaves out the closed ones', immediate: true })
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
      return { text: 'topics: prw-dev is not built (run cargo build --release --manifest-path dev/board-window/Cargo.toml)' }
    }
  })

  on('session.receive', async ($, e, next) => {
    if (!tools || e.agentId || e.origin.kind !== 'peer') return next(e)
    try {
      const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'worker', 'take', tools], { stdin: e.text })
      const name = out.stdout.trim()
      if (!name) return next(e)
      waiting.push(name)
    } catch {
      return next(e) // no program: read as any message
    }
    if (!clearing) {
      clearing = true
      $.clock.after(WAIT_MS, () => $.command.run({ command: 'clear' }).catch(() => { clearing = false }))
    }
    return { consumed: 'a worker task: the tab clears first' }
  })

  on('prompt.submit', ($, e, next) => {
    turns++
    return next(e)
  })

  on('turn.start', ($, e, next) => {
    turns++
    return next(e)
  })

  on('turn.complete', async ($, e, next) => {
    if (!tools || e.agentId || e.isAborted || pending) return next(e) // a subagent's turn or an Esc is no reply's end; a clear that waits is asked for once
    const skip = settling
    settling = false
    try {
      // after a reload of the mod no start was seen: the session id then finds the chat's transcript
      const stdin = start || JSON.stringify({ session_id: await $.session.id().catch(() => '') })
      const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'settle', 'stop', tools], { stdin })
      const word = out.stdout.trim()
      if (word === 'clear') {
        pending = true
        timers.push($.clock.after(WAIT_MS, () => $.command.run({ command: 'clear' }).catch(() => { pending = false })))
      }
      if (word === 'settle' && !skip) {
        settling = true
        timers.push($.clock.after(WAIT_MS, () => $.command.run({ command: 'settle' }).catch(() => { settling = false }))) // the host refuses a prompt that starts with /
      }
    } catch {
      // no program, no clear
    }
    if (waiting.length && !clearing) { // the next task's turn: the one before it has just ended
      clearing = true
      $.clock.after(WAIT_MS, () => $.command.run({ command: 'clear' }).catch(() => { clearing = false }))
    }
    return next(e)
  })

  on('classic.SessionStart', ($, e, next) => {
    if (tools) start = JSON.stringify({ session_title: e.session_title, transcript_path: e.transcript_path })
    if (tools && e.source === 'clear') {
      const id = e.session_id
      newest = id
      pending = false
      timers.forEach((timer) => timer.cancel())
      timers = []
      const quiet = turns
      $.clock.after(WAIT_MS, async () => {
        if (newest !== id) return
        const name = waiting.shift()
        if (name) {
          try {
            const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'worker', 'next', tools, name])
            const task = JSON.parse(out.stdout) as { effort: string; text: string }
            await $.command.run({ command: 'effort', args: task.effort })
            await $.prompt.submit({ text: task.text })
          } catch {
            // no program or no kept task: a cleared chat, nothing sent
          }
          clearing = false
          return
        }
        const idle = () => !pending && turns === quiet // another clear's start sends its own resume
        if (!idle()) return
        try {
          const out = await $.process.run([`${tools}/board-window/target/release/prw-dev`, 'settle', 'resume', tools, id])
          if (out.stdout.trim() === 'resume' && idle()) await $.prompt.submit({ text: 'resume' })
        } catch {
          // no program, no resume
        }
      })
    }
    return next(e)
  })
}
