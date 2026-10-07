// The one check before a push (it was run-queue.sh's syntax_check): each Python and shell script the item changed
// parses, read from git (no checkout, no test run: the tests job tests each release). Seconds. Pure: the runner's
// world comes in as a CheckWorld, the real one from cli.mjs (shipworld.mjs).
import { short } from './names.ts'

export type Parser = 'python' | 'bash'

export type CheckWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fileAt(sha: string, path: string): string | null  // that file's text at <sha>; null: the item removed it
  parse(parser: Parser, path: string, text: string): { ok: boolean; said: string }   // ast.parse or bash -n
  syntaxLog(sha: string): string                    // sessions/syntax-<sha>.log
  write(path: string, text: string): void
  say(line: string): void                           // a queue.log line
}

// What reads a file: by its name (.py, .sh), else a Python first line (#!…python); '' for any other file
export function parserOf(path: string, text: string): Parser | '' {
  if (path.endsWith('.py')) return 'python'
  if (path.endsWith('.sh')) return 'bash'
  return /^#!.*python/.test(text.split('\n')[0] ?? '') ? 'python' : ''
}

// The files of <sha> that do not parse (none: it parses), and the log of what the parsers said
export function syntaxCheck(w: CheckWorld, sha: string): { bad: string[]; log: string } {
  const log = w.syntaxLog(sha)
  const bad: string[] = []
  let said = ''
  for (const path of w.changed(sha)) {
    const text = w.fileAt(sha, path)
    if (text === null) continue                     // the item removed it
    const parser = parserOf(path, text)
    if (!parser) continue
    const parsed = w.parse(parser, path, text)
    said += parsed.said
    if (!parsed.ok) bad.push(path)
  }
  w.write(log, said)
  w.say(bad.length ? `  ${short(sha)} does not parse: ${bad.join(' ')}`
    : `  ${short(sha)} parses (the tests job tests its release)`)
  return { bad, log }
}
