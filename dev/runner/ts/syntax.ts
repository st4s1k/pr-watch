// The one check before a push (it was run-queue.sh's syntax_check): each Python and shell script the item changed
// parses, read from git (no checkout, no test run: the tests job tests each release). Seconds. A parser killed at its
// timeout (60 s, parsefile.mjs) is no syntax error: that file is checked once more, and a second timeout ends the
// check. Pure: the runner's world comes in as a CheckWorld, the real one in shipworld.mjs.
import { short } from './names.ts'

export type Parser = 'python' | 'bash'

export type Parsed = { ok: boolean; said: string; timedOut: boolean }   // timedOut: the parser was killed

// How the check ended: the files that do not parse, its log, and the file it timed out on twice ('': none)
export type Checked = { bad: string[]; log: string; timedOut: string }

export type CheckWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fileAt(sha: string, path: string): string | null  // that file's text at <sha>; null: the item removed it
  parse(parser: Parser, path: string, text: string): Parsed   // ast.parse or bash -n, 60 s at most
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

// The files of <sha> that do not parse (none: it parses), and the log of what the parsers said; a file timed out on
// twice ends it with no answer
export function syntaxCheck(w: CheckWorld, sha: string): Checked {
  const log = w.syntaxLog(sha)
  const bad: string[] = []
  let said = ''
  for (const path of w.changed(sha)) {
    const text = w.fileAt(sha, path)
    if (text === null) continue                     // the item removed it
    const parser = parserOf(path, text)
    if (!parser) continue
    let parsed = w.parse(parser, path, text)
    if (parsed.timedOut) {
      w.say(`  the parse check timed out on ${path}: checking it once more`)
      parsed = w.parse(parser, path, text)
    }
    said += parsed.said
    if (parsed.timedOut) {
      w.write(log, said)
      return { bad, log, timedOut: path }
    }
    if (!parsed.ok) bad.push(path)
  }
  w.write(log, said)
  w.say(bad.length ? `  ${short(sha)} does not parse: ${bad.join(' ')}`
    : `  ${short(sha)} parses (the tests job tests its release)`)
  return { bad, log, timedOut: '' }
}
