// Release notes are written to the writing-std skill. The maintainer, 2026-10-08: "release notes should use
// writing-std skill". ship-docs runs `prw writing check` on the section a build session wrote. It refuses the
// section while a sentence is over 25 words. Past sections are not checked. The check is the installed prw's, not the
// build's own: a change to it reaches ship-docs after a release and an update. Pure: the check is run by the caller
// (shipdocsworld.mjs).

export const CHECK = 'prw writing check'
const RULES = `ship-docs: write the changelog section to the writing-std skill (skills-prw/writing-std/SKILL.md). Its first
bullet says what changes for the user, or "Nothing changes for you" for a test-only or internal fix. Keep one idea
per sentence, at most 25 words. Write commands, settings, files and versions exactly, in backticks. For example:

### Fixed a failing test of approving again after the lock
- **Fixed** Nothing changes for you, only a test. \`test_an_approval_the_lock_dropped_…\` failed since v1.92.0
  because it mistook the lock's removal (\`DISMISS\`) for the approval. It now tells them apart.

`

// How the check ran: its exit status (a signal's: minus its number, as Python says it), what it printed, its errors
export type Ran = { status: number; out: string; err: string }

// What ship-docs says when the section breaks the writing-std check, or null when it passes. <ran>: how the check ran
// on the section, null when prw is not found. Exit 1 is long sentences (prw may also write a line to stderr)
export function writingRefusal(ran: Ran | null): string | null {
  if (!ran) return RULES + `${CHECK} did not run: prw is not found, so the section cannot be checked.`
  if (ran.status === 0) return null
  const told = ran.status === 1 ? 'Split these sentences:' : `${CHECK} failed (exit ${ran.status}):`
  const lines = (ran.out + (ran.status === 1 ? '' : ran.err)).trim().split(/\r\n|\r|\n/)
  return RULES + told + '\n  ' + lines.join('\n  ')
}
