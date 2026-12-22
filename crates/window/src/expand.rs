use crate::prw::Prw;
use crate::reading::Reading;
use crate::ticketcomments::TicketComments;
use crate::ticketdescription::TicketDescription;
use crate::ticketpictures::TicketPictures;
pub use prw_answers::tickets::{Comment, Comments};
use serde_json::Value;

pub struct ExpandView {
    pub key: String,
    pub comments: TicketComments,
    description: Option<TicketDescription>,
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

    pub fn description(&mut self, doc: &Value) -> (&TicketDescription, &mut TicketPictures) {
        let pictures = &mut self.pictures;
        self.description.take_if(|kept| !kept.is_of(doc));
        let description = self.description.get_or_insert_with(|| {
            pictures.text_changed();
            TicketDescription::of(doc)
        });
        (description, pictures)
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
