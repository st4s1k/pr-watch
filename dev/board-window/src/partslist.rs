use crate::cards::{part, Head};
use crate::controls::web_link;
use crate::links::Links;
use crate::reader::parts::{PartLine, PartMark};
use crate::reader::partsrow::PartsRow;
use crate::tables::{self, col, table, Cell, Row, Table};
use crate::Board;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;

const COLUMNS: [tables::Col; 5] = [
    col("#", Cell::Mark),
    col("When", Cell::Time),
    col("Commit", Cell::Commit),
    col("Size", Cell::Size),
    col("Part", Cell::Title),
];
const PAGE: usize = 8;

fn when(l: &PartLine, since: &str, next: Option<u32>) -> String {
    match l.mark {
        PartMark::Done => l.when.clone(),
        PartMark::Check => "in its check".to_string(),
        PartMark::Hand if since.is_empty() => "next".to_string(),
        PartMark::Hand => format!("in hand since {since}"),
        PartMark::ToCome if since.is_empty() && next == Some(l.n) => "next".to_string(),
        PartMark::ToCome => "to come".to_string(),
    }
}

fn said_ended(ui: &mut Ui, p: &PartsRow) {
    let t = theme::tokens(ui.ctx());
    for line in &p.ended {
        ui.label(RichText::new(line).color(t.faint));
    }
}

pub struct PartsList<'a> {
    row: &'a PartsRow,
    web: &'a str,
    in_row: bool,
}

impl PartsList<'_> {
    fn rows(&self) -> Vec<Row> {
        let next = self
            .row
            .since
            .is_empty()
            .then(|| {
                self.row
                    .list
                    .iter()
                    .find(|l| matches!(l.mark, PartMark::Hand | PartMark::ToCome))
                    .map(|l| l.n)
            })
            .flatten();
        self.row
            .list
            .iter()
            .map(|l| Row {
                cells: vec![
                    l.n.to_string(),
                    when(l, &self.row.since, next),
                    l.commit.clone(),
                    l.size.clone(),
                    l.words.clone(),
                ],
                title: format!("part {}", l.n),
                mark: Some(if l.mark == PartMark::Hand && self.row.since.is_empty() {
                    PartMark::ToCome
                } else {
                    l.mark
                }),
                url: Links::commit(self.web, &l.commit).unwrap_or_default(),
                flags: crate::tables::RowFlags {
                    fixed: self.in_row,
                    release: false,
                },
                ..Row::default()
            })
            .collect()
    }

    fn show(&self, ui: &mut Ui, b: &mut Board) {
        let p = self.row;
        let key = if self.in_row {
            format!("PARTS {} IN ROW", p.id)
        } else {
            format!("PARTS {}", p.id)
        };
        if !self.in_row && b.later_seen.insert(key.clone()) && !b.touched.contains_key(&key) {
            b.folded.insert(key.clone());
        }
        let t = theme::tokens(ui.ctx());
        let terse = !b.folded.contains(&key) && !p.queued;
        let (head, before, after) = p.words(terse);
        let said = |ui: &mut Ui, words: &str| {
            if !words.is_empty() {
                ui.label(RichText::new(words.trim_start()).color(t.faint));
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
            &Head::new(&key, &head).after(&rest),
            |_, _| {},
            |ui, b| {
                let list = format!("{key} LIST");
                let hand = p
                    .list
                    .iter()
                    .find(|l| matches!(l.mark, PartMark::Hand | PartMark::Check))
                    .map_or(p.part, |l| l.n) as usize;
                let rows = tables::shown(b, &list, PAGE).min(p.list.len()).max(1);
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
                said_ended(ui, p);
                if let Some(why) = &p.unread {
                    crate::lane::Lanes::unread_lines(ui, std::slice::from_ref(why));
                }
            },
        );
    }
}

pub fn parts(ui: &mut Ui, b: &mut Board, p: &PartsRow, web: &str) {
    PartsList {
        row: p,
        web,
        in_row: false,
    }
    .show(ui, b);
}

pub fn in_row(ui: &mut Ui, b: &mut Board, p: &PartsRow) {
    let web = b.web.clone();
    let ctx = ui.ctx().clone();
    crate::rowmenu::RowMenu::inside(&ctx, || {
        PartsList {
            row: p,
            web: &web,
            in_row: true,
        }
        .show(ui, b);
    });
}
