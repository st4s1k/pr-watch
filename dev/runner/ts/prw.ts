// What a `prw <words> --json` run gave: its JSON, or why it gave none. Pure: world.mjs prwJson runs it, this reads the
// result. PR Watch's public command prints {"version":1,...}; any other version is not read.
export type PrwRead = { json: any } | { failed: string }

const VERSION = 1                                   // the JSON version the dev tools read

// <words>: the prw words asked (for the reason); <ran>: spawnSync's result
export function readOf(words: string[], ran: { error?: any; status: number | null; stdout?: string | null; stderr?: string | null }): PrwRead {
  const name = `prw ${words.join(' ')}`
  if (ran.error) return { failed: ran.error.code === 'ENOENT' ? 'prw is not found' : `${name} did not run (${ran.error.message})` }
  if (ran.status !== 0) {
    const why = (ran.stderr ?? '').split('\n').find((l) => l.trim())?.trim() ?? ''
    return { failed: `${name} failed (exit ${ran.status})${why ? `: ${why}` : ''}` }
  }
  let json: any
  try {
    json = JSON.parse(ran.stdout ?? '')
  } catch {
    return { failed: `${name} printed no JSON` }
  }
  if (json?.version !== VERSION) return { failed: `${name} is version ${json?.version}, the dev tools read ${VERSION}` }
  return { json }
}
