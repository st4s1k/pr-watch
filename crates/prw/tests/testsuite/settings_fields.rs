//! A one-line text or number field on Settings and setup is a value on a thin solid line (dotted is for a dropdown) (the
//! maintainer, 2026-11-06: "build it now"): no fill and no box at rest, the rows' faint wash on hover with the line kept
//! neutral and, while typing, no fill and a thicker line in the accent (the maintainer, 2026-11-07, quiz pick "Build B
//! (Recommended)"), a grey example when empty, a click on the value side focuses it, and control text is 14 px. The
//! search and a box of several lines keep their box. Each runs in headless Chrome against the real server
//! (`common/browser.rs`).
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90, "review_level": "full",
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// What a script reads of a field: its box at rest, then its box once focused, and the example's colour.
const READ: &str = r#"
  const rest = el => { const s = getComputedStyle(el); return {
    sides: [s.borderTopColor, s.borderLeftColor, s.borderRightColor], bottom: s.borderBottomStyle + ' ' + s.borderBottomWidth,
    fill: s.backgroundColor, size: s.fontSize, weight: s.fontWeight }; };
  const lit = el => { const high = el.getBoundingClientRect().height; el.focus(); const s = getComputedStyle(el);
    const got = { sides: [s.borderTopColor, s.borderLeftColor, s.borderRightColor], fill: s.backgroundColor, line: s.borderBottomStyle + ' ' + s.borderBottomWidth,
      colour: s.borderBottomColor, outline: s.outlineStyle, moved: el.getBoundingClientRect().height - high }; el.blur(); return got; };
  const quiet = el => !el.closest('.wp-in, #groupRows');
  const fields = () => [...document.querySelectorAll('main input[type=text], main input[type=number], main input[type=password]')].filter(quiet);
"#;

/// What a page's one-line fields do, read in one run: at rest, focused, their size and their example, the click on a
/// row's value side, the search and a box of several lines.
fn script() -> String {
    format!(
        r#"{READ}
  document.querySelectorAll('details').forEach(d => {{ d.open = true; }});
  const out = {{}};
  const clear = 'rgba(0, 0, 0, 0)';
  const list = fields();
  out.names = list.map(el => el.name);
  out.boxed = list.filter(el => {{ const r = rest(el); return r.fill !== clear || r.sides.some(c => c !== clear) || !r.bottom.startsWith('solid 1'); }}).map(el => el.name);
  out.size = [...new Set(list.map(el => rest(el).size))];
  const accent = (() => {{ const i = document.createElement('i'); i.style.color = 'var(--hl)'; document.body.append(i); return getComputedStyle(i).color; }})();
  out.focus = list.filter(el => {{ const f = lit(el); return f.fill !== clear || f.sides.some(c => c !== clear) || f.line !== 'solid 2px' || f.colour !== accent || f.outline !== 'none' || f.moved !== 0; }}).map(el => el.name);
  const flat = l => [...l].flatMap(r => r.cssRules && !r.selectorText ? flat(r.cssRules) : [r]);
  const hovers = flat(document.styleSheets).filter(r => r.selectorText && r.selectorText.includes(':hover') && /input/.test(r.selectorText) && !r.selectorText.includes('.wp') && !r.selectorText.includes('.rsw'));
  out.hoverWash = hovers.some(r => r.cssText.includes('color-mix') && r.cssText.includes('var(--text) 5%'));
  out.hoverAccent = hovers.filter(r => r.cssText.includes('var(--hl)')).map(r => r.selectorText);
  const empty = list.filter(el => !el.value && el.type !== 'number');
  out.noExample = empty.filter(el => !el.placeholder).map(el => el.name);
  const probe = document.createElement('i'); probe.style.color = 'var(--muted)'; document.body.append(probe);
  out.grey = empty.filter(el => getComputedStyle(el, '::placeholder').color !== getComputedStyle(probe).color).map(el => el.name);
  const search = document.querySelector('input[type=search]');
  out.search = [getComputedStyle(search).borderTopWidth, getComputedStyle(search).backgroundColor];
  const side = list[0].closest('.field').querySelector('.controls');
  side.click();
  out.clicked = [list[0].name, document.activeElement.name];
  return out;"#
    )
}

#[test]
fn a_one_line_field_is_a_value_on_a_solid_underline_with_a_faint_wash_on_hover_and_a_thick_accent_line_in_focus(
) {
    let (_s, server) = started();
    let Some(got) = browser::run(&server, "/settings/jira", &script()) else {
        return;
    };
    assert!(got["names"].as_array().unwrap().len() >= 3, "{got}");
    assert_eq!(
        got["boxed"],
        json!([]),
        "no box, no fill, a solid bottom line at rest: {got}"
    );
    assert_eq!(
        got["focus"],
        json!([]),
        "in focus: no fill, no box, a 2 px accent line, no ring, the field does not move: {got}"
    );
    assert_eq!(got["size"], json!(["14px"]), "control text is 14px: {got}");
    assert_eq!(
        got["hoverWash"], true,
        "hovering gives the rows' faint wash (the text colour at 5 %): {got}"
    );
    assert_eq!(
        got["hoverAccent"],
        json!([]),
        "the line stays neutral on hover, the accent is for typing: {got}"
    );
    assert_eq!(
        got["noExample"],
        json!([]),
        "an empty field shows an example: {got}"
    );
    assert_eq!(got["grey"], json!([]), "the example is grey: {got}");
    assert_eq!(got["search"][0], "1px", "the search keeps its box: {got}");
    assert_ne!(
        got["search"][1], "rgba(0, 0, 0, 0)",
        "the search keeps its fill: {got}"
    );
    assert_eq!(
        got["clicked"][0], got["clicked"][1],
        "a click on the value side focuses the field: {got}"
    );
}

#[test]
fn an_interval_number_and_the_hours_are_underline_fields_too() {
    let (_s, server) = started();
    let Some(got) = browser::run(&server, "/settings/checking", &script()) else {
        return;
    };
    let names = got["names"].to_string();
    assert!(
        names.contains("working_hours.from") && names.contains("still_failing"),
        "{got}"
    );
    assert_eq!(got["boxed"], json!([]), "{got}");
    assert_eq!(got["focus"], json!([]), "{got}");
    assert_eq!(got["size"], json!(["14px"]), "{got}");
}
