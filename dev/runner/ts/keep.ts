// What a build left uncommitted in a build folder goes on a new branch stopped/<folder>-<time> (keepwork.mjs), said
// in queue.log: at Stop (stop.ts) and before each build (buildloop.ts), so a build never meets an earlier one's
// leftovers (2026-10-09: part 5 of "Start on a ticket" sat uncommitted in ../pr-watch-work/dev, the next build would stop
// on it with FAILED).
import { nameOf } from './names.ts'

export const STOPPED_BY_YOU = 'Stopped by you'      // the kept commit's message starts so, at Stop
export const LEFT_BEFORE = 'Left by an earlier build'   // before a build

export type KeepWorld = {
  keepWork(dir: string, name: string, why: string): { branch: string; ok: boolean } | null   // what is uncommitted
  // in <dir>, on a new branch stopped/<name>-<time>, its commit's message opening with <why>, the folder left
  // clean; null: no folder, or nothing to keep
  say(line: string): void
}

// What <dir> has uncommitted goes on a branch, said
export function keep(w: KeepWorld, dir: string, name: string, why: string) {
  const kept = w.keepWork(dir, name, why)
  if (kept?.ok) w.say(`kept what ${nameOf(dir)} had uncommitted: branch ${kept.branch}`)
  else if (kept) w.say(`could not keep what ${nameOf(dir)} had uncommitted (git -C ${dir} status)`)
}
