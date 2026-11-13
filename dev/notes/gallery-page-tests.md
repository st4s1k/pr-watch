# The catalogue's two page tests

The parts catalogue (`/gallery`, DECISIONS "A component gallery") has two page tests. A tools commit may hold no page
test (a file with `browser::`), so the tests lane built them: they are in `chrome.rs`, `mod gallery`. The first hand run
found 154 faults in today's parts. The tests lane also added:

- `common/browser.rs`: `pub fn run_with(chrome: &Path, server: &Server, path: &str, width: u32, script: &str) -> Value`,
  the body of `run_at` after its `let Some(chrome)`; `run_at` calls it. The page runs as a local file. So `?theme=`
  and `?only=` do nothing in these tests. The script picks a theme (`applyTheme`) and a part (`section[data-part=...]`).
- `dev/board-window/src/testsjob/world.rs`, `steps`: with no names, after nextest, run the render test alone:
  `cargo nextest run --no-fail-fast --workspace --run-ignored only --success-output final -E 'test(the_gallery_)'`,
  its status counted. A rerun by name adds `--run-ignored all`. Update `tests/testsjobreal.rs` to match.
- `dev/board-window/src/loops/batch.rs`, `PAGE_FILES`: add `prw::testsuite::chrome::gallery::the_gallery_`, and a case
  in `tests/release.rs` (a red render test only releases).
- The faults the first run names are a bug item each. Cut text in chat, newticket, ticketchat, mergedlist, mytickets,
  ticketcard, ticketsubs and sessions, in all 12 themes. The mine strip draws an error instead (item gallery-minestrip). Faint colour (4.1 to 4.4) in questions, sessionview,
  mapticket, chat and button-stages. Queue them before the job's step goes live, so no release suite ends red.
