// The runners' session settings written: after the press that set one (a dropdown's option or the workflows button,
// register.tsx, then this hook), each press not yet written goes to run-queue.sh set-setting (runner/ts/settingwrite.mjs,
// state/sessions.json's one writer, under a lock) SETTINGS_MS after the last of a run of them, one at a time, in order.
// A write that fails says so; the next read shows what is on disk.
import type { EngineInterface, On, Timer } from 'claude-code'
import { pending, SETTINGS_MS } from './settings.ts'
import { runQueue } from './switches.ts'
import { PANE } from './state.ts'

let timer: Timer | null = null

async function write($: EngineInterface) {
  if (pending.writing) return pending.writing                // the write after it takes the latest
  pending.writing = (async () => {
    while (pending.written < pending.seq) {
      const seq = pending.seq
      for (const { lane, part, value } of pending.changes.splice(0)) {
        const failed = await runQueue($, ['set-setting', lane || 'runner', part, value])
        if (failed) $.ui.toast('Could not save the session settings: ' + failed)
      }
      pending.written = seq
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
    void write($)
  })
}

export function registerSettings(on: On) {
  on('ui.press', async ($, e, next) => {
    const done = await next(e)
    later($, e)
    return done
  })
}
