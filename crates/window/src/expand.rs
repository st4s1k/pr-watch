use crate::prw::Prw;
use crate::reading::Reading as PollReading;
use crate::ticketparts::TicketParts;
use crate::ticketpictures::TicketPictures;
pub use prw_answers::tickets::{Comment, Comments};
use std::sync::mpsc::Receiver;

type Reading = Receiver<Result<Comments, String>>;

pub struct ExpandView {
    pub key: String,
    pub comments: Option<Result<Comments, String>>,
    reading: Option<Reading>,
    pub parts: TicketParts,
    pub pictures: TicketPictures,
}

impl ExpandView {
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        let reading = Some(prw.comments(key.clone()));
        ExpandView {
            key,
            comments: None,
            reading,
            parts: TicketParts::default(),
            pictures: TicketPictures::default(),
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.pictures.poll(prw);
        let Some(receiver) = &self.reading else {
            return;
        };
        let Some(result) = PollReading::recv(receiver, "Reading the comments") else {
            return;
        };
        self.reading = None;
        self.comments = Some(result);
    }
}
