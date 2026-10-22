// The real words a picture still shows. It reads the picture's words (readwords.swift: the Mac's own text reading,
// headless) and finds a team's ticket key (XYZ-4672; the gallery's API- and ABC- keys aside) and each real word
// neutral.ts swaps: the word lists', PR Watch's config's, and the logins and names in its authors.json. PR Watch's
// tracked files keep no real names, and a picture's words count: found 2026-10-13, redrawn tests/looks/ pictures kept a
// teammate's login in a mockup half, and real data in 11 built halves. run-queue.sh side-by-side refuses a picture that
// shows one, or blurs the built half's (--blur-built); ship-docs checks a build's tests/looks/ pictures
// (runner/ts/namecheck.ts). Pure: the Swift tools are run by the caller's Swift (swifttool.mjs).
import { KEPT, named, type Pair } from './neutral.ts'

const CAPTION = String.raw`(?<![A-Za-z])Mockup\s*[·•∙]`   // side-by-side's name line over the mockup, where that half starts
export const BUILT = 'the built half'
export const MOCKUP = 'the mockup half'
export const WHOLE = 'the picture'
const UNREAD = 'its name line "Mockup · …" did not read, so its other words may not have either'
export const ROUNDS = 3                              // a blur can make the word beside it read as another (API-12 as APT-12)

// The tool could not be built, or stopped with an error
export class Failed extends Error {}

// A Swift tool run (swifttool.mjs): its output; <given> goes to its input; Failed when it could not
export type Swift = (name: string, args: string[], given?: string) => string

export type Word = { word: string; x: number; y: number; w: number; h: number }
export type Shown = [word: string, half: string]

const byCodePoint = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0)
const length = (text: string) => [...text].length

// One regular expression for the real words and the mockup's name line, read alike by node and Swift (ICU)
export function pattern(pairs: Pair[]): string {
  const kept = [...KEPT].sort(byCodePoint).join('|')
  const found = [String.raw`(?<![\w-])(?!(?:${kept})-)[A-Z][A-Z0-9]{1,9}-\d+(?!\w)`]   // a key neutral.swap swaps
  const reals = [...new Set(pairs.filter(([real, made]) => real.toLowerCase() !== made.toLowerCase())
    .map(([real]) => real.toLowerCase()))].sort((a, b) => length(b) - length(a) || byCodePoint(a, b))
  if (reals.length) found.push(named(reals))         // a word neutral.swap swaps: whole, or one part of a CamelCase name
  return [...found, CAPTION].join('|')
}

const isCaption = (word: Word) => new RegExp(`^(?:${CAPTION})$`).test(word.word)

// The half a word is in, by its middle: the built one left of the edge; with no edge, the whole picture
export const half = (word: Word, edge: number | null) =>
  (edge === null ? WHOLE : word.x + word.w / 2 < edge ? BUILT : MOCKUP)

// The word's box for blurboxes.swift, cut at the edge: the mockup half stays as drawn
export const box = (word: Word, edge: number) =>
  `${word.x},${word.y},${Math.max(1, Math.min(word.w, Math.trunc(edge - word.x)))},${word.h}`

const byPlace = (a: [number, number], b: [number, number]) => a[0] - b[0] || a[1] - b[1]

// The real words the picture shows, from the top, and the edge: the one given, which needs the mockup's name line
// to read (else Failed), or that line's left, the top one; null when the picture has none
function read(swift: Swift, png: string, pairs: Pair[], edge: number | null): [Word[], number | null] {
  const found = swift('readwords', [png], pattern(pairs)).split(/\r\n|\r|\n/).filter((l) => l.trim())
    .map((l) => JSON.parse(l) as Word)
  const captions = found.filter(isCaption).map((w): [number, number] => [w.y, w.x]).sort(byPlace)
  if (edge !== null && !captions.length) throw new Failed(UNREAD)
  const at = edge ?? captions[0]?.[1] ?? null
  return [found.filter((w) => !isCaption(w)).sort((a, b) => byPlace([a.y, a.x], [b.y, b.x])), at]
}

// The real words the picture shows: [word, half], each once, from the top. <edge>: where the mockup half starts, in
// device px, for a picture side-by-side has just drawn: its name line ("Mockup · …") must read, else the reading failed
// (Failed). With no edge, the name line's left; a picture with none is one part (a shot from before the build) and is
// read whole. <blur>: the built half's words are blurred, and the picture read again, until none is left, at most
// ROUNDS times
export function check(swift: Swift, png: string, pairs: Pair[], edge: number | null = null, blur = false): Shown[] {
  let [words, at] = read(swift, png, pairs, edge)
  for (let round = 0; round < (blur && at !== null ? ROUNDS : 0); round++) {
    const built = words.filter((w) => half(w, at) === BUILT)
    if (!built.length) break
    swift('blurboxes', [png, ...built.map((w) => box(w, at!))])
    ;[words, at] = read(swift, png, pairs, at)
  }
  const shown = new Map<string, Shown>()
  for (const w of words) {                           // a word read in two tiles is named once
    const where = half(w, at)
    const key = `${w.word.toLowerCase()}\0${where}`
    if (!shown.has(key)) shown.set(key, [w.word, where])
  }
  return [...shown.values()]
}

// What a refusal says: the picture, then each real word and its half
export const said = (shown: Shown[], picture: string) =>
  `${picture} still shows real words, and PR Watch's tracked files keep none:\n` +
  shown.map(([word, where]) => `  ${word}, in ${where}`).join('\n')
