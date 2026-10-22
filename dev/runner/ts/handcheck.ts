// A plain control has the arrow, as in a Mac app: DECISIONS.md "PR Watch feels like a Mac app" (the rest has the
// arrow). On 2026-10-08 a bug build took out eight `cursor: pointer` rules that four items had shipped, copied from
// their mockups: tests/test_native.py finds the hand only after the release. ship-docs asks handRefusal(): a build that
// adds `cursor: pointer` under dashboard/ (dashboard/vendor/ aside) is refused, with its lines. Pure: the lines come
// from builddiff.mjs.
import type { Added } from './builddiff.ts'

const HAND = /cursor\s*:\s*pointer/i                  // what test_the_hand_is_for_links_only looks for
export const PAGES = 'dashboard/'                    // the app's pages
const VENDOR = 'dashboard/vendor/'                   // other people's code
const RULES = `ship-docs: this build sets the hand cursor (\`cursor: pointer\`). PR Watch feels like a Mac app: a plain control
has the arrow (DECISIONS.md), and tests/test_native.py fails on the hand after the release. A link has the hand
without it. Take these lines out, a mockup's \`cursor: pointer\` too, then run ship-docs again:
  `

// Python's sort of (file, number, text): by file, then number, then text
const order = (a: Added, b: Added) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : a[1] - b[1] || (a[2] < b[2] ? -1 : a[2] > b[2] ? 1 : 0))

// What ship-docs says when the build adds the hand under dashboard/ (<added>: the lines it adds there), else null
export function handRefusal(added: Added[]): string | null {
  const lines = [...added].sort(order).filter(([name, , text]) => !name.startsWith(VENDOR) && HAND.test(text))
    .map(([name, number, text]) => `${name}:${number}: ${text.trim()}`)
  return lines.length ? RULES + lines.join('\n  ') : null
}
