// asks.js: what the hooks ask of the program, word by word, as the Rust crate's tests run it too
declare const ASKS: Record<string, { ask: Record<string, unknown> | null; answer?: string[] }>
export default ASKS
