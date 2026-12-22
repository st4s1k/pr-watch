use crate::prw::Prw;
use crate::reading::Reading;
use crate::ticketcomments::TicketComments;
use crate::ticketdescription::TicketDescription;
use crate::ticketpictures::TicketPictures;
pub use prw_answers::tickets::{Comment, Comments};

pub struct ExpandView {
    pub key: String,
    pub comments: TicketComments,
    pub description: Option<TicketDescription>,
    pub pictures: TicketPictures,
}

impl ExpandView {
    pub fn open(prw: &dyn Prw, key: String) -> ExpandView {
        ExpandView {
            comments: TicketComments::Reading(prw.comments(key.clone())),
            key,
            description: None,
            pictures: TicketPictures::default(),
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.pictures.poll(prw);
        let TicketComments::Reading(receiver) = &self.comments else {
            return;
        };
        if let Some(answer) = Reading::recv(receiver, "Reading the comments") {
            self.comments = TicketComments::of(&self.key, answer);
        }
    }
}
