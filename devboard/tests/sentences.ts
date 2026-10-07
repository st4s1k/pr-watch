// The writing standard's sentence check (specs/writing-std.md, "The check"), for the board's own words: each sentence
// over 25 words. A sentence ends at a full stop, a question mark or an exclamation mark; a colon or a semicolon does
// not end it. Code, links and quoted text are left out. On a row of the board, " · " and a gap of two spaces or more
// set facts side by side (the standard: " · " lays out the row and joins no ideas), so each part counts on its own.
export const MOST = 25

export function sentences(text: string): string[] {
  const plain = text.replace(/`[^`]*`/g, ' ').replace(/https?:\/\/\S+/g, ' ').replace(/"[^"]*"|“[^”]*”/g, ' ')
  return plain.split(/ · | {2,}|\n/).flatMap((part) => part.split(/(?<=[.?!])\s+/)).map((s) => s.trim()).filter(Boolean)
}

// A word has a letter or a digit: "·", "–" and "→" are none
export const words = (sentence: string) => sentence.split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length

// The sentences of `text` over MOST words
export const tooLong = (text: string) => sentences(text).filter((s) => words(s) > MOST)
