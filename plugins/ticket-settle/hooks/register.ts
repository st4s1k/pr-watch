// A ticket session clears itself (the maintainer, 2026-11-08: "settle for ticket-workflow is a separate thing, don't
// keep all eggs in one basket"): shares no code, file or flag with the dev chat's /settle. The ticket-settle skill calls
// the tool `clear` once the hand-over is in WORK.md. The flag is this module's memory, nothing on disk. At the turn's
// end the chat clears; at the start after the clear, one prompt resumes the ticket. A session PR Watch started
// (PR_WATCH_BACKGROUND set) gets no tool: its end hook would read the clear as an end (dev/topics/ticket-settle.md).
import type { EngineInterface, On } from 'claude-code'
import { CLEAR_TOOL, parse, resumeText, settleArgs, settleSkill, type Handover } from './resume.ts'

const WAIT_MS = 500        // /clear is refused inside the hook itself; a moment later it runs
const STALE_MS = 15000     // a clear that did not happen must not make a later clear of the user's resume

export function register(on: On) {
  let off = true                          // not interactive, or PR Watch's: the tool does nothing
  let ours = false                        // this mod registered /settle; a project's own /settle is left alone
  let armed: Handover | null = null       // the tool was called; the turn's end takes it
  let waiting: Handover | null = null     // the clear ran; the start after it takes it

  on('session.start', async ($, e, next) => {
    off = !e.isInteractive || Boolean(await $.env.get('PR_WATCH_BACKGROUND'))
    if (!off) {
      try {
        await $.tool.register(CLEAR_TOOL)
      } catch (err) {
        off = true
        $.ui.log('ticket-settle: the clear tool was not added: ' + (err instanceof Error ? err.message : String(err)))
      }
      if (!off && !(await hasProjectSettle($, e.cwd))) ours = await addCommand($)
    }
    return next(e)
  })

  on('tool.call', { tool: 'mcp__ticket-settle__clear' }, async ($, e) => {
    if (off) return { result: 'Clearing is not available in this session. Keep working here.' }
    const h = parse(e)
    if (typeof h === 'string') return { result: h }
    armed = h
    return { result: 'Clear armed for ' + h.key + '. End this turn now with the one line the skill gives; the chat clears after it.' }
  })

  // /settle costs no model turn of its own: the skill it runs does the work. It starts from a timer, because $.command.run
  // is refused inside this hook itself.
  on('command.run', { command: 'settle' }, async ($, e, next) => {
    if (off || !ours) return next(e)
    $.clock.after(1, () => runSettle($))
    return {}
  })

  on('turn.complete', async ($, e, next) => {
    if (off || !armed || e.agentId || e.isAborted) return next(e)   // a subagent's turn or an Esc is no reply's end
    const h = armed
    armed = null
    waiting = h
    $.clock.after(WAIT_MS, async () => {
      try {
        await $.command.run({ command: 'clear' })
      } catch {
        waiting = null
      }
    })
    $.clock.after(STALE_MS, () => { if (waiting === h) waiting = null })
    return next(e)
  })

  on('classic.SessionStart', ($, e, next) => {
    if (!off && waiting && e.source === 'clear') {
      const h = waiting
      waiting = null
      $.clock.after(WAIT_MS, async () => {
        try {
          await $.prompt.submit({ text: resumeText(h) })
        } catch (err) {
          $.ui.log('ticket-settle: the resume was not sent: ' + (err instanceof Error ? err.message : String(err)))
        }
      })
    }
    return next(e)
  })
}

// A project skill named settle (the dev chat's, in the pr-watch clone) keeps the name: no command of ours there
async function hasProjectSettle($: EngineInterface, cwd: string): Promise<boolean> {
  const root = await $.session.root().catch(() => cwd)
  for (const dir of new Set([cwd, root])) if (await $.fs.exists(dir + '/.claude/skills/settle')) return true
  return false
}

async function addCommand($: EngineInterface): Promise<boolean> {
  try {
    await $.command.register({ name: 'settle', description: 'Hand this chat over and start fresh; the ticket goes on' })
    return true
  } catch (err) {
    $.ui.log('ticket-settle: /settle was not added: ' + (err instanceof Error ? err.message : String(err)))
    return false
  }
}

// The team's ticket-workflow when this Mac has one (its Settle section can change PR Watch's), else PR Watch's
async function runSettle($: EngineInterface) {
  const home = (await $.env.get('HOME')) || ''
  const team = await $.fs.exists(home + '/.claude/skills/ticket-workflow/SKILL.md')
  try {
    await $.command.run({ command: settleSkill(team), args: settleArgs })
  } catch (err) {
    $.ui.log('ticket-settle: /settle did not run: ' + (err instanceof Error ? err.message : String(err)))
  }
}
