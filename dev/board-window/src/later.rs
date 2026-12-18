use crate::cards::{part, Head};
use crate::lane::Lanes;
use crate::run::cmd;
use crate::snapshot::{Lane, Snapshot};
use crate::tables::{col, table, Cell, Col, Row, Table};
use crate::Board;
use eframe::egui::Ui;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;

const LATER: [Col; 3] = [
    col("Queued", Cell::Time),
    col("Name", Cell::Name),
    col("Title", Cell::Title),
];

pub struct LaterPart;

impl LaterPart {
    pub fn show(ui: &mut Ui, b: &mut Board, l: &Lane) {
        let (items, bad) = (&l.later.rows, &l.later.bad);
        if items.is_empty() && bad.is_empty() {
            return;
        }
        let key = format!("{} LATER", l.title);
        if !b.later_seen.contains(&key) {
            b.later_seen.insert(key.clone());
            if !b.touched.contains_key(&key) {
                b.folded.insert(key.clone());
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
            &head,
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
                        Some(id) => cmd(&["queuedir", "queue-it", Snapshot::folder(l.key), &id]),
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
