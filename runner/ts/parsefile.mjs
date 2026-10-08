// One script parsed for the parse check (runner/ts/syntax.ts), for real: its text written to a temp file the parser
// reads (Python's ast.parse, bash -n), what the parser says written to another, no pipe between node and the parser,
// and the parser killed after 60 s. Found 2026-10-07: the bug runner's ship hung for hours on tests/test_pages.py
// (677 KB passed on stdin), Python waiting on stdin while node held the pipe.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { runInto } from './world.mjs'

export const PARSE_SECONDS = 60                     // a parser still running then is killed

const PARSE = 'import ast, sys; ast.parse(open(sys.argv[1], "rb").read(), sys.argv[2])'

// <text> of <path> parsed by <parser>: ok, what the parser said (naming <path>, not the temp file), and timedOut when
// it was killed after <seconds> (no syntax error: the check tries it once more)
export function parseFile(parser, path, text, seconds = PARSE_SECONDS) {
  const dir = mkdtempSync(join(tmpdir(), 'pr-watch-parse.'))
  try {
    const file = join(dir, 'script')
    const said = join(dir, 'said')
    writeFileSync(file, text)
    const [cmd, args] = parser === 'python' ? ['/usr/bin/python3', ['-c', PARSE, file, path]] : ['bash', ['-n', file]]
    const ran = runInto(said, cmd, args, { timeout: seconds * 1000, killSignal: 'SIGKILL' })
    return { ok: ran.status === 0, said: readFileSync(said, 'utf8').split(file).join(path),
      timedOut: ran.error?.code === 'ETIMEDOUT' }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
