#[derive(Clone, Default)]
pub struct Edit {
    pub title: Option<String>,
    pub body_file: Option<String>,
    pub base: Option<String>,
}
