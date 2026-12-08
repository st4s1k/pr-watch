#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub subtitle: String,
    pub message: String,
    pub url: String,
    pub group: String,
    pub card: String,
}
