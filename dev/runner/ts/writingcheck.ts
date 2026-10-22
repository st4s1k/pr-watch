// Release notes are written to the writing-std skill. The maintainer, 2026-10-08: "release notes should use
// writing-std skill". ship-docs runs the build's own skills/writing-std/check.py on the section a build session wrote.
// It refuses the section while a sentence is over 25 words. Past sections are not checked. Pure: the check is run by
// the caller (shipdocsworld.mjs).

export const CHECK = 'skills/writing-std/check.py'  // in the build's folder, so the build's own rules
const RULES = `ship-docs: write the changelog section to the writing-std skill (skills/writing-std/SKILL.md). Its first
bullet says what changes for the user, or "Nothing changes for you" for a test-only or internal fix. Keep one idea
per sentence, at most 25 words. Write commands, settings, files and versions exactly, in backticks. For example:

### Fixed a failing test of approving again after the lock
- **Fixed** Nothing changes for you, only a test. \`test_an_approval_the_lock_dropped_…\` failed since v1.92.0
  because it mistook the lock's removal (\`DISMISS\`) for the approval. It now tells them apart.

`

// How the check ran: its exit status (a signal's: minus its number, as Python says it), what it printed, its errors
export type Ran = { status: number; out: string; err: string }

// What ship-docs says when the section breaks the writing-std check, or null when it passes. <check>: the check's
// path; <ran>: how it ran on the section, null when it is missing
export function writingRefusal(check: string, ran: Ran | null): string | null {
  if (!ran) return RULES + `${check} is missing, so the section cannot be checked. Build on origin/main, which has it.`
  if (ran.status === 0) return null
  const long = ran.status === 1 && !ran.err          // a crash exits 1 too, but writes to stderr
  const told = long ? 'Split these sentences:' : `${CHECK} failed (exit ${ran.status}):`
  const lines = (ran.out + ran.err).trim().split(/\r\n|\r|\n/)
  return RULES + told + '\n  ' + lines.join('\n  ')
}
