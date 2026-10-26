// A runner that stopped because its queue is empty finished its work: it is no fault (the maintainer, 2026-10-23, over
// the red banner: "why is this red? is it something bad?"). Pure, no $.
import type { Stopped } from './model.ts'

export const finished = (s: Stopped | null | undefined) => !!s && /the queue is empty/.test(s.why || '')

// A runner you stopped (run-queue.sh stop, stop-bugs, ...; the board's Stop): its loop ended on the STOP file, amber "stopped
// by you at 20:54", never red STUCK (the maintainer, 2026-10-26: the bug runner's STUCK card said "stopped (STOP file)")
export const byYou = (s: Stopped | null | undefined) => !!s && /^stopped \(STOP/.test(s.why || '')

// No fault: its queue ran out, or you stopped it
export const calm = (s: Stopped | null | undefined) => finished(s) || byYou(s)

// What its row says when you stopped it, else ''
export const byYouWords = (s: Stopped | null | undefined) => (byYou(s) ? 'stopped by you' + (s?.time ? ' at ' + s.time : '') : '')
