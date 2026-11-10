// One headless Claude session (it was runner/common.sh's session, with limited and offline): it starts once ready
// (waits.ts); one the network or a Pause cut off goes on in the same session when it is green again, and so does one
// that ended while its background task still ran (claude -p stops it 10 min after the last turn; 2026-10-09: a
// build's review agent so, no READY line, the runner stopped), told to run it again in the foreground (at most 6
// times in all). Its model, effort and workflows: the dev board's for the runner's lane and the session's stage (plan
// or build, below; state/sessions.json, read once: a session keeps them to its end; "default": no --model, no --effort,
// Claude Code's own); the one retry of a failed build or fix always Opus, high. Its answer, the last
// READY, WAITING, FAILED or PARKED line (PARKED: the tools runner's), and how it ended go back to its caller. Its
// prompt opens with runner/charter.md, who does what (the maintainer, 2026-10-08: "maybe it shouldn't be a memory, but
// something a watchdog knows"). Nothing it does shows on the maintainer's screen: its prompt says so and a guard
// refuses what would (screen.ts).
// Pure: the runner's world comes in as a SessionWorld, the real one in sessionworld.mjs.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { JOBS } from '../../devboard/hooks/reader/sessionsettings.ts'
import { AGY_GOES_ON, agyArgs, agyEffort, agyModel, agyName, poolName, isFable, isGemini, poolsOf, refusalLine, refused, refusalUntil, TOO_LOW, tokensLine, type Pool, type Quota } from './agy.ts'
import { limitWait, NO_RESET, type LimitWait } from './limitwait.ts'
import { loginFailed } from './login.ts'
import { modelNote } from './keepworking.ts'
import { SCREEN_RULE } from './screen.ts'
import { ready, type WaitsWorld } from './waits.ts'

export const MOST_CUTS = 6                          // a cut-off session goes on at most this many times
export const AFTER_DROP = 60                        // seconds before it goes on after the API dropped, the network up

export type Settings = { model: string; effort: string; flows: string }   // as the settings tool says them: '' when not said

export type SessionWorld = WaitsWorld & {
  charter: string                                   // runner/charter.md: who does what, the maintainer's intent
  lane: string                                      // '' the feature runner, bugs or tools
  pauses: string                                    // the runner whose own Pause holds it (queue, bugs, tools; '' none)
  held: string                                      // the lock the runner holds (hold.ts): it starts while stopping now
  guard: string                                     // claude's --settings: screen.ts's guardSettings
  mcp: string                                       // claude's --mcp-config: mcpWithout's JSON
  now(): Date
  settings(stage: string, size: string): Settings   // this lane's for that stage and item size ('' unknown), from
                                                    // run-queue.sh settings <lane> --stage <stage> --size <size>
  answerFile(label: string): string                 // a new answer file: sessions/<time>-<label>.txt
  started(answer: string): void                     // names the session in its caller's end file (the ship beside)
  write(path: string, text: string): void
  read(path: string): string                        // '' when none
  claude(answer: string, label: string, args: string[], bin?: string): Promise<void>   // claude <args> (bin: agy) in its
  // folder, until it ends; its stream through board-window/src/cmds/livestream.rs (the tmux pane, live.log, <answer> and its .sid, a
  // conversation id for agy), its pid in <answer>.pid
  source(pool: Pool, stage?: string): string        // what this lane's or job's sessions run on now (settings --source), read each run
  agyNote: string                                   // runner/prompt-agy.md: what an Antigravity session is told more
  agyRefused(words: string, until: number, pool: Pool, left?: number): void   // a pool of Antigravity refused (at <left> % when the last read said): it rests until then (seconds since 1970), said once
  agyQuota(pool: Pool): Quota | null                // the pool's last quota read (agy.ts quotaOf)
  agySkipped(pool: Pool, q: Quota): void            // a pool with under TOO_LOW % left: it rests until its refill, said once
  agyMissed(pool: Pool): number                     // a session on it ended with no result and no refusal: how many in a row
  agyOk(pool: Pool): void                           // a session on it answered
  creditUsedUp(label: string): void                         // the API credit ran out: the flag off, said once (sessionworld.mjs)
  commitOf(sha: string): string                     // the full sha of that commit in the session's folder: itself when it
  // is one, the folder's HEAD when only that starts with it, '' when it is no commit
  usage(sids: string[]): string                     // what they cost, these sessions alone: run-queue.sh usage --session
}

// How a session ended: its result line ('' when none), its answer file, whether the account's usage limit, the
// network or its login stopped it, and how long to wait for that limit (limitwait.ts)
// and the model it ran on (the lane's; for "default" the one Claude Code said it started on, board-window/src/cmds/livestream.rs's
// <answer>.model, '' when none: the one more session is not asked when that was Opus already)
export type SessionEnd = { result: string; answer: string; limited: boolean; fableLimit: boolean; offline: boolean; login: boolean; credit: boolean; limitWait: LimitWait
  model: string; stopped: boolean }   // fableLimit: the limit is Fable's alone, not the plan's; stopped: its STOP came while it waited to start again

// What a caller says of the session it starts: the item's size (S, M, L, XL; the settings' "by size"), a retry (Opus,
// high: the one more session after a failed build or fix), the plan sessions this build follows and the failed builds
// it takes over from (their answer files' names, kept in its .how for what the item cost), the runner's STOP file
// (ends): its coming ends the wait while paused, the session not started again; <settings>: its own, not the lane's (queue-add's
// fold question); <over>: ends the wait too, at each look
export type SessionOpts = { size?: string; retry?: boolean; settings?: Settings; plans?: string[]; before?: string[]; ends?: string; over?: () => boolean }

// The settings of a retry: Opus, high (the maintainer, 2026-10-15: "choose apropriate efforts plz")
export const RETRY: Settings = { model: 'opus', effort: 'high', flows: '' }

// The stage or job key a session's label takes its settings from: a job's own key for groom, docsweep, doctor and
// triage; the lane's plan or build line for the rest
export const stageOf = (label: string) => (label in JOBS ? label : label === 'plan' ? 'plan' : 'build')

// The words a build prompt gets when the dev board turned workflows on for this lane
export const WORKFLOWS_NOTE = 'WORKFLOWS ON, overrides step 4\'s "No Workflow tool" for the review only (the ' +
  'maintainer, 2026-10-06: "yes and it should be a part of the dashboard session configuration alonside model, ' +
  'effort, and workflows toggle"; he turned it on in the dev board): run step 4\'s review as ONE workflow: 3 or 4 ' +
  'reviewers at once on the diff (correctness and edge cases; clean code and the house rules; docs and the tour; ' +
  'tests), then one more that checks their findings against the code and keeps only the real ones. Fix what it ' +
  'keeps (at most two rounds). No other workflow anywhere in your task.'

// What a session that was cut off is told when it goes on
export const cutOffPrompt = (paused: boolean) => `You were cut off mid-work (${paused ? 'the maintainer paused the ' +
  'runners' : 'the network or Claude\'s servers dropped'}); it is back now. A step of yours may have been stopped ` +
  'halfway (a command, an edit, a commit): look at the state of your folder first, then go on with your task from ' +
  'where you were. End as your task says, with its one last line.'

// What a session that ended while its background task still ran is told when it goes on
export const BACKGROUND_PROMPT = 'Your session ended while something you started in the background still ran (a ' +
  'review agent, a command), so claude -p stopped it and its work is lost. Run it again, in the foreground ' +
  '(run_in_background false) where you can, and wait for it to end, then finish your task. End as your task says, ' +
  'with its one last line.'

const LIMITED = /usage limit|hit your .*limit|reached your .*limit|limit reached|rate limit/i
// No network, VPN off, an outage
const OFFLINE = /can't reach the api|ENOTFOUND|ECONNRESET|ETIMEDOUT|overloaded|network/i

// The login is gone: "Not logged in" after the VPN dropped (2026-10-06: the maintainer "retry on it too"), "Failed to
// authenticate" for one that expired (2026-10-15 02:35: the build lane stopped and a tools build parked on it, though
// the login came back at 02:47), access taken away partway (2026-10-22 17:32: "disabled Claude subscription access"),
// "Please run /login", "Invalid API key", "OAuth token". The runners wait for the login (login.ts), the maintainer,
// 2026-10-22: "yes". The API credit gone has its own flag (CREDIT, below): that wait needs no probe.
const LOGIN = /not logged in|failed to authenticate|disabled claude subscription access|please run \/login|invalid api key|oauth token/i

// The API credit is gone (HTTP 400 invalid_request_error, "Your credit balance is too low ..."; claude -p ends with
// "Credit balance is too low", its message error billing_error: the maintainer, 2026-10-22: "yes, queue the fallback")
const CREDIT = /credit balance (is )?too low|billing_error/i

const lastLines = (texts: string[], n: number) => texts.flatMap((t) => splitLines(t).slice(-n))   // as tail -n, each
const anyLine = (texts: string[], n: number, said: RegExp) => lastLines(texts, n).some((l) => said.test(l))

// The session stopped on the account's usage limit (the week's or the 5 h window's): the last 5 lines of its answer
// and of its stderr
export const limited = (answer: string, err: string) => anyLine([answer, err], 5, LIMITED)

// The limit is Fable's own ("You've reached your Fable limit"), not the plan's
const FABLE_LIMIT = /reached your fable limit/i
export const fableLimited = (answer: string, err: string) => anyLine([answer, err], 5, FABLE_LIMIT)

// That limit's line, the one that names when it resets when one does ('' when none)
export function limitLine(answer: string, err: string) {
  const said = lastLines([answer, err], 5).filter((l) => LIMITED.test(l))
  return said.find((l) => /\bresets?\b|\|\d{10}\b/i.test(l)) ?? said[0] ?? ''
}

// The session died on the network or the API: the last 3 lines of its answer and of its stderr
export const offline = (answer: string, err: string) => anyLine([answer, err], 3, OFFLINE)

// The session died on its login: the last 3 lines of its answer and of its stderr
export const loginEnd = (answer: string, err: string) => anyLine([answer, err], 3, LOGIN)

// The session ended on the API credit being gone: the last 5 lines of its answer and of its stderr
export const creditGone = (answer: string, err: string) => anyLine([answer, err], 5, CREDIT)

// claude -p stopped what the session still ran in the background after its last turn ("Background tasks still
// running 10m after the last turn ...; stopping them", "... after 600s; terminating"): the last 3 lines of its stderr
export const backgroundStopped = (err: string) => anyLine([err], 3, /^Background tasks still running\b/i)

// Why a session with no result line goes on in the same session: its queue.log words, what it is told, the seconds
// before it goes on
const GOES_ON = {
  paused: { said: 'cut off (paused by you)', prompt: cutOffPrompt(true), wait: 0 },
  offline: { said: 'cut off (the network or the API)', prompt: cutOffPrompt(false), wait: AFTER_DROP },
  background: { said: 'ended while its background task ran (claude -p stopped it)', prompt: BACKGROUND_PROMPT,
    wait: 0 },
}

// Which of those (claude -p's own words before a guess from the network's), null when it ended for another reason
function goesOn(w: SessionWorld, answer: string, onAgy: boolean) {
  const err = w.read(answer + '.err')
  if (w.paused()) return GOES_ON.paused
  if (!onAgy && backgroundStopped(err)) return GOES_ON.background
  return offline(w.read(answer), err) ? GOES_ON.offline : null
}

// Its result: the last READY, WAITING, FAILED or PARKED line of its answer; a line wrapped in backticks or ** counts
// (2026-10-15: a build ended with "`READY ...`" and the runner said "no result line")
export const resultOf = (answer: string) =>
  answer.split('\n').map((l) => l.trim().replace(/^(?:`|\*\*)+/, '').replace(/(?:`|\*\*)+$/, ''))
    .filter((l) => /^(READY|WAITING|FAILED|PARKED) /.test(l)).at(-1) ?? ''

// Its READY with the sha made sure of (2026-10-25: a build answered a sha with its first 9 characters right and the
// rest made up; the runner trusted it). A real commit: as it is. Only HEAD starts with it: HEAD, said in queue.log.
// Neither: a FAILED answer. Not a sha ("-", a word, a path) and the words after the sha stay.
export function sureOf(w: SessionWorld, result: string, label: string) {
  const [word, sha, ...rest] = result.split(' ')
  if (word !== 'READY' || !sha || !/^[0-9a-f]{7,40}$/i.test(sha)) return result // a word or a path is no sha
  const real = w.commitOf(sha)
  if (real === sha) return result
  if (!real) return `FAILED ${label} · the READY sha ${sha} is not a commit`
  w.say(`  ${label} session: the READY sha ${sha} is not a commit, its folder's HEAD ${real} starts the same: used`)
  return [word, real, ...rest].join(' ')
}

// The tools no runner session may call: claude -p stays up until a wakeup or a timer fires, so the runner waits for
// nothing (2026-10-10: a build said READY at 23:57, its 20 min wakeup kept it up to 00:14, a doctor ended it)
export const NO_WAKEUPS = 'ScheduleWakeup,CronCreate,CronDelete'

// The session's name by its job, so the dev board's Sessions card and /resume say what each one is (the maintainer,
// 2026-10-15: "I want normal, descriptive names/suffixes", over pr-watch-ef and pr-watch-e0): the label picks it, then
// the lane
export function sessionName(lane: string, label: string) {
  if (label === 'doctor' || label === 'triage') return 'pr-watch-' + label
  if (label === 'docsweep') return 'pr-watch-docs'
  return { tools: 'pr-watch-tools', bugs: 'pr-watch-bugfix', testfix: 'pr-watch-testfix', refactor: 'pr-watch-refactor' }[lane] ?? 'pr-watch-build'
}

// claude's arguments: the prompt, the session to go on in, its name, the lane's model and effort, no wakeups, the
// screen guard's settings
export const claudeArgs = (prompt: string, sid: string, s: Settings, guard: string, name = '', mcp = '{}') => ['-p', prompt,
  ...(sid ? ['--resume', sid] : []), ...(name ? ['--name', name] : []), ...(s.model ? ['--model', s.model] : []), '--permission-mode', 'auto',
  ...(s.effort ? ['--effort', s.effort] : []), '--output-format', 'stream-json', '--verbose',
  '--disallowedTools', NO_WAKEUPS, '--settings', guard, '--strict-mcp-config', '--mcp-config', mcp]

// The MCP servers a runner session starts: the user's own, never the SonarQube one (it pulls a docker image per session and
// makes macOS ask "node would like to access data from other apps"; the maintainer, 2026-10-24). <servers>: ~/.claude.json's
export const mcpWithout = (servers: Record<string, unknown> = {}) =>
  JSON.stringify({ mcpServers: Object.fromEntries(Object.entries(servers).filter(([name]) => !/sonar/i.test(name))) })

// The lane's settings as the settings tool says them: "default" is Claude Code's own, so not passed
export function settingsOf(said: string): Settings {
  const [model = '', effort = '', ...flows] = said.trim().split(/\s+/)
  return { model: model === 'default' ? '' : model, effort: effort === 'default' ? '' : effort, flows: flows.join(' ') }
}

// Where a run goes and on which model, for the dev board's runner row (<answer>.source, JSON): Antigravity with its
// model and effort, or Claude with the lane's (empty for "default": the board reads what live saw), and when Antigravity
// is out till when a Claude run follows a refusal (seconds since 1970, 0 for none)
export const sourceOf = (onAgy: boolean, s: Settings, pool: Pool, outTill: number) => JSON.stringify(onAgy
  ? { source: 'antigravity', model: agyName(s, pool), effort: agyEffort(s), out_till: 0 }
  : { source: 'claude', model: s.model, effort: s.effort, out_till: outTill })

// The session's end in the part's end file (node cli.mjs session): its answer file, its result line, then the words
// limited, offline, login and credit when they hold
export const endLines = (end: SessionEnd) => [end.answer, end.result,
  [end.limited ? 'limited' : '', end.offline ? 'offline' : '', end.login ? 'login' : '', end.credit ? 'credit' : '']
    .filter(Boolean).join(' ')].join('\n') + '\n'

// One session of <task> named <label> (plan, build, fix, rebase, doctor, triage, groom), until it answers or stops for
// good
export async function session(w: SessionWorld, task: string, label: string, opts: SessionOpts = {}): Promise<SessionEnd> {
  const stage = opts.retry ? 'retry' : stageOf(label)
  const s = opts.retry ? RETRY : opts.settings ?? w.settings(stage, opts.size ?? '')
  const ranOf = (m: string) => `${m || 'default'} · ${s.effort || 'default'} · workflows ${s.flows || 'off'}`
  const ran = ranOf(s.model)
  const cs = isGemini(s.model) ? { ...s, model: '' } : s   // the subscription has no Gemini: its own default model
  const how = `${stage} · ${ran}`                   // the .how file; queue.log's line has the stage when label is not it
  const costs = opts.plans?.length || opts.before?.length   // the dev board adds these sessions to this one's cost
    ? `${(opts.plans ?? []).join(' ')}\n${(opts.before ?? []).join(' ')}\n` : ''
  const base = [w.charter.trim(), task, SCREEN_RULE, ...(s.flows === 'on' && label === 'build' ? [WORKFLOWS_NOTE] : []),
    ...(label === 'build' || label === 'fix' ? [modelNote(s)] : [])]
    .filter(Boolean).join('\n\n')
  let prompt = base
  let sid = ''                                      // the session (Claude) or conversation (agy) to go on in
  let sidAgy = false                                // whether that is agy's
  const sids: string[] = []                         // every Claude session id of this one (a cut one goes on as another)
  let answer = ''
  let result = ''
  let onCredit = true                               // the one go on after the API credit ran out
  let cuts = 0
  let onAgy = false
  let outTill = 0                                   // when Antigravity's refusal ends, once it has refused here
  const pools = isFable(s.model) ? [] : poolsOf(label, s)   // the Antigravity pools to try in turn, then the subscription; it has no Fable (agy models): a Fable stage runs on Claude Code only
  let at = 0                                        // the pool tried now
  let pool: Pool = pools[0] ?? 'claude'
  const goOnAtOnce = (next: string, nextSid: string) => {   // the credit's end and Antigravity's: no cut counted, no wait
    prompt = next
    sid = nextSid
    sidAgy = false                                  // both go on as Claude
  }
  const lowPool = (p: Pool) => {                    // under TOO_LOW % left: it rests (the next look finds it resting)
    const q = w.agyQuota(p)
    if (q && q.percent < TOO_LOW) w.agySkipped(p, q)
    return !!q && q.percent < TOO_LOW
  }
  for (;;) {
    if (!ready(w, opts.ends ?? '', w.held, true, opts.over)) {  // a STOP while paused: what the item left stays
      w.say(opts.over?.() ? `  ${label} session: not started, its item ended while it waited`
        : `  ${label} session: not started again, the runner's STOP came while it waited`)
      return { result: '', answer, limited: false, fableLimit: false, offline: false, login: false, credit: false, limitWait: NO_RESET, model: '', stopped: true }
    }
    while (at < pools.length && (w.source(pools[at]!, stage) !== 'antigravity' || lowPool(pools[at]!))) at++   // a pool resting, off or nearly spent is passed over
    pool = pools[Math.min(at, pools.length - 1)] ?? 'claude'
    onAgy = at < pools.length
    if (sid && sidAgy !== onAgy) {                  // the other source cannot go on in that one: the task again
      sid = ''
      prompt = AGY_GOES_ON + '\n\n' + base
    }
    answer = w.answerFile(label)
    w.write(answer + '.how', `${how}\n${w.lane || 'runner'}\n${w.pauses}\n${costs}`)   // the dev board's Watch names it; with
    w.started(answer)                               // the lane, its "default (Opus 5.5)" finds what live saw
    // (<answer>.model); a runner's own Pause finds its sessions by the third line
    w.write(answer + '.source', sourceOf(onAgy, onAgy ? s : cs, pool, outTill))   // where it runs, for the board's row
    if (onAgy) await w.claude(answer, label, agyArgs(sid ? prompt : prompt + '\n\n' + w.agyNote, sid, s, pool), 'agy')
    else await w.claude(answer, label, claudeArgs(prompt, sid, cs, w.guard, sessionName(w.lane, label), w.mcp))
    const sidText = w.read(answer + '.sid')
    const own = sidText.split('\n')[0] ?? ''
    if (own && !onAgy && !sids.includes(own)) sids.push(own)
    result = sureOf(w, resultOf(w.read(answer)), label)
    if (result) {
      if (onAgy) w.agyOk(pool)
      break
    }
    if (!onAgy && onCredit && creditGone(w.read(answer), w.read(answer + '.err'))) {   // on the subscription from now: the same
      onCredit = false                              // session goes on at once (a new one when none started), no cut
      w.creditUsedUp(label)
      w.say(`  ${label} session: the API credit ran out: it goes on at once on the subscription`)
      goOnAtOnce(sidText ? cutOffPrompt(false) : prompt, sidText ? own : sid)
      continue
    }
    if (!onAgy && loginEnd(w.read(answer), w.read(answer + '.err'))) {   // the login is gone: the lanes wait for it, nothing is resumed
      if (w.login) loginFailed(w.login)
      break
    }
    const on = goesOn(w, answer, onAgy)
    if (on && cuts < MOST_CUTS && sidText) {
      sid = own
      sidAgy = onAgy
      cuts++
      w.say(`  ${label} session ${on.said}: it goes on in the same session when it is green`)
      prompt = on.prompt
      if (on.wait) w.sleep(on.wait)                 // the API dropped with the network up: not at once
      continue
    }
    if (!onAgy) break
    const err = w.read(answer + '.err')             // Antigravity ended with no result: Claude takes the task at once
    if (refused(err) || w.agyMissed(pool) >= 2) {       // a refusal, or two ends in a row with none: it rests
      const line = refusalLine(err) || 'two sessions in a row ended with no result'
      outTill = refusalUntil(line, w.now())
      w.agyRefused(line, outTill, pool, w.agyQuota(pool)?.percent)
    }
    at++                                            // the next pool, else Claude Code: this pool's rest holds only itself
    let next = at                                   // what runs next, as the top of the loop will pick it
    while (next < pools.length && w.source(pools[next]!, stage) !== 'antigravity') next++
    w.say(`  ${label} session: Antigravity stopped partway: it goes on at once ${next < pools.length ? `on ${poolName(pools[next]!)}` : 'as a Claude Code session'}`)
    goOnAtOnce(AGY_GOES_ON + '\n\n' + base, '')
    cuts = 0                                        // Claude's cut-offs are counted from none
  }
  const used = onAgy ? tokensLine(Number(w.read(answer + '.tokens')) || 0) : w.usage(sids)
  const shown = onAgy && pool !== 'claude' ? ran.replace(s.model || 'default', agyModel(s, pool)) : onAgy ? ran : ranOf(cs.model)   // the log names the model that ran
  w.say(`  ${label} session: ${result || `no result line (see ${answer})`} · ${used} · ${stage === label ? shown : `${stage} · ${shown}`}`)
  const [text, err] = [w.read(answer), w.read(answer + '.err')]
  return { result, answer, limited: limited(text, err), fableLimit: fableLimited(text, err), offline: offline(text, err), login: !result && loginEnd(text, err),
    credit: creditGone(text, err), limitWait: limitWait(limitLine(text, err), w.now()), model: cs.model || w.read(answer + '.model').trim(),
    stopped: false }
}
