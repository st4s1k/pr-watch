// The runners' loops, in Rust (part 6 of the dev tools' move, the ninth slice): the tools runner's loop, `prw-dev run tools-loop`
// (cmd.rs; tmux pr-watch-tools-runner). What a pass does alike in both build loops is pass.rs, an item from its plan to its
// build is plan.rs, the tools loop is tools.rs and its real world toolsworld.rs. The build loop is the next slice: until then
// node keeps its own pass.ts, plan.ts and pauseat.ts for it (change both or neither).
pub mod cmd;
pub mod pass;
pub mod plan;
pub mod tools;
pub mod toolsworld;
