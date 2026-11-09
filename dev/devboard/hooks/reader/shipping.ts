// The item handed to its check, from the items' lines in queue.log: its check (that its scripts parse, cargo and the
// changed files' tests pass, and test_docs when it changed the docs; before 2026-10-06 the full suite), push and release; what builds, pushes and releases
// usually take; the item built and not shipped yet; and an item's size and kind from its item file.
import type { Ship } from '../model.ts'
import { median, round, secondsBetween, stamp } from './clock.ts'
import { out, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { after, newestRelease, RELEASE, title } from './text.ts'
import { itemTag, type Lane } from './queuefolder.ts'
import { laneBy } from './lanetable.ts'

export const CHECKED =                              // an item's check
  /  (\w{7}) (?:parses|does not parse|(?:passes|fails) test_docs)|  (?:suite|quick checks) (\w{7})/
export const PUSHED = /  pushed (?!the queue)(\w+) to main/


// The middle length of the last 10 builds, in minutes: each start to its build session's READY
export function buildMinutes(log: string[]) {
  const took: number[] = []
  let began: Date | null = null
  for (const l of log) {
    const at = stamp(l)
    if (l.includes(' start: ') && at) began = at
    else if (l.includes('build session: ') && at && began) {
      if (l.includes('build session: READY')) took.push(secondsBetween(began, at) / 60)
      began = null
    }
  }
  return took.length ? round(median(took.slice(-10))) : null
}

// The bug runner's usual build: its own builds', else the feature runner's
export const bugBuildMinutes = (bugLines: string[], items: string[]) => buildMinutes(bugLines) || buildMinutes(items)

// The item's size and kind, from its item file in the lane's queue folder (else its done folder)
export async function sizeKind(io: Io, item: string, folder = 'pr-watch-dev'): Promise<[string, string]> {
  const lane = (laneBy('tmux', folder)?.folder ?? 'app') as Lane   // the lane's queue folder (lanetable.ts)
  const tag = await itemTag(io, filesOf(io), item, [lane])
  return tag ? [tag.size, tag.kind] : ['', '']
}

export type ShipRun = { sha: string; secs: number }   // a ship that runs (node cli.mjs ship <sha>): how long

// A line written before <start>, to the minute (the log's times are whole minutes)
const before = (line: string, start: number) => (stamp(line)?.getTime() ?? 0) < Math.floor(start / 60000) * 60000

// The step a running check is on, from the last of its step lines: cargo, the changed files' tests, or between steps
function stepOf(rest: string[], sha: string): string {
  const line = [...rest].reverse().find((l) => new RegExp(`  ${sha} (?:runs|passes|fails|parses|waits)`).test(l))
  if (!line) return ''
  if (line.includes(' waits for the cargo lock')) return 'lock'
  return line.includes(' runs cargo') ? 'cargo' : line.includes("runs its changed files' tests") ? 'tests' : ''
}

// A ship that runs and wrote no line yet: its Check runs since it started (the last check in the log is an older one's)
async function checking(io: Io, run: ShipRun): Promise<Ship> {
  const subject = await out(io, 'git', '-C', filesOf(io).repo, 'log', '-1', '--format=%s', run.sha)
  return { commit: run.sha.slice(0, 7), title: title(subject), check: 'running', push: 'waits', release: 'waits', version: '',
    checked: '', checked_at: '', running_secs: run.secs, step: 'scripts' }
}

// The item handed to its check last: its check, push and release, each waits, running, done or failed. <log>: the
// items' lines only (the tests job's left out); <run>: the ship that runs now, if one does; <releases>: false for the
// tests runner, whose push is not released at once (2026-10-23): it goes out with the next release
export async function shipping(io: Io, log: string[], tested: string, releaseNow: { version: string } | null,
  run: ShipRun | null = null, releases = true): Promise<Ship | null> {
  const repo = filesOf(io).repo
  let sha = tested
  let at: number | null = null
  if (!sha) {
    for (let i = log.length - 1; i >= 0; i--) {
      const m = CHECKED.exec(log[i]!)
      if (m) {
        sha = m[1] || m[2]!
        at = i
        break
      }
    }
  }
  if (run && !tested && (at === null || before(log[at]!, io.now.getTime() - run.secs * 1000))) return checking(io, run)
  if (!sha) return null
  if (at === null) {
    const i = log.findIndex((l) => new RegExp('  (?:suite|quick checks) ' + sha).test(l))
    at = i >= 0 ? i : log.length
  }
  const rest = log.slice(at)
  const has = (pattern: RegExp) => rest.some((l) => pattern.test(l))
  const line = log[at]
  const state: Ship = { commit: sha, title: title(await out(io, 'git', '-C', repo, 'log', '-1', '--format=%s', sha)),
    check: tested ? 'running' : 'waits', push: 'waits', release: 'waits', version: '',
    checked: line !== undefined ? line.slice(17).trim() : '', checked_at: line !== undefined ? line.slice(11, 16) : '' }
  if (!tested) {
    if (has(new RegExp(`  (${sha} (?:${run ? "" : "passes test_docs|"}passes its changed files' tests)|suite ${sha}: ALL CHECKS PASSED|quick checks ${sha}: ALL CHECKS PASSED|quick checks ${sha} \\(text)|  flaky: |  rerun passed`))) state.check = 'done'
    else if (has(new RegExp(`  (${sha} (?:does not parse|fails test_docs|fails cargo|fails its changed files' tests)|suite ${sha}|quick checks ${sha})`))) state.check = 'failed'
    else if (has(new RegExp(`  ${sha} (?:parses|passes test_docs)`))) state.check = run ? 'running' : 'done'   // no ship runs: it stopped short of a push
    if (state.check === 'running') state.step = stepOf(rest, sha)
  }
  if (has(PUSHED)) [state.push, state.check] = ['done', 'done']
  else if (has(/  push failed \(GitHub/)) state.push = 'running'
  else if (has(/main moved under|  park: the push failed/)) state.push = 'failed'
  const released = rest.map((l) => /  released (v\S+)|  release (v\S+) failed/.exec(l)).find((m) => m)
  if (released) [state.release, state.version] = released[1] ? ['done', released[1]] : ['failed', released[2]!]
  else if (state.push === 'done' && releaseNow) [state.release, state.version] = ['running', releaseNow.version]
  const pushed = rest.map((l) => PUSHED.exec(l)).find((m) => m)?.[1]
  if (pushed) state.pushed = pushed                                  // on GitHub now: the board links its commit page
  if (pushed && (state.release === 'failed' || state.release === 'waits')) {   // the other runner's release took it, or nothing to release
    const tag = (await out(io, 'git', '-C', repo, 'tag', '--contains', pushed, '--sort=v:refname')).split(/\s+/)
      .find((t) => RELEASE.test(t))                                  // (a test-only fix writes no changelog section)
    if (tag) [state.release, state.version] = ['done', tag]
    else if (has(/  nothing to release/) && await onlyWorkMd(io, repo, pushed)) {   // a build that changed nothing to ship
      [state.release, state.nothing] = ['done', true]
      const shipped = /already shipped in (v\d+\.\d+\.\d+)/.exec(await out(io, 'git', '-C', repo, 'log', '-1', '--format=%s', pushed))
      if (shipped) state.shipped_in = shipped[1]!
    } else if (!releases || has(/  nothing to release/)) [state.release, state.later] = ['waits', true]
  }
  if (has(/  parked "/)) state.parked = true
  if (run) state.running_secs = run.secs
  return state
}

// Whether the commit changed WORK.md and nothing else (nothing the app ships)
async function onlyWorkMd(io: Io, repo: string, sha: string) {
  const files = (await out(io, 'git', '-C', repo, 'show', '--name-only', '--format=', sha)).split('\n').filter((f) => f.trim())
  return files.length > 0 && files.every((f) => f === 'WORK.md')
}

// The middle length, in minutes, of the last 10 pushes (check or changed-file tests passed, to pushed) and releases (pushed to released)
export function medians(log: string[]) {
  const push: number[] = []
  const release: number[] = []
  let passed: Date | null = null
  let pushed: Date | null = null
  for (const l of log) {
    const at = stamp(l)
    if (!at) continue
    if (/  (suite \w+: ALL CHECKS PASSED|quick checks \w+|flaky: |\w{7} parses|\w{7} passes its changed files' tests)/.test(l)) passed = at
    else if (PUSHED.test(l)) {
      if (passed) push.push(secondsBetween(passed, at) / 60)
      passed = null
      pushed = at
    } else if (l.includes('  released v') && pushed) {
      release.push(secondsBetween(pushed, at) / 60)
      pushed = null
    }
  }
  const middle = (xs: number[], least: number) => (xs.length ? Math.max(least, round(median(xs.slice(-10)))) : least)
  return { push: middle(push, 1), release: middle(release, 3) }
}

// The newest release tag of pr-watch, "" for none
export const latestTag = async (io: Io, repo: string) =>
  newestRelease(await out(io, 'git', '-C', repo, 'tag', '--sort=-v:refname'))

// The release the runner cuts after pushing <sha>: minor when its CHANGELOG's Unreleased has an Added, else patch
export async function nextVersion(io: Io, sha: string): Promise<[string, string]> {
  const repo = filesOf(io).repo
  const last = await latestTag(io, repo)
  if (!last) return ['', '']
  const [major, minor, patch] = last.slice(1).split('.').map(Number) as [number, number, number]
  const log = await out(io, 'git', '-C', repo, 'show', sha + ':CHANGELOG.md')
  const unreleased = log.includes('## Unreleased') ? after(log, '## Unreleased').split('\n## ')[0]! : ''
  if (unreleased.includes('**Added**')) return ['minor', `v${major}.${minor + 1}.0`]
  return ['patch', `v${major}.${minor}.${patch + 1}`]
}

// The item built and not pushed yet (its READY after the last push), while nothing builds
export function builtWaiting(lines: string[], buildingNow: unknown, tested = '') {
  let lastPush = -1
  lines.forEach((l, i) => { if (l.includes('pushed ')) lastPush = i })
  const ready = lines.slice(lastPush + 1).filter((l) => l.includes('build session: READY') && after(l, 'READY ').slice(0, 7) !== tested)
  if (!ready.length || buildingNow) return null
  return after(after(ready[ready.length - 1]!, 'READY '), ' ').split(' · ')[0]!
}

