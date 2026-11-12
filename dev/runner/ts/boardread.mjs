// Where the Rust program is: the last one built (board-window/target/release/prw-dev; run-queue.sh progress and the window's
// Restart to update build it). Node hands its moved commands to it (rusttool.mjs), and the watchdog runs two of them
// (watchworld.mjs). No node reads the board any more: the error watch that did is Rust's (board-window/src/errors/).
import { join } from 'node:path'

// The program in the tools folder <t>
export const programOf = (t) => join(t, 'board-window', 'target', 'release', 'prw-dev')
