// data.js (tools/fixture.mjs writes it): the fixture's files under /fixture, and facts.json
import type { FactsFile } from '../fakefacts.ts'

declare const DATA: { files: Record<string, string>; facts: FactsFile }
export default DATA
