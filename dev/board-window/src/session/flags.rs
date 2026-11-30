#[derive(Default, Clone)]
pub struct Flags {
    pub tag: Option<String>,
    pub pauses: Option<String>,
    pub started: String,
    pub who: Option<String>,
    pub held: Option<String>,
    pub lane: Option<String>,
}
