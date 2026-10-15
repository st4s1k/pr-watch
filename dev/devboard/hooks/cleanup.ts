// What Clean up on the Sessions card ends: your pr-watch sessions that sit idle and whose name was not given by hand
// (the maintainer, 2026-10-15: "end them if eneded, or ask you to end them, clean-up"). Never a busy or blocked one,
// never one named by hand, never the board's own (pr-watch-dev), never one outside the development folders (the
// installed PR Watch's reviews are there). Pure, no $.
import type { OtherSession, Sessions } from './model.ts'
import { NAME } from './sessionname.ts'

export const cleanable = (s: Sessions | undefined, self = '') =>
  (s?.other || []).filter((o: OtherSession) => o.state === 'idle' && !o.byHand && o.name !== NAME && !!o.pid && !!o.sid && o.sid !== self)
