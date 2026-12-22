use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::World;
use crate::common::fixed::WORLD;
use crate::common::windowed::first_card;
use eframe::egui::Role;
use egui_kittest::kittest::Queryable;
use prw_window::pane::Pane;
use prw_window::search::{Scope, Search};

const PRS: World = World::of(WORLD, &["/band/cards"]);
const REPOS: World = World::of(WORLD, &["/watched"]);
const LONG_QUERY: &str = "retry the upload of every order whose refund cleared after the nightly run of the payment check and whose session is gone";

fn menu(name: &'static str, open: fn(&mut Window)) -> View {
    View::of(name, Pane::List).fills(&[Fill::Full]).then(open)
}

fn search(name: &'static str, query: &'static str) -> View {
    View::of(name, Pane::List)
        .prs(PRS)
        .fills(&[Fill::Full])
        .set_up(move |app| {
            let mut search = Search::new(Scope::All);
            search.query = query.into();
            app.state.search = Some(search);
        })
}

fn labelled_rails(name: &'static str, on: bool) -> View {
    View::of(name, Pane::List)
        .fills(&[Fill::Full])
        .set_up(move |app| {
            app.frame.left_labels = on;
            app.frame.right_labels = on;
        })
}

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "frame",
        views: vec![
            View::of("window", Pane::List)
                .prs(PRS)
                .set_up(|app| app.state.selected = first_card()),
            menu("check-menu", |window| {
                window
                    .get_by_role_and_label(Role::ComboBox, "Every")
                    .click();
            }),
            menu("check-steps", |window| {
                window.get_by_label_contains(" ago").click();
            }),
            menu("theme-menu", |window| {
                window.get_by_role_and_label(Role::Button, "Theme").click();
            }),
            menu("load-panel", |window| window.get_by_label("Load").click()).at_least(700),
            search("search", "a").fills(&[Fill::Full, Fill::Long]),
            search("search-none", "zebra"),
            search("search-long-query", LONG_QUERY),
            View::of("sidebar", Pane::Sidebar).prs(REPOS),
            labelled_rails("rails-labelled", true),
            labelled_rails("rails-bare", false),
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
