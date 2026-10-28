// The login wait (the maintainer, 2026-10-22: "yes"; the account lost Claude Code access for 26 min and the runners
// stopped for good). A session that ends on a login failure writes state/login-failed; while it is there no Claude
// session starts (waits.ts). One small probe, at most every 5 min, finds when the login works again: the file goes and
// every waiting lane goes on in its own loop. Pure: the file and the probe come in as a LoginWorld (waitsworld.mjs).

export const PROBE_EVERY = 300                      // seconds between two probes

export type LoginWorld = {
  read(): string                                    // state/login-failed, '' when none: "<HH:MM>\n<probed, seconds since 1970>"
  write(text: string): void
  clear(): void
  seconds(): number                                 // the time now, in seconds since 1970
  clock(): string                                   // HH:MM now
  probe(): boolean                                  // claude -p "Say ok" on the cheapest model: true when it answers
  say(line: string): void                           // a queue.log line
}

// A session ended on a login failure: the first one writes the file (the time it failed)
export function loginFailed(w: LoginWorld) {
  if (!w.read()) w.write(`${w.clock()}\n${w.seconds()}\n`)
}

// Why no session may start on the login now, '' when one may. While the file is there the probe runs at most every 5
// min; when it works the file goes and the line is said once
export function loginWhy(w: LoginWorld) {
  const [at = '', probed = '0'] = w.read().split('\n')
  if (!at) return ''
  const said = `login failed at ${at}, waiting`
  if (w.seconds() - Number(probed) < PROBE_EVERY) return said
  if (!w.probe()) {
    w.write(`${at}\n${w.seconds()}\n`)
    return said
  }
  w.clear()
  w.say(`${said}; started again at ${w.clock()}`)
  return ''
}
