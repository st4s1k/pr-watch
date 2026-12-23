use prw_answers::mineparts::{FoldOwner, FoldRow, ReviewSettled, SettledSection};
use prw_answers::myprs::RowMark;

use crate::mineitems::{Item, MineItems};
use crate::mineopens::settled_body;
use crate::owncard::OwnCard;

const KINDS: [(&str, &str, &str); 3] = [
    ("finding", "Finding", "Findings"),
    ("comment", "Comment", "Comments"),
    (
        "change",
        "Change handed to the session",
        "Changes handed to the session",
    ),
];

pub(crate) struct SettledFold;

impl SettledFold {
    pub(crate) fn of(pr: &OwnCard, now: i64) -> Option<ReviewSettled> {
        let items = MineItems::of(pr).settled();
        if items.is_empty() {
            return None;
        }
        let row = |item: &Item| FoldRow {
            id: item.id.clone(),
            kind: item.kind.clone(),
            mark: RowMark::Ok,
            severity: None,
            title: item.title.clone(),
            who: item.who.clone(),
            words: item.words.clone(),
            call: item.call,
            body: true,
            part: format!("settled {}", item.id),
            owner: FoldOwner::default(),
            opens: settled_body(pr, now, &item.kind, &item.id),
        };
        let sections: Vec<SettledSection> = KINDS
            .iter()
            .filter_map(|(kind, one, many)| {
                let of_kind: Vec<&Item> = items.iter().filter(|item| item.kind == *kind).collect();
                let heading = if of_kind.len() == 1 { *one } else { *many };
                let rows: Vec<FoldRow> = of_kind.into_iter().map(row).collect();
                (!rows.is_empty()).then(|| SettledSection {
                    heading: heading.into(),
                    rows,
                })
            })
            .collect();
        Some(ReviewSettled {
            summary: "Settled".into(),
            count: items.len(),
            sections,
        })
    }
}
