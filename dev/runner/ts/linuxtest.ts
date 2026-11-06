// run-queue.sh linux-test <folder>: `cargo nextest run` and `cargo test --doc` of <folder>'s Rust workspace on Linux, in one Docker container this code owns
// (the maintainer, 2026-10-31: "make sure the owner of the container opens and closes it in code"). The container is
// named prw-linux-test-<lane>, runs with --rm from an image that already has Rust (built once, kept), and is removed on
// every way out: the test ends, fails, runs past its limit, or the command is stopped (stop() below, from a signal).
// Build sessions run Linux tests only through it. Pure: the world comes in as a LinuxWorld, the real one in
// linuxtestworld.mjs.

export const IMAGE = 'prw-linux-test:1'
export const LIMIT_MINUTES = 30                     // a run that takes longer is stopped and removed
export const TAIL_LINES = 25                        // the log's last lines it prints

export type LinuxWorld = {
  dockerUp(): boolean
  hasImage(): boolean
  buildImage(): void                                // from rust:1, with the tools cargo test needs; throws when it fails
  remove(name: string): void                        // docker rm -f; none to remove is fine
  run(name: string, limitMinutes: number): Promise<{ status: number; timedOut: boolean; log: string }>
  say(line: string): void
}

export const containerName = (lane: string) => `prw-linux-test-${lane.replace(/[^A-Za-z0-9_.-]+/g, '-') || 'dev'}`

// The test; says the log's tail and a last line "Linux: green", "Linux: fails", "Linux: timed out" or "Linux: skipped, <why>"
export async function linuxTest(w: LinuxWorld, lane: string): Promise<string> {
  const done = (last: string) => (w.say(last), last)
  if (!w.dockerUp()) return done('Linux: skipped, Docker not running')
  const name = containerName(lane)
  try {
    if (!w.hasImage()) w.buildImage()
    w.remove(name)                                  // a leftover of a killed run
    const ran = await w.run(name, LIMIT_MINUTES)
    for (const line of ran.log.split('\n').filter(Boolean).slice(-TAIL_LINES)) w.say(line)
    return done(ran.timedOut ? 'Linux: timed out' : ran.status === 0 ? 'Linux: green' : 'Linux: fails')
  } catch (e) {
    return done(`Linux: skipped, ${String((e as Error)?.message ?? e).split('\n')[0]}`)
  } finally {
    try { w.remove(name) } catch { /* --rm took it already */ }
  }
}
