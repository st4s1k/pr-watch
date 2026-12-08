use crate::reach::Reach;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    pub reach: Reach,
}
