// WORK.md's "## In progress" has one line per runner: "Next: <item>" (the feature runner's) and "Next bug: <item>" (the
// bug runner's). ship-docs --in-progress sets only the line of the runner that ships; the other line and the rest stay.
// On 2026-10-08 a bug runner's ship replaced the whole section and the feature runner's line went with it. Which
// runner: its build folder, ../pr-watch-work/bugs for the bug runner, any other for the feature runner. When the two
// runners' ships meet, workmd-merge takes each line from the side that changed it (merge). Pure.

export const BUGS = 'bugs'                          // the bug runner's build folder (pr-watch-work/bugs)
export const FEATURE = 'Next:'                      // in this order in the section
export const BUG = 'Next bug:'
const END = /^(?:## |\*\*Live install state)/       // what follows the section's lines

// A folder without the slashes at its end
export const trimSlashes = (folder: string) => {
  let end = folder.length
  while (end > 0 && folder[end - 1] === '/') end--
  return folder.slice(0, end)
}

// A folder's last name, as Python's os.path.basename of its absolute path (the caller makes it absolute)
export const lastName = (folder: string) => trimSlashes(folder).split('/').pop() ?? ''

// The line this build folder's runner owns (<folder>: absolute)
export const label = (folder: string) => (lastName(folder) === BUGS ? BUG : FEATURE)

export const owns = (line: string, own: string) => line === own || line.startsWith(own + ' ')

// The runner's line in <text>, null when it has none
export const lineOf = (text: string, own: string): string | null => text.split('\n').find((l) => owns(l, own)) ?? null

// Python's ' '.join(text.split()): its words on one line
const oneLine = (text: string) => text.split(/[\s\x1c-\x1f]+/).filter(Boolean).join(' ')

// WORK.md with the runner's own line set to "<label> <text>"; a label already in <text> is not doubled. <folder>: the
// build folder, absolute
export function setNext(work: string, folder: string, text: string): string {
  const own = label(folder)
  const item = oneLine(text).replace(/^Next( bug)?:\s*/, '')
  return put(work, own, `${own} ${item}`.trimEnd())
}

// WORK.md with <own>'s line in "## In progress" set to <line>. With no such line, it is added in its place: the
// feature line first, the bug line after it. No "## In progress": as it was
export function put(work: string, own: string, line: string): string {
  const lines = work.split('\n')
  if (!lines.includes('## In progress')) return work
  const start = lines.indexOf('## In progress') + 1
  let end = lines.findIndex((l, i) => i >= start && END.test(l))
  if (end < 0) end = lines.length
  const found = lines.findIndex((l, i) => i >= start && i < end && owns(l, own))
  if (found >= 0) {
    lines[found] = line
    return lines.join('\n')
  }
  let at = start
  while (at < end && !lines[at]!.trim()) at += 1      // past the blank line under the heading
  if (own === BUG && at < end && owns(lines[at]!, FEATURE)) at += 1
  lines.splice(at, 0, line)
  if (at + 1 < lines.length && lines[at + 1]!.trim() && !owns(lines[at + 1]!, BUG)) {
    lines.splice(at + 1, 0, '')                       // a blank line before what follows: the install state, a heading
  }
  if (at === start) lines.splice(at, 0, '')          // a blank line under the heading
  return lines.join('\n')
}

// The "## In progress" section both sides changed: each runner's line from the side that changed it, the rest from
// the side that changed it. null when both changed the same line or the rest, or a line went: git merge-file settles
// it then
export function merge(base: string | null, ours: string | null, theirs: string | null): string | null {
  if (base === null || ours === null || theirs === null) return null
  const rest = [base, ours, theirs].map((s) => s.split('\n')
    .filter((l) => l.trim() && !owns(l, FEATURE) && !owns(l, BUG)).join('\n'))
  if (rest[1] !== rest[2] && rest[0] !== rest[1] && rest[0] !== rest[2]) return null
  let out = rest[1] === rest[0] ? theirs : ours
  for (const own of [FEATURE, BUG]) {
    const [b, o, t] = [base, ours, theirs].map((s) => lineOf(s, own))
    if (b !== o && o !== t && t !== b) return null    // both changed this line
    const pick = (o !== b ? o : t) ?? null
    if (pick === null && lineOf(out, own) === null) continue   // no side has it
    if (pick === null) return null
    out = put(out, own, pick)
  }
  return out
}
