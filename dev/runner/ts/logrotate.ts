// The dev logs' daily step (the maintainer, 2026-10-29: "yes, same rule for dev logs", the archive "configurable in
// settings, default 1 week"), the logrotate way with delaycompress: each log in devboard/hooks/reader/logtable.ts moves
// into state/archive/<name>-<day>.log, and the day after it is compressed (a writer that still had the file open adds
// its line first); archives past the keep days go, as do sessions' files the keep days after their last write and the
// mockups' Chrome profiles. Once a day, under one lock. Pure: logrotateworld.mjs touches the files; the health loop
// (commands.mjs) calls it each pass.
import { ymd } from '../../devboard/hooks/reader/clock.ts'
import { archiveName, expired, SID_DAYS, tooOld } from '../../devboard/hooks/reader/logtable.ts'

export type World = {
  now(): Date
  keep(): number                                    // the days kept (sessions.json's keepLogsDays)
  marked(): string                                  // state/.logs-day: the day of the last step, '' when none
  mark(day: string): void
  locked<T>(fn: () => T): T                         // fn run holding state/.logs.lock.d
  archive(): string[]                               // the file names in state/archive/
  logs(): { name: string; mtimeMs: number }[]       // the listed logs in state/ that are not empty
  compress(file: string): void                      // archive/<file>.log to .log.gz (added as a member when it exists); the plain one goes
  move(name: string, to: string): void              // state/<name> to archive/<to>; the text added when <to> exists
  drop(file: string): void                          // an archive file deleted
  sessions(): { path: string; mtimeMs: number }[]   // every file under sessions/
  dropSession(path: string): void
  tidy(): void                                      // sessions/'s empty folders removed
  chromes(): number                                 // every mockups/*/.chrome removed; how many
  say(line: string): void
}

export function rotate(w: World): void {
  const today = ymd(w.now())
  if (w.marked() === today) return
  w.locked(() => {
    if (w.marked() === today) return                // another pass did it while this one waited
    const now = w.now()
    const yesterday = ymd(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1))
    for (const file of w.archive().filter((f) => f.endsWith('.log'))) w.compress(file)   // yesterday's move
    const logs = w.logs()
    for (const l of logs) {                         // a log last written today (the first pass of the day) is still yesterday's
      const day = ymd(new Date(l.mtimeMs))
      w.move(l.name, archiveName(l.name, day < yesterday ? day : yesterday))
    }
    w.mark(today)                                   // the logs are moved: a failure below must not move them again in 30 s
    let removed = 0
    const clean = (what: () => number) => {         // each clean-up on its own: one that fails does not stop the others
      try {
        removed += what()
      } catch (error) {
        w.say(`logs: a clean-up failed: ${(error as Error).message}`)
      }
    }
    clean(() => expired(w.archive(), today, w.keep()).map((f) => w.drop(f)).length)
    clean(() => {
      const old = w.sessions().filter((s) => tooOld(ymd(new Date(s.mtimeMs)), today, s.path.endsWith('.txt.sid') ? SID_DAYS : w.keep()))
      old.forEach((s) => w.dropSession(s.path))
      w.tidy()
      return old.length
    })
    clean(() => w.chromes())
    w.say(`logs: moved ${logs.length} to archive, removed ${removed} old files`)
  })
}
