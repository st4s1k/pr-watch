// A runner that stopped because its queue is empty finished its work: it is no fault (the maintainer, 2026-10-23, over
// the red banner: "why is this red? is it something bad?"). Pure, no $.
import type { Stopped } from './model.ts'

export const finished = (s: Stopped | null | undefined) => !!s && /the queue is empty/.test(s.why || '')
