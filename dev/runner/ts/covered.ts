// The page tests among a commit's files (the tools runner refuses them in toolsland.ts). The coverage check before a push is
// Rust's (board-window/src/ship/covered.rs, which has a copy of pageTests: change both or neither).
const TEST_FILE = /^(crates\/[^/]+|dev\/board-window)\/tests\/.*\.rs$/   // crates/prw/tests/testsuite/x.rs, tests/x.rs

// The test files among <files> that draw a page: their text has browser:: (browser_group.rs only names the marker)
export const pageTests = (files: string[], text: (f: string) => string | null): string[] =>
  files.filter((f) => TEST_FILE.test(f) && !f.endsWith('/browser_group.rs') && (text(f) ?? '').includes('browser::'))
