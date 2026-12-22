use std::collections::{BTreeMap, BTreeSet};

use prw_store::keep;
use prw_store::store::{AsRx, Rx, Tx};
use prw_types::failure::Failure;
use prw_types::TicketKey;
use serde_json::json;

use crate::draftunread::DraftUnread;
use crate::lostpress::LostPress;
use crate::madeinchatunread::MadeInChatUnread;

const NOTE: &str = "lost-press";

pub(crate) struct LostTickets {
    titles_by_project: BTreeMap<String, BTreeSet<String>>,
}

impl LostTickets {
    pub(crate) fn read(rx: &Rx<'_>) -> Result<Self, MadeInChatUnread> {
        let mut lost = Self::noted(rx)?;
        lost.add(&LostPress::of_all_drafts(rx)?);
        Ok(lost)
    }

    pub(crate) fn keep(tx: &Tx<'_>, presses: &[LostPress]) -> Result<(), Failure> {
        if presses.is_empty() {
            return Ok(());
        }
        let mut lost = Self::noted(&tx.as_rx())?;
        lost.add(presses);
        for (project, titles) in &lost.titles_by_project {
            keep::put_note(tx, NOTE, project, &json!(titles).to_string())?;
        }
        Ok(())
    }

    fn noted(rx: &Rx<'_>) -> Result<Self, Failure> {
        let titles_by_project = keep::Keep::on(rx)
            .notes(NOTE)?
            .into_iter()
            .map(|(project, titles)| Ok((project, serde_json::from_str(&titles)?)))
            .collect::<Result<_, _>>()
            .map_err(DraftUnread::LostTitles)?;
        Ok(Self { titles_by_project })
    }

    fn add(&mut self, presses: &[LostPress]) {
        for press in presses {
            self.titles_by_project
                .entry(press.text("project").to_string())
                .or_default()
                .insert(press.text("summary").to_string());
        }
    }

    pub(crate) fn may_have(&self, key: &str, title: &str) -> bool {
        key.parse::<TicketKey>().is_ok_and(|key| {
            self.titles_by_project
                .get(key.project())
                .is_some_and(|titles| titles.contains(title))
        })
    }
}
