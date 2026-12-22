// asks.js: what the hooks ask of the program, word by word, as the Rust crate's tests run it too
import type { Jira } from '../../hooks/model.ts'

type Example = { ask: Record<string, unknown> | null; answer?: string[] }
declare const ASKS: Record<string, Example> & { moves: { ask: { known: string | null; card: Jira } } }
export default ASKS
