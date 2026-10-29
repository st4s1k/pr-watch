// run-queue.sh health-check [--cached N]: GitHub, Claude's servers and Claude's login asked at once, state/health.json
// written, one line printed; exit 0 green, 1 red (runner/ts/healthcheck.ts says each)
import { execFile } from 'node:child_process'
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fresh, healthLine, hostOf, nextHealth } from '../healthcheck.ts'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--cached N]',
  help: "GitHub, Claude's servers and Claude's login asked at once, state/health.json written, one line printed. Exit 0 green, 1 red.",
}

// <argv> within <seconds>: its exit status and what it printed; null when it did not start or ran out of time
const run = (argv, seconds) => new Promise((done) => {
  execFile(argv[0], argv.slice(1), { encoding: 'utf8', timeout: seconds * 1000, killSignal: 'SIGKILL' }, (error, stdout) => {
    if (error && (typeof error.code !== 'number' || error.killed)) done(null)
    else done({ code: error ? error.code : 0, out: stdout })
  })
})

async function github(repo) {
  const url = (await run(['git', '-C', repo, 'remote', 'get-url', 'origin'], 5))?.out.trim() ?? ''
  const r = await run(['gh', 'api', 'user', '--hostname', hostOf(url), '--jq', '.login'], 20)
  return Boolean(r && r.code === 0 && r.out.trim())
}

async function claudeServers() {
  try {
    const answer = await fetch('https://api.anthropic.com/', { signal: AbortSignal.timeout(10000) })
    await answer.body?.cancel()
    return true                                      // it answered (a 404 is an answer)
  } catch {
    return false
  }
}

async function claudeLogin() {
  const r = await run(['claude', 'auth', 'status'], 40)   // slow at times: a slow answer is not "logged out"
  try {
    return Boolean(r && JSON.parse(r.out)?.loggedIn)
  } catch {
    return false
  }
}

const load = (file) => {
  try {
    const h = JSON.parse(readFileSync(file, 'utf8'))
    return h && typeof h === 'object' ? h : {}
  } catch {
    return {}
  }
}

async function check(f, file) {
  const answers = await Promise.all([github(f.repo), claudeServers(), claudeLogin()])
  const failing = ['GitHub', "Claude's servers", "Claude's login"].filter((_, i) => !answers[i])
  const h = nextHealth(failing, load(file), new Date())
  const temp = `${file}.${process.pid}.tmp`          // the health loop and a runner's own check may write at once
  writeFileSync(temp, JSON.stringify(h))
  renameSync(temp, file)
  return h
}

export async function main(args) {
  const f = folders()
  const file = join(f.s, 'health.json')
  let h
  if (args.length > 1 && args[0] === '--cached') {
    h = load(file)
    if (!fresh(h, new Date(), Number(args[1]))) h = await check(f, file)
  } else h = await check(f, file)
  console.log(healthLine(h))
  return h.green ? 0 : 1
}
