// The strings of tests/strings.sh, the check the commit hook and the suite run, put out of a queue item as it lands in
// WORK.md, which that check reads: queue-add's items and the ones written straight into the inbox (inbox-apply).
// 2026-10-06: queued items quoting a repo's name failed a suite; 2026-10-19: the bug runner's queue commit was refused
// for a home path and a team repo's name and it sat idle two days, then for one hand-written inbox item three hours.
// Pure: the tools read <repo>/tests/strings.sh and hand its text here.

const GREP = /git grep \$mode -n -i -E "([^"]+)"/
const EDGE = `()[]{},;:. '"/-`                          // what a match may take in at its edges (the bare user id's)

// The pattern in the text of tests/strings.sh: read from it, so the two never differ. null without one
export function stringsPattern(stringsSh: string): string | null {
  for (const line of stringsSh.split('\n')) {
    const m = GREP.exec(line)
    if (m) return m[1]!
  }
  return null
}

// (text, how many): a home path becomes ~, a team repo "team-repo" (a number of the pattern "…"); <pattern>: the
// strings check's (stringsPattern), null: the text as it is
export function scrub(text: string, pattern: string | null): [string, number] {
  if (!pattern) return [text, 0]
  let count = 0
  text = text.replace(/\/Users\/[^/\s`'"]+/g, () => {   // a home path whatever the user, before the words are looked at
    count++
    return '~'
  })
  text = text.replace(new RegExp(pattern, 'gim'), (word) => {   // the pattern's edges stay as they were
    count++
    let lead = 0
    while (lead < word.length && EDGE.includes(word[lead]!)) lead++
    let tail = 0
    while (tail < word.length && EDGE.includes(word[word.length - 1 - tail]!)) tail++
    return word.slice(0, lead) + (/\d/.test(word) ? '…' : 'team-repo') + word.slice(word.length - tail)
  })
  return [text, count]
}

// The queue.log line for <count> strings put out ('' for none)
export const said = (count: number) =>
  count ? `scrubbed ${count} personal or company string${count !== 1 ? 's' : ''} (tests/run.sh's check)` : ''
