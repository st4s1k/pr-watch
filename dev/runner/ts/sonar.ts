// The SonarQube look after a tests job run (the maintainer, 2026-10-24: "run sonar before every release"; picked "Scan
// each release, queue findings"): origin/main is scanned once, in the tests job's slot, after its suite. New reliability and security issues of a scan
// become one item per lane (the maintainer, 2026-10-27: "Skip specs + one item"), grouped by file; maintainability is only counted. The first scan only sets the
// baseline. A key is queued once, ever, so an issue that is closed and reopens is not queued again. Docker or the
// server down: one line, no failure. Pure: the runner's world comes in as a SonarWorld, the real one in testsworld.mjs.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import type { Item, World } from './bugitems.ts'

export type Issue = { key: string; rule: string; file: string; line: number; message: string; quality: string; hash: string }
export type Seen = { keys: string[]; commit: string; at: string }   // state/sonar-seen.json: every key queued or in the baseline

export type SonarWorld = Pick<World, 'now' | 'say'> & {
  mainCommit(): string                              // origin/main now
  seen(): Seen | null                               // none: no scan yet
  saveSeen(s: Seen): void
  scan(): { skipped?: string; failed?: string; note?: string }   // run-queue.sh sonar-rescan --quiet; skipped: Docker or the server is down; note: a stopped container was started
  issues(): Issue[]                                 // the open reliability and security issues
  maintainability(): number                         // the open maintainability count
  add(item: Item, lane: 'bugs' | 'tools'): { ok: boolean; said: string }
  messages(from: string, to: string): string[]      // the commit messages on main after <from> up to <to>; none when <from> is gone
  markFalse(key: string, why: string): void         // false positive on the server, <why> as its comment; throws when refused
  sonarLine(text: string): void                     // the Tests heading's words, in tests-job.json
}

// The quality an issue is queued for: its first reliability or security impact (an issue may have several)
const qualityOf = (impacts: { softwareQuality?: string }[] = []) =>
  impacts.map((x) => x.softwareQuality ?? '').find((q) => q === 'RELIABILITY' || q === 'SECURITY') ?? ''

// What a failed scan said: its first ERROR line, else its first plain line (no stack, WARN or INFO line), else none
export function scanError(text: string): string {
  const all = text.split('\n').map((l) => l.trim()).filter(Boolean)
  return all.find((l) => /(^|\s|\[)ERROR(\s|\])/.test(l))
    ?? all.find((l) => !/^at\s/.test(l) && !/^(\S+\s+)?\[?(WARN|INFO)\b/.test(l))
    ?? all[0] ?? ''
}

// The issues of the pages of /api/issues/search; the CLI prints a banner before the JSON
export function issuesOf(pages: string[]): Issue[] {
  return pages.flatMap((page) => {
    const json = JSON.parse(page.slice(page.indexOf('{'))) as { issues?: Record<string, unknown>[] }
    return (json.issues ?? []).map((i) => ({
      key: String(i.key), rule: String(i.rule), file: String(i.component ?? '').replace(/^[^:]+:/, ''),
      line: Number(i.line ?? 0), message: String(i.message ?? ''), hash: String(i.hash ?? ''),
      quality: qualityOf(i.impacts as { softwareQuality?: string }[] | undefined),
    }))
  })
}

// The tools have their own queue: an issue in dev/ goes there, the rest to the bugs
export const laneOf = (file: string): 'bugs' | 'tools' => (file.startsWith('dev/') ? 'tools' : 'bugs')

// What the scan never queues: the accepted pages and mockups never ship (the maintainer, 2026-10-27)
export const skipped = (file: string) => file.startsWith('dev/specs/') || file.startsWith('dev/mockups/')

// The one item of a scan's new issues <list> in one lane, found by the scan of release <tag> at <at> ("2026-10-25 10:05"):
// a line per issue under its file, rule, line and message
export function sonarItem(list: Issue[], tag: string, at: string, lane: string): Item {
  const title = `SonarQube: ${list.length} new finding${list.length === 1 ? '' : 's'} on ${tag}.`
  const files = [...new Set(list.map((i) => i.file))].sort((a, b) => a.localeCompare(b))
  const groups = files.map((f) => `\n**${f}**\n` + list.filter((i) => i.file === f)
    .map((i) => `- ${i.rule}, line ${i.line}, ${i.quality.toLowerCase()}: ${i.message}`).join('\n')).join('\n')
  const text = `**${title}** *(S · bug)* Found by SonarQube's scan of release ${tag} (${at}). Fix the code so each ` +
    `issue is gone for the right reason; never a NOSONAR or a won't-fix.\n${groups}\n`
  return { name: `sonar-${tag.replace(/[^A-Za-z0-9]+/g, '-')}-${lane}`, title, text }
}

export type FalsePositive = { rule: string; file: string; line: number; why: string }

// The false positives a build named in its commit message: "Sonar false positive: <rule> <file>:<line>, <why>"
export const falsePositives = (messages: string[]): FalsePositive[] =>
  messages.flatMap((m) => [...m.matchAll(/Sonar false positive: (\S+) (\S+):(\d+), ([^\n]+)/g)]
    .map((x) => ({ rule: x[1]!, file: x[2]!, line: Number(x[3]), why: x[4]!.trim() })))

// The open issue a false positive means: the same rule, file and line; else the one issue of that rule in that file
// (a later item may have moved the line)
export function matchOf(fp: FalsePositive, issues: Issue[]): Issue | undefined {
  const same = issues.filter((i) => i.rule === fp.rule && i.file === fp.file)
  return same.find((i) => i.line === fp.line) ?? (same.length === 1 ? same[0] : undefined)
}

// One look after a run on release <tag>. Never throws: a scan that cannot run is a line, not a stop
export function sonarLook(w: SonarWorld, tag: string): void {
  const head = w.mainCommit()
  const seen = w.seen()
  if (head === seen?.commit) return                 // the same main: a nightly run is not scanned again
  const ran = w.scan()
  if (ran.note) w.say(ran.note)
  if (ran.skipped || ran.failed) {
    const why = ran.skipped ?? ran.failed ?? ''
    w.say(ran.skipped ? `sonar: skipped, ${why}` : `sonar: failed, ${why.split('\n')[0]}`)
    w.sonarLine(ran.failed ? 'scan failed' : why.includes('Docker') ? 'skipped, Docker down' : 'skipped, SonarQube down')
    return
  }
  let all: Issue[], maintain: number
  try {                                             // a server that does not answer: a line, not a stop
    all = w.issues()
    maintain = w.maintainability()
  } catch (e) {
    w.say(`sonar: failed, ${String((e as Error).message ?? e).split('\n')[0]}`)
    w.sonarLine('scan failed')
    return
  }
  const at = w.now()
  if (!seen) {                                      // the first scan: what is open now is never queued
    w.saveSeen({ keys: all.map((i) => i.key), commit: head, at: ymdhm(at) })
    w.say(`sonar: baseline set, ${all.length} issues`)
    w.sonarLine(`baseline set, ${maintain} maintainability`)
    return
  }
  const keys = [...seen.keys]
  for (const fp of falsePositives(w.messages(seen.commit, head))) {
    const i = matchOf(fp, all.filter((x) => !keys.includes(x.key)))
    if (!i) continue
    try {
      w.markFalse(i.key, fp.why)
      keys.push(i.key)                              // marked: the queue below skips it
      w.say(`  sonar ${tag}: ${i.key}: false positive, ${fp.why}`)
    } catch (e) {                                   // refused: queued below as before
      w.say(`  sonar ${tag}: ${i.key}: not marked, ${String((e as Error).message ?? e).split('\n')[0]}`)
    }
  }
  let queued = 0
  const fresh = all.filter((x) => !keys.includes(x.key))
  for (const i of fresh.filter((x) => skipped(x.file))) keys.push(i.key)   // never queued, never asked again
  const open = fresh.filter((x) => !skipped(x.file))
  for (const lane of ['bugs', 'tools'] as const) {
    const list = open.filter((x) => laneOf(x.file) === lane)
    if (!list.length) continue
    const took = w.add(sonarItem(list, tag, ymdhm(at), lane), lane)
    w.say(`  sonar ${tag}: ${lane}: ${list.length} findings: ${took.said}`)
    if (took.ok) {                                  // a refused one is tried at the next scan
      keys.push(...list.map((x) => x.key))
      queued += list.length
    }
  }
  w.saveSeen({ keys, commit: head, at: ymdhm(at) })
  w.sonarLine(`${queued} new queued, ${maintain} maintainability`)
}
