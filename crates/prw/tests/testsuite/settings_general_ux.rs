//! Settings › General after its ux-check (2026-11-11): on a phone each field's name stands above its control
//! (`dashboard/ui/settingsframe/settingsframe.css`), a look PR Watch did not keep says so under its row and the form's
//! check leaves that line alone, and the Reduce animations box says when nothing is kept, so the page can follow macOS.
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

/// settingsframe.css: under 700 px a field is one column, and its help line stays in it. A help line left in column 2
/// made a second column that took the whole width, and the name's box had none.
#[test]
fn on_a_phone_each_field_name_stands_above_its_control() {
    let (_s, server) = started();
    let script = r#"
  document.querySelectorAll('details').forEach(d => { d.open = true; });
  const box = el => el.getBoundingClientRect();
  return [...document.querySelectorAll('main .field:not(.swf)')].map(field => {
    const top = box(field.querySelector('.top')), controls = box(field.querySelector('.controls'));
    return { id: field.id, above: top.bottom <= controls.top + 0.5, wide: top.width >= box(field).width / 2 };
  });"#;
    let Some(got) = browser::run_at(&server, "/settings/general", 520, script) else {
        return;
    };
    let fields = got.as_array().unwrap();
    assert_eq!(fields.len(), 4, "{got}");
    for field in fields {
        assert_eq!(field["above"], true, "the name is above: {field}");
        assert_eq!(field["wide"], true, "the name has room: {field}");
    }
}

#[test]
fn a_theme_pick_that_is_not_kept_says_so_and_a_kept_one_clears_it() {
    let (_s, server) = started();
    let script = r#"
  const says = () => document.querySelector('#e-ui_theme').textContent;
  window.fetch = () => Promise.reject(new Error('no answer'));
  document.querySelector('.tt-tile input[value=cosmic]').click();
  await sleep(50);
  const lost = says();
  window.fetch = async () => ({ok: true});
  document.querySelector('.tt-tile input[value=github]').click();
  await sleep(50);
  return [lost, says()];"#;
    let Some(got) = browser::run(&server, "/settings/general", script) else {
        return;
    };
    assert_eq!(
        got,
        json!(["Not kept. PR Watch did not answer, so pick it again.", ""]),
        "{got}"
    );
}

#[test]
fn the_reduce_animations_box_says_when_nothing_is_kept() {
    let (_s, server) = started();
    let motion_box = |html: &str| {
        let at = html.find("data-look=\"motion\"").expect("the motion box");
        let end = at + html[at..].find('>').unwrap();
        html[at..end].to_string()
    };
    let unset = motion_box(&server.page("/settings/general").body);
    assert!(unset.contains("data-unset"), "{unset}");

    let kept = server.api("POST", "/api/ui", &json!({"motion": "full"}));
    assert_eq!(kept.json()["ok"], true, "{}", kept.body);
    let set = motion_box(&server.page("/settings/general").body);
    assert!(!set.contains("data-unset"), "{set}");
}

#[test]
fn a_reduce_animations_pick_that_is_not_kept_says_so_under_its_row() {
    let (_s, server) = started();
    let script = r#"
  const box = el => el.getBoundingClientRect();
  const motion = document.querySelector('input[data-look="motion"]'), line = document.querySelector('#e-ui_motion');
  window.fetch = () => Promise.reject(new Error('no answer'));
  motion.click();
  await sleep(50);
  const name = box(document.querySelector('#reduce-animations .name'));
  return { says: line.textContent, beside: name.top < box(motion).bottom && name.left > box(motion).right,
    under: box(line).top >= Math.max(name.bottom, box(motion).bottom) - 0.5 };"#;
    let Some(got) = browser::run(&server, "/settings/general", script) else {
        return;
    };
    assert_eq!(
        got,
        json!({"says": "Not kept. PR Watch did not answer, so pick it again.", "beside": true, "under": true}),
        "{got}"
    );
}

/// The form's check answers every change on the page, a look's pick too, with each field's red line. A look's line
/// is the page's own (`look.js`): the check must not send it, or its empty line would wipe "Not kept".
#[test]
fn the_forms_check_leaves_a_looks_red_line_alone() {
    let (_s, server) = started();
    let reply = server.form("/settings/general/check", &[("title", "Team PR watch")]);
    assert!(reply.body.contains("id=\"e-title\""), "{}", reply.body);
    for line in ["id=\"e-ui_theme\"", "id=\"e-ui_motion\""] {
        assert!(!reply.body.contains(line), "{line}: {}", reply.body);
    }
}
