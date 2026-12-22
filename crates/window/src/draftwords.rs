use prw_answers::newticket::Draft;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftWords {
    pub under: String,
    pub place: String,
    pub answers: String,
    pub press: String,
    pub needs: String,
    pub updated: String,
    pub removes: Vec<String>,
}

impl DraftWords {
    pub fn of(draft: &Draft) -> Self {
        let needs = if draft.missing.is_empty() {
            String::new()
        } else {
            format!(
                "Jira still needs: {}. Ask for it in the chat.",
                draft.missing.join(", ")
            )
        };
        let answers = if draft.answers.is_empty() {
            String::new()
        } else {
            format!("Answers: {}", draft.answers)
        };
        DraftWords {
            under: draft.in_project(),
            place: draft.where_(),
            answers,
            press: draft.press_word(),
            needs,
            updated: draft
                .change
                .as_ref()
                .map_or_else(String::new, |change| format!("Updated {}", change.clock())),
            removes: draft
                .links
                .iter()
                .map(|link| format!("Remove {link}"))
                .collect(),
        }
    }
}
