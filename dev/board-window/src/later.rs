// A lane's Later table: the items kept in dev/queue/later/, folded at first, each with its Valuable line when opened, and
// Queue it on a hovered row.
use crate::cards::{part, Head};
use crate::icons::Icon;
use crate::lane::Lanes;
use crate::read::{folder, Lane};
use crate::run::cmd;
use crate::tables::{col, table, Cell, Col, Row, Table};
use crate::theme::Tone;
use crate::Board;
use eframe::egui::Ui;

const LATER: [Col; 3] = [
    col("Queued", Cell::Time),
    col("Name", Cell::Name),
    col("Title", Cell::Title),
];

/// A lane's Later table
pub struct LaterPart;

impl LaterPart {
    /// The lane's later items (dev/queue/later/): folded at first, each with the Valuable line that kept it, and Queue it
    /// on a hovered row (the maintainer, 2026-10-27, parked tools/later-card: "yes looks good")
    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let (items, bad) = (&l.later.rows, &l.later.bad);
        if items.is_empty() && bad.is_empty() {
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
                cells: vec![x.day.clone(), x.id.clone(), x.title.clone()],
                title: x.title.clone(),
                name: x.id.clone(),
                more: [vec![x.valuable.clone()], Lanes::text_line(&x.md)].concat(),
                md: x.md.clone(),
                link: None,
                ..Row::default()
            })
            .collect();
        let head =
            Head::new(&key, "Later").facts(Lanes::count_facts(items.len(), bad.len(), Tone::Plain));
        part(
            ui,
            b,
            false,
            head,
            |_, _| {},
            |ui, b| {
                let id_of = |title: &str| {
                    items
                        .iter()
                        .find(|x| x.title == title)
                        .map(|x| x.id.clone())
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
                if !items.is_empty() {
                    table(ui, b, t, rows);
                }
                Lanes::unread_lines(ui, bad);
            },
        );
    }
}
