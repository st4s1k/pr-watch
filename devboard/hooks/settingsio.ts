// The runners' session settings written: after the pick or press that set one (its Select's onSelect or its Button's
// onPress, register.tsx, then these hooks), state/sessions.json is written SETTINGS_MS after the last of a run of them, one write at a time, the
// latest last, whole (a temp file, then a rename). A write that fails says so; the next read shows what is on disk.
import type { EngineInterface, On, Timer } from 'claude-code'
import { pending, SETTINGS_MS, settingsJson } from './settings.ts'
import { board, PANE, paths } from './state.ts'

let timer: Timer | null = null

async function write($: EngineInterface) {
  if (pending.writing) return pending.writing                // the write after it takes the latest
  pending.writing = (async () => {
    while (pending.written < pending.seq && pending.want) {
      const seq = pending.seq
      const path = board.tools + paths.sessions
      try {
        await $.fs.write(path + '.tmp', settingsJson(pending.want))
        const r = await $.process.run(['/bin/mv', '-f', path + '.tmp', path], { timeoutMs: 10000 })
        if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
        pending.written = seq
      } catch (err) {
        $.ui.toast('Could not save the session settings: ' + (err instanceof Error ? err.message : String(err)))
        pending.want = null
        pending.written = pending.seq
      }
    }
  })().finally(() => { pending.writing = null })
  return pending.writing
}

// A setting set on the pane: its write SETTINGS_MS after the last of a run
function later($: EngineInterface, e: { requestId?: string; element: string }) {
  if (e.requestId !== PANE || !/^set-/.test(e.element) || pending.written >= pending.seq) return
  if (timer) timer.cancel()
  timer = $.clock.after(SETTINGS_MS, () => {
    timer = null
    write($)
  })
}

export function registerSettings(on: On) {
  on('ui.press', async ($, e, next) => {
    const done = await next(e)
    later($, e)
    return done
  })
  on('ui.select', async ($, e, next) => {
    const done = await next(e)
    later($, e)
    return done
  })
}
