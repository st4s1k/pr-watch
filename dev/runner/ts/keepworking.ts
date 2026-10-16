// The paragraphs a build, fix or retry session's prompt ends with on the models that stop early or skip the check
// (the maintainer, 2026-10-15: "queue the rest", after Anthropic's Haiku 5.5 and Sonnet 5.5 pages; the words are
// theirs, specs/model-effort-tree.md): Haiku at any effort and Sonnet at medium or low get the keep-working and
// real-check paragraphs; Sonnet at xhigh or max gets the stop-and-report line; Opus, and Sonnet at high, get nothing.
import type { Settings } from './session.ts'

export const KEEP_WORKING = 'Keep working until everything the user asked for is done, and only stop to ask when you ' +
  'can\'t go on without the user or before a risky step. When the work the user asked for is done and checked, stop ' +
  'and report. Don\'t add new features, docs, or refactors that weren\'t asked for. If you think one would help, ' +
  'mention it at the end instead of doing it.'

export const REAL_CHECK = 'When you change code that can be run, built, or type-checked, run a real check that ' +
  'exercises the change before reporting it done: the project\'s tests, type-checker, or build, or the changed ' +
  'command itself. A syntax-only check, or a check command that failed to start, does not count. Only if no real ' +
  'check can run here, say which one you did not run and why instead of reporting the change as done.'

export const STOP_AND_REPORT = 'When the work the user asked for is done and its checks pass, stop and report. Don\'t ' +
  'start extra rounds of review or hardening on your own, and don\'t launch reviewer sub-agents unless the user asked ' +
  'for a review.'

// The words to end a session's prompt with ('' for none), from the model and effort it runs on
export function modelNote(s: Settings): string {
  if (/haiku/i.test(s.model)) return `${KEEP_WORKING}\n\n${REAL_CHECK}`
  if (!/sonnet/i.test(s.model)) return ''
  if (s.effort === 'medium' || s.effort === 'low') return `${KEEP_WORKING}\n\n${REAL_CHECK}`
  return s.effort === 'xhigh' || s.effort === 'max' ? STOP_AND_REPORT : ''
}
