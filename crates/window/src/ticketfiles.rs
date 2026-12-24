use prw_answers::ticketpictures::TicketPicture;

#[derive(Clone, Copy, Default)]
enum Age {
    #[default]
    OlderThanText,
    Reads,
    ReadsForOldText,
    Current,
}

pub enum Found<'a> {
    One(&'a TicketPicture),
    Asks,
    Reads,
    Not(&'a str),
}

#[derive(Default)]
pub struct TicketFiles {
    files: Vec<TicketPicture>,
    why_not: String,
    age: Age,
}

impl TicketFiles {
    pub const NOT_FOUND: &str = "Jira has no file with this name on the ticket.";

    pub fn text_changed(&mut self) {
        self.age = match self.age {
            Age::OlderThanText | Age::Current => Age::OlderThanText,
            Age::Reads | Age::ReadsForOldText => Age::ReadsForOldText,
        };
    }

    pub fn find(&mut self, name: &str, id: &str) -> Found<'_> {
        if !id.is_empty() {
            if let Some(one) = self.files.iter().find(|one| one.id == id) {
                return Found::One(one);
            }
        }
        if !name.is_empty() {
            if let Some(one) = self.files.iter().find(|one| one.name == name) {
                return Found::One(one);
            }
        }
        match self.age {
            Age::OlderThanText => {
                self.age = Age::Reads;
                Found::Asks
            }
            Age::Reads | Age::ReadsForOldText => Found::Reads,
            Age::Current => Found::Not(&self.why_not),
        }
    }

    pub fn land(&mut self, answer: Result<Vec<TicketPicture>, String>) {
        self.age = match self.age {
            Age::ReadsForOldText => Age::OlderThanText,
            Age::OlderThanText | Age::Reads | Age::Current => Age::Current,
        };
        self.why_not = match answer {
            Ok(files) => {
                self.files = files;
                Self::NOT_FOUND.into()
            }
            Err(why) => why,
        };
    }
}
