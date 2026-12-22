use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View};
use super::world::World;
use crate::common::scrolled_click;
use crate::look;
use prw_window::pane::Pane;
use prw_window::settings::Section;

fn settings(name: &'static str, section: Section) -> View {
    View::of(name, Pane::Settings)
        .fills(&[Fill::Full])
        .set_up(move |app| app.open_setting(section))
}

const SIGNED_IN: World = World::of(
    r#"{
        "github": {"hosts": [{"host": "github.com", "signedIn": "me", "answered": true}]},
        "jira": {"site": "https://acme.atlassian.net", "team": "Orders", "email": "me@work.test",
            "tokenSaved": true, "signedIn": true},
        "provider": {"claude": {"signedIn": true}}
    }"#,
    &[],
);
const SIGNED_OUT: World = World::of(
    r#"{
        "github": {"hosts": [{"host": "github.com", "signedIn": "", "answered": true,
            "why": "GitHub said no: the token has expired",
            "tokenPage": "https://github.com/settings/tokens/new"}]},
        "jira": {"site": "", "team": "", "email": "", "tokenSaved": false, "signedIn": false},
        "provider": {"claude": {"signedIn": false, "why": "Not signed in"}}
    }"#,
    &["/github/hosts"],
);

fn accounts(name: &'static str, world: World) -> View {
    settings(name, Section::Accounts)
        .feeding(move |feed, fill| feed.accounts = Some(world.read(fill)))
}

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "settings",
        views: vec![
            settings("general", Section::General),
            accounts("accounts-signed-in", SIGNED_IN)
                .fills(&[Fill::Full, Fill::Long])
                .then(|window| look::access_checked(window.state_mut())),
            accounts("accounts-signed-out", SIGNED_OUT).fills(&[Fill::Full, Fill::Empty]),
            settings("reviews-settings", Section::Reviews),
            settings("my-prs-settings", Section::MyPrs),
            settings("tickets-settings", Section::Tickets),
            settings("shortcuts", Section::Shortcuts),
            settings("undo", Section::General)
                .then(|window| scrolled_click(window, "Undo last save")),
        ],
        known: KNOWN,
    }
}

#[test]
fn full_views_keep_their_texts_apart() {
    group().check(Fill::Full);
}

#[test]
fn empty_views_keep_their_texts_apart() {
    group().check(Fill::Empty);
}

#[test]
fn long_views_keep_their_texts_apart() {
    group().check(Fill::Long);
}
