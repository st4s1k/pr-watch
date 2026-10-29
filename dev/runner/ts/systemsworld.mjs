// The three systems' check's world for real (systems.ts, the daily run's: systemsdayworld.mjs): the commit goes to the
// branch ci/<sha7> on the private github.com copy (by its URL, not origin: the company server gets no branch), its run
// of .github/workflows/rust.yml is waited for with gh, each job's conclusion is read, and the branch is deleted at the
// end. Everything gh and git print goes into the log. Not tested for real (no test pushes or runs gh); systems.ts and
// the daily run carry the tests.
import { spawnSync } from 'node:child_process'
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { SYSTEMS, WAIT_MINUTES } from './systems.ts'
import { sleep } from './waitsworld.mjs'
import { git, ownEnv } from './world.mjs'

export const COPY = 'st4s1k/pr-watch'
const URL = `https://github.com/${COPY}.git`
const WAIT = WAIT_MINUTES * 60                      // seconds the whole run may take
const FIND = 120                                    // seconds to find the run after the push
const env = ownEnv({ GH_HOST: 'github.com' })

// gh <args> with <seconds> at most; what it printed goes into the log
function gh(log, seconds, ...args) {
  const ran = spawnSync('gh', args, { encoding: 'utf8', env, timeout: seconds * 1000 })
  appendFileSync(log, `$ gh ${args.join(' ')}\n${ran.stdout ?? ''}${ran.stderr ?? ''}${ran.error ? `${ran.error.message}\n` : ''}`)
  return ran
}

// The ids of the runs of the workflow for <sha> (newest first)
function runsOf(log, sha) {
  const ran = gh(log, 60, 'run', 'list', '--repo', COPY, '--workflow', 'rust.yml', '--commit', sha, '--json', 'databaseId', '--limit', '20')
  try {
    return JSON.parse(ran.stdout).map((r) => String(r.databaseId))
  } catch {                                         // not json: gh said why in the log
    return []
  }
}

// The newest run for <sha> that was not there before the push (<old>: the ones that were: an earlier try of the same
// commit); '' when none shows within FIND seconds
function findRun(log, sha, old) {
  for (let waited = 0; waited <= FIND; waited += 10) {
    const id = runsOf(log, sha).find((r) => !old.includes(r))
    if (id) return id
    sleep(10)
  }
  return ''
}

// Each system's conclusion for run <id>: '' when its job did not finish
function conclusions(log, id) {
  const ran = gh(log, 60, 'run', 'view', id, '--repo', COPY, '--json', 'jobs')
  const answer = Object.fromEntries(SYSTEMS.map((s) => [s, '']))
  try {
    for (const job of JSON.parse(ran.stdout).jobs) if (job.status === 'completed') answer[job.name] = job.conclusion || ''
  } catch { /* not json: all silent */ }
  return answer
}

// Push <sha> to ci/<sha7> from <dir> (a folder of the clone that has the commit), wait for the run, read the three
// conclusions, delete the branch
export function runSystems(dir, sha, log) {
  mkdirSync(dirname(log), { recursive: true })
  writeFileSync(log, '')
  const branch = `ci/${sha.slice(0, 7)}`
  const silent = Object.fromEntries(SYSTEMS.map((s) => [s, '']))
  try {
    const old = runsOf(log, sha)
    const pushed = git(dir, 'push', URL, `${sha}:refs/heads/${branch}`, '--force')
    appendFileSync(log, `$ git push ${URL} ${sha}:refs/heads/${branch}\n${pushed.stdout ?? ''}${pushed.stderr ?? ''}`)
    if (pushed.status !== 0) return silent
    const started = Date.now()
    const id = findRun(log, sha, old)
    if (!id) return silent
    const left = Math.max(1, WAIT - Math.round((Date.now() - started) / 1000))
    gh(log, left, 'run', 'watch', id, '--repo', COPY, '--exit-status', '--interval', '30')
    const answer = conclusions(log, id)
    if (SYSTEMS.some((s) => !answer[s])) gh(log, 60, 'run', 'cancel', id, '--repo', COPY)   // a run not done is stopped
    if (SYSTEMS.some((s) => answer[s] && answer[s] !== 'success')) gh(log, 120, 'run', 'view', id, '--repo', COPY, '--log-failed')
    return answer
  } finally {
    const gone = git(dir, 'push', URL, '--delete', branch)
    appendFileSync(log, `$ git push ${URL} --delete ${branch}\n${gone.stdout ?? ''}${gone.stderr ?? ''}`)
  }
}
