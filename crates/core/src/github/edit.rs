#[derive(Default)]
pub struct Edit<'a> {
    pub title: Option<&'a str>,
    pub body_file: Option<&'a str>,
    pub base: Option<&'a str>,
}
