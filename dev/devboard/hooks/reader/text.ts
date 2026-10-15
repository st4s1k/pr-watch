// The few text cuts every part of the reader makes, Python's split(sep, 1) and rstrip(".") in one place.

// A title without its closing dots
export const plain = (t: string) => t.replace(/\.+$/, '')

// A bold title inside a regular expression: its closing ** never follows a space, as in Markdown (queuefile.BOLD;
// 2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **")
export const BOLD = String.raw`\*\*(.*?\S)\*\*`

// A text to match as it is inside a regular expression
export const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

// A title, its closing dots off, to match inside a regular expression where it may run onto the next lines
export const titlePattern = (t: string) => plain(t).trim().split(/\s+/).map(escape).join('\\s+')

// The text after the first <sep>, "" when it is not there
export const after = (s: string, sep: string) => (s.includes(sep) ? s.slice(s.indexOf(sep) + sep.length) : '')

// A commit subject is its title, then the whole story
export const title = (subject: string) => plain(subject.split('. ')[0]!)

// A release tag: vX.Y.Z
export const RELEASE = /^v\d+\.\d+\.\d+$/

// The first release tag in git's list of tags, newest first ("git tag --sort=-v:refname"); "" for none
export const newestRelease = (tags: string) => tags.split('\n').find((t) => RELEASE.test(t)) || ''

// A text of at most <n> columns, cut with "…" when longer
export const cut = (s: string, n: number) => (s.length <= n ? s : s.slice(0, Math.max(0, n - 1)).trimEnd() + '…')

// /progress's lines: at most LINE columns; a title among other words without its closing dots, cut to TITLE
export const LINE = 100
export const TITLE = 60
export const short = (t: string) => cut(plain(t), TITLE)

// <before><title><after> in <room> columns: the title cut to what the words around it leave, never under 20
export const fit = (before: string, t: string, after: string, room: number) =>
  before + cut(plain(t), Math.max(20, Math.min(TITLE, room - before.length - after.length))) + after
