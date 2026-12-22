// boards.js is what the program answers in each made-up world (the program's tests write it: UPDATE_FIXTURE=1 cargo test
// answer), by the name of the world in scenarios.json; "<world>, <key>" is the same world with that story picked. `base` is
// one world whole, and each of `worlds` holds only what differs from it: worlds.ts puts them together
declare const RECORDED: { base: unknown; worlds: Record<string, unknown> }
export default RECORDED
