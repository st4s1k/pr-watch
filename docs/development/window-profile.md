# The window's profile

How long the window takes to draw a frame, and where that time goes. Back to [Development](README.md).

egui draws every frame again, so a cost inside a row is paid on every frame. This page lists what each screen costs today.
Each speed-up of the window takes its work from this page and says which row it fixed.

## How it is measured

1. Run `cargo nextest run -p prw-window --features dev --test all -E 'test(/^profile::/)' --no-capture`.
2. Read one line per screen. It holds the median frame time and the three costliest scopes.

The test `profiles_all_seventeen_screens_over_long_lists` draws each of the 17 screens headless with `egui_kittest`. It
draws one warm-up frame, then 30 frames. The frame time is the median of the 30. Each scope's cost is its median over the
same 30 frames, so a busy Mac moves it less than a mean would.

Since part 2 a frame's time is the CPU time of its thread, not the wall time (`FrameClock` in
`crates/window/tests/profile/clock.rs`). The tables of "Each screen" and "The first ten costs" were measured before, in wall
time, and stay as they are. The numbers of "The budget" are CPU time.

Each list that a screen draws as rows holds 60 rows. The test checks it. `Screen::drawn` names the screen's row builder, and
the test fails when a frame calls it fewer than 60 times. The lists are:

- My PRs 60 cards, PR reviews 4 bands of 15 rows, My tickets 60 rows, Stages 60 subtasks.
- Sessions, Review queue, Activity, Logs, Welcome, Chat and the Search popup 60 rows each.
- Errors 60 open errors, with the Resolved fold shut. Health 60 checks.
- Settings 60 repos and 60 rules. The menu-bar panel 60 rows in its picked tile, "your turn".
- Usage and New ticket draw their lists inside `UsagePane::ui` and `DraftPane::ui`, with no row builder marked, so the
  test cannot count their rows.

Since 2026-12-09 ten of these screens draw only the rows in view. They are My PRs, PR reviews, My tickets, Sessions,
Review queue, Errors, Activity, Logs, Settings and Chat. The Search popup does so since 2026-12-22. `Screen::in_view`
marks them. For those the test fails when a frame calls the row builder 60 times or more, or never. Stages, Welcome,
Health and the menu-bar panel still draw every row.

The frame, each pane's `ui` and each row builder carry a scope. A scope is a function with `crate::profile_fn!()` in it.
A scope's self time is its time without the scopes inside it. The tables show self time per frame.

The frame time is more than the sum of the scopes. The rest is egui's own layout and drawing, and the work `egui_kittest`
does at each step. The times come from the test profile (no optimising) with puffin on, so they are larger than the shipped
app's. Compare them with each other, not with a stopwatch.

Measured on 2026-11-24 on this Mac, with a load average over 100 (other builds were running). Each number is the best of
four runs of the test, so a quiet Mac may give less.

`cargo nextest run` of the whole workspace does not pass `--features dev`, so it skips this test and the UI kit's. The
landing's dev step and the night's run pass it and run both.

## Each screen

Files are in `crates/window/src/`. A cost reads `scope · file:line · self ms per frame · calls per frame`.

| Screen | Median frame | Costliest | Second | Third |
|---|---|---|---|---|
| My PRs | 6.00 ms | `List::row` · `list.rs:359` · 2.07 ms · 60 | `App::tiles_ui` · `app.rs:1510` · 0.58 ms · 1 | `Detail::ui` · `detail.rs:50` · 0.49 ms · 1 |
| PR reviews | 7.19 ms | `ReviewRowView::show` · `reviewrow.rs:51` · 3.85 ms · 60 | `App::tiles_ui` · 0.41 ms · 1 | `Bars::top` · `bars.rs:32` · 0.24 ms · 1 |
| My tickets | 6.73 ms | `RowView::show` · `ticketrow.rs:82` · 3.38 ms · 60 | `App::tiles_ui` · 0.38 ms · 1 | `MyTickets::ui` · `ticketlist.rs:207` · 0.27 ms · 1 |
| Stages | 3.96 ms | `List::entry` · `stageslist.rs:207` · 0.73 ms · 60 | `App::tiles_ui` · 0.39 ms · 1 | `RowView::show` · 0.28 ms · 4 |
| New ticket | 6.42 ms | `DraftPane::ui` · `draftpane.rs:28` · 2.15 ms · 1 | `App::tiles_ui` · 0.56 ms · 1 | `MessageView::show` · `chatmessage.rs:44` · 0.28 ms · 4 |
| Sessions | 4.01 ms | `SessionRowView::show` · `sessionrow.rs:29` · 1.76 ms · 60 | `App::tiles_ui` · 0.28 ms · 1 | `Bars::top` · 0.21 ms · 1 |
| Review queue | 6.09 ms | `QueueRowView::show` · `queuerow.rs:60` · 3.08 ms · 61 | `App::tiles_ui` · 0.37 ms · 1 | `QueuePane::ui` · `queuepane.rs:48` · 0.28 ms · 1 |
| Usage | 6.63 ms | `UsagePane::ui` · `usagepane.rs:47` · 3.19 ms · 1 | `App::tiles_ui` · 0.44 ms · 1 | `Bars::top` · 0.26 ms · 1 |
| Errors | 10.24 ms | `ErrorsPane::row` · `errorspane.rs:342` · 5.37 ms · 60 | `App::tiles_ui` · 0.44 ms · 1 | `ErrorsPane::ui` · `errorspane.rs:38` · 0.28 ms · 1 |
| Health | 4.96 ms | `ErrorsPane::check` · `errorspane.rs:178` · 1.86 ms · 60 | `App::tiles_ui` · 0.40 ms · 1 | `ErrorsPane::ui` · 0.22 ms · 1 |
| Activity | 3.23 ms | `LogRow::show` · `logrow.rs:50` · 0.93 ms · 65 | `App::tiles_ui` · 0.35 ms · 1 | `ActivityPane::ui` · `activitypane.rs:37` · 0.28 ms · 1 |
| Logs | 3.89 ms | `LogRow::show` · 0.92 ms · 60 | `LogsPane::lines` · `logspane.rs:214` · 0.91 ms · 1 | `App::tiles_ui` · 0.29 ms · 1 |
| Settings | 28.00 ms | `RulesSection::row` · `rulesection.rs:107` · 14.33 ms · 61 | `ReposSection::repo` · `reposection.rs:56` · 2.63 ms · 60 | `FieldsSection::setting` · `fieldssection.rs:85` · 1.75 ms · 5 |
| Welcome | 3.37 ms | `WelcomePane::row` · `welcome.rs:190` · 1.00 ms · 60 | `App::tiles_ui` · 0.41 ms · 1 | `Bars::top` · 0.22 ms · 1 |
| Search popup | 7.45 ms | `List::row` · 2.17 ms · 60 | `Search::row` · `search.rs:418` · 0.74 ms · 87 | `App::tiles_ui` · 0.60 ms · 1 |
| Chat | 9.60 ms | `MessageView::show` · 3.58 ms · 60 | `ChatView::show` · `chattext.rs:319` · 0.76 ms · 30 | `App::tiles_ui` · 0.47 ms · 1 |
| Menu-bar panel | 1.44 ms | `PanelView::pr_row` · `panelview.rs:302` · 0.73 ms · 60 | `PanelView::show` · `panelview.rs:24` · 0.36 ms · 1 | |

The Search popup draws over the default layout, so its `List::row` is the My PRs list behind it. The panel draws alone, so
its time is the panel's own.

## The first ten costs

All screens together, by total self time per frame (the sum of each screen's cost).

| # | Scope | Where | Total |
|---|---|---|---|
| 1 | `RulesSection::row` | `rulesection.rs:107` | 14.33 ms |
| 2 | `App::tiles_ui` | `app.rs:1510` | 7.06 ms |
| 3 | `ErrorsPane::row` | `errorspane.rs:342` | 5.37 ms |
| 4 | `MessageView::show` | `chatmessage.rs:44` | 5.02 ms |
| 5 | `List::row` | `list.rs:359` | 4.90 ms |
| 6 | `Bars::top` | `bars.rs:32` | 3.99 ms |
| 7 | `ReviewRowView::show` | `reviewrow.rs:51` | 3.85 ms |
| 8 | `RowView::show` | `ticketrow.rs:82` | 3.66 ms |
| 9 | `UsagePane::ui` | `usagepane.rs:47` | 3.17 ms |
| 10 | `QueueRowView::show` | `queuerow.rs:60` | 3.08 ms |

## What it says

- A row builder costs about 9 to 235 µs per row, on every frame. Seven of the ten costs are row builders (rows 1, 3, 4, 5, 7,
  8 and 10).
- Part 3 took the copies out of row 1 (`RulesSection::row`) and out of `DraftPane::ui`, and the thread copy of
  `ChatPane::thread`. Row 4 (`MessageView::show`, `chatmessage.rs`) is not touched. It is still open, with its cost
  unchanged. A frame of the rules, the presets and Claude Code sections of Settings no longer copies a whole answer or an
  option list of strings. The answers of the Settings tools, the chat's thread and the draft sit in an `Arc`, and a pick
  reads its choices where they are. The rule rows pick from one list of repos and one of authors, built once per frame for
  all the rows (`RuleLists`, `rulelists.rs`). These are two lists of pointers, no string copied. They are not kept between
  frames. No version number tells when the data changed. 96 % of a rule row is egui drawing it, so keeping the lists
  would save next to nothing. Part 4 took the lists of My tickets, the Search popup, Logs, Activity and Errors out of the
  frame. They are kept between frames, or borrowed and not copied (see "Part 4"). Part 5 took the strings of those five
  screens (see "Part 5"). Part 7 took the strings of My PRs, PR reviews, Review queue and Stages, and the fold keys (see
  "Part 7"). Part 8 took the strings of Settings (see "Part 8"). Part 9 took Chat and New ticket (see "Part 9"). Part 10
  took the strings of the bars, Sessions, Usage and the menu-bar panel, and the write check of the layout file (see "Part 10").
  Part 6 took the repaint: a thread that has an answer wakes the window, and the window no longer polls for it (see
  "Part 6"). It found no read to move onto a thread.
- Sampling the budget test (`sample`, 1 ms steps) put 4 % of `RulesSection::row` in building strings and 96 % in egui
  drawing. `ErrorsPane::row` took 2 % and `QueueRowView::show` 12 % in strings. So part 3 moved the medians of Settings,
  Chat and New ticket by no more than the noise of a loaded Mac (see "Part 3").
- Most of a row's time is egui drawing it. Until 2026-12-09 every pane drew all its rows, in view or not. Since then the
  long lists of ten screens draw only the rows in view, with `LongList` in `crates/window/src/longlist.rs` (see "Only the
  rows in view").
- A rule row of Settings costs 0.23 ms, five times a repo row (`ReposSection::repo`, 0.04 ms). With 60 rules Settings takes
  28 ms a frame. With the 4 rules of the first profile it took 8 ms.
- `App::tiles_ui` and `Bars::top` cost between 0.2 and 0.6 ms of their own on every screen. That time sat in code with no
  scope. `App::tiles_ui` is `App::frame_ui` now. Part 10 marked the bars and the frame, and took their strings.
- `UsagePane::ui` and `DraftPane::ui` are single scopes with nothing marked inside. The part that fixes one marks its loops first.
- Settings (28 ms), Errors (10 ms) and Chat (9.6 ms) are over 8 ms. In CPU time PR reviews, My tickets, Review queue and
  Usage are over it in some runs too. Part 2 gives these seven an `allowed` limit (see "The budget").
- The test's `prw` answers at once, so the profile cannot show a wait on GitHub, Jira, git or the disk. Part 6 read the code
  for those. Every ask of `prw` already runs on a thread. No read runs in a frame (see "Part 6").

## The budget

The test `every_screen_draws_a_frame_within_its_limit` holds each of the 17 screens to a limit on the allocations of a
frame. Run it with `cargo nextest run -p prw-window --test all -E 'test(/^budget::/)' --no-capture`. It prints one line per screen, with its
count and its limit. When a screen is over, the test names the screen and its count, as in
`<screen> allocates 3400 times in a frame, its limit is 3200`.

- A screen draws one warm-up frame, then 30 frames. The count is the median over the 30 of the allocations of the frame's
  thread (`Counting` in `crates/window/tests/profile/allocs.rs`).
- The limits stand in `Screen::limit_of` (`crates/window/tests/profile/screen.rs`). A limit is the count of 2026-12-22 on
  Linux times 1.1, rounded up to 100, and never above the limit it had before.
- Every system counts the same. The screens are drawn with the fonts the app brings, not the system's own
  (`set_up_alike`), and at a fixed time.
- The test holds no time. A count does not move with the load of the Mac. A frame's CPU time does: on 2026-11-30, at a
  load average of about 120, unchanged screens read 1.5 to 2 times over the old time limits.
- So a frame that gets slower with no more allocations is not caught here. The profile above shows its time.
- It runs on every system, in the plain build. Only `--features dev` skips it, because puffin would add to each frame.

Until 2026-11-30 the budget was the median CPU time of a frame: 8 ms, or the screen's own `allowed` limit. The tables
below were measured then, and their limits are those time limits.

Measured on 2026-11-24 on this Mac, at a load average of 64 to 140. This is the "before" of parts 3 to 6.

| Screen | Median frame | Limit |
|---|---|---|
| My PRs | 6.57 ms | 8 ms |
| PR reviews | 8.31 ms | 12.5 ms |
| My tickets | 8.13 ms | 12.5 ms |
| Stages | 6.51 ms | 8 ms |
| New ticket | 7.00 ms | 8 ms |
| Sessions | 4.51 ms | 8 ms |
| Review queue | 7.50 ms | 11.5 ms |
| Usage | 7.89 ms | 13.5 ms |
| Errors | 13.61 ms | 20.5 ms |
| Health | 5.90 ms | 8 ms |
| Activity | 3.79 ms | 8 ms |
| Logs | 4.89 ms | 8 ms |
| Settings | 29.95 ms | 45 ms |
| Welcome | 4.21 ms | 8 ms |
| Search popup | 7.46 ms | 13 ms |
| Chat | 9.74 ms | 15 ms |
| Menu-bar panel | 1.68 ms | 8 ms |

### Part 3

Answers shared and rule lists made once per frame: Settings, Chat and New ticket. Measured on 2026-11-24 in one sitting. The
old code ran 3 times at a load average of 69 to 47. The new code ran 5 times at 77 to 45. The limits do not move: Settings
stays at 45 ms and Chat at 15 ms, their highest medians in the table above (29.95 and 9.74 ms) times 1.5. The 5 runs were on
a quieter Mac than the first ones, so their highest medians would give lower limits that a busier Mac fails. Chat keeps its
`allowed` because its highest median in the 5 runs, 8.07 ms, is over 7 ms.

| Screen | Before (median, range) | After (median, range) | Limit |
|---|---|---|---|
| Settings | 22.20 ms (20.89 to 22.23) | 21.45 ms (21.23 to 26.90) | 45 ms |
| Chat | 7.35 ms (7.19 to 8.51) | 7.59 ms (7.26 to 8.07) | 15 ms |
| New ticket | 5.23 ms (5.14 to 5.35) | 5.45 ms (5.33 to 5.88) | 8 ms |

The medians do not move beyond the noise. What changed is the copies. The `.clone()` in `crates/window/src` went from 397 to
389. `format!` plus `to_string()` went from 558 to 548. Ten of the `.clone()` left clone an `Arc`, a pointer and not an
answer. They are in `ReposSection::view`, `RulesSection::rules`, four of `ClaudeSection` (`switch`, `instructions`,
`permission_rules` and `mine`), the two preset readers, the chat's thread and the draft.

The profile draws Settings on its Repos & rules section, so the medians above do not show the Claude Code section. One more
run of the budget test after the review's fixes, at a load average of 152: Settings 22.07 ms, Chat 7.67 ms, New ticket
6.07 ms. All three are within their limits.

### Part 4

Lists kept or borrowed for My tickets, the Search popup, Logs, Activity and Errors. Measured on 2026-11-24 in one sitting, at a
load average of 126 to 136. The old code ran the budget test 3 times, then the new code 3 times. My tickets and Errors keep
their `allowed`, because their highest median after (10.30 and 14.86 ms) is over 7 ms. The Search popup gets one: its
highest median seen is 8.53 ms, over 7 ms, so its limit is 13 ms (8.53 times 1.5, rounded up to 0.5 ms). The other limits do
not move.

| Screen | Before (median, range) | After (median, range) | Limit |
|---|---|---|---|
| My tickets | 8.00 ms (7.69 to 8.41) | 8.59 ms (8.36 to 10.30) | 12.5 ms |
| Search popup | 7.43 ms (7.38 to 7.84) | 7.50 ms (7.37 to 7.79) | 13 ms |
| Logs | 4.41 ms (4.06 to 4.83) | 4.64 ms (4.43 to 5.65) | 8 ms |
| Activity | 4.40 ms (3.37 to 5.08) | 3.85 ms (3.79 to 4.35) | 8 ms |
| Errors | 12.52 ms (12.33 to 13.97) | 13.10 ms (12.70 to 14.86) | 20.5 ms |

The medians do not move beyond the noise. What changed is the work in each frame and the copies.

- Logs. `LogDays` (`logdays.rs`) keeps the days of the picked log. It is built again when the log has a new answer, the filter
  changes, another log is picked or the local day changes. A frame no longer filters every line, reads the zone for every
  line or names every day. The pane draws from the kept days and borrows their names (`LogsState::days` refreshes when needed and returns `(&[Day], &LogFollow)`),
  so no frame copies a name or builds a list of lines. The Repo and Source choices are built once per answer
  (`LogFollow::names`), not sorted and copied in each frame. The cost `LogsPane::lines` stays second on Logs. It was 0.91 ms
  before and 0.95 ms after, at a load average of 159 in the test profile, before the last review's fixes. It has no scope
  inside it, so the strings of each row (`LogsPane::event`, `LogsPane::error` and `LogsPane::when`) count in its self time.
  Part 5 takes them.
- My tickets. `Tickets::keys` borrows each key. The frame used to clone the key, title and address of every ticket to get
  its keys (`App::poll_tickets`). `TicketsState` now keeps the joined keys of each answer, so no frame walks the tickets for
  them, and `TicketChats::poll` takes them as a `&str`. The asks for a ticket (`NeededCard::placed`) are borrowed too. The
  pane clones the `Arc` of the answer, not its asks.
- Search popup. `Search` keeps its `Findable` while the cards and the Jira sign-in stay the same, and until a tickets answer
  comes. The cards are told apart by `state.read_at`, set with every My PRs answer. `Search::show` is not among the three
  costliest scopes of the screen, before or after. The My PRs list behind it costs more (`List::row`, 2.17 ms), then its own
  87 rows (`Search::row`, 0.74 ms).
- Errors and Activity. The Source and Repo choices are `Vec<&str>` borrowed from the answer, not strings copied in each frame.
- The Search popup sat at its 8 ms limit before and after. On one run at a load average of 56 all three series were over
  it (8.53 ms) and the test failed. The old code did the same once (8.42 ms). A review asked for headroom, as for the other
  screens over 7 ms, so the popup now has `allowed(13.0)`.
- `LogDays` takes the picked log, its version, its lines and the filter, not the whole `LogsState`. `tests/logdays.rs` tests
  it alone: it fits what it was built from, and stops fitting for each part of its key.

One more run of the budget test after the last review's fixes, at a load average of 74 to 162: My tickets 6.88 ms, Search
popup 7.69 ms, Logs 4.59 ms, Activity 3.42 ms, Errors 11.15 ms. All five are within their limits.

The `.clone()` in `crates/window/src` went from 389 to 385. `format!` plus `to_string()` went from 548 to 547: the chat read
keeps its keys with one `to_string()` where it kept a clone.

Part 5 takes what is left of these screens. That is the strings of a row (`RowActions::of`, `LogsPane::when`,
`Found::name`, `LogRow::when_ago` and `Filter::shown`) and the `LogFilter` clone in `LogsPane::ui` and `LogsState::poll`. It
takes the Kind labels of Activity too (`activitypane.rs`), at most five short strings with a count. Drawing only the rows in
view needs the maintainer's yes. The threads and the repaint are part 6.

### Part 5

Strings borrowed for My tickets, the Search popup, Logs, Activity and Errors. Measured on 2026-11-24 in one sitting. The old
code ran the budget test 3 times at a load average of 48 to 117. The new code ran it 3 times at 150 to 189. The new runs were
on a much busier Mac, so their times are higher and are not compared with the old ones. The allocations do not depend on the
load. They are the proof of this part, and the count is the same in every run.

The budget test counts them (`Counting` in `crates/window/tests/profile/allocs.rs`, the global allocator of the test). It
counts each `alloc` and `realloc` of the frame's thread, and prints the median over 30 frames beside each screen's time.

| Screen | Allocations before | after | Median before (range) | Median after (range) | Limit |
|---|---|---|---|---|---|
| My tickets | 4518 | 4036 | 5.61 ms (5.55 to 5.93) | 6.54 ms (6.49 to 6.73) | 12.5 ms |
| Search popup | 3923 | 3719 | 4.82 ms (4.56 to 5.07) | 5.64 ms (5.40 to 6.16) | 13 ms |
| Logs | 3251 | 2903 | 3.57 ms (3.49 to 3.78) | 4.71 ms (4.21 to 5.36) | 8 ms |
| Activity | 2703 | 2619 | 2.79 ms (2.79 to 3.25) | 3.47 ms (3.34 to 3.87) | 8 ms |
| Errors | 5780 | 5745 | 9.35 ms (9.01 to 9.96) | 10.88 ms (10.71 to 11.66) | 20.5 ms |

My tickets, the Search popup and Errors keep their `allowed`. The medians did not move beyond the noise, and part 4 saw My
tickets at 10.30 ms and the Search popup over 8 ms at a load average of 56. Only the part that fixes a screen removes its
limit.

- My tickets. `RowAction<'a>` borrows its label, hover text, key and version from the row (`rowactions.rs`). It holds what a
  press does as an `Act<'a>`, and `RowAction::does()` builds the `Does` of the press only when it is pressed. A frame of each
  row builds no string for its buttons. `Opening::run` takes the `Does` by value, so its three clones are gone. The row takes
  its fold key from `Opening::tree` and builds none. `TicketRow::owner` borrows the owner line it keeps, and `Under` borrows the
  link of a Jira line. `TicketChats::label` asks `RowAction::is_chat()`.
- Search popup. `Find` (`search.rs`) holds a find with its name and its lower-case words, made once when the list is built.
  `Findable::find` returns `&Find`, and `Search::row` builds no name. A pick clones its `Found`.
- Logs. `LogLine::when` builds the second line of a row in one `String`, with no list of parts and no join. The details it
  is given are copied into that `String` once. The time and the age are still built as their own strings and copied in
  (`clock::local_time`, `LogRow::ago`). `LogRow` owns its words and moves them into the layout, so an event row copies none
  a second time. `LogsPane::bar` and its filters say whether a filter changed,
  so the pane keeps no copy of the `LogFilter` to compare, only a copy of the typed words (empty words allocate nothing).
  `LogsState::poll` borrows its filter beside the follow, as two
  fields. A pick of the value already kept is no change, and neither is a paste of the same words over the filter: the list
  stays where it is.
- Activity. `RowGo<'a>` borrows the address of a row. The `String` of `ActivityGo::Open` is built on the click. The line under a
  row moves into the row.
- Errors. `ErrorRow::link_words` borrows. `Filter::has_open` answers the bar's question without two lists. A row writes its
  Details state only when the fold changes. `ErrorsPane::named` builds its name inside the closure that egui calls for a
  screen reader.

What stays, and why:

- egui's `layout` and `layout_no_wrap` take a `String`. A row's words, the note of a find and the label of a chip each cost
  one allocation, borrowed or not.
- Activity builds at most six short Kind labels a frame. They are not per row.
- `LogRow::when_ago` is not touched. It builds the line under every Activity and Recent row as `clock::when`, `LogRow::ago`
  and a `format!`, 3 to 4 strings a row. A borrow needs the clock functions of `prw_core` (`when`, `span`) to write into a
  buffer, which is a change in another crate. It stays open for a later part, with `LogLine::when`'s time and age.
- `Filter::shown` in `ErrorsPane::list` builds two lists of pointers a frame. No string is copied.
- The test's screen reader is on, so the allocations of Errors still hold the two names of `ErrorsPane::named`. That is why
  Errors falls by 35 only. Its rows are egui labels, pills and folds.

The `.clone()` in `crates/window/src` went from 387 to 375. `format!` plus `to_string()` went from 555 to 545. A string that
moves to a press still counts.

Part 7 takes the fold keys: `Folds::ticket` and its eight siblings build a `String` per row. Drawing only the rows in view still
needs the maintainer's yes.

### Part 6

The repaint. A frame is drawn when an answer comes, not every 100 ms while the window waits. This part fixes no row of the
page: the test's `prw` answers at once, so the page shows no wait.

What the plan session found, before the change:

- No read of GitHub, Jira or git runs in a frame. Every ask of `prw` already runs on a thread and answers over a channel
  (`Served::on_thread`, `windowwords.rs`). Part 6 moves none.
- No thread and the frame write the same value. Part 6 adds no lock.
- `App::schedule_repaint` asked for a frame every 100 ms while one of 23 waits was open. No thread woke the frame.
- `Shell::login_is_on` asked macOS for the login item on every frame. One call took 210 ms. That is the median of 300 calls
  of `SMAppService.mainApp.status`, measured on 2026-11-24 from a program outside an app bundle. Inside the bundle it is not
  measured.

What changed:

- `Wake` (`wake.rs`) is a call that asks the window for a frame. `Window::open` makes it from the egui context with
  `Wake::of_root` and gives it to the window's door to `prw` and to the login item. `Served::on_thread` runs the ask through
  `Wake::on_thread`: the thread sends its answer, drops the sender, then wakes the window. Work that panics sends nothing and
  wakes the window just the same. The wake asks for the root window, not for the window drawn at that instant: an answer that
  lands while the menu-bar panel is drawn would wake the panel's window, which may close in that frame, and the request would
  be lost.
- `App::schedule_repaint` asks for a frame at the soonest of the timed waits (the menu-bar panel, the sign-in, Errors, Logs,
  Sessions, PR reviews, the chat and the My PRs refresh). It asks for no frame while a wait is open. The open menu-bar panel
  and a running Quit keep their 100 ms poll, because a hidden window gets no input of its own and a quit lasts seconds.
- A timed wait gives nothing while its own read is open. The sign-in wait and the My PRs wait did not check that. They would
  have asked for a frame on every frame, with the 100 ms floor gone.
- The delay a frame asks for with a read open was 100 ms. It is now no frame at all, then the next timed read: 10 s in the test
  `a_wait_asks_for_no_frame_before_its_answer`.
- `Login::seen_on` gives the last answer at once and asks macOS on a thread of its own, through `Wake`, at most once in
  `LOOK_EVERY`, 2 s. No look waits in a frame for the 210 ms. Until the first answer the menu row is grey with no tick: the
  state is unknown, not off. A toggle turns the kept answer round, so it asks no look in its frame. It still registers or
  unregisters in its frame, and a turn on reads the approval state there. It shows its new state at the next frame, and an
  uninstall forgets the answer. A login item changed in System Settings shows in the menu up to 2 s later. Inside the app
  bundle the look is not measured, and its call from a thread is not run.
- The chat and the draft each have their wait (`ChatState::next_wait`, `DraftState::next_wait`). The chat's wait counts only
  while the Chat pane shows, because only that pane reads the chat. Counting the Draft pane for it would give 0 on every
  frame, as the chat is not read then. The phone has its wait too (`PhoneState::next_read`): 5 s while Settings shows the Phone section with the
  phone on.
- Deleted, with no caller left: `SettingsState::has_pending`, `Tools::has_pending`, `TicketAsks::is_busy`, `is_busy` of
  the keys, look, update check, fields, phone, Claude Code, statuses, repos, undo, uninstall, chat, update line and panel
  states, `is_reading` of Welcome, Errors, Health, Sessions (both), What's new, Merged, Recent, the draft, Expand, Did and
  Stages, `ReviewNow::is_pressing`, and the three `READING_AGAIN` polls of the Expand, Did and Stages dialogs.

The budget test before and after. The two runs were at a load average of 171 and 83, so the times are not compared. The
allocations are the same, as this part changes no code of a frame. The limits stay as they were.

| Screen | Median before | Median after | Allocations |
|---|---|---|---|
| My PRs | 5.71 ms | 4.67 ms | 3774 |
| PR reviews | 6.89 ms | 6.34 ms | 4735 |
| My tickets | 8.30 ms | 6.20 ms | 4069 |
| Stages | 3.64 ms | 3.08 ms | 2678 |
| New ticket | 5.67 ms | 4.67 ms | 3038 |
| Sessions | 4.50 ms | 4.24 ms | 2527 |
| Review queue | 8.87 ms | 6.43 ms | 3942 |
| Usage | 6.94 ms | 6.33 ms | 3377 |
| Errors | 11.60 ms | 10.39 ms | 5778 |
| Health | 5.09 ms | 5.04 ms | 2734 |
| Activity | 3.18 ms | 3.20 ms | 2652 |
| Logs | 5.19 ms | 4.02 ms | 2936 |
| Settings | 26.07 ms | 22.79 ms | 16034 |
| Welcome | 3.26 ms | 3.25 ms | 2158 |
| Search popup | 5.48 ms | 5.62 ms | 3752 |
| Chat | 8.49 ms | 7.80 ms | 4779 |
| Menu-bar panel | 1.59 ms | 1.44 ms | 1320 |

Counted with `grep -o` over `crates/window/src`, this part re-counts its base, so the numbers differ from part 5's. `.clone()`
went from 389 to 391: two clones of an `Arc`, in `Wake::on_thread` and in `Window::open`. `format!` plus `to_string()` stayed
at 555.

Left for part 10: `Layout::keep` (`layout.rs`) turns the layout and the folds into JSON on every frame to compare them. It writes
the file in the frame on a change.

Found, needs an item of its own: `ChatInput::attach_path` (`chatinput.rs`) reads a dropped file in the frame, whole, before the
8 MB check. A thread needs a marker row, which is a new look.

Found, a bug, read in the code and not run: with the window hidden, `App::show` returns before `poll_check`. A Check Now from
the menu-bar menu then says "Checking…" until the window shows.

Not run: no headless test shows a hidden window that takes the wake of a real thread. The live check is this. With the window
closed, the menu-bar count follows a new PR within about 10 s.

### Part 7

Strings borrowed for My PRs, PR reviews, Review queue and Stages, and the fold keys. Measured on 2026-11-24 in one sitting.
The old code ran the budget test 3 times at a load average of 29 to 70. The new code ran it 3 times at 46 to 116. The Mac was
busier for the new runs, so their times are not compared with the old ones. The allocations do not depend on the load. They are
the proof of this part, and the count is the same in every run. The medians are the middle of 3 runs.

| Screen | Allocations before | after | Median before (range) | Median after (range) | Limit |
|---|---|---|---|---|---|
| My PRs | 3774 | 3103 | 4.90 ms (4.61 to 5.11) | 4.50 ms (4.27 to 5.26) | 8 ms |
| PR reviews | 4735 | 4064 | 6.51 ms (6.18 to 6.58) | 6.38 ms (6.35 to 6.70) | 12.5 ms, now 8 ms |
| Review queue | 3942 | 3857 | 6.01 ms (5.53 to 6.63) | 6.54 ms (6.38 to 7.22) | 11.5 ms |
| Stages | 2678 | 1969 | 2.96 ms (2.84 to 3.05) | 2.80 ms (2.79 to 2.92) | 8 ms |
| My tickets | 4069 | 3947 | 5.90 ms (5.88 to 6.12) | 6.07 ms (5.82 to 6.17) | 12.5 ms |
| Settings | 16034 | 15918 | 23.12 ms (21.31 to 23.38) | 23.25 ms (23.05 to 24.44) | 45 ms |

New ticket stays at 3038 allocations. PR reviews loses its `allowed` and holds the 8 ms limit. Its highest median after is
6.70 ms, under the 7 ms this part sets for dropping a limit. Review queue keeps its `allowed`, because its highest median
after is 7.22 ms. Part 7 fixes the rows `List::row`, `ReviewRowView::show`, `QueueRowView::show`, `List::entry` and `Detail::ui`.

- Fold keys. A key is a `Fold` (`fold.rs`), four pieces of text borrowed from the row. Its nine builders and the three new ones
  (`how`, `repo`, `again`) build no `String`. `Folds::open` reads the map through a `Borrow` of the key's pieces and allocates
  nothing, which the test `a_fold_is_read_with_no_allocation` holds. `Folds::keep` joins the pieces into one `String` on a press.
  The map is still `BTreeMap<String, bool>`, so the layout file reads as before (`a_fold_kept_by_an_older_window_reads_back`).
- My PRs. `List::row` lays the state word and the title out once, at their room. Their `Galley::elided` says a cut text, so the
  second layout that measured the full width is gone. The "#N ↗" link moves its galley and reads its words from it. `meta_job`
  appends one `String`, built by `Card::meta_tail`, where it joined a list of three. `List::rebase_all` clones no keys in a frame.
  It borrows the list and the reason, counts the keys, and clones them on the click. `Detail::ui` borrows the opened card
  (`Outs::of` gives it), where it cloned the whole card. `FoldBody::mark_box` borrows its labels.
- PR reviews. `Line::of` lays " · " out once for a row, where each of its 4 places laid it out. `put`, `hover` and `link` move
  their text into the layout. `link` reads its words from the galley. `fit` lays out once.
- Review queue. `QueueRowView::presses_width` sums the widths with no list. Nothing else in a queue row can borrow, because each
  other string is the one copy egui's layout takes. So this screen hardly moves.
- Stages. The dialog clones neither the answer nor the `shown` set in a frame. `Entry.label` and the `since` words borrow. A
  row lays its time out only when it has text. `Diagram::arrow` moves its points into the line.
- My tickets and Settings. The fold keys of their rows, the Advanced folds, Claude Code's "How it works" and a repo's details.

What stays, and why:

- egui's `layout` and `layout_no_wrap` take a `String`. A row's words each cost one allocation, borrowed or not.
- Each row builds its hover words in every frame, in `ReviewRowView::show` and `List::row`. egui also hands those words to the
  screen reader as the row's description. A hover built only when shown changes what a screen reader hears. It needs its own item.
- `List::number_width` formats and lays out the number of every card in each frame. A kept width needs a key of the answer, the
  font and the zoom.
- The words of an opened card (`cardbar.rs`, `cardquestion.rs`, `checksteps.rs` and the rest of `foldbody.rs`) are each the one
  `String` their label takes, once a frame.

Counted with `grep -o` over `crates/window/src`. `.clone()` went from 393 to 376. `format!` plus `to_string()` went from 556 to
534. The 12 files this part touched keep 62 clones. 32 of them run only on a press, and 5 clone an `Arc`.

The 58 pictures of `crates/window/tests/look.rs` are the same, file by file with `cmp`, before and after. The test
`settings_keys_conflict_picture` fails on the base commit too when `PRW_PICTURES` is set, and draws no file.

Found, needs a bugs item: `CHANGELOG.md` holds "Tool buttons can be dragged between the icon bars" and "Settings, Welcome and
Usage open in their own windows" twice under `## Unreleased`, on main too.

### Part 8

Strings borrowed for Settings. Measured on 2026-11-25 in one sitting. The old code ran the budget test 3 times at a load average
of 12 to 22. The new code ran it 3 times at 25 to 46. The Mac was busier for the new runs, so their times are not compared with the
old ones. The allocations do not depend on the load. They are the proof of this part, and the count is the same in every run.
The medians are the middle of 3 runs.

| Screen | Allocations before | after | Median before (range) | Median after (range) | Limit |
|---|---|---|---|---|---|
| My PRs | 3103 | 3103 | 4.19 ms (4.17 to 4.31) | 3.81 ms (3.81 to 3.84) | 8 ms |
| PR reviews | 4064 | 4064 | 6.33 ms (5.97 to 6.50) | 5.45 ms (5.44 to 5.48) | 8 ms |
| My tickets | 3947 | 3947 | 5.67 ms (5.61 to 5.75) | 5.25 ms (5.18 to 5.64) | 12.5 ms |
| Stages | 1969 | 1969 | 2.89 ms (2.67 to 2.92) | 2.54 ms (2.49 to 2.54) | 8 ms |
| New ticket | 3038 | 3038 | 4.63 ms (4.45 to 4.68) | 4.18 ms (4.17 to 4.21) | 8 ms |
| Sessions | 2472 | 2472 | 3.94 ms (3.72 to 3.98) | 3.54 ms (3.53 to 3.96) | 8 ms |
| Review queue | 3857 | 3857 | 5.99 ms (5.96 to 6.16) | 5.47 ms (5.43 to 5.94) | 11.5 ms |
| Usage | 3321 | 3310 | 6.04 ms (5.88 to 6.49) | 5.87 ms (5.53 to 5.98) | 13.5 ms |
| Errors | 5723 | 5719 | 9.99 ms (9.36 to 10.19) | 8.89 ms (8.88 to 9.42) | 20.5 ms |
| Health | 2679 | 2675 | 4.77 ms (4.40 to 5.10) | 4.18 ms (4.13 to 4.29) | 8 ms |
| Activity | 2645 | 2641 | 2.84 ms (2.78 to 3.60) | 2.70 ms (2.64 to 2.78) | 8 ms |
| Logs | 2881 | 2877 | 3.74 ms (3.67 to 4.33) | 3.26 ms (3.25 to 3.54) | 8 ms |
| Settings | 15918 | 13806 | 24.07 ms (21.41 to 26.93) | 20.28 ms (20.05 to 20.68) | 45 ms |
| Welcome | 2103 | 2103 | 3.07 ms (3.05 to 3.18) | 2.71 ms (2.70 to 2.71) | 8 ms |
| Search popup | 3202 | 3202 | 4.93 ms (4.54 to 5.19) | 4.10 ms (4.10 to 4.14) | 13 ms |
| Chat | 4724 | 4724 | 7.65 ms (7.31 to 9.09) | 7.32 ms (6.97 to 7.58) | 15 ms |
| Menu-bar panel | 1320 | 1319 | 1.57 ms (1.50 to 1.70) | 1.37 ms (1.37 to 1.51) | 8 ms |

Settings drops 2112 allocations of 15918, 13 %. Settings keeps its `allowed`: its highest median after is 20.68 ms, over the
7 ms this part sets for dropping a limit. Part 8 fixes the rows `RulesSection::row`, `ReposSection::repo` and
`FieldsSection::setting` of "The first ten costs". The other screens that move draw a dropdown.

- The dropdown (`dropdown_with`, `crates/ui/src/controls.rs`). It kept a copy of its shown words to know its width again. It keeps
  their hash (`egui::util::hash`) and the width. It also copied the whole `Style` for each dropdown. `ui.style()` held an `Arc`,
  so `style_mut` made a copy of the style. It now keeps the `widgets` it flattens and puts them back. A rule row draws up to 6
  dropdowns, so most of the gain is here. Usage, Errors, Health, Activity, Logs and the menu-bar panel move by 1 to 11 for that.
- The text box (`toolparts::typed` and `SettingsState::edit`). It edits a `Cow` that borrows the draft, or else the saved text.
  It copies the text when you type, and when focus leaves it. A frame in which you do neither copies nothing.
- `toolparts::muted` and `red` take `impl Into<String>`, so a text built in the frame moves into its label. It is not copied
  again. `RulesSection::fixed` and `rules` build each sentence once, and Everyone's in one `String`.
- `FieldsState::answer` is an `Arc<Fields>`. `FieldsSection::ui` clones the `Arc` and copies no section. `find` is not a
  `String`. `FieldsSection::control` borrows its shown text and the name of its control, and builds a name only for a setting
  with several parts. A save writes through `Arc::make_mut`, on a press.
- The names of a rule and of a repo (`RuleNames`, `RepoNames`: `rulenames.rs`, `reponames.rs`). `RuleRow::named` and
  `RepoRow::named` build them once, as an answer is read. A frame builds no name for the controls of a rule or of a repo.
  The names hold the words the controls had, which the tests `a_rule_row_is_read_with_the_names_of_its_controls` and
  `a_repo_row_is_read_with_its_key_and_the_name_of_its_switch` pin. Those two cannot fail first: they pin words that exist.
  A row made without reading an answer has empty names, so rows are made only by reading one.

What stays, and why:

- The hover words of the grid's column members, of a preset's Use and of a theme's swatch. egui hands them to the screen reader.
  A hover built only when shown changes what the screen reader says.
- An editor that is open (a group, a preset, an instruction, a new rule), the row of the new rule and the reference folder field.
  Each copies what it edits while it is open. A person types in one at a time.
- The account on the GitHub and Jira pages, which is copied once a frame. The three keys of the Claude Code switches. A group's key.
- The name of a control whose setting has several parts. It joins the setting's name and the part's label.
- Drawing only the rows in view. It is the app item "Every long list draws only the rows in view, and no row pops in or out".

Counted with `grep -o` over `crates/window/src`. `.clone()` went from 376 to 374. `format!` plus `to_string()` went from 534 to 529.

The 60 pictures of `crates/window/tests/look.rs` and `appearance.rs` are the same, file by file with `cmp`, before and after. The test
`settings_keys_conflict_picture` fails on the base commit too when `PRW_PICTURES` is set, and draws no file.

Left for part 9, Chat and New ticket:

- `MessageView::bubble` (`chatmessage.rs`) copies each message's text for its menu.
- `ChatView::show` (`chattext.rs`) reads every message's markdown again in each frame, with a `String` per line and per span.
  Reading it once per message, and once per draft body (`draftpane.rs`), takes it out of the frame.
- `ChatView::lines` (`chattext.rs`) builds the screen reader's words and the address of each link in each frame.
- `DraftPane::head` and `links` (`draftpane.rs`) build a `String` per link.
- `BodyDiff::show` and `DraftBody::whole` (`draftbody.rs`) copy each line into a `Piece`. `Line::show` joins its text in each frame.

Found, a bug, read in the code and not run: `ReposState::pressed` (`repostool.rs`) drops every draft whose key starts with the key
of the kept rule. A kept press on rule 1 also drops what is typed on rules 10 to 19.

### Part 9

Strings borrowed for Chat and New ticket. Measured on 2026-11-25 in one sitting. The old code ran the budget test 3 times at a
load average of 13 to 22. The new code ran it 3 times at 31 to 124. The Mac was much busier for the new runs, so their times
are not compared with the old ones. The allocations do not depend on the load, and the count is the same in every run. The
medians are the middle of 3 runs.

| Screen | Allocations before | after | Median before (range) | Median after (range) | Limit |
|---|---|---|---|---|---|
| My PRs | 3103 | 2888 | 3.89 ms (3.87 to 3.96) | 4.66 ms (4.60 to 5.48) | 8 ms |
| PR reviews | 4064 | 3924 | 5.68 ms (5.51 to 6.06) | 6.88 ms (6.55 to 7.22) | 8 ms |
| My tickets | 3947 | 3854 | 5.56 ms (5.20 to 5.72) | 6.16 ms (6.02 to 7.03) | 12.5 ms |
| Stages | 1969 | 1862 | 2.50 ms (2.44 to 2.73) | 3.16 ms (3.11 to 3.60) | 8 ms |
| New ticket | 3038 | 2652 | 4.55 ms (4.10 to 4.72) | 5.03 ms (4.91 to 5.48) | 8 ms |
| Sessions | 2472 | 2379 | 3.60 ms (3.54 to 3.82) | 4.76 ms (4.44 to 5.02) | 8 ms |
| Review queue | 3857 | 3760 | 5.44 ms (5.42 to 5.91) | 6.65 ms (6.64 to 7.11) | 11.5 ms |
| Usage | 3310 | 3271 | 5.49 ms (5.47 to 6.24) | 6.43 ms (6.32 to 6.63) | 13.5 ms |
| Errors | 5719 | 5413 | 9.32 ms (8.65 to 9.85) | 10.80 ms (10.28 to 10.81) | 20.5 ms |
| Health | 2675 | 2570 | 4.26 ms (4.14 to 4.29) | 5.54 ms (5.12 to 5.85) | 8 ms |
| Activity | 2641 | 2545 | 2.72 ms (2.64 to 3.03) | 3.37 ms (3.09 to 3.53) | 8 ms |
| Logs | 2877 | 2749 | 3.35 ms (3.25 to 3.96) | 4.09 ms (4.05 to 4.17) | 8 ms |
| Settings | 13806 | 13701 | 21.12 ms (19.36 to 22.33) | 25.60 ms (23.29 to 27.79) | 45 ms |
| Welcome | 2103 | 2011 | 3.08 ms (2.84 to 3.30) | 3.95 ms (3.86 to 4.39) | 8 ms |
| Search popup | 3202 | 2996 | 4.50 ms (4.17 to 5.05) | 5.44 ms (5.01 to 5.69) | 13 ms |
| Chat | 4724 | 3977 | 7.35 ms (6.75 to 7.89) | 8.40 ms (7.33 to 8.42) | 15 ms |
| Menu-bar panel | 1319 | 1251 | 1.34 ms (1.34 to 1.50) | 1.50 ms (1.45 to 1.54) | 8 ms |

Chat drops 747 allocations of 4724, 16 %. New ticket drops 386 of 3038, 13 %. No screen allocates more. Chat keeps its `allowed`:
its highest median after is 8.42 ms, over the 7 ms this part sets for dropping a limit. This part fixes row 4 of "The first
ten costs" (`MessageView::show`) and `DraftPane::ui`, which the page had named as a single scope.

- The markdown of a message is read once, as the thread is read. `Message::read` (`chat.rs`), the reader of `Thread::messages`,
  sets `blocks` (`ChatText::blocks`) and `time` for each message. `ChatView` draws `&[Block]` and reads no text. A frame builds
  no line and no span of a message. The time of day is no longer worked out in the frame either, and `Message::clock` is gone.
- `ChatView::lines` builds no words for the screen reader. Its label is `galley.text()`, the words it already holds. A link's
  address is a `&str` in the span, not a copy. The job reserves its text and its sections once, from the spans.
- `MessageView::bubble` copies a message's text only on a click of its menu.
- The working line (`ChatPane::tail`) builds its words in one `format!`, and `ChatState::poll` borrows the chat's id.
- `theme::semibold` is called about 150 times in the window. Each call built the family's `Arc<str>`. It now clones one
  `LazyLock<FontFamily>`. The other 15 screens fall by 39 to 306 allocations each. This is the only change in them.
- The draft's words (`DraftWords`, `draftwords.rs`) are built once, as the draft is read (`Draft::parse`). They are the line
  under the heading, the place, the button's word, what Jira still needs, the "Updated" note and the name of each ×.
  A new ticket's body is read into `blocks` there too. An edit has none, as its diff draws. `DraftPane` and `DraftRow` build no
  string for them, and `DraftPane::head`, `fields`, `links` and `read` are scopes of the profile.
- `Line` of the diff body (`draftbody.rs`) borrows its words (`Words::Whole` or `Words::Pieces`). No row is copied into a
  `Piece` and no `Vec` is made for a line. A fold's key is a hash of its count and its first line, as the dropdown keeps its
  words. `DraftState::folds` is a `HashSet<u64>`, changed only when a fold opens or closes.

The two tests `a_new_tickets_draft_is_read_with_its_words_and_its_body` and `an_edits_draft_is_read_with_its_words_and_no_blocks`,
and `a_thread_is_read_with_each_messages_blocks_and_time`, failed first only by not compiling, because their fields are new.
`a_run_of_text_is_named_by_its_plain_words` pins words that exist, so it cannot fail first.

What stays, and why:

- The box's attachment rows and its Add a text panel. They are built only while one is open.
- `MessageView::attached`, "Was:", the "Copied" and "Left empty" lists, "· what ·" and a list's markers. Each is the one `String`
  its label takes.
- The `LayoutJob` of each run of text. Its width is the pane's.

Counted with `grep -o` over `crates/window/src`. `.clone()` went from 374 to 367. `format!` plus `to_string()` went from 529 to 523.

The 64 pictures of `chatpictures.rs`, `look.rs` and `appearance.rs` are the same, file by file with `cmp`, before and after. The test
`settings_keys_conflict_picture` fails on the base commit too when `PRW_PICTURES` is set, and draws no file.

Left for part 10:

- `Look::tool_slot` (`look.rs`) copies each tool pane's title in every frame, and `ChatState::title` clones.
- The bars and tiles, Sessions, Usage, Health, Welcome and the menu-bar panel.

Found, read in egui's code and not measured: `ui.spacing_mut()` in a new child `Ui` copies the whole `Style`, because `style_mut` is
clone-on-write. Most rows of the window do it.

Found: only tests draw `DraftBody::whole`. The Draft pane draws a new ticket's body with `ChatView`.

### Part 10

Strings borrowed for the bars, the tiles, Sessions, Usage and the menu-bar panel, and a layout file that is compared with no
JSON. Measured on 2026-11-25. The old numbers are the "after" column of "Part 9". The code was the same at the start of this
part. The new code ran the budget test 3 times at a load average of 33 to 51. The part 9 runs were at 31 to 124, so the
times are not compared. The allocations do not depend on the load, and the count is the same in every run. The medians are
the middle of 3 runs.

| Screen | Allocations before | after | Median before (range) | Median after (range) | Limit |
|---|---|---|---|---|---|
| My PRs | 2888 | 2777 | 4.66 ms (4.60 to 5.48) | 3.94 ms (3.84 to 4.20) | 8 ms |
| PR reviews | 3924 | 3815 | 6.88 ms (6.55 to 7.22) | 5.75 ms (5.44 to 5.97) | 8 ms |
| My tickets | 3854 | 3745 | 6.16 ms (6.02 to 7.03) | 5.21 ms (5.17 to 5.71) | 8 ms |
| Stages | 1862 | 1751 | 3.16 ms (3.11 to 3.60) | 2.48 ms (2.47 to 2.59) | 8 ms |
| New ticket | 2652 | 2542 | 5.03 ms (4.91 to 5.48) | 4.37 ms (4.26 to 4.58) | 8 ms |
| Sessions | 2379 | 2268 | 4.76 ms (4.44 to 5.02) | 3.71 ms (3.60 to 3.73) | 8 ms |
| Review queue | 3760 | 3649 | 6.65 ms (6.64 to 7.11) | 5.75 ms (5.45 to 6.13) | 8 ms |
| Usage | 3271 | 3116 | 6.43 ms (6.32 to 6.63) | 5.82 ms (5.76 to 6.03) | 8 ms |
| Errors | 5413 | 5302 | 10.80 ms (10.28 to 10.81) | 9.53 ms (9.29 to 9.75) | 20.5 ms |
| Health | 2570 | 2459 | 5.54 ms (5.12 to 5.85) | 4.57 ms (4.35 to 4.60) | 8 ms |
| Activity | 2545 | 2434 | 3.37 ms (3.09 to 3.53) | 2.85 ms (2.81 to 2.87) | 8 ms |
| Logs | 2749 | 2638 | 4.09 ms (4.05 to 4.17) | 3.34 ms (3.30 to 3.51) | 8 ms |
| Settings | 13701 | 13592 | 25.60 ms (23.29 to 27.79) | 20.18 ms (20.00 to 20.96) | 45 ms |
| Welcome | 2011 | 1902 | 3.95 ms (3.86 to 4.39) | 2.74 ms (2.69 to 2.92) | 8 ms |
| Search popup | 2996 | 2885 | 5.44 ms (5.01 to 5.69) | 4.58 ms (4.26 to 4.69) | 8 ms |
| Chat | 3977 | 3867 | 8.40 ms (7.33 to 8.42) | 6.96 ms (6.52 to 7.06) | 15 ms |
| Menu-bar panel | 1251 | 1243 | 1.50 ms (1.45 to 1.54) | 1.36 ms (1.35 to 1.39) | 8 ms |

Every screen allocates about 110 fewer times in a frame, and Usage 155 fewer. No screen allocates more. The frame is drawn
on every screen, so what the frame itself builds each time is paid by all of them. This part marks the code of two rows of
"Each screen" that had no scope, `App::tiles_ui` (now `App::frame_ui`) and `Bars::top`, and takes their strings. My tickets, Review queue, Usage and the Search
popup lose their `allowed`: their highest median after is under 7 ms. Chat keeps its `allowed`, as its highest is 7.06 ms.

- The layout file. `Layout::keep` turned the frame and the folds into JSON on every frame, to compare them with the last
  write. It allocated 42 times in the test's call with nothing changed. It now keeps the last written pair (`FrameLayout`, `Folds`)
  and compares the two, so a frame with nothing changed allocates nothing (the test
  `a_layout_that_did_not_change_is_kept_with_no_allocation`). The JSON is built only when the pair changed.
- `App::show` keeps the layout only while no pointer button is down. A panel edge that is dragged writes the file once. That is
  when it is let go, not on every frame of the drag (the test `a_dragged_panel_edge_is_written_when_it_is_let_go`). Closing the
  window still writes it (`on_exit`).
- The View menu. `MenuBarItem` holds the pane's name, and the title "Show <name>" is built where the Mac menu is made
  (`MenuBarItem::title`). `AppMenu::build` built one `String` for each pane before.
- The check interval. `PanelPreset` is `AsRef<str>` and `PanelAnswer::every` gives a `Cow`. The Every list of the top bar and
  the one of the panel pick from `presets` and copy no list of strings. `PanelAnswer::seconds_of` finds a preset by its
  words. The top bar and the panel each had a copy of that search.
- The bars. The status chip builds its words in one `String` (`Bars::chip_words`, `step_tail`). The version is borrowed and
  copied on the click only. The theme button borrows the look. `tool_groups` loops by index and copies no list of tools. A
  button's name is a `Cow<'static, str>`. Only a counted name (Sessions, Errors, a waiting ticket) is built. `Look::tool_slot`
  copies a title only for Chat. `Sidebar::repos` borrows the list of watched repos and copies it no more.
- Sessions. `SessionRow::under_name` gives an iterator and no `Vec`.
- Usage. `UsageLimits` holds `share_words` and `stop_words`. Each holds the none word first, then each choice in %. They are built once, as
  the answer is parsed (`UsageAnswer::parse`). A list shows from them and its shown word is a `Cow`. It borrows the none
  word, or the word of the choice that equals the saved number. A number that equals no choice, and a number just typed, are
  built as before. This is equal to the exact number, not within 0.01: a saved 10.004 shows "10.004 %" as it did. The chart's
  four closures borrow the ticks of the view and copy none. `numbers`, `chart`, `budget` and `stops` are scopes of the profile.
- The menu-bar panel. The name a tile, a PR row and the "+3 more" row give a screen reader is built inside `widget_info`, where
  egui asks for it. The Errors row's name is a `Cow`.
- Health and Welcome have no change. Each string left in them is the one copy its label takes.

The test `a_limit_list_has_its_none_word_first_then_each_choice_in_percent` pins the words the lists had, so it cannot fail first
except by not compiling. The two tests above failed first for the right reason. One counted 42 allocations. The other found
a file written while the edge was held.

What stays, and why:

- Each hover text. egui hands it to the screen reader, so building it only when shown changes what a screen reader hears.
- The Chat tool's title, the name of a repo's switch in the sidebar and a badge's number. Each is the one `String` its label takes.
- The tray's icon words and its menu (`PanelState::shown`, `TrayMenu::entries`).
- A session row's list of galleys.
- The gap field of Usage.
- The points of a chart line.
- The write of the layout file in the frame, once for each change.

Counted with `grep -o` over `crates/window/src`. `.clone()` went from 367 to 359, and `format!` plus `to_string()` went from 523
to 512. The 72 pictures of `look.rs`, `appearance.rs`, `traypictures.rs`, `iconbar.rs` and `topbar.rs` are the same, file by file
with `cmp`, before and after. The test `settings_keys_conflict_picture` fails on the base commit too when `PRW_PICTURES` is set,
and draws no file.

The gain of the whole item, from 10 parts:

- `.clone()` in `crates/window/src` went from 399 to 359. The goal was under 200. It is not met.
- `format!` plus `to_string()` went from 551 to 512. The goal was under 300. It is not met.
- Settings (20.18 ms) and Errors (9.53 ms) are still over 8 ms. Chat (6.96 ms) is under it and keeps its `allowed` as its
  highest median is over 7 ms. Most of what is left in them is egui drawing every row, in view or not. The app item "Every long
  list draws only the rows in view, and no row pops in or out" owns that time.
- A window with nothing changed draws no frame. Part 6 did it. This part makes a frame that does draw allocate less.

The Repos button shows no badge.

Found, read in egui's code and not measured: `ui.spacing_mut()` in a new child `Ui` copies the whole `Style`, because `style_mut` is
clone-on-write. Most rows of the window do it. It is out of scope of this item.

### Only the rows in view

The item "Every long list draws only the rows in view, and no row pops in or out" moved the long lists of ten screens to
`LongList` in `crates/window/src/longlist.rs`. A list draws the rows in view and one row on each side. It keeps the space of
every other row, so the scroll bar and the scroll offset stay as they were. One run of the budget test on 2026-12-09 gave
these counts, before the item and after its three parts.

| Screen | Allocations before | after | Limit before | after |
|---|---|---|---|---|
| My PRs | 3741 | 2274 | 4012 | 2600 |
| PR reviews | 4024 | 1904 | 4200 | 2100 |
| My tickets | 3885 | 1622 | 4200 | 1800 |
| Sessions | 2697 | 1233 | 3000 | 1400 |
| Review queue | 6039 | 2702 | 6600 | 3000 |
| Errors | 5470 | 1358 | 5900 | 1500 |
| Activity | 2395 | 1247 | 2700 | 1400 |
| Logs | 2505 | 2546 | 3000 | 2800 |
| Settings | 18772 | 3510 | 19100 | 3900 |
| Chat | 5038 | 1984 | 5400 | 2200 |
| Search popup | 3792 | 2325 | 4100 | 2600 |

- Logs went up by 41. Its 60 lines fill most of the window, so it draws 38 of them. Each drawn row has a scope of its own
  now, with an id made from its key, and the scope costs allocations. A longer log gains, because a line out of view costs
  nothing.
- Stages, New ticket, Usage, Health and Welcome went up by 16 to 33. The short lists they show have a scope for each row too.
  Their limits stay.
- The Search popup falls because My PRs, behind it, draws only the rows in view.

How a list keeps its rows in place:

- A list keeps the height of each row it drew, by the row's key. A row it never drew counts as the mean of the rows it
  measured.
- When a row above the view turns out taller or shorter than counted, the list moves the scroll by the difference in the
  same frame. The first row in view stays where it was.
- The scroll areas of these lists jump with no animation (`LongList::area`). With an animation, a wheel turn in the same
  frame drops the list's move, and the first row in view jumps.
- A focused row stays drawn when it scrolls out, so Tab and the arrow keys go on from it. A row that gets focus out of view
  scrolls into view.
- Each list tells a screen reader its name and its length, such as "Sessions, 60 sessions".
- A list whose rows have fixed heights says them (`LongList::known`), so it guesses nothing. My PRs does. It is one list of
  stories, subtasks and PRs (`crates/window/src/prlines.rs`), and its tree lines are painted from those heights.
- A test that looks for a row out of view scrolls to it first, with `wheel_until` in `crates/window/tests/common/mod.rs`.

## In a dev build

`cargo run -p prw --features dev -- window` starts the window with puffin. Press F12 to open the profiler window. It adds up
the self time of each scope over the last 120 frames, and says so.

- **Save** writes the frames to `window-layout.puffin`, beside `window-layout.json` in the state folder. Its first frame
  names every scope, so a file of any length reads back whole. A write that fails says so.
- **Load** reads that file back and shows its costs.
- **Live** goes back to the running window.

The profiler window has a scope of its own, `Profiler::show`. While it is open its time stands there and is not counted
in `App::show`.

No release build has puffin. The test `no_release_build_has_puffin` asks cargo for the crates a release builds
(`cargo tree --workspace -e no-dev`). It fails when puffin is among them, however `dev` came on. A default feature, a feature
of a dependency or another crate each count. It also fails when `bin/build-app.sh`, `bin/release.sh` or the release
workflow passes `--features dev`, `-F dev` or `--all-features`.

`puffin_egui` is not used. Its latest release (0.30.0) needs egui 0.33, and PR Watch uses egui 0.37. The window draws its own small
profiler in `crates/window/src/profile.rs`.
