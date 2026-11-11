// The logs table: every log and session file the dev side writes, once (the maintainer, 2026-10-29: "this covers all
// existing log files and future ones to be added"). The daily step (board-window/src/control/logs.rs, which has the state/ names of this table: change both or neither) and the readers of past
// days (io.ts's pastLogLines, runner/ts/logrotateworld.mjs) read it; the test runner/ts/tests/logtable.test.mjs fails on a
// state/ log a source writes that is not here. Pure.
//   name    the file (a folder ends with /)    writer  who writes it     where   its folder under dev/
//   keep    archive: moved each day to state/archive/, gone after the keep days
//           last-write: gone the keep days after its last write
//           none: gone at the daily step
export const LOGS = [
  { name: 'queue.log', writer: 'the runners (sayer, run_node, toolLogged)', where: 'state', keep: 'archive' },
  { name: 'live.log', writer: 'board-window/src/cmds/livestream.rs, one line per step of a session', where: 'state', keep: 'archive' },
  { name: 'flaky.log', writer: 'world.mjs bugWorld, a test that passed in the rerun', where: 'state', keep: 'archive' },
  { name: 'prw-dev.log', writer: 'the devboard (board-window/src/cmds/restart.rs): what the program says', where: 'state', keep: 'archive' },
  { name: 'boot.log', writer: 'setup.sh, the LaunchAgent', where: 'state', keep: 'archive' },
  { name: 'live-after.log', writer: 'the post-merge git hook (board-window/src/githooks.rs): the "Live after dev/setup.sh" parts it ran', where: 'state', keep: 'archive' },
  { name: 'settle-resume.log', writer: 'board-window/src/settle.rs: each resume grant the start hook leaves and each ask for it', where: 'state', keep: 'archive' },
  { name: 'sessions/', writer: 'every session: plans, answers, suites, checks', where: 'sessions', keep: 'last-write' },
  { name: '.chrome', writer: 'a mockup shot (pictures/panel-states.py)', where: 'mockups/*', keep: 'none' },
] as const

export const KEEP_DAYS = 7                           // the least, and the default
export const MAX_DAYS = 365
export const SID_DAYS = 28                           // the sessions' .txt.sid files: the work day reads back this far

// The days the archive keeps: state/sessions.json's keepLogsDays when it is a whole number from 7 to 365, else 7
export function keepDays(json: unknown): number {
  const got = json && typeof json === 'object' ? (json as Record<string, unknown>).keepLogsDays : undefined
  return typeof got === 'number' && Number.isInteger(got) && got >= KEEP_DAYS && got <= MAX_DAYS ? got : KEEP_DAYS
}

export const STATE_LOGS: string[] = LOGS.filter((l) => l.where === 'state').map((l) => l.name)

const stem = (name: string) => name.replace(/\.log$/, '')

// The archive file of <name> for <day> ("2026-10-28"): queue-2026-10-28.log
export const archiveName = (name: string, day: string) => `${stem(name)}-${day}.log`

// The day an archive file (.log or .log.gz) holds; null for any other name
export const dayOf = (file: string): string | null => /-(\d{4}-\d{2}-\d{2})\.log(\.gz)?$/.exec(file)?.[1] ?? null

const dayNumber = (day: string) => {
  const [y, m, d] = day.split('-').map(Number)
  return Math.round(Date.UTC(y!, m! - 1, d!) / 86400000)
}

// Whether <day> is more than <keep> days before <today> (calendar days, so a clock change moves nothing)
export const tooOld = (day: string, today: string, keep: number) => dayNumber(today) - dayNumber(day) > keep

// The archive files in <files> to read for the kept days, oldest first (a name with no day is no archive)
export const pastNames = (files: string[], today: string, keep: number) =>
  files.filter((f) => dayOf(f) && !tooOld(dayOf(f)!, today, keep))
    .sort((a, b) => dayOf(a)!.localeCompare(dayOf(b)!) || a.localeCompare(b))

// The archive files in <files> past the keep days
export const expired = (files: string[], today: string, keep: number) =>
  files.filter((f) => dayOf(f) && tooOld(dayOf(f)!, today, keep))

// The state/ log names a source <text> writes (a path under state/, or a join on the state folder) that LOGS lacks
export function unlisted(text: string): string[] {
  const found = [...text.matchAll(/state\/([A-Za-z0-9_-]+\.log)\b|join\((?:f\.s|s), '([A-Za-z0-9_-]+\.log)'\)/g)]
    .map((m) => m[1] ?? m[2]!)
  return [...new Set(found)].filter((n) => !STATE_LOGS.includes(n))
}
