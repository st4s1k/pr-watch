// One headless Claude session as node sees it: the session itself runs in Rust (`prw-dev run session`,
// board-window/src/session/), and node starts none. Here: what a caller said of the session it started and how it ended (no
// reader is left: they go with this folder), and the words of a login that is gone, which the part `ready`'s login wait still reads
// (login.ts, loginworld.mjs; twin of `login_end` in board-window/src/session/ends.rs: change both or neither).
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import type { LimitWait } from './limitwait.ts'

export type Settings = { model: string; effort: string; flows: string }   // as the settings tool says them: '' when not said

// How a session ended: its result line ('' when none), its answer file, whether the account's usage limit, the
// network or its login stopped it, and how long to wait for that limit (limitwait.ts)
// and the model it ran on (the lane's; for "default" the one Claude Code said it started on, '' when none: the one more
// session is not asked when that was Opus already)
export type SessionEnd = { result: string; answer: string; limited: boolean; fableLimit: boolean; offline: boolean; login: boolean; credit: boolean; limitWait: LimitWait
  model: string; stopped: boolean }   // fableLimit: the limit is Fable's alone, not the plan's; stopped: its STOP came while it waited to start again

// What a caller says of the session it starts: the item's size (S, M, L, XL; the settings' "by size"), a retry (Opus,
// high: the one more session after a failed build or fix), the plan sessions this build follows and the failed builds
// it takes over from (their answer files' names, kept in its .how for what the item cost), the runner's stop
// (ends, its lane id): its coming ends the wait while paused, the session not started again; <settings>: its own, not the
// lane's (queue-add's fold question); <overFile>: that file, once there, ends the wait too; <noWait>: one that may not
// start at once is not waited for
export type SessionOpts = { size?: string; retry?: boolean; settings?: Settings; plans?: string[]; before?: string[]; ends?: string; overFile?: string; noWait?: boolean }

// The login is gone: "Not logged in" after the VPN dropped (2026-10-06: the maintainer "retry on it too"), "Failed to
// authenticate" for one that expired (2026-10-15 02:35: the build lane stopped and a tools build parked on it, though
// the login came back at 02:47), access taken away partway (2026-10-22 17:32: "disabled Claude subscription access"),
// "Please run /login", "Invalid API key", "OAuth token". The runners wait for the login (login.ts), the maintainer,
// 2026-10-22: "yes"
const LOGIN = /not logged in|failed to authenticate|disabled claude subscription access|please run \/login|invalid api key|oauth token/i

// A run died on its login: the last 3 lines of its answer and of its stderr
export const loginEnd = (answer: string, err: string) => [answer, err].flatMap((t) => splitLines(t).slice(-3)).some((l) => LOGIN.test(l))
