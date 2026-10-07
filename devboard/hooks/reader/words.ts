// /progress in a few plain lines, ready to pass on: released since the last look, what is being shipped and built,
// the tests job, the bug runner, the tools, the inbox, a pause or a stop, whether the runner runs (a stopped runner
// says on what and why), failed tests, the weekly groom's questions, the watchdog and usage against the calendar.
import { gateParts } from '../gate.ts'
import type { BoardData, Bugs, Stage, Usage } from '../model.ts'
import { hm } from './clock.ts'
import { stopWords } from './stop.ts'
import { words as jobWords } from './testsjob.ts'
import { toolsWords } from './tools.ts'
import { plain } from './text.ts'

// What the gate does: off, the week's last 12 h, or where builds pause and its times ("builds pause past the
// calendar, on pace again about Thu 14:20, no pause from Sun 20:00"); how far ahead is said before it
function gateWords(u: Usage) {
  if (u.gate_on === false) return `gate off: builds never pause (${u.gate_points} when on)`
  if (u.gate_free) return "no pause in the week's last 12 h"
  return 'builds pause past ' + (u.gate_points ? u.gate_points + ' % ahead' : 'the calendar') + gateParts(u).slice(1).map((p) => ', ' + p).join('')
}

// One stage after the build, in a few words: "scripts parse", "pushed 00:31", "release: v1.76.3 · being cut"
function shipWords(x: Stage) {
  const name = x.name.toLowerCase()
  if (x.state === 'done') return ({ check: x.detail, push: 'pushed ' + x.value, release: 'released ' + x.value } as Record<string, string>)[name] ?? x.detail
  if (x.state === 'running') return `${name}: ${x.detail}, ${x.value} ${x.unit}`.trimEnd()
  if (x.state === 'failed') return `${name} failed: ${x.detail}`
  return `${name} ${x.detail}`
}

const shipped = (stages: Stage[]) => stages.slice(1).map(shipWords).join(', ')

// The bug runner in one plain line
function bugWords(b: Bugs) {
  const r = b.runner
  const f = b.flight
  const n = b.queue?.count ?? 0
  const inbox = b.inbox || []
  const listed = (n ? `${n} bug${n !== 1 ? 's' : ''} in its list` : 'no bug in its list') + (inbox.length ? `, ${inbox.length} in inbox/bugs` : '')
  if (r.state === 'off') return `Bug runner: not running (run-queue.sh start starts it); ${listed}.`
  if (r.state === 'stopped' && r.stopped) {
    const s = r.stopped
    return `Bug runner: stopped at ${s.time}${s.item ? ' on ' + plain(s.item) : ''}: ${s.why}; ${listed}.`
  }
  if (r.state === 'waiting') return 'Bug runner: waiting for a bug (it looks at main every 5 min)' + (inbox.length ? `; ${inbox.length} in inbox/bugs` : '') + '.'
  let doing = b.building ? `building ${plain(b.building.item)} (${b.building.minutes} min in)` : ''
  if (f && f.commit) doing = (doing ? doing + '; ' : '') + `shipping ${f.item} (${f.commit}): ` + shipped(f.stages)
  const state = ({ paused: 'paused by the usage gate', stopping: 'stops after this bug' } as Record<string, string>)[r.state] ?? ''
  return 'Bug runner: ' + [state, doing, listed].filter(Boolean).join('; ') + '.'
}

export function text(d: BoardData, start: Date): string[] {
  const lines = (d.released || []).map((r) => `Released ${r.tag} (${r.time}): ` + r.titles.join('; '))
  if (!d.released?.length) lines.push(`Nothing released since ${hm(start)}.`)
  for (const l of d.settled || []) {                // what the runner settled by itself: it waits for you
    lines.push((l.includes('parked') ? 'Parked (waits for you in WORK.md): ' : 'Shipped past a flaky test: ') + l)
  }
  const f = d.flight
  if (f && f.commit) {                              // handed to its check: the check, the push and the release
    lines.push(`Being shipped: ${f.item} (${f.commit}): ` + shipped(f.stages) + (f.release_eta ? `; release about ${f.release_eta}` : '') + '.')
  }
  if (d.building) {
    const b = d.building
    lines.push(`Being built: ${b.item} (${b.minutes} min in)` + (b.note ? ': ' + b.note.slice(0, 140) : ''))
  }
  if (d.waiting) lines.push('Built, next to ship: ' + d.waiting)
  if (d.tests_job) lines.push(jobWords(d.tests_job))
  if (d.bugs) lines.push(bugWords(d.bugs))
  const tools = d.tools ? toolsWords(d.tools) : ''
  if (tools) lines.push(tools)
  if (d.inbox.length) lines.push('Inbox (joins the queue at the next build): ' + d.inbox.join('; '))
  const p = d.pause
  if (p) {
    lines.push((p.by === 'you' ? `Paused by you since ${p.since}: no Claude session starts until Resume`
      : `Paused since ${p.since}: no network, it goes on by itself when the health check is green`)
      + (p.waiting_for.length ? ` (not answering: ${p.waiting_for.join(', ')})` : '') + '.')
  }
  const st = d.stop
  if (st) lines.push(stopWords(st))
  const r = d.runner
  if (!r.running && !st) {
    lines.push('The runner is NOT running. Last line: ' + (r.last || ''))
    const s = r.stopped
    if (s) lines.push(`Stopped on: ${s.item || 'no item'} (${s.time}): ${s.why}` + (s.said ? `. Its session's last words: ${s.said}` : ''))
  } else if (/paused by the usage gate|stopping|queue is empty/.test(r.last || '')) lines.push('Runner: ' + r.last)
  for (const x of d.failing || []) lines.push(`Failed: ${x.test}: ${x.error}`)
  for (const n of d.not_applied || []) lines.push(`Inbox${n.lane ? ' (bugs)' : ''} at ${n.time.slice(11)}: ${n.text}`)
  const asks = d.queue?.groom?.asks || []
  if (asks.length) lines.push('The weekly groom asks you about: ' + asks.map((a) => `${a.title} (${a.list}: ${a.why})`).join('; ') + '.')
  for (const l of d.watchdog.since || []) lines.push('Watchdog: ' + l)
  if (!d.watchdog.running && !st) lines.push('The watchdog is not running (run-queue.sh start starts it).')
  const u = d.usage
  if (u) {                                          // the week only: the 5-hour windows never run out (2026-10-04)
    const against = u.calendar !== null ? `, ${u.pace} of the calendar (${u.calendar}%; ${gateWords(u)})`.replace('on pace of the calendar', 'on pace with the calendar') : ''
    lines.push(`Usage: ${u.week}% of the week${against}.`)
  }
  return lines
}
