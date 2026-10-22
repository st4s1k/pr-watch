// What a build adds or changes, not committed yet: ship-docs runs just before the item's one commit. Not the branch
// since origin/main: an item is built on the one before while that one is tested (buildloop.ts). lookcheck.ts asks
// which files, handcheck.ts which lines. The pure part: git's output read; builddiff.mjs runs git.

export type Added = [file: string, line: number, text: string]

const HUNK = /^@@ -\d+(?:,\d+)? \+(\d+)/              // where a part of the diff starts in the new file

// git's -z output as its names
export const names = (text: string) => text.split('\0').filter(Boolean)

// Split as git counts lines: on a newline only, not on a form feed
export const lines = (text: string) => (text.endsWith('\n') ? text.slice(0, -1).split('\n') : text ? text.split('\n') : [])

// The lines a changed file gains, by number, from its `git diff -U0` (one file at a time, so no header to read: a git
// setting can change its names, diff.noprefix, diff.mnemonicPrefix)
export function newLines(diff: string, name: string): Added[] {
  const found: Added[] = []
  let number = 0
  let inPart = false
  for (const line of lines(diff)) {
    const start = HUNK.exec(line)
    if (start) {
      number = Number(start[1])
      inPart = true
    } else if (inPart && line.startsWith('+')) {      // not the header's "+++ b/<name>": it comes before
      found.push([name, number, line.slice(1)])
      number += 1
    }
  }
  return found
}
