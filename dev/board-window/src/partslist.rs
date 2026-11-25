// The Parts block of an In flight card and of an open Queue row: "Part 4 of 8 · last push 15:48 d4b4406 · 5 pushes today" as a fold title,
// and under it, opened by a press, the item's parts as the board's paged table of 8 rows (a mark and the number, when,
// commit, the part's words). The one drawer of the list; the reads are in reader/partsrow.rs.
use crate::cards::{part, Head};
use crate::controls::web_link;
use crate::links::Links;
use crate::reader::parts::{PartLine, PartMark};
use crate::reader::partsrow::PartsRow;
use crate::tables::{self, col, table, Cell, Row, Table};
use crate::theme::TEXT3;
use crate::Board;
use eframe::egui::{RichText, Ui};

const COLUMNS: [tables::Col; 4] = [
    col("#", Cell::Mark),
    col("When", Cell::Time),
    col("Commit", Cell::Commit),
    col("Part", Cell::Title),
];
const PAGE: usize = 8; // the rows of a page

/// The "When" cell of a line: a done part's time, "in hand since 14:26" for the part in hand, "to come" for the rest
fn when(l: &PartLine, since: &str) -> String {
    match l.mark {
        PartMark::Done => l.when.clone(),
        PartMark::Hand if since.is_empty() => "next".to_string(),
        PartMark::Hand => format!("in hand since {since}"),
        PartMark::ToCome => "to come".to_string(),
    }
}

/// One Parts block: the row's reads and the page of the item's web, drawn as a fold of the list
pub struct PartsList<'a> {
    row: &'a PartsRow,
    web: &'a str,
    in_row: bool, // drawn in an open Queue row: open at first, and a press on a part does not close that row
}

impl PartsList<'_> {
    fn rows(&self) -> Vec<Row> {
        self.row
            .list
            .iter()
            .map(|l| {
                Row {
                    cells: vec![
                        l.n.to_string(),
                        when(l, &self.row.since),
                        l.commit.clone(),
                        l.words.clone(),
                    ],
                    title: format!("part {}", l.n), // one title for each row: a press opens that row only
                    mark: Some(if l.mark == PartMark::Hand && self.row.since.is_empty() {
                        PartMark::ToCome
                    } else {
                        l.mark
                    }), // no build in hand: no spinner
                    url: Links::commit(self.web, &l.commit).unwrap_or_default(),
                    fixed: self.in_row,
                    ..Row::default()
                }
            })
            .collect()
    }

    fn show(&self, ui: &mut Ui, b: &mut Board) {
        let p = self.row;
        // no lane in it: the pinned header never takes it (pin.rs); a Queue row's list is its own, never the card's
        let key = if self.in_row {
            format!("PARTS {} IN ROW", p.id)
        } else {
            format!("PARTS {}", p.id)
        };
        if !self.in_row && b.later_seen.insert(key.clone()) && !b.touched.contains_key(&key) {
            b.folded.insert(key.clone()); // closed at first, but in a Queue row
        }
        let terse = !b.folded.contains(&key) && !p.queued; // open, the list under the title says the rest
        let (head, before, after) = p.words(terse);
        let said = |ui: &mut Ui, words: &str| {
            if !words.is_empty() {
                ui.label(RichText::new(words.trim_start()).color(TEXT3));
            }
        };
        let rest = |ui: &mut Ui| {
            said(ui, &before);
            if let Some((_, sha)) = p.last_push.as_ref().filter(|_| !terse) {
                match Links::commit(self.web, sha) {
                    Some(url) => web_link(ui, sha, &url),
                    None => said(ui, sha),
                }
            }
            said(ui, &after);
        };
        part(
            ui,
            b,
            true,
            Head::new(&key, &head).after(&rest),
            |_, _| {},
            |ui, b| {
                let list = format!("{key} LIST");
                let hand = p
                    .list
                    .iter()
                    .find(|l| l.mark == PartMark::Hand)
                    .map_or(p.part, |l| l.n) as usize;
                let rows = tables::shown(b, &list, PAGE).min(p.list.len()).max(1); // the rows the list shows, its Rows pick or 8
                                                                                   // the page with the part in hand, set again when the part in hand changes
                let seen = format!("{list} HAND");
                if b.pages.insert(seen, hand) != Some(hand) {
                    b.pages
                        .insert(list.clone(), hand.saturating_sub(1) / rows * rows);
                }
                let t = Table {
                    key: &list,
                    columns: &COLUMNS,
                    first: PAGE,
                    actions: &[],
                    menu: &[],
                    act: &tables::nothing,
                };
                table(ui, b, t, self.rows());
                if let Some(why) = &p.unread {
                    crate::lane::Lanes::unread_lines(ui, std::slice::from_ref(why));
                }
            },
        );
    }
}

/// The part in hand, its push line and (folded at first) the list of every part under it
pub fn parts(ui: &mut Ui, b: &mut Board, p: &PartsRow, web: &str) {
    PartsList {
        row: p,
        web,
        in_row: false,
    }
    .show(ui, b);
}

/// The same list in an open Queue row, open at first
pub fn in_row(ui: &mut Ui, b: &mut Board, p: &PartsRow) {
    let web = b.web.clone();
    let ctx = ui.ctx().clone();
    crate::rowmenu::RowMenu::inside(&ctx, || {
        PartsList {
            row: p,
            web: &web,
            in_row: true,
        }
        .show(ui, b)
    }); // its rows are no new row of the table
}
