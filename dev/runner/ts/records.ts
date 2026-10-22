// A short name from a title, for the dev side's files (records.mjs reads and writes the records themselves).

// A title's first 40 letters and digits, small, joined by "-"
export const slug = (title: string) =>
  title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '')
