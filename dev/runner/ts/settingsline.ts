// run-queue.sh settings [lane] [--stage plan|build] [--size S|M|L|XL] | [lane] --source: the session
// settings the dev board set for a runner's sessions (state/sessions.json, written by the board's runner lines; the
// maintainer, 2026-10-06: "it's the model and effort for the spawned sessions for build test and so on"): prints
// "<model> <effort> <workflows>" for the runner's session, which reads it as each session starts (a session already
// running keeps its own). The lane: "" (the feature runner: its builds, fixes, rebases, the watchdog's doctors and the
// errors loop's triage), bugs (the bug runner), testfix (the tests runner) or tools (the tools runner, work.md).
//
// Each lane has two stages (the maintainer, 2026-10-15: "those lower models can be good with a good plan, and faster
// and cheaper"; specs/plan-build-split.md): "plan" (the plan session, the doctors, the triage, the groom) and "build"
// (the build, fix, rebase and docs sweep sessions). No --stage: build.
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
import { BY_SIZE, bySizeFrom, SIZES, settingsFrom } from '../../devboard/hooks/reader/sessionsettings.ts'
import { inEffect, LANES } from '../../devboard/hooks/settings.ts'

const STAGES = ['plan', 'build'] as const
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
  const s = settingsFrom(json)[(args.find((a) => (LANES as readonly string[]).includes(a)) ?? '') as Lane]
  const src = inEffect(s.source, masters.api, masters.agy)
  if (args.includes('--source')) return src
  const stage = option(args, '--stage', STAGES, 'build') as (typeof STAGES)[number]
  const part = s[stage]
  let effort = resolved(part.effort, option(args, '--size', SIZES, ''), bySizeFrom(json)[stage])
  if (effort === 'default' && !args.includes('--says-default')) effort = 'xhigh'   // a runner loop started before
  // 2026-10-07 passes what it reads as --effort, and claude takes no "default": its old default, till its restart
  return `${part.model} ${effort} ${s.workflows ? 'on' : 'off'}`
}
