pub struct Note<'a> {
    pub id: &'a str,
    pub by: &'a str,
    pub body: &'a str,
    pub hidden: bool,
}
