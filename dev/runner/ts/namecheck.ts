// A build's tests/looks/ pictures show no real names: PR Watch's tracked files keep none, and a picture's words count
// (found 2026-10-13: redrawn pictures kept a teammate's login, and real data in 11 built halves). ship-docs asks
// nameRefusal(): each picture the build adds or changes is read (pictures/realwords.ts), and one that shows a team's
// ticket key, a listed word, or a login or name from PR Watch's authors.json is refused, naming the word and its half.
// Pure: the reading comes in as <shows>.
import { Failed, said, type Shown } from '../../pictures/realwords.ts'

const AGAIN = `Draw it again with {TOOLS}/run-queue.sh side-by-side: --blur-built blurs the built half's words, and a word in
the mockup half goes in {TOOLS}/pictures/neutral-words.local.txt ("real = neutral"), so it is swapped. Then run ship-docs
again.`

// What ship-docs says when a picture of the build (<pictures>) shows a real word, or cannot be read; else null.
// <shows>: the real words a picture shows (realwords.check, Failed when it cannot read them); <tools>: the tools root
export function nameRefusal(pictures: string[], shows: (name: string) => Shown[], tools: string): string | null {
  const told: string[] = []
  let shownAny = false
  for (const name of pictures) {
    let shown: Shown[]
    try {
      shown = shows(name)
    } catch (e) {
      if (!(e instanceof Failed)) throw e
      told.push(`ship-docs: the words of ${name} could not be read, so real names cannot be ruled out: ${e.message}`)
      continue
    }
    if (shown.length) {
      told.push('ship-docs: ' + said(shown, name))
      shownAny = true
    }
  }
  return [...told, ...(shownAny ? [AGAIN.replaceAll('{TOOLS}', () => tools)] : [])].join('\n\n') || null
}
