// /progress laid out in named sections, one line per thing (the maintainer, 2026-10-07: "jumble of words, would be
// nice to have some formatting", then "yes" to specs/progress-format.txt): the header, Released, Running now, Needs
// your answer and Usage, a blank line between; a section with nothing in it is left out. A line is at most LINE
// columns, a title in it cut with "…".
import { gateParts, ownMode, stopWords, tenth, usedOf } from '../gate.ts'
import type { BoardData, Release, Usage } from '../model.ts'
import { needs } from './needs.ts'
import { running } from './running.ts'
import { cut, LINE } from './text.ts'

// Released: how many, from which to which; the last three newest first, time, version and title in columns. `from`:
// "today", or since --since and --all's time
function released(all: Release[], from: string): string[] {
  if (!all.length) return []
  const span = all[0]!.tag + (all.length > 1 ? ' to ' + all[all.length - 1]!.tag : '')
  const last = all.slice(-3).reverse()
  const wide = Math.max(...last.map((r) => r.tag.length))
  return [`Released ${from}: ${all.length} (${span})` + (all.length > 3 ? '; the last three:' : ':'), ...last.map((r) => {
    const lead = '  ' + (r.time || r.when.slice(-5)) + '  ' + r.tag.padEnd(wide) + '  '
    return (lead + cut(r.titles.join('; '), LINE - lead.length)).trimEnd()
  })]
}

// Needs your answer, numbered: each its question and its proof, the proof on a line of its own when both do not fit
const asked = (d: BoardData) => needs(d).flatMap((n, i) => {
  const lead = '  ' + (i + 1) + '. '
  const one = lead + n.ask + ' ' + n.proof
  return one.length <= LINE ? [one] : [cut(lead + n.ask, LINE), cut(' '.repeat(lead.length) + n.proof, LINE)]
})

// What the usage gate does, by what builds may use: "builds never wait" (the whole week), "builds stop at 84 %" (a share
// kept for your own work), the week's last 12 h, or where builds pause and its times ("builds pause past the calendar,
// builds go on about Thu 14:20, no pause from Sun 20:00"); the builds' own line (budget, rate): "builds 36 % of their 40 %, …"
function gateWords(u: Usage) {
  const stop = stopWords(u)
  if (stop) return stop
  if (u.gate_free) return "no pause in the week's last 12 h"
  if (ownMode(u)) return gateParts(u).join(', ')
  return 'builds pause past ' + (u.gate_points ? u.gate_points + ' points ahead' : 'the calendar') + gateParts(u).slice(1).map((p) => ', ' + p).join('')
}

// Usage in one line: the week against the calendar and the gate, the gate on a line of its own when both do not fit
// (the week only: the 5-hour windows never run out, 2026-10-04)
function usage(u: Usage) {
  const week = '  ' + [tenth(usedOf(u)) + ' % of the week', ...(u.calendar !== null ? ['calendar ' + tenth(u.calendar) + ' %',
    u.pace.replace(/ % (ahead|behind|to spare)$/, (_, side) => ' points ' + (side === 'behind' ? 'to spare' : side))] : [])].filter(Boolean).join(' · ')
  const gate = u.calendar !== null ? gateWords(u) : ''
  if (!gate) return [week]
  return (week + ' · ' + gate).length <= LINE ? [week + ' · ' + gate] : [week, cut('  ' + gate, LINE)]
}

const section = (head: string, lines: string[]) => (lines.length ? [head, ...lines] : [])

export function text(d: BoardData, from: string): string[] {
  const parts = [
    ['PR Watch dev · ' + d.now],
    released(d.released || [], from),
    section('Running now', running(d)),
    section('Needs your answer', asked(d)),
    section('Usage', d.usage ? usage(d.usage) : []),
  ]
  return parts.filter((p) => p.length).flatMap((p, i) => (i ? ['', ...p] : p))
}
