// The three systems' check's world for real (systems.ts, the daily run's: systemsdayworld.mjs): the commit goes to the
// branch ci/<sha7> on the private github.com copy (by its URL, not origin: the company server gets no branch), its run
// of .github/workflows/rust.yml is looked at with gh every 30 s, each job's conclusion is read, and the branch is deleted at the
// end. Everything gh and git print goes into the log. Not tested for real (no test pushes or runs gh); systems.ts and
// the daily run carry the tests.
import { spawnSync } from 'node:child_process'
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { SYSTEMS, WAIT_MINUTES } from './systems.ts'
import { firstError } from './systemslog.ts'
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

// The jobs of run <id> (name, status, conclusion, databaseId); none when gh did not answer
function jobsOf(call, id) {
  const ran = call(60, 'run', 'view', id, '--repo', COPY, '--json', 'jobs')
  try {
    return JSON.parse(ran.stdout).jobs
  } catch {                                         // not json: gh said why in the log
    return []
  }
}

// Each system's conclusion ('' when its job did not finish) from the jobs <jobs> lists
function answerOf(jobs) {
  const answer = Object.fromEntries(SYSTEMS.map((s) => [s, '']))
  for (const job of jobs) if (job.status === 'completed' && job.name in answer) answer[job.name] = job.conclusion || ''
  return answer
}

// The log of the failed job <job> is saved the moment its job ends (gh run view --log-failed refuses while the run is
// still in progress, so the job's own log by gh api: the maintainer, 2026-11-07), under its system's name; <say>(system,
// text) puts what went wrong into queue.log
function saveFailed(call, log, job, say) {
  appendFileSync(log, `== ${job.name} ==\n`)
  const ran = call(120, 'api', `repos/${COPY}/actions/jobs/${job.databaseId}/logs`, '--allow-escape-sequences')
  const text = ran.status === 0 || ran.status === undefined ? ran.stdout ?? '' : ''
  if (!text) return say(job.name, 'no log for ' + job.name)
  appendFileSync(log, `${text}\n`)
  say(job.name, firstError(job.steps ?? [], text) || 'no error line in its log')
}

// Look at run <id> every <every> seconds until the three jobs are done or <wait> seconds have passed; a job that failed
// has its log saved at once. → each system's conclusion ('' when its job did not finish)
export function watchRun(call, log, id, say, wait = WAIT, every = 30, pause = sleep, now = Date.now) {
  const seen = []
  const until = now() + wait * 1000
  for (;;) {
    const jobs = jobsOf(call, id)
    for (const job of jobs) {
      if (job.status !== 'completed' || job.conclusion !== 'failure' || seen.includes(job.name)) continue
      seen.push(job.name)
      saveFailed(call, log, job, say)
    }
    const answer = answerOf(jobs)
    if (SYSTEMS.every((s) => answer[s]) || now() + every * 1000 > until) return answer
    pause(every)
  }
}

// A run that is not done is stopped (a cancelled run keeps no log, which is why the failed ones were saved first)
export function afterRun(call, id, answer) {
  if (SYSTEMS.some((s) => !answer[s])) call(60, 'run', 'cancel', id, '--repo', COPY)
  return answer
}

// Push <sha> to ci/<sha7> from <dir> (a folder of the clone that has the commit), watch the run, read the three
// conclusions, delete the branch; <say>(system, text) is a queue.log word for a system
export function runSystems(dir, sha, log, say = () => {}) {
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
    const call = (seconds, ...args) => gh(log, seconds, ...args)
    const left = Math.max(1, WAIT - Math.round((Date.now() - started) / 1000))
    return afterRun(call, id, watchRun(call, log, id, say, left))
  } finally {
    const gone = git(dir, 'push', URL, '--delete', branch)
    appendFileSync(log, `$ git push ${URL} --delete ${branch}\n${gone.stdout ?? ''}${gone.stderr ?? ''}`)
  }
}
