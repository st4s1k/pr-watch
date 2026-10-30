# The devboard's idle load, 2026-10-30

## Before (the item's numbers)
- The devboard idled at a few percent of a core.
- A spinner asked for a frame every 200 ms, also when scrolled out of view.
- The read was cloned in full on many frames (the Now table, the lanes, the side, the settings, the pin).
- The week chart's cursor followed the pointer anywhere in the window and asked for a frame at each lit day.

## Cuts
1. A spinner turns at 30 frames a second (33 ms) and asks only while it is in view (`src/spin.rs`).
2. The read is shared (`Arc<Value>`): a frame clones a pointer. A press copies it once (`Arc::make_mut`, `src/lib.rs`).
3. The Now table takes its rows from the read without a copy (`src/runners.rs`).
4. The week chart's cursor and lit day follow the pointer only inside the chart (`src/weekchart.rs`).

## The bursts' cause
- Looked for in a scratch test, then deleted: 30 steps each with the board idle, a pointer resting on the board, a row
  open, and the pointer on the week chart. No frame was asked for by anything but a spinner. So no burst repeats in a
  headless run. The open row's height ask (`tables.rs`) stops once the height is the same twice: left as it is.
- Not checked: macOS's wait for a window to draw while covered. It needs a real window; at 33 ms the steps follow
  macOS's own pace. No change to vsync or the present mode (a guess without a measure).

## After
- Not measured here: it needs a real window. The target is under 8 % of a core while a lane builds.
- The tests: `spin::tests`, `the_read_is_shared_not_copied_each_frame`, `the_week_chart_lights_a_day_only_while_the_pointer_is_inside`,
  and the idle board asks for no frame at all.
