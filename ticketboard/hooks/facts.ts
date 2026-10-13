// The reader's Io from $: programs through $.process.run, files through $.fs, Jira through $.http.fetch, the clock.
// Handed to state.ts from a session.start of its own (registered before register.tsx's, so it is there for the probe);
// the reader (reader/real.ts) makes its Facts from it and never sees $.
import type { EngineInterface, On } from 'claude-code'
import type { Io } from './reader/real.ts'
import { wire } from './state.ts'

function ioOf($: EngineInterface): Io {
  return {
    async run(argv, cwd, timeoutMs = 30000) {
      const r = await $.process.run(argv, { ...(cwd ? { cwd } : {}), timeoutMs })
      return { code: r.exitCode, stdout: r.stdout, stderr: r.stderr }
    },
    async read(path) {
      try {
        return String(await $.fs.read(path))
      } catch {
        return null
      }
    },
    async write(path, text) {
      await $.fs.write(path + '.tmp', text)
      await $.process.run(['/bin/mv', '-f', path + '.tmp', path])
    },
    async list(dir) {
      try {
        return (await $.fs.list(dir)).map((e) => ({ name: e.name, dir: e.kind === 'dir' }))
      } catch {
        return null
      }
    },
    async stat(path) {
      try {
        const s = await $.fs.stat(path)
        return { mtimeMs: s.mtimeMs, dir: s.kind === 'dir' }
      } catch {
        return null
      }
    },
    async fetch(url, headers) {
      const r = await $.http.fetch(url, { headers })
      return { status: r.status, text: r.text }
    },
    async vars() {
      return { HOME: (await $.env.get('HOME')) || '', TMPDIR: (await $.env.get('TMPDIR')) || '', JIRA_CREDENTIALS: (await $.env.get('JIRA_CREDENTIALS')) || '',
        CLAUDE_CONFIG_DIR: (await $.env.get('CLAUDE_CONFIG_DIR')) || '' }
    },
    now: () => $.clock.now(),
  }
}

export function registerFacts(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    wire.io = ioOf($)
    return next(e)
  })
}
