// run-queue.sh settings [lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source:
// the session settings the dev board set for a runner's or a job's sessions (state/sessions.json, written by the
// board's Settings table; the maintainer, 2026-10-06: "it's the model and effort for the spawned sessions for build
// test and so on"): prints "<model> <effort> <workflows>" for the session, which reads it as each session starts (a
// session already running keeps its own). The lane: "" (the feature runner: its plans, builds, fixes and rebases),
// bugs (the bug runner), testfix (the tests runner) or tools (the tools runner, work.md). The job (--job): groom,
// docsweep, doctor or triage; each has its own model, effort and source, and falls back to the feature runner's line
// for the stage it borrowed (plan for groom, doctor and triage; build for docsweep).
//
// Each lane has two stages (the maintainer, 2026-10-15: "those lower models can be good with a good plan, and faster
// and cheaper"; specs/plan-build-split.md): "plan" (the plan session) and "build" (the build, fix and rebase
// sessions). No --stage: build.
//
//   model      Claude Code's own name for it, from its /config list ("default": Claude Code's default, no --model)
//   effort     default, by-size, low, medium, high, xhigh or max (claude --effort; "default": none, Claude Code's own);
//              by-size: the effort the Settings card's By size table gives the item's size, the Plan or Build row for the
//              stage (state/sessions.json's bySize; plan S medium, M high, L xhigh, XL max; build S medium, M medium, L
//              high, XL xhigh till set), M's when --size is not said
//   workflows  on or off: on, the build prompt allows one workflow, for its review step only
//
//   source     subscription, api or antigravity (--source prints it alone): what the runner's sessions run on, its
//              pick while that source's master switch is on (state/api-key.on, state/antigravity.on and
//              no refusal wait in state/antigravity-until, runner/ts/agy.ts), else the subscription (the
//              maintainer, 2026-10-25: "global is a master gate"). A stored cloud reads as the subscription (the cloud
//              left the sources, 2026-10-30)
//
// Missing, unreadable or not one of those: the stage's default, plan opus by-size, build sonnet by-size, workflows off,
// source api. The file read as the board reads it (devboard/hooks/reader/sessionsettings.ts: each part checked, a lane
// from before the split read in the new shape). Pure: the file's JSON is given (tools/settings.mjs reads it).
import type { RunnerEnv } from '../../devboard/hooks/reader/lanetable.ts'
import { BY_SIZE, bySizeFrom, JOBS, jobFrom, SIZES, settingsFrom } from '../../devboard/hooks/reader/sessionsettings.ts'
import { inEffect, LANES } from '../../devboard/hooks/settings.ts'

const STAGES = ['plan', 'build'] as const
const JOB_KEYS = Object.keys(JOBS)
type Lane = RunnerEnv

// by-size as the effort claude takes: the map's for the item's size, M's when no size is said
export const resolved = (effort: string, size: string, map = BY_SIZE.build) => (effort === 'by-size' ? map[size] ?? map.M! : effort)

// The value after <flag> in the command line when it is one of <allowed>, else <fallback>
function option(args: string[], flag: string, allowed: readonly string[], fallback: string) {
  const at = args.indexOf(flag)
  const got = at >= 0 && at + 1 < args.length ? args[at + 1] ?? '' : ''
  return allowed.includes(got) ? got : fallback
}

// What the tool prints for <args>, <json> the file's (undefined: none, or no JSON), <masters> which master switches are on
const NONE = { api: false, agy: false }
export function settingsLine(args: string[], json: unknown, masters = NONE): string {
  const all = settingsFrom(json)
  const job = option(args, '--job', JOB_KEYS, '')
  if (job) {
    const base = all['']
    const j = jobFrom(json, job)
    if (args.includes('--source')) return inEffect(j.source ?? base.source, masters.api, masters.agy)
    const stage = JOBS[job]!
    const part = base[stage]
    let effort = j.effort ?? resolved(part.effort, '', bySizeFrom(json)[stage])
    if (effort === 'default' && !args.includes('--says-default')) effort = 'xhigh'
    return `${j.model ?? part.model} ${effort} off`
  }
  const s = all[(args.find((a) => (LANES as readonly string[]).includes(a)) ?? '') as Lane]
  const src = inEffect(s.source, masters.api, masters.agy)
  if (args.includes('--source')) return src
  const stage = option(args, '--stage', STAGES, 'build') as (typeof STAGES)[number]
  const part = s[stage]
  let effort = resolved(part.effort, option(args, '--size', SIZES, ''), bySizeFrom(json)[stage])
  if (effort === 'default' && !args.includes('--says-default')) effort = 'xhigh'   // a runner loop started before
  // 2026-10-07 passes what it reads as --effort, and claude takes no "default": its old default, till its restart
  return `${part.model} ${effort} ${s.workflows ? 'on' : 'off'}`
}
