// The wait between two tries of a push that failed (the tools runner's landing, toolsland.ts): no network, VPN off or GitHub
// down. The push itself is Rust's (board-window/src/ship/push.rs, which has a copy: change both or neither).

// Seconds before the next push after <tries> failed: 1, 2, 4, 8 min, then every 10 min
export const pushWait = (tries: number) => Math.min(60 * 2 ** Math.min(tries - 1, 4), 600)
