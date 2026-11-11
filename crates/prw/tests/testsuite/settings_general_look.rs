//! Settings › General, after the maintainer's look findings (2026-11-06, the dev chat's UX pass): the custom minutes field
//! has its example, the bar sits at the bottom of the sheet, typed values and dropdown values start at one left edge,
//! the sidebar has one, the page's fold is "More options", a typed field has a thin solid line reaching 3:1 that turns
//! to the theme's accent in focus only (a dropdown keeps its dotted line), both number fields show their arrows
//! alike, and Mode's chosen segment wears the accent. Each runs in headless Chrome against the real server.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// What the scripts share: a colour as numbers (a canvas reads `color-mix` too), the accent as the page's own tokens
/// give it, the contrast of two colours (WCAG), and every style rule even inside a layer.
const TOOLS: &str = r#"
  document.querySelectorAll('details').forEach(d => { d.open = true; });
  const px = c => { const k = document.createElement('canvas').getContext('2d'); k.fillStyle = '#000'; k.fillStyle = c; k.fillRect(0, 0, 1, 1); return [...k.getImageData(0, 0, 1, 1).data].slice(0, 3).join(','); };
  const token = (name, prop = 'color') => { const i = document.createElement('i'); i.style[prop] = 'var(--' + name + ')'; document.body.append(i); const c = getComputedStyle(i)[prop]; i.remove(); return px(c); };
  const lum = c => { const [r, g, b] = c.split(',').map(v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + .05) / (Math.min(x, y) + .05); };
  const rules = list => [...list].flatMap(r => r.cssRules && !r.selectorText ? rules(r.cssRules) : [r]);
  const sheet = () => [...document.styleSheets].flatMap(s => rules(s.cssRules));
  const typed = () => [...document.querySelectorAll('main input[type=text], main input[type=number]')].filter(el => !el.closest('.wp-in, #groupRows'));
"#;

#[test]
fn the_custom_minutes_field_shows_a_grey_example() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const n = document.querySelector('.timefield .tnum');
  const grey = token('muted');
  return [n.placeholder, px(getComputedStyle(n, '::placeholder').color) === grey, n.value];"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(got, json!(["custom", true, ""]), "{got}");
}

#[test]
fn the_bar_is_at_the_bottom_of_the_sheet_and_the_path_says_what_it_is() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const bottom = el => el.getBoundingClientRect().bottom;
  const path = document.querySelector('.cfgmain .path');
  const file = path.lastElementChild || path;
  return {{ gap: bottom(document.querySelector('#settings')) - bottom(document.querySelector('.actions')),
    path: path.textContent.replace(/\s+/g, ' ').trim(), grey: px(getComputedStyle(file).color) === token('muted') }};"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert!(
        got["gap"].as_f64().unwrap().abs() < 1.0,
        "the bar ends the sheet: {got}"
    );
    assert!(
        got["path"].as_str().unwrap().starts_with("Config file ")
            && got["path"].as_str().unwrap().ends_with("config.json"),
        "{got}"
    );
    assert_eq!(got["grey"], true, "the path is grey: {got}");
}

#[test]
fn typed_values_dropdown_values_and_the_sheets_other_controls_start_at_one_left_edge() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const left = el => el.getBoundingClientRect().left;
  const inner = el => {{ const s = getComputedStyle(el); return left(el) + parseFloat(s.borderLeftWidth) + parseFloat(s.paddingLeft); }};
  const words = el => {{ const r = document.createRange(); r.selectNodeContents(el); return r.getBoundingClientRect().left; }};
  const motion = document.querySelector('input[data-look=motion]').closest('.field');
  const edge = left(document.querySelector('.field .controls'));
  const at = {{
    title: inner(document.querySelector('input[name=title]')),
    keep: inner(document.querySelector('main input[type=number]:not(.tnum)')),
    dropdown: words(document.querySelector('.timefield .tpick + .wp .wp-w')),
    mode: words(document.querySelector('.tt-label')),
    tile: left(document.querySelector('.tt-tile')) }};
  const off = Object.entries(at).filter(([, x]) => Math.abs(x - edge) > .6);
  const nav = document.querySelector('.cfgnav a.here');
  const box = [nav, ...document.querySelectorAll('.cfgfoot a'), document.getElementById('cfgUninstall')].map(left);
  const label = [nav.querySelector('.nm'), ...document.querySelectorAll('.cfgfoot a')].map(words);
  const name = motion.querySelector('.name'), track = motion.querySelector('.cb');
  const mid = r => (r.top + r.bottom) / 2;
  const range = document.createRange(); range.selectNodeContents(name.firstChild);
  return {{ edge, off, checkbox: left(track) - left(document.querySelector('.field:not(.swf) .name')), box, label, toggle: mid(track.getBoundingClientRect()), name: mid(range.getBoundingClientRect()) }};"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(
        got["off"],
        json!([]),
        "one left edge in the field column: {got}"
    );
    let same = |key: &str| {
        let all: Vec<f64> = got[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        all.iter().all(|x| (x - all[0]).abs() < 0.6)
    };
    assert!(
        got["checkbox"].as_f64().unwrap().abs() < 0.6,
        "a toggle's checkbox is flush with the labels' left edge, ahead of its own label: {got}"
    );
    assert!(
        same("box"),
        "the pill, the links and Uninstall start together: {got}"
    );
    assert!(
        same("label"),
        "the labels and the links start together: {got}"
    );
    assert!(
        (got["toggle"].as_f64().unwrap() - got["name"].as_f64().unwrap()).abs() < 1.0,
        "the checkbox is level with its label's middle: {got}"
    );
}

#[test]
fn the_pages_fold_is_more_options_and_the_sidebar_keeps_advanced() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  return [document.querySelector('details.advanced > summary').textContent.trim(),
    document.querySelector('.cfgnav a[data-sec=advanced] .nm').textContent.trim()];"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(got, json!(["More options", "Advanced"]), "{got}");
    // the fold's own answer, and another section's fold, are as before
    let page = |path: &str| {
        server
            .get(&format!(
                "{path}{}t={}",
                common::server::join(path),
                server.token
            ))
            .body
    };
    assert!(page("/settings/checking").contains(">Advanced</summary>"));
    assert!(page("/settings/general").contains(">More options</summary>"));
}

#[test]
fn a_typed_field_has_a_thin_solid_line_reaching_3_to_1_and_a_dropdown_keeps_its_dotted_one() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const themes = ['light', 'dark', 'githublight', 'githubdark', 'ocean', 'cosmic', 'steampunk', 'spring', 'springnight'];
  const out = {{ low: [], style: [], dotted: [] }};
  for (const t of themes) {{
    document.documentElement.dataset.theme = t;
    const panel = px(getComputedStyle(document.querySelector('.cfgsheet')).backgroundColor);
    for (const el of typed()) {{
      const s = getComputedStyle(el);
      if (s.borderBottomStyle !== 'solid' || s.borderBottomWidth !== '1px') out.style.push(t + ' ' + el.name);
      const c = contrast(px(s.borderBottomColor), panel);
      if (c < 3) out.low.push(t + ' ' + el.name + ' ' + c.toFixed(2));
      out.min = Math.min(out.min || 99, c);
    }}
    const wp = getComputedStyle(document.querySelector('.wp'));
    if (wp.borderBottomStyle !== 'dotted') out.dotted.push(t);
  }}
  out.count = typed().length;
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert!(got["count"].as_u64().unwrap() >= 3, "{got}");
    assert_eq!(got["style"], json!([]), "a 1px solid line at rest: {got}");
    assert_eq!(
        got["low"],
        json!([]),
        "3:1 against the panel in every theme: {got}"
    );
    assert_eq!(
        got["dotted"],
        json!([]),
        "a dropdown keeps its dotted line: {got}"
    );
}

#[test]
fn only_focus_takes_the_themes_accent_for_a_typed_field_and_a_dropdown_and_hover_is_a_wash() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const out = {{}};
  const hovers = (has) => sheet().filter(r => r.selectorText && r.selectorText.includes(':hover') && has(r.selectorText));
  out.accentOnHover = hovers(s => /input|\.wp/.test(s) && !s.includes('.rsw') && !s.includes('.swf')).filter(r => r.cssText.includes('var(--hl)')).map(r => r.selectorText);
  out.washField = hovers(s => /input/.test(s) && !s.includes('.wp')).some(r => r.cssText.includes('var(--text) 5%'));
  out.washWord = hovers(s => /\.wp/.test(s)).some(r => r.cssText.includes('var(--text) 5%'));
  const wp = document.querySelector('.wp'), button = wp.querySelector('button');
  for (const t of ['spring', 'springnight', 'steampunk']) {{
    document.documentElement.dataset.theme = t;
    const accent = token('hl');
    const bad = typed().filter(el => {{ el.focus(); const s = getComputedStyle(el); const ok = px(s.borderBottomColor) === accent && s.borderBottomWidth === '2px' && s.borderBottomStyle === 'solid'; el.blur(); return !ok; }});
    out['focus ' + t] = bad.map(el => el.name);
    button.focus(); const w = getComputedStyle(wp);
    out['word ' + t] = [px(w.borderBottomColor) === accent, w.borderBottomWidth, w.borderBottomStyle, w.outlineStyle];
    button.blur();
    const on = document.querySelector('.tseg > label.on');
    out['mode ' + t] = [px(getComputedStyle(on).color) === accent, px(getComputedStyle(on).backgroundColor) === token('hl-bg', 'backgroundColor')];
  }}
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(
        got["accentOnHover"],
        json!([]),
        "hovering a field or a dropdown never shows the accent: {got}"
    );
    assert_eq!(
        got["washField"], true,
        "hovering a field shows the faint wash: {got}"
    );
    assert_eq!(
        got["washWord"], true,
        "hovering a dropdown shows the same wash: {got}"
    );
    for theme in ["spring", "springnight", "steampunk"] {
        assert_eq!(
            got[format!("focus {theme}")],
            json!([]),
            "focus is a 2 px accent line in {theme}: {got}"
        );
        assert_eq!(
            got[format!("word {theme}")],
            json!([true, "2px", "dotted", "none"]),
            "a dropdown in focus has a 2 px dotted accent line and no ring in {theme}: {got}"
        );
        assert_eq!(
            got[format!("mode {theme}")],
            json!([true, true]),
            "Mode's chosen segment is the accent in {theme}: {got}"
        );
    }
}

#[test]
fn both_number_fields_hide_their_arrows_at_rest_and_show_them_on_hover_and_focus() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const numbers = [...document.querySelectorAll('main input[type=number]')];
  const arrows = pick => sheet().filter(r => r.selectorText && r.selectorText.includes('spin-button') && pick(r.selectorText));
  const shown = (r, opacity) => r.style.opacity === opacity && numbers.every(el => el.matches(r.selectorText.replace(/::?[-\w]*spin-button/g, '').replace(/:(hover|focus)/g, '')));
  return {{ kinds: numbers.map(el => el.classList.contains('tnum') ? 'tnum' : el.name),
    hidden: arrows(s => !/:(hover|focus)/.test(s)).some(r => shown(r, '0')),
    shown: ['hover', 'focus'].map(on => arrows(s => s.includes(':' + on)).some(r => shown(r, '1'))),
    appearance: numbers.map(el => getComputedStyle(el).appearance) }};"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(got["kinds"].as_array().unwrap().len(), 2, "{got}");
    assert_eq!(got["hidden"], true, "no arrows at rest, in both: {got}");
    assert_eq!(
        got["shown"],
        json!([true, true]),
        "arrows on hover and on focus, in both: {got}"
    );
    assert_eq!(got["appearance"][0], got["appearance"][1], "{got}");
}

#[test]
fn the_theme_tiles_are_wide_three_to_a_line_with_the_swatch_flush_to_the_top_and_sides() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const out = {{}};
  for (const t of ["light", "steampunk"]) {{
    document.documentElement.dataset.theme = t;
    const tiles = [...document.querySelectorAll('.tt-tile')];
    const tops = [...new Set(tiles.map(el => Math.round(el.getBoundingClientRect().top)))];
    const tile = tiles[0], r = tile.getBoundingClientRect(), s = getComputedStyle(tile);
    const sw = tile.querySelector('.tsw').getBoundingClientRect();
    const words = el => {{ const g = document.createRange(); g.selectNodeContents(el); return g.getBoundingClientRect().left; }};
    const nm = tile.querySelector('.tt-name'), n = nm.getBoundingClientRect(), ns = getComputedStyle(nm);
    const bw = parseFloat(s.borderLeftWidth);
    const on = document.querySelector('.tt-tile.on');
    out[t] = {{ count: tiles.length, lines: tops.length,
      wide: r.width > 100 && Math.abs(document.querySelector('.tt-tiles').getBoundingClientRect().right - tiles[2].getBoundingClientRect().right) < 1,
      flush: [sw.top - r.top - bw, sw.left - r.left - bw, r.right - bw - sw.right].map(Math.abs).every(v => v < .6),
      height: sw.height,
      name: [ns.textAlign, parseFloat(ns.paddingLeft) > 0, parseFloat(ns.paddingBottom) > 0, words(nm) > sw.left + 1, Math.abs(n.top - sw.bottom) < 1],
      picked: px(getComputedStyle(on).borderTopColor) === token('focus') }};
  }}
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    for theme in ["light", "steampunk"] {
        let g = &got[theme];
        assert_eq!(g["count"], 6, "six families in {theme}: {got}");
        assert_eq!(
            g["lines"], 2,
            "three to a line, two lines in {theme}: {got}"
        );
        assert_eq!(
            g["wide"], true,
            "wide tiles reach the field's edge in {theme}: {got}"
        );
        assert_eq!(
            g["flush"], true,
            "the swatch meets the tile's top and sides in {theme}: {got}"
        );
        assert_eq!(g["height"], 40, "{got}");
        assert_eq!(
            g["name"],
            json!(["left", true, true, true, true]),
            "the name sits under it, padded, at the left in {theme}: {got}"
        );
        assert_eq!(
            g["picked"], true,
            "the picked tile has the accent border in {theme}: {got}"
        );
    }
}
