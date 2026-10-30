// A lane's Later table: the items kept in dev/queue/later/, folded at first, each with the Valuable line that kept it, and
// Queue it on a hovered row.
use crate::cards::{part, Head};
use crate::icons::Icon;
use crate::lane::text_line;
use crate::parts::fact;
use crate::read::{folder, list, text, Lane};
use crate::run::cmd;
use crate::tables::{col, table, Cell, Col, PauseMark, Row, Table};
use crate::theme::Tone;
use crate::Board;
use eframe::egui::Ui;

const LATER: [Col; 3] = [
    col("Queued", Cell::Time),
    col("Title", Cell::Title),
    col("Kept because", Cell::Quiet),
];

/// The lane's later items (dev/queue/later/): folded at first, each with the Valuable line that kept it, and Queue it
/// on a hovered row (the maintainer, 2026-10-27, parked tools/later-card: "yes looks good")
pub fn later(ui: &mut Ui, b: &mut Board, l: &Lane) {
    let items = list(&b.read["later"][l.key]).to_vec();
    if items.is_empty() {
        return;
    }
    let key = format!("{} LATER", l.title);
    if !b.later_seen.contains(&key) {
        b.later_seen.insert(key.clone());
        if !b.touched.contains_key(&key) {
            b.folded.insert(key.clone()); // folded at first
        }
    }
    let rows = items
        .iter()
        .map(|x| Row {
            cells: vec![
                text(x, "day").into(),
                text(x, "title").into(),
                text(x, "valuable").into(),
            ],
            title: text(x, "title").into(),
            building: false,
            vip: false,
            pause: PauseMark::None,
            goes_on: String::new(),
            under: String::new(),
            more: [vec![text(x, "valuable").into()], text_line(x)].concat(),
            md: text(x, "md").into(),
            link: None,
        })
        .collect();
    let head = Head::new(&key, "Later").facts(vec![fact(items.len(), "", Tone::Plain)]);
    part(
        ui,
        b,
        false,
        head,
        |_, _| {},
        |ui, b| {
            let id_of = |title: &str| {
                items.iter().find(|x| text(x, "title") == title).map(|x| text(x, "id").to_string())
            };
            let t = Table {
                key: &key,
                columns: &LATER,
                actions: &[(Icon::Unpark, "Queue it")],
                act: &|_, row| match id_of(&row.title) {
                    Some(id) => cmd(&["queuedir", "queue-it", folder(l.key), &id]),
                    None => vec![],
                },
                menu: &[],
                first: 4,
            };
            table(ui, b, t, rows);
        },
    );
}
