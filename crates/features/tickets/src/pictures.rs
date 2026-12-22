use std::collections::BTreeMap;

use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_core::jira::ticket::Attachment;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::TicketKey;

use crate::pictureserror::PicturesError;

pub struct Pictures<'a> {
    pub board: Option<&'a dyn TicketBoard>,
}

impl Pictures<'_> {
    fn board(&self) -> Result<&dyn TicketBoard, PicturesError> {
        self.board.ok_or(PicturesError::NoLogin)
    }

    pub fn listed(&self, key: &str) -> Result<Vec<TicketPicture>, PicturesError> {
        let key: TicketKey = key.parse().map_err(|_| PicturesError::NotAKey)?;
        let ticket = self.board()?.read_ticket(&key, TicketScope::Attachments)?;
        Ok(Self::singles(ticket.attachments))
    }

    fn singles(files: Vec<Attachment>) -> Vec<TicketPicture> {
        let mut named: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for file in files {
            named.entry(file.filename).or_default().push(file.id);
        }
        named
            .into_iter()
            .filter_map(|(name, ids)| {
                let [id] = <[String; 1]>::try_from(ids).ok()?;
                Some(TicketPicture { id, name })
            })
            .collect()
    }

    pub fn bytes(&self, id: &str, size: PictureSize) -> Result<Vec<u8>, PicturesError> {
        let board = self.board()?;
        Ok(match size {
            PictureSize::Thumb => {
                board.attachment_thumb(id, PictureSize::THUMB_WIDTH, PictureSize::THUMB_HEIGHT)?
            }
            PictureSize::Full => board.attachment_bytes(id)?,
        })
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
