// The three systems' check before a push, last of the checks: a commit that changed a file under rust/ ships only when
// its run on the private github.com copy is green on windows, linux and macos (the maintainer, 2026-10-29: "all your
// picks": Decided 7 of specs/rust-migration.md). A system that fails gets a fix session; one that does not answer in
// time parks the item with no fix session (the machine is off, no code can mend that). A commit that changes nothing
// under rust/ starts no run. Pure: the runner's world comes in as a SystemsWorld, the real one in systemsworld.mjs.
import { RUST } from './cargo.ts'
import { short } from './names.ts'

export const SYSTEMS = ['windows', 'linux', 'macos']
export const WAIT_MINUTES = 60                      // how long a run may take before a system counts as silent
const SILENT = ['cancelled', 'timed_out']          // a job cut off (the machine went away) says nothing about the code

export type SystemsWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  systems(sha: string, log: string): Record<string, string>   // push the branch, wait for the run: each system's conclusion
                                                    // ('success', 'failure', 'cancelled'; '' when it did not answer in time)
  systemsLog(sha: string): string                   // sessions/systems-<sha>.log
  say(line: string): void                           // a queue.log line
}

// The systems that failed or did not answer for <sha> (a cancelled job did not answer), and the log; none when all three are green or no rust/ file changed
export function systemsCheck(w: SystemsWorld, sha: string): { bad: string[]; quiet: string[]; log: string } {
  if (!w.changed(sha).some((path) => RUST.test(path))) return { bad: [], quiet: [], log: '' }
  const log = w.systemsLog(sha)
  w.say(`  ${short(sha)} runs on the three systems`)   // the watchdog times this wait as its own stage (hang.ts)
  const answer = w.systems(sha, log)
  const quiet = SYSTEMS.filter((s) => !answer[s] || SILENT.includes(answer[s]!))
  const bad = SYSTEMS.filter((s) => !quiet.includes(s) && answer[s] !== 'success')
  if (bad.length) w.say(`  ${short(sha)} fails on ${bad.join(', ')}`)
  else if (quiet.length) w.say(`  ${short(sha)}: no answer from ${quiet.join(', ')} (see the log)`)
  else w.say(`  ${short(sha)} on ${SYSTEMS.join(', ')}: green`)
  return { bad, quiet, log: bad.length || quiet.length ? log : '' }
}
