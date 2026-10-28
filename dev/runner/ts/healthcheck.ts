// run-queue.sh health-check [--cached N]: can the runners work? Green when all three answer: GitHub (gh logged in on
// pr-watch's host), Claude's servers, and Claude Code's login. The runners start no Claude session while it is red, and
// go on by themselves once it is green again (the maintainer, 2026-10-06: "if connection disappears assume it's
// paused", "when connection reappears resume", "resumed automatically if healthcheck is green").
//
//   health-check            check now, write health.json, print one line; exit 0 green, 1 red
//   health-check --cached N use health.json when it is younger than N s, else check now
//
// state/health.json: {"green", "at", "failing": [what did not answer], "red_since": when it went red (null while green)}.
// The health loop (run-queue.sh health-loop) runs it every 30 s as a process of its own, which the board's Watch finds
// (devboard/hooks/reader/lanehang.ts). Pure: tools/health-check.mjs asks and writes.
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'

export type Health = { green: boolean; at: string; failing: string[]; red_since: string | null }

export const CHECKS = ['GitHub', "Claude's servers", "Claude's login"] as const

// The GitHub host of the clone's origin (git@host:owner/repo, https://host/owner/repo); github.com when none
export function hostOf(url: string) {
  const user = url.indexOf('@')
  const host = user >= 0 ? url.slice(user + 1) : url
  const scheme = host.indexOf('://')
  return (scheme >= 0 ? host.slice(scheme + 3) : host).split(':')[0]?.split('/')[0] || 'github.com'
}

// The record after a check: what did not answer, and since when it is red (the old record's time, while it stays red)
export const nextHealth = (failing: string[], old: Record<string, unknown>, now: Date): Health => ({
  green: failing.length === 0, at: isoSeconds(now), failing,
  red_since: failing.length === 0 ? null : (typeof old.red_since === 'string' && old.red_since) || isoSeconds(now) })

// health.json younger than <seconds> (its at: local time, to the second)
export function fresh(h: Record<string, unknown>, now: Date, seconds: number) {
  return typeof h.at === 'string' && h.at !== '' && (now.getTime() - new Date(h.at).getTime()) / 1000 < seconds
}

// The one line it prints
export const healthLine = (h: Health) =>
  h.green ? 'green' : `red: ${h.failing.join(', ')} not answering since ${(h.red_since ?? '').slice(11, 16)}`
