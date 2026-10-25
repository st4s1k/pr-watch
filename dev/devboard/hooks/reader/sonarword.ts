// The "Sonar:" word a build's commit message ends with (the maintainer, 2026-10-24: "would be nice to ship releases
// without sonar issues"): "Sonar: clean", "Sonar: 2 fixed" or "Sonar: skipped, <why>". The Done row shows it short:
// "clean", "2 fixed", "skipped".
import { out, type Io } from './io.ts'
import { plain } from './text.ts'

const WORD = /^Sonar: (clean|\d+ fixed|skipped)\b/m

// The word of each commit's message, by the sha as given; a commit with no word, or no commit, is left out
export async function sonarWords(io: Io, repo: string, shas: string[]): Promise<Map<string, string>> {
  const words = new Map<string, string>()
  if (!shas.length) return words
  const log = await out(io, 'git', '-C', repo, 'show', '-s', '--format=%x00%H%n%B', ...shas)
  for (const record of log.split('\0')) {
    const [sha = '', ...body] = record.split('\n')
    const word = WORD.exec(body.join('\n'))?.[1]
    if (sha && word) for (const s of shas) if (sha.startsWith(s)) words.set(s, plain(word))
  }
  return words
}

// Each item with its commit's word, when it has one
export async function withSonar<T extends { sha: string }>(io: Io, repo: string, items: T[]): Promise<(T & { sonar?: string })[]> {
  const words = await sonarWords(io, repo, items.map((x) => x.sha))
  return items.map((x) => (words.has(x.sha) ? { ...x, sonar: words.get(x.sha)! } : x))
}
