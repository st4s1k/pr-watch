# The catalogue's two page tests

The parts catalogue (`/gallery`, DECISIONS "A component gallery") needs two page tests. A tools commit may hold no page
test (a file with `browser::`), so they wait here for the tests lane. The code below was written and run once by hand on
2026-11-13. It found 154 faults in today's parts. The tests lane puts it in `chrome.rs` as `mod gallery` and adds:

- `common/browser.rs`: `pub fn run_with(chrome: &Path, server: &Server, path: &str, width: u32, script: &str) -> Value`,
  the body of `run_at` after its `let Some(chrome)`; `run_at` calls it. The page runs as a local file. So `?theme=`
  and `?only=` do nothing in these tests. The script picks a theme (`applyTheme`) and a part (`section[data-part=...]`).
- `dev/board-window/src/testsjob/world.rs`, `steps`: with no names, after nextest, run the render test alone:
  `cargo nextest run --no-fail-fast --workspace --run-ignored only --success-output final -E 'test(the_gallery_)'`,
  its status counted. A rerun by name adds `--run-ignored all`. Update `tests/testsjobreal.rs` to match.
- `dev/board-window/src/loops/batch.rs`, `PAGE_FILES`: add `prw::testsuite::chrome::gallery::the_gallery_`, and a case
  in `tests/release.rs` (a red render test only releases).
- The faults the first run names are a bug item each. Cut text in chat, newticket, ticketchat, mergedlist, mytickets,
  ticketcard, ticketsubs, sessions and minestrip, in all 12 themes. Faint colour (4.1 to 4.4) in questions, sessionview,
  mapticket, chat and button-stages. Queue them before the job's step goes live, so no release suite ends red.

The tests need `root()` (`Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")`) and the uses of `mod gallery` in `pages.rs`
(`BTreeMap`, `fs`, `Path`, `PathBuf`, `Regex`, `Server`, `PRW`, `Sandbox`, `crate::common`):

```rust
/// The page check of every drawn part (`.gdraw`): a cut text, a colour under 4.5 against the one under it (3 for bold
/// text from 18.66 px, as WCAG's large text), the first solid background with each see-through one laid over it. A
/// moved box (a transform) is measured where it sits, a drawn line (empty, aria-hidden, out of the flow) is left out,
/// a text cut with "…" on purpose is not a cut. A control that is off is asked no contrast.
const PROBLEMS: &str = r#"
  const scope = '.gdraw';
  const unmoved = document.head.appendChild(document.createElement('style'));
  unmoved.textContent = scope + ' * { transform: none !important; } ' + scope + ' [data-unmeasured] { display: none !important; }';
  const lines = [...document.querySelectorAll(scope + ' *')].filter(el => el.matches('[aria-hidden="true"]:empty') && getComputedStyle(el).position === 'absolute');
  lines.forEach(el => { el.dataset.unmeasured = ''; });
  const found = [...document.querySelectorAll('.gerror')].map(el => 'error: ' + el.textContent.trim().slice(0, 120));
  const rgb = text => { const p = (text.match(/[\d.]+/g) || []).map(Number);
return text.startsWith('color(srgb') ? p.slice(0, 3).map(v => v * 255).concat(p.slice(3)) : p; };
  const lum = ([r, g, b]) => [r, g, b].map(v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
.reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const laid = (base, tints) => tints.reduceRight((low, top) => low.map((v, i) => top[i] * top[3] + v * (1 - top[3])), base);
  const under = el => { const tints = [];
for (; el; el = el.parentElement) { const style = getComputedStyle(el), c = rgb(style.backgroundColor);
  if (c.length === 3 || c[3] >= 1) return laid(c.slice(0, 3), tints);
  const stop = style.backgroundImage.match(/rgba?\([^)]*\)/);
  if (c[3] > 0) tints.push(c);
  if (stop) return laid(rgb(stop[0]).slice(0, 3), tints); }
return laid([255, 255, 255], tints); };
  const named = el => el.className + ' ' + el.textContent.trim().slice(0, 40);
  try {
for (const draw of document.querySelectorAll(scope)) {
  const cell = draw.closest('.gcell'), where = cell.closest('section').dataset.part + ' · ' + cell.dataset.state;
  for (const el of draw.querySelectorAll('*')) {
    const style = getComputedStyle(el);
    if (style.display !== 'inline' && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1 && style.textOverflow !== 'ellipsis')
      found.push(where + ': cut: ' + named(el));
    const text = [...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
    if (!text || style.visibility === 'hidden' || el.disabled) continue;
    const [a, b] = [lum(rgb(style.color)), lum(under(el))].sort((x, y) => y - x), ratio = (a + 0.05) / (b + 0.05);
    const large = parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700;
    if (ratio < (large ? 3 : 4.5)) found.push(where + ': contrast ' + ratio.toFixed(2) + ': ' + el.textContent.trim().slice(0, 40));
  }
}
  } finally { unmoved.remove(); lines.forEach(el => { delete el.dataset.unmeasured; }); }
  return {cells: document.querySelectorAll(scope).length, errors: window.__errors || [], found};
"#;

/// Before a theme is painted: no transition or animation, or the colours are read half-way from the theme the page loaded in.
const STILL: &str = "document.head.append(Object.assign(document.createElement('style'), {textContent: '*, *::before, *::after { transition: none !important; animation: none !important; }'}));";

/// The ids of the themes (every family and mode, the Autos too) in `dashboard/theme.js`.
fn themes() -> Vec<String> {
    let source = fs::read_to_string(root().join("dashboard/theme.js")).unwrap();
    let list = source
        .split("const THEMES = [")
        .nth(1)
        .and_then(|rest| rest.split("\n];").next())
        .expect("THEMES in theme.js");
    let ids: Vec<String> = Regex::new(r#"\{id: "([a-z]+)", name:"#)
        .unwrap()
        .captures_iter(list)
        .map(|caught| caught[1].to_string())
        .collect();
    assert!(
        ids.len() > 3,
        "{} themes found: the reader is lost",
        ids.len()
    );
    ids
}

/// The headless shell of this Mac, found from the home folder. A Mac without one says so in a line: the tests job runs these
/// tests with their output shown even when they pass (`--success-output`), so the line is in its log.
fn headless_shell() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = Path::new(&home).join(".cache/chrome-headless-shell/current");
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "no headless shell at {}: the gallery's render test is skipped",
            path.display()
        ))
    }
}

#[test]
#[ignore = "needs the headless shell: run it by hand or in the tests job"]
fn the_gallery_renders_clean_in_every_theme() {
    let chrome = match headless_shell() {
        Ok(chrome) => chrome,
        Err(line) => {
            eprintln!("{line}");
            return;
        }
    };
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "Test"}"#);
    let server = Server::start(&s, &[]);
    // a problem is named once, with the themes that show it
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for theme in themes() {
        // the page is a local file, so its own address has no ?theme=: the script paints the theme as the page does
        let answer = common::browser::run_with(
            &chrome,
            &server,
            "/gallery",
            1240,
            &format!("{STILL}applyTheme('{theme}');{PROBLEMS}"),
        );
        if answer["cells"].as_u64().unwrap_or(0) == 0 {
            found
                .entry("no part drawn".into())
                .or_default()
                .push(theme.clone());
        }
        let said = |key: &str| answer[key].as_array().cloned().unwrap_or_default();
        for problem in said("errors").into_iter().chain(said("found")) {
            let text = problem
                .as_str()
                .map_or_else(|| problem.to_string(), String::from);
            found.entry(text).or_default().push(theme.clone());
        }
    }
    let lines: Vec<String> = found
        .iter()
        .map(|(problem, themes)| format!("{problem} [{} themes]", themes.len()))
        .collect();
    assert!(
        found.is_empty(),
        "{} problems:\n{}",
        lines.len(),
        lines.join("\n")
    );
}

/// What is typed in a cell's box is what is drawn: a key taken out of the box is gone from the cell too.
#[test]
#[ignore = "needs the headless shell: run it by hand or in the tests job"]
fn the_gallery_box_draws_what_is_typed_and_nothing_else() {
    let chrome = match headless_shell() {
        Ok(chrome) => chrome,
        Err(line) => {
            eprintln!("{line}");
            return;
        }
    };
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "Test"}"#);
    let server = Server::start(&s, &[]);
    let script = r#"
  const cell = document.querySelector('section[data-part="button-main"] .gcell[data-state="disabled"]'), box = cell.querySelector('textarea');
  const off = () => !!cell.querySelector('.gdraw button:disabled');
  const before = off(), typed = JSON.parse(box.value);
  delete typed.off;
  box.value = JSON.stringify(typed); box.dispatchEvent(new Event('input'));
  await sleep(50);
  const after = off();
  box.value = '{'; box.dispatchEvent(new Event('input'));
```
