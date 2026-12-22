use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View};
use super::world::{World, ROWS};
use crate::devpanes;
use crate::docs::developer::{devboard, DEVBOARD};
use crate::long::Long;
use prw_dev::loops::digs::Dig;
use prw_dev::topics::Topic;
use prw_dev::Board;
use prw_window::pane::Pane;
use serde_json::Value;

const BOARD: World = World::of(DEVBOARD, &["/queues/queue/rows", "/done/queue/Ok"]);

const KNOWN: &[Known] = &[];

fn dev(name: &'static str, pane: Pane) -> View {
    View::of(name, pane)
        .board(|fill| devboard(BOARD.filled(fill)))
        .set_up(|app| app.close_pane(Pane::Detail))
}

fn populated(fill: Fill) -> Board {
    let mut read: Value = serde_json::from_str(DEVBOARD).expect("the dev board's world");
    read["errors"] = devpanes::errors_read();
    let read = World::of(read.to_string().leak(), &["/errors/Ok/rows"]);
    let mut board = devboard(read.filled(fill));
    let populated = devpanes::populated_board("views-dev-board");
    board.topics = populated.topics;
    board.digs = populated.digs;
    match fill {
        Fill::Full => {}
        Fill::Empty => {
            board.topics = Some(Vec::new());
            board.digs = Some(Vec::new());
        }
        Fill::Long => {
            board.topics = board.topics.as_deref().map(many_topics);
            board.digs = board.digs.as_deref().map(many_digs);
        }
    }
    board
}

fn many_topics(topics: &[Topic]) -> Vec<Topic> {
    let numbered = topics.iter().cycle().take(ROWS).enumerate();
    numbered
        .map(|(at, topic)| Topic {
            stem: format!("{}-{at}", topic.stem),
            name: Long::title(&topic.name),
            line: Long::title(&topic.line),
            ..topic.clone()
        })
        .collect()
}

fn many_digs(digs: &[Dig]) -> Vec<Dig> {
    let numbered = digs.iter().cycle().take(ROWS).enumerate();
    numbered
        .map(|(at, dig)| Dig {
            topic: format!("{}-{at}", dig.topic),
            brief: Long::title(&dig.brief),
            ..dig.clone()
        })
        .collect()
}

fn ui_kit(name: &'static str, part: &'static str) -> View {
    dev(name, Pane::UiKit)
        .fills(&[Fill::Full])
        .set_up(move |app| app.state.ui_kit.select(part))
}

pub fn group() -> Group {
    Group {
        name: "dev",
        views: vec![
            dev("lanes", Pane::Lanes),
            dev("build-usage", Pane::BuildUsage),
            dev("build-activity", Pane::BuildActivity),
            dev("build-alerts", Pane::BuildAlerts).board(populated),
            dev("topics", Pane::Topics).board(populated),
            dev("build-settings", Pane::BuildSettings),
            ui_kit("ui-kit-button", "plain-button"),
            ui_kit("ui-kit-table", "table-parts"),
            ui_kit("ui-kit-dropdown", "dropdown"),
            ui_kit("ui-kit-step-bar", "step-bar"),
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
