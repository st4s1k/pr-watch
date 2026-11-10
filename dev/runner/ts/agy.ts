// A runner session on Antigravity (the maintainer, 2026-10-30: "I don't want any approvals blocking work"): agy -p, the
// Claude models and Gemini 4 Argon of the Google AI Pro plan, on a quota of its own that never counts in the Claude week. What it starts
// with (its model id, its arguments), how a refusal reads, and when to try again. Pure; session.ts uses it, the stream
// of a run is board-window/src/cmds/livestream.rs's. The words of a real refusal (2026-10-30): tests/fixtures/agy-refused-stderr.txt.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { resetOf } from './limitwait.ts'
import type { Settings } from './session.ts'

const REST = 5 * 3600                               // seconds of rest when the refusal names no time

// A session that stopped partway on Antigravity goes on as a Claude session with these words before its prompt
export const AGY_GOES_ON = 'A first session stopped partway: look at the folder\'s state, then go on.'

// Antigravity's two quota pools, each with its own refusal wait. A build or fix session tries Antigravity's Claude first,
// then Gemini 4 Argon, then the Claude Code subscription (the maintainer, 2026-11-04: "agy claude -> agy argon -> claude
// code subscription"); the docs sweep and the errors triage go to the Gemini pool alone, then the subscription, when the
// model in their settings is a Gemini one (2026-11-08: Gemini 3.8 Flash again, chosen by the settings, not the label; its
// own pool, refusal wait and quota line, so Argon's refusal does not rest it); every other session only the Claude pool, then the subscription
export type Pool = 'claude' | 'gemini' | 'flash'   // flash: Gemini 3.8 Flash, its own wait and quota line
export const isGemini = (model: string) => model.startsWith('gemini-')
export const isFable = (model: string) => /fable/i.test(model)
export const poolsOf = (label: string, s?: Settings): Pool[] => label === 'build' || label === 'fix' ? ['claude', 'gemini']
  : (label === 'docsweep' || label === 'triage') && s && isGemini(s.model) ? ['flash'] : ['claude']
export const ARGON = 'gemini-4-argon'
// What a pool is called in the log and in the message (2026-11-04: "Antigravity refused" did not say which pool)
export const poolName = (pool: Pool) => pool === 'gemini' ? "Antigravity's Argon" : pool === 'flash' ? "Antigravity's Flash" : "Antigravity's Claude models"

// agy's model: Argon for the Gemini pool, the settings' Gemini model for the Flash pool: "fable" in the lane's model is Fable 5.2 (agy has none: a Fable stage never goes there, the id stays
// honest), "opus" Opus 5.5, any other (sonnet, haiku, default) Sonnet 5.5; its effort low, medium or high (agy has no id above high); its id is the two with a hyphen
export const agyName = (s: Settings, pool: Pool = 'claude') => pool === 'gemini' ? ARGON : pool === 'flash' ? s.model : s.model.includes('fable') ? 'claude-fable-5-2' : `claude-${s.model.includes('opus') ? 'opus' : 'sonnet'}-5-5`
export const agyEffort = (s: Settings) => ['low', 'medium', 'high'].includes(s.effort) ? s.effort : 'high'
export const agyModel = (s: Settings, pool: Pool = 'claude') => `${agyName(s, pool)}-${agyEffort(s)}`

// agy's arguments: the prompt, the conversation to go on in, no approvals, no slash commands, the stream, the model
export const agyArgs = (prompt: string, conversation: string, s: Settings, pool: Pool = 'claude') => ['-p', prompt,
  ...(conversation ? ['--conversation', conversation] : []), '--dangerously-skip-permissions', '--disable-slash-commands',
  '--output-format', 'stream-json', '--model', agyModel(s, pool)]

// agy gave up: an "AGY_ERROR:" line (a model or API failure, the quota the usual one) or a sign-in line, in the last 5
// lines of its stderr; '' when it did not
export const refusalLine = (err: string) =>
  splitLines(err).slice(-5).reverse().find((l) => /(?:^AGY_ERROR:)|(?:\b(?:sign(?:ed)?|log(?:ged)?) ?in\b)|(?:\bunauthenticated\b)/i.test(l)) ?? ''
export const refused = (err: string) => refusalLine(err) !== ''

// When Antigravity is tried again, in seconds since 1970: the wait the refusal names ("Resets in 2h49m28s", "in 2h 30m",
// "after 3h58m"), a clock time ("resets 21:40"), else 5 hours
export function refusalUntil(line: string, now: Date) {
  const unit = { h: 3600, m: 60, s: 1 }
  const at = /\b(?:in|after)\s+(?=\d)/i.exec(line)
  const part = /(\d+)\s*(h|m(?!s)|s)(?![a-z])\s*/iy        // each "2h", "49m", "28s" after it, one after the other
  let left = 0
  part.lastIndex = at ? at.index + at[0].length : 0
  for (let m = at ? part.exec(line) : null; m; m = part.exec(line)) left += Number(m[1]) * unit[m[2]!.toLowerCase() as 'h' | 'm' | 's']
  if (left > 0) return Math.round(now.getTime() / 1000) + left
  const clock = resetOf(line, now)
  return clock ? Math.round(clock.at.getTime() / 1000) : Math.round(now.getTime() / 1000) + REST
}

// The last quota read (state/.progress-quota.json, the devboard's `agy /usage`: tab-separated family, limit, % left,
// refill time UTC): the pool's limit with the least left, null when the read is older than 15 minutes, has none for the
// pool or only "disabled" ones (the 429 refusal still catches those). Under TOO_LOW % the pool is skipped (the maintainer,
// 2026-11-04: "ok" to skipping Argon under 10 % left and showing the percent)
export const TOO_LOW = 10
export type Quota = { percent: number; of: string; until: number }   // of: "the week" or "the five hours"; until: its refill, seconds since 1970
export function quotaOf(json: string, pool: Pool, now: Date): Quota | null {
  let read: { at?: number; out?: string }
  try {
    read = JSON.parse(json)
  } catch {
    return null
  }
  if (typeof read.at !== 'number' || now.getTime() / 1000 - read.at > 15 * 60) return null
  const family = { claude: 'Claude and GPT models', gemini: 'Gemini 4 Argon', flash: 'Gemini Models' }[pool]
  let low: Quota | null = null
  for (const line of (read.out ?? '').split('\n')) {
    const [fam, limit, left, refill] = line.split('\t')
    const percent = /^(\d+(?:\.\d+)?)%$/.exec(left ?? '')
    const until = Date.parse(refill ?? '')
    if (fam !== family || !percent || Number.isNaN(until) || (low && Number(percent[1]) >= low.percent)) continue
    low = { percent: Number(percent[1]), of: /five hour/i.test(limit ?? '') ? 'the five hours' : 'the week', until: until / 1000 }
  }
  return low
}

// What the session line says of the run's size, from the result's total tokens: "Antigravity 8.6k tokens"
export const tokensLine = (tokens: number) => `Antigravity ${tokens < 1000 ? tokens : (tokens / 1000).toFixed(1) + 'k'} tokens`
