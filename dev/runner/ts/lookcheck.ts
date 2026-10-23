// A build that changes the look shows it next to its mockup. The maintainer, 2026-10-08: "the styles don't match ...
// are you using a different style for the mockup? I like the mockup style it's cleaner, more modern". ship-docs asks
// lookRefusal() with the item's text: an item that names a mockup or an accepted picture (mockups/<name>,
// specs/<name>-accepted.png) needs a new or changed tests/looks/*.png in its build, made by run-queue.sh side-by-side.
// An item that says "Nothing visible yet" ships without one: it names a mockup only as the look a later part takes
// (2026-10-08, the pulse page's log). Pure: the build's pictures come from builddiff.mjs (shipdocsworld.mjs).

const W = String.raw`\p{L}\p{N}_`                    // Python's \w
// a mockup's folder, an accepted picture
const MOCKUP = new RegExp(String.raw`mockups/[${W}.-]+|[~${W}./-]*-accepted[${W}-]*(?:\.[${W}]+)+`, 'gu')
const SHOWS_NOTHING = /\bnothing\s+visible(?:\s+yet\b|\s*\.)/i   // no built part to shoot yet
export const LOOKS = 'tests/looks/'                  // not shipped in the app, not a docs picture
const RULES = `ship-docs: this item names a mockup ({named}). Its commit needs the built part next to that mockup in one
picture, in tests/looks/. Shoot the part at the mockup's width (pictures/shoot.py, or page-shots.py --clip).
Then make the picture:

  {TOOLS}/run-queue.sh side-by-side <built.png> <mockup.png> --out {wt}/tests/looks/<item>.png

Give it the whole accepted picture: it draws the mockup again from its page with neutral names (its --help).
Look at it and fix every difference, until the two match. Then run ship-docs again.`

// A changed file that may be a side-by-side picture: tests/looks/*.png (the caller checks it is a real PNG)
export const isLook = (name: string) => name.startsWith(LOOKS) && name.endsWith('.png')

// What ship-docs says when the item names a mockup, shows a part and the build has no side-by-side picture
// (<pictures>: the build's), else null. <wt>: the build folder, <tools>: the tools root, both named in it
export function lookRefusal(item: string, pictures: string[], wt: string, tools: string): string | null {
  const named = [...new Set(item.match(MOCKUP) ?? [])].sort((a, b) => Number(a > b) - Number(a < b))
  if (!named.length || SHOWS_NOTHING.test(item)) return null   // no mockup, or nothing built to put next to it
  const fields: Record<string, string> = { named: named.join(', '), wt, TOOLS: tools }
  return pictures.length ? null : RULES.replace(/\{(named|wt|TOOLS)\}/g, (_, k: string) => fields[k]!)
}
