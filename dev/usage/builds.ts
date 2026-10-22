// Which replies are the builds' own (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
// my own use?"): the runners' sessions, counted apart from the maintainer's own and PR Watch's.
//
// One rule, the dev board's too (devboard/hooks/reader/shares.ts, each runner's share): a runner session is one whose id
// a runner wrote in sessions/<time>-<label>.txt.sid (runner/ts/live.ts, for every session runner/ts/session.ts starts: the
// feature, bug and tools runners' builds, fixes and rebases, the watchdog's doctors, the errors triage, the groom),
// named from 12 h before the week on; its subagents' and workflows' logs beside its transcript (<id>/**/*.jsonl) too.
// Measured on 2026-10-14: the folders alone (the tools runner's tools-wt-runner, the work folders' pr-watch-work) found
// 6 % of the week, as the queue and bug runners run in the clone itself, beside the maintainer's own sessions; the ids
// found all 36 %. PR Watch's sessions run in its checkouts: a project folder with "pr-watch-checkouts" in its name.
// Pure: usageworld.mjs reads sessions/ for the ids (runnerIds).
import { HOUR, strftime } from './py.ts'

export const BEFORE = 12 * HOUR                      // a session started up to 12 h before the week may reply in it (shares.ts BEFORE_MS)
export const PR_WATCH = 'pr-watch-checkouts'         // PR Watch's own checkouts: its reviews, fixes and channels

// A reply as usage.ts reads it: its moment (microseconds), its units, its output tokens and the log it is in
export type Row = { at: number; units: number; output: number; path: string }

// The first runner answer file named from 12 h before `since` on (this Mac's time: sessions/20261012-075959-build.txt.sid)
export const firstName = (since: number) => strftime(since - BEFORE, '%Y%m%d-%H%M%S')

// The ids of the runner sessions among these answer files (their names, and the text of each: its lines), as
// shares.ts takes them: named from 12 h before `since` on
export function runnerIds(files: { name: string; text: () => string | null }[], since: number): Set<string> {
  const stamp = firstName(since)
  const ids = new Set<string>()
  for (const f of files) {
    if (!f.name.endsWith('.txt.sid') || f.name.startsWith('.') || f.name < stamp) continue
    for (const line of (f.text() ?? '').split('\n')) if (line.trim()) ids.add(line.trim())   // gone while read: the next look has it
  }
  return ids
}

// The log's path under `root` (Claude Code's projects folder), in parts
const partsOf = (path: string, root: string) => path.slice(root.length + 1).split('/')

// Whether the log at `path` is a runner session's: its own id, or a folder on its way there (a subagent's or a
// workflow's log beside the transcript), is one of `ids`
export const isRunner = (path: string, root: string, ids: Set<string>) =>
  partsOf(path, root).slice(1).some((p) => ids.has(p.endsWith('.jsonl') ? p.slice(0, -'.jsonl'.length) : p))

// Whether the log at `path` is a PR Watch session's: its project folder is one of PR Watch's checkouts
export const isPrWatch = (path: string, root: string) => partsOf(path, root)[0]!.includes(PR_WATCH)

// The runners' replies and PR Watch's among `rows`
export function parts(rows: Row[], root: string, ids: Set<string>): [Row[], Row[]] {
  return [rows.filter((r) => isRunner(r.path, root, ids)), rows.filter((r) => !isRunner(r.path, root, ids) && isPrWatch(r.path, root))]
}

// What `part` used of the week from `begin` to `now`, in %: its units' share of all of `rows`' there, of `used` (the
// week as the gate reads it), the scale usage.ts's course() draws with
export function share(part: Row[], rows: Row[], used: number, begin: number, now: number): number {
  const units = (rs: Row[]) => rs.reduce((sum, r) => (begin <= r.at && r.at <= now ? sum + r.units : sum), 0)
  const total = units(rows)
  return total ? (used * units(part)) / total : 0.0
}
