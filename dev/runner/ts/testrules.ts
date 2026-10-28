// The test rule is written once: WORK.md's "### Tests" section (DECISIONS "Tests" has the table per lane). The feature
// and bug build prompts carry it word for word, read from the base commit by code (the maintainer, 2026-10-27: "no,
// drop the old switch, queue it").
export const TESTS_HEAD = '\n\nTESTS, WORK.md\'s Rules for building, word for word:\n'

// The "### Tests" heading and its lines up to the next "## " or "### " heading, trimmed; '' when there is none
export const testsSection = (workmd: string): string => {
  const lines = workmd.split('\n')
  const from = lines.findIndex((l) => l.trim() === '### Tests')
  if (from < 0) return ''
  const rest = lines.slice(from + 1)
  const next = rest.findIndex((l) => /^##+ /.test(l))
  return [lines[from], ...(next < 0 ? rest : rest.slice(0, next))].join('\n').trim()
}
