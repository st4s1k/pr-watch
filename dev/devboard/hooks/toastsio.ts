// The toasts: on the 30 s timer, from the last read; each event once per session, kept as a notification
import { atom, read as readState, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'
import { board } from './state.ts'
import { fresh, type Note } from './toasts.ts'

// What a toast has already said in this session (a stop, a failed test, a release, a failed tests job run, a Stuck
// row): each once. It lives in $.state, so a reload of the module does not say it again; the releases that shipped
// before the session are noted without a toast. The notifications the toasts made are kept until dismissed.
const told = atom({ plugin: 'devboard', key: 'told' } as const, [] as string[])
const kept = atom({ plugin: 'devboard', key: 'notes' } as const, [] as Note[])

export async function tell($: EngineInterface) {
  if (!board.data) return
  const said = await readState($, told)
  board.notes = await readState($, kept)
  const { all, shown, first } = fresh(board.data, said)
  if (!all.length) return
  const at = await $.clock.now()
  for (const n of shown) $.ui.toast(n.text)
  if (shown.length) {
    await update($, kept, (old) => [...old, ...shown.map((n) => ({ key: n.key, text: n.text, at }))])
    board.notes = await readState($, kept)
    $.ui.invalidate('ui.render')
  }
  await update($, told, (old) => [...old, ...(first ? ['baseline'] : []), ...all.map((n) => n.key)])
}

export async function dismiss($: EngineInterface, key: string) {
  await update($, kept, (old) => old.filter((n) => key !== '*' && n.key !== key))
  board.notes = await readState($, kept)
  $.ui.invalidate('ui.render')
}
