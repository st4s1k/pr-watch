use prw_answers::myprs::{Band, Card, Count};
use serde_json::Value;

use crate::minebehind::BehindBody;
use crate::mineentry::list;
use crate::minerow::Row;
use crate::minestate::Kind;
use crate::pageheader::PageHeader;

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static BAND_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub struct MineBand;

impl MineBand {
    #[cfg(any(test, feature = "mocks"))]
    pub fn band_calls() -> usize {
        BAND_CALLS.get()
    }

    pub fn band(header: &PageHeader, cards: &Value, now: i64) -> Band {
        Self::band_of(&Self::rows(cards), header, now, false)
    }

    fn rows(cards: &Value) -> Vec<Row<'_>> {
        let mut rows: Vec<Row> = list(&cards["myPrs"]).iter().map(Row::of).collect();
        rows.sort_by(Row::order);
        rows
    }

    fn band_of(rows: &[Row], header: &PageHeader, now: i64, with_extras: bool) -> Band {
        #[cfg(any(test, feature = "mocks"))]
        BAND_CALLS.set(BAND_CALLS.get() + 1);
        let cards: Vec<Card> = rows
            .iter()
            .map(|row| row.card(header, now, with_extras))
            .collect();
        Band {
            count: rows.len(),
            counts: Self::counts(rows),
            cards,
            groups: Vec::new(),
            rebase_all: Vec::new(),
        }
    }

    pub fn keys(cards: &Value) -> Vec<String> {
        list(&cards["myPrs"])
            .iter()
            .map(|pr| Row::of(pr).key())
            .collect()
    }

    pub fn window(header: &PageHeader, cards: &Value, now: i64) -> Band {
        let rows = Self::rows(cards);
        let mut band = Self::band_of(&rows, header, now, true);
        let prs: Vec<&Value> = list(&cards["myPrs"]).iter().collect();
        let behind = BehindBody::all_behind(&prs, header);
        if behind.len() > 1 {
            band.rebase_all = behind;
        }
        band
    }

    fn counts(rows: &[Row]) -> Vec<Count> {
        let said = |count: usize, word: &str, strong: bool| Count {
            count,
            word: word.into(),
            strong,
        };
        let needing = rows
            .iter()
            .filter(|row| row.needs() && row.kind() != "stopped")
            .count();
        let stopped = rows.iter().filter(|row| row.kind() == "stopped").count();
        let mut calm: Vec<(&str, usize)> = Vec::new();
        for kind in Kind::ALL {
            let Some(word) = kind.count_word() else {
                continue;
            };
            let here = rows
                .iter()
                .filter(|row| !row.needs() && Kind::named(row.kind()) == Some(kind))
                .count();
            match calm.iter_mut().find(|(known, _)| *known == word) {
                Some((_, count)) => *count += here,
                None => calm.push((word, here)),
            }
        }
        let need_word = if needing == 1 {
            "needs you"
        } else {
            "need you"
        };
        let all = std::iter::once(said(needing, need_word, true))
            .chain(std::iter::once(said(stopped, "stopped", false)))
            .chain(
                calm.into_iter()
                    .map(|(word, count)| said(count, word, false)),
            );
        all.filter(|part| part.count != 0).collect()
    }
}

#[cfg(test)]
#[path = "tests/mineband.rs"]
mod tests;
