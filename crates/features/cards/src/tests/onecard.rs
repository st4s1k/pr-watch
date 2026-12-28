use std::collections::BTreeMap;

use prw_pr::missing::Missing;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::store;

use crate::ask_notes::AskNotes;
use crate::card::Card;
use crate::items::Items;
use crate::merge_notes::MergeNotes;
use crate::push_notes::PushNotes;
use crate::review_notes::ReviewNotes;

const KEY: &str = "orders#167";

pub(crate) fn card(state: Pr, why: &str, pic: Picture) -> Card {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    Card {
        key: KEY.into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
        state,
        word: String::new(),
        owner: "app".into(),
        since: 0,
        read_at: 0,
        parked: false,
        why: why.into(),
        items: Items::of(&conn, KEY, &[]).unwrap(),
        ended: false,
        auto_fix: true,
        gate: None,
        review: ReviewNotes::default(),
        push: PushNotes::of(&conn, KEY).unwrap(),
        merge: MergeNotes::of(&conn, KEY, &pic, &prw_pr::pictureshelf::PictureShelf::new())
            .unwrap(),
        asking: AskNotes::of(&conn, KEY).unwrap(),
        questions: Vec::new(),
        said: BTreeMap::new(),
        author_name: String::new(),
        level: "",
        level_why: String::new(),
        auto_review: prw_settings::prauto::PrAuto::default(),
        fix_starts: None,
        fix_fault: None,
        ended_fixes: Vec::new(),
        stopped_left: None,
        hand: None,
        missing: Missing::of(&pic),
        pic,
    }
}
