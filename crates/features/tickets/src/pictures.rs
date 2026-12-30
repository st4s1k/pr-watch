use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_core::jira::ticket::Attachment;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::TicketKey;

use crate::pictureserror::PicturesError;

pub struct Pictures<'a> {
    pub board: Result<&'a dyn TicketBoard, SignedOut>,
}

impl Pictures<'_> {
    pub fn listed(&self, key: &str) -> Result<Vec<TicketPicture>, PicturesError> {
        let key: TicketKey = key.parse().map_err(|_| PicturesError::NotAKey)?;
        let ticket = self
            .board
            .clone()?
            .read_ticket(&key, TicketScope::Attachments)?;
        Ok(Self::listed_files(ticket.attachments))
    }

    fn listed_files(files: Vec<Attachment>) -> Vec<TicketPicture> {
        let mut pictures: Vec<TicketPicture> = files
            .into_iter()
            .map(|file| TicketPicture {
                id: file.id,
                name: file.filename,
            })
            .collect();
        pictures.sort_by(|left, right| left.name.cmp(&right.name).then(left.id.cmp(&right.id)));
        pictures.dedup();
        pictures
    }

    pub fn bytes(&self, id: &str, size: PictureSize) -> Result<Vec<u8>, PicturesError> {
        if !Attachment::is_safe_id(id) {
            return Err(PicturesError::Refused(format!(
                "invalid attachment id: {id}"
            )));
        }
        let board = self.board.clone()?;
        Ok(match size {
            PictureSize::Thumb => match board.attachment_thumb(
                id,
                PictureSize::THUMB_WIDTH,
                PictureSize::THUMB_HEIGHT,
            ) {
                Ok(bytes) if !bytes.is_empty() => bytes,
                Ok(_) | Err(_) => board.attachment_bytes(id)?,
            },
            PictureSize::Full => board.attachment_bytes(id)?,
        })
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
