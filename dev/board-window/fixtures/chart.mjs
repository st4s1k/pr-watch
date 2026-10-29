// The chart's numbers the window cannot make itself yet, made by the terminal board's own model (devboard/hooks/chartdata.ts:
// dayroom.ts, dayview.ts) from the saved read. Run from dev/board-window (the time zone the read's times are in):
//   TZ=Europe/Chisinau node fixtures/chart.mjs > fixtures/chart.json
// The tests read them as the read's usage.chart (lib.rs saved()); the window adds the steps and the plan (chart.rs).
// The real window gets them in the read itself (`progress.mjs --json`).
import { readFileSync } from 'node:fs'
import { chartOf } from '../../devboard/hooks/chartdata.ts'

const read = JSON.parse(readFileSync(new URL('./read.json', import.meta.url), 'utf8'))
process.stdout.write(JSON.stringify(chartOf(read)) + '\n')
