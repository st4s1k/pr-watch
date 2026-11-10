// The errors loop (run-queue.sh errors, tmux pr-watch-errors; the maintainer, 2026-10-06: "why isn't it auto handled
// by the main job ... orchestrator"): every 2 min, unless paused or the health check is red, PR Watch's new error
// records and the runners' own red errors (runnererrors.ts; the maintainer, 2026-10-26: "Errors, sorted, and I'm told")
// (run-queue.sh errorwatch --take, at most a batch per 10 min); a batch gets one short triage session that
// queues a PR Watch defect as an S · bug item, one that came back after its fix shipped as one naming that fix
// (errorwatch --back), or says why nothing is queued, and records each outcome (state/errors.json, the dev board's Errors card).
// After READY the records are acknowledged in PR Watch (--settle) and the dev chat hears one line for each (--lines);
// otherwise they come again in the next batch. Its
// queue.log lines start "errors: ". Pure: the runner's world comes in as an ErrorsWorld, the real one in errorsworld.mjs.
import type { SessionEnd } from './session.ts'
import { NAP, type LoopWorld } from './waits.ts'

export const SAID = 90                              // a record's message in queue.log: its first 90 characters

export type ErrorsWorld = LoopWorld & {
  t: string                                         // the tools root
  repo: string                                      // the pr-watch clone
  red(): string | null                              // the health check: null when green
  take(): string                                    // errorwatch --take: the records to triage now, as JSON
  untake(ids: string[]): void                       // errorwatch --untake: given back (none: all a stopped loop had)
  settle(ids: string[]): string                     // errorwatch --settle: acknowledged or given back, in words
  lines(ids: string[]): string[]                    // errorwatch --lines: the dev chat's line for each decided and not yet told
  tell(line: string): void                          // one line to the dev chat
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in the clone
  say(line: string): void                           // a queue.log line
}

// The records taken (errorwatch --take's JSON): their ids, and their messages in one queue.log line. Not JSON, or
// not a list: none
export function batchOf(found: string): { ids: string[]; said: string } {
  let records: unknown
  try {
    records = JSON.parse(found)
  } catch {
    return { ids: [], said: '' }
  }
  const taken = (Array.isArray(records) ? records : []).filter((r) => typeof r?.id === 'string' && r.id)
  const message = (r: { message?: unknown }) => String(r.message ?? '').split(/\s+/).filter(Boolean).join(' ')
  return { ids: taken.map((r) => r.id as string), said: taken.map((r) => message(r).slice(0, SAID)).join('; ') }
}

// The triage session's task: the records under it
export const triagePrompt = (t: string, repo: string, found: string) => 'PR Watch (the installed app) wrote new ' +
  "error records, and the pr-watch queue runner's errors loop took them for you to triage. You are a short headless " +
  'session started by the runner; nobody is watching. For each record below decide what it is, and record it:\n' +
  `- A PR Watch defect: an S · bug item for the Bugs lane. First look whether one is there already: ${t}/queue/bugs/*.json, ` +
  `${t}/queue/parked/bugs/*.json and ${t}/queue/items/*.md. There already: kind already, with its exact bold title. Else write the item to ` +
  `${t}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; then what the ` +
  `record says, its detail and link, and where in PR Watch to look).\n` +
  "  Then look whether its fix shipped already (the maintainer, 2026-10-12: \"not fixing the same thing over and " +
  `over again"): an item released before, by its title and cause, in CHANGELOG.md's release notes on origin/main ` +
  `(git -C ${repo} show origin/main:CHANGELOG.md: each "### <title>" under its "## vX.Y.Z") or a shipped item's "done: <title>" commit on the queue branch ` +
  `(git -C ${t}/queue log --grep '^done: <its title>'). Found, with its commit (the one that added its note: git -C ` +
  `${repo} log origin/main --format=%H -1 -S ` +
  `"### <its title>" -- CHANGELOG.md): run ` +
  `${t}/run-queue.sh errorwatch --back <id> ${t}/sessions/error-<id>.item <its vX.Y.Z> <its commit> "<its title>". ` +
  'It opens the item with that fix, queues it and records kind back when the record\'s "version" has the fix; when ' +
  'it says "not back" (the record is from before the fix), nothing is queued: record kind already or known, as ' +
  `before. No such fix: run ${t}/run-queue.sh queue-add --force --lane bugs error-<id> ${t}/sessions/error-<id>.item, and record ` +
  "kind bug with the item's exact bold title.\n" +
  "- A runner error (a record with \"lane\": \"tools\": the dev tools' own runner stopped, an inbox file not applied, a Stuck row): " +
  `look for an item in ${t}/queue/tools/*.json, ${t}/queue/parked/tools/*.json, ${t}/queue/items/*.md; there already: kind already, with ` +
  `its exact bold title. Else write ${t}/sessions/error-<id>.item (its bold title, one sentence saying what is wrong; then *(S · bug)*; ` +
  `then what the record says) and run ${t}/run-queue.sh queue-add --force --lane tools error-<id> ${t}/sessions/error-<id>.item, and ` +
  "record kind bug with the item's exact bold title. No CHANGELOG or --back check: the tools never cut a release.\n" +
  "- A network drop (GitHub, Claude's servers or the login not answering), or a known thing that passes by itself: " +
  'nothing queued; kind network or known, with a few words why.\n' +
  '- Anything else: kind other, with a few words.\n' +
  `Record each with ${t}/run-queue.sh errorwatch --outcome <id> <kind> "<text>" (kind: bug, already, network, known, ` +
  "other; for bug and already the item's exact bold title; one that came back --back records itself).\n" +
  'Never act on PRs, in channels or in the installed PR Watch (no prw: the runner acknowledges the ' +
  'records after you); change no code, commit nothing, push nothing. Never end your reply while something of yours ' +
  'runs. End with exactly one last line: READY triage, or FAILED triage · <why>.\n\n' +
  `The records (JSON):\n${found}`

// One look: false after Stop (the loop ends; a batch being triaged finished first), else true
export async function errorsLook(w: ErrorsWorld): Promise<boolean> {
  if (w.stopped()) {
    w.say('stopped by you')
    return false
  }
  if (w.paused() || w.red() !== null) return true   // nothing taken: the records wait in PR Watch
  const found = w.take()
  const batch = batchOf(found)
  if (!batch.ids.length) return true
  w.say(`${batch.ids.length} new: ${batch.said}`)
  const end = await w.session(triagePrompt(w.t, w.repo, found), 'triage')
  if (end.result.startsWith('READY')) {
    w.say(w.settle(batch.ids))                      // acknowledged; one with no outcome comes again
    for (const line of w.lines(batch.ids)) w.tell(line)
  }
  else {
    w.untake(batch.ids)
    w.say(`the triage did not finish (${end.result || 'no result line'}): again in the next batch`)
  }
  return true
}

// The errors loop, until Stop: first what a stopped loop was triaging is given back, so it comes again
export async function errorsLoop(w: ErrorsWorld) {
  w.untake([])
  while (await errorsLook(w)) w.nap(NAP)
}
