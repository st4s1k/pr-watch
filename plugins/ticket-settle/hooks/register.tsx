// A ticket session clears itself (the maintainer, 2026-11-08: "settle for ticket-workflow is a separate thing, don't
// keep all eggs in one basket"): shares no code, file or flag with the dev chat's /settle. The Settle section calls
// the tool `clear` once the hand-over is in WORK.md, or in a file of its own for a session with no ticket. The flag is
// this module's memory, nothing on disk. At the turn's end the chat clears; at the start after the clear, one prompt
// resumes the work. A session PR Watch started
// (PR_WATCH_BACKGROUND set) gets no tool: its end hook would read the clear as an end (dev/topics/ticket-settle.md).
import type { EngineInterface, On } from 'claude-code'
import { CLEAR_TOOL, handoverArgs, parse, resumeText, settleArgs, settleSkill, type Handover } from './resume.ts'

const WAIT_MS = 500        // /clear is refused inside the hook itself; a moment later it runs
const STALE_MS = 15000     // a clear that did not happen must not make a later clear of the user's resume
const COMMANDS = {
  settle: { description: 'Mark the work done, save its lessons, clear this chat and resume', args: (_dir: string | null) => settleArgs },
  handover: { description: 'Save this chat\'s state, clear it and resume; the work goes on', args: handoverArgs },
}
type Command = keyof typeof COMMANDS
const BUTTONS: Command[] = ['handover', 'settle']

export function register(on: On) {
  let off = true                          // not interactive, or PR Watch's: the tool does nothing
  const ours = new Set<string>()          // the commands this mod registered; a project's own skill keeps its name
  let projectDir: string | null = null    // the session's folder under ~/.claude/projects/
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
      for (const [name, { description }] of off ? [] : Object.entries(COMMANDS)) {
        if (!(await hasProjectSkill($, e.cwd, name)) && (await addCommand($, name, description))) ours.add(name)
      }
      $.ui.invalidate('ui.render')
    }
    return next(e)
  })

  on('tool.call', { tool: 'mcp__ticket-settle__clear' }, async ($, e) => {
    if (off) return { result: 'Clearing is not available in this session. Keep working here.' }
    const h = parse(e)
    if (typeof h === 'string') return { result: h }
    if ('file' in h && !(await isUnderProjects($, h.file))) {
      return { result: 'The hand-over file must exist under ~/.claude/projects/.' }
    }
    armed = h
    return { result: 'Clear armed for ' + ('file' in h ? h.file : h.key) + '. End this turn now with the one line the skill gives; the chat clears after it.' }
  })

  // Neither command costs a model turn of its own: the skill it runs does the work. It starts from a timer, because
  // $.command.run is refused inside this hook itself. A button does the same as the typed command.
  on('command.run', { command: 'settle' }, async ($, e, next) => {
    if (off || !ours.has('settle')) return next(e)
    runLater($, COMMANDS.settle.args(projectDir))
    return {}
  })

  on('command.run', { command: 'handover' }, async ($, e, next) => {
    if (off || !ours.has('handover')) return next(e)
    runLater($, COMMANDS.handover.args(projectDir))
    return {}
  })

  // The footer row under the prompt: the two buttons, then all that is beneath. Buttons first puts them before the
  // usage-line mod's line whichever of the two mods the engine nests outside.
  on('ui.render', { component: 'SessionMode' }, async ($, e, next) => {
    if (off || !BUTTONS.every((name) => ours.has(name))) return next(e)
    const { Box, Button, Text } = $.ui.resolve(e)
    return (
      <Box key="settle-row">
        {BUTTONS.map((name) => (
          <Box key={`box-${name}`}>
            <Button key={name} label={name} onPress={() => runLater($, COMMANDS[name].args(projectDir))} />
            <Text> </Text>
          </Box>
        ))}
        {e.props.modes.length > 0 ? <Text dimColor>· </Text> : null}
        {await next(e)}
      </Box>
    )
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
    projectDir = e.transcript_path?.slice(0, e.transcript_path.lastIndexOf('/')) || null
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

// A project skill of the same name (the dev chat's, in the pr-watch clone) keeps it: no command of ours there
async function hasProjectSkill($: EngineInterface, cwd: string, name: string): Promise<boolean> {
  const root = await $.session.root().catch(() => cwd)
  for (const dir of new Set([cwd, root])) if (await $.fs.exists(dir + '/.claude/skills/' + name)) return true
  return false
}

async function addCommand($: EngineInterface, name: string, description: string): Promise<boolean> {
  try {
    await $.command.register({ name, description })
    return true
  } catch (err) {
    $.ui.log(`ticket-settle: /${name} was not added: ` + (err instanceof Error ? err.message : String(err)))
    return false
  }
}

async function isUnderProjects($: EngineInterface, file: string): Promise<boolean> {
  const home = (await $.env.get('HOME')) || ''
  const landing = async (path: string) => (await $.fs.stat(path, { resolve: true })).realPath
  try {
    const root = await landing(home + '/.claude/projects')
    const real = await landing(file)
    return Boolean(root && real?.startsWith(root + '/'))
  } catch {
    return false
  }
}

function runLater($: EngineInterface, args: string) {
  $.clock.after(1, () => runWorkflow($, args))
}

// The team's ticket-workflow when this Mac has one (its Settle section can change PR Watch's), else PR Watch's
async function runWorkflow($: EngineInterface, args: string) {
  const home = (await $.env.get('HOME')) || ''
  const team = await $.fs.exists(home + '/.claude/skills/ticket-workflow/SKILL.md')
  try {
    await $.command.run({ command: settleSkill(team), args })
  } catch (err) {
    $.ui.log('ticket-settle: the workflow did not run: ' + (err instanceof Error ? err.message : String(err)))
  }
}
