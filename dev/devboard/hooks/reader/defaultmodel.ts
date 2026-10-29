// Which model and which effort "default" is for each runner's sessions, in words, for the board's session settings
// ("default (Opus 5.5)", "default (xhigh)"; the maintainer: "devboard default should mention which default", then,
// 2026-10-07: "why isn't the effort showing default as well?"). Known, not guessed:
//   1. what the latest session of that lane run on the default ran on: tools/live.mjs keeps it from Claude Code's
//      init event in <answer>.model and <answer>.effort; the runner's session (runner/ts/session.ts) writes
//      <answer>.how, "<stage> · default · …" on its first line and the lane (runner, bugs, tools) on its second
//   2. before any such session: Claude Code's own setting: ANTHROPIC_MODEL in settings.json's "env", then in the
//      environment, then settings.json's "model"; the effort: modelSettings.<model id>.effortLevel, then effortLevel
//   3. neither: "" (the board says "not known yet")
// And each alias's version for the model rows (opus, fable, sonnet, haiku: versions()), known, not guessed:
//   1. the newest session that ran on that alias: its <answer>.model, in words, without " 1M"
//   2. before any: Claude Code's own cache of /model's rows, additionalModelOptionsCache in .claude.json under the
//      config folder or the home ("Fable 5.1 · Most capable ..." in its description: the version, then the line)
//   3. neither: absent (the board's own table, models.ts, fills it)
// A model in words: claude-opus-5-5 → "Opus 5.5", claude-haiku-4-5-20251001 → "Haiku 4.5", opus → "Opus", [1m] → " 1M".
import type { Defaults, Settings } from '../model.ts'
import type { Versions } from '../models.ts'
import { asRecord, readJson, splitLines, type Entry, type Io } from './io.ts'
import { RUNNERS } from './lanetable.ts'

const MODEL_ID = /^(?:[\w.-]+\.)?claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(?:-v\d+(?::\d+)?)?$/
const LOOKED = 400                                   // the latest answers looked at, newest first
const LANES = RUNNERS.map((r) => [r.env, r.session] as const)   // the settings key, the key of a session's .how

// A model id or alias in words; "" for none
export function name(model: string) {
  let text = model.trim()
  const big = /\[(\d+)m\]$/i.exec(text)
  text = text.replace(/\[\w+\]$/, '')
  const found = MODEL_ID.exec(text)
  const words = found ? found[1]!.charAt(0).toUpperCase() + found[1]!.slice(1) + ' ' + found[2] + (found[3] ? '.' + found[3] : '')
    : /^[A-Za-z]+$/.test(text) ? text.charAt(0).toUpperCase() + text.slice(1).toLowerCase() : text
  return words + (big && words ? ' ' + big[1] + 'M' : '')
}

type How = { lane: string; ran: string[]; base: string }
const kept = new Map<string, How>()                  // a .how file is written once, as its session starts: kept between reads

// The .how files of the latest answers, newest first, each read when first asked for
function hows(io: Io, folder: string) {
  let names: Promise<Entry[]> | null = null
  const read = new Map<string, Promise<How>>()
  const one = async (e: Entry): Promise<How> => {
    const base = folder + '/' + e.name.slice(0, -4)
    const key = base + ' ' + e.size + ' ' + e.mtimeMs  // a file written again under the name is read again
    const known = kept.get(key)
    if (known) return known
    const lines = splitLines((await io.read(folder + '/' + e.name)) ?? '')
    const ran = lines.length ? lines[0]!.split(' · ').map((x) => x.trim()) : []
    if (/^(plan|build|retry)$/.test(ran[0] ?? '')) ran.shift()   // the stage first, as session.ts writes it since 2026-10-15
    const how = { lane: (lines[1] ?? '').trim(), ran, base }
    if (lines.length >= 2) kept.set(key, how)
    return how
  }
  return async function* () {
    names ||= io.list(folder).then((all) => all.filter((e) => e.name.endsWith('.how') && !e.name.startsWith('.'))
      .sort((a, b) => (a.name < b.name ? 1 : -1)).slice(0, LOOKED))
    for (const e of await names) {
      if (!read.has(e.name)) read.set(e.name, one(e))
      yield await read.get(e.name)!
    }
  }
}

// What the latest session of <lane> run on the default kept of it: part model, the model one run with no --model ran
// on; part effort, the effort one run with no --effort on <model> ran at; "" for none
async function fromSessions(io: Io, all: () => AsyncGenerator<How>, lane: string, part: 'model' | 'effort', model = 'default') {
  for await (const h of all()) {
    if (h.lane !== lane || h.ran.length < 2 || h.ran[0] !== model) continue
    if (part === 'effort' && h.ran[1] !== 'default') continue
    const kept = ((await io.read(h.base + '.' + part)) ?? '').trim()
    if (kept) return kept
  }
  return ''
}

// Claude Code's own model: ANTHROPIC_MODEL in its settings.json "env", then in the environment, then its "model"
async function ownModel(io: Io, settings: Record<string, unknown>) {
  const env = asRecord(settings.env)
  const found = [env.ANTHROPIC_MODEL, await io.env('ANTHROPIC_MODEL'), settings.model]
    .find((v) => typeof v === 'string' && v.trim())
  return typeof found === 'string' ? found.trim() : ''
}

// Claude Code's own effort for <model id>: modelSettings.<id>.effortLevel, then effortLevel
function ownEffort(settings: Record<string, unknown>, id: string) {
  const per = asRecord(settings.modelSettings)
  for (const k of [id, id.replace(/\[\w+\]$/, '')]) {
    const one = k ? asRecord(per[k]) : {}
    if (typeof one.effortLevel === 'string') return one.effortLevel
  }
  return typeof settings.effortLevel === 'string' ? settings.effortLevel : ''
}

// Which model and which effort "default" is, a lane each; "" where not known yet
export async function defaults(io: Io, answers: string, set: Settings): Promise<{ model: Defaults; effort: Defaults }> {
  const dir = (await io.env('CLAUDE_CONFIG_DIR')) || io.home + '/.claude'
  const settings = asRecord(await readJson(io, dir + '/settings.json'))
  const all = hows(io, answers)
  const own = await ownModel(io, settings)
  const model = Object.fromEntries(LANES.map(([key]) => [key, ''])) as Defaults
  const effort = Object.fromEntries(LANES.map(([key]) => [key, ''])) as Defaults
  for (const [key, lane] of LANES) {
    model[key] = name(await fromSessions(io, all, lane, 'model')) || name(own)
    const chosen = set[key]?.build.model || 'default'    // one hint a lane, from its build line
    const seen = await fromSessions(io, all, lane, 'effort', chosen)
    const id = (await fromSessions(io, all, lane, 'model', chosen)) || (chosen === 'default' ? own : '')
    effort[key] = seen || (id ? ownEffort(settings, id) : '')
  }
  return { model, effort }
}

// The newest session that ran on <alias> (--model <alias>, any lane): the model it ran on, in words; "" for none
async function aliasModel(io: Io, all: () => AsyncGenerator<How>, alias: string) {
  for await (const h of all()) {
    if (h.ran[0] !== alias) continue
    const kept = ((await io.read(h.base + '.model')) ?? '').trim()
    if (kept) return name(kept).replace(/ \d+M$/, '')
  }
  return ''
}

// Claude Code's cache of /model's rows: for each alias its version and line, from the description "Fable 5.1 · Most ..."
async function fromCache(io: Io, dir: string) {
  const found: Versions = {}
  const cache = asRecord(await readJson(io, dir + '/.claude.json')).additionalModelOptionsCache
  for (const row of Array.isArray(cache) ? cache : []) {
    const one = asRecord(row)
    const alias = typeof one.label === 'string' ? one.label.trim().toLowerCase() : ''
    const [version, ...rest] = (typeof one.description === 'string' ? one.description : '').split(' · ')
    if (alias && version?.trim()) found[alias] = { version: version.trim(), ...(rest.length ? { line: rest.join(' · ').trim() } : {}) }
  }
  return found
}

// Each alias's version, known: a session first, then the cache; an alias with neither is absent
export async function versions(io: Io, answers: string): Promise<Versions> {
  const home = (await io.env('CLAUDE_CONFIG_DIR')) || io.home
  const cached = await fromCache(io, home)
  const all = hows(io, answers)
  const found: Versions = {}
  for (const alias of ['opus', 'fable', 'sonnet', 'haiku']) {
    const seen = await aliasModel(io, all, alias)
    if (seen) found[alias] = { version: seen, ...(cached[alias]?.version === seen && cached[alias]?.line ? { line: cached[alias]!.line } : {}) }
    else if (cached[alias]) found[alias] = cached[alias]
  }
  return found
}
