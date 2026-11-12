// A loop started before node's runner code went still starts `node cli.mjs ship`, `live` and `health-check`: this hands
// their words to the Rust program (`prw-dev run <words>`) and exits as it did. It goes with a later slice of part 8, once no such
// loop is left.
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const program = fileURLToPath(new URL('../../board-window/target/release/prw-dev', import.meta.url))
process.exit(spawnSync(program, ['run', ...process.argv.slice(2)], { stdio: 'inherit' }).status ?? 1)
