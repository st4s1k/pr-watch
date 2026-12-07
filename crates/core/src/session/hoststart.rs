pub struct HostStart<'a> {
    pub id: Option<&'a str>,
    pub job: &'a str,
    pub ticket: &'a str,
    pub pr: &'a str,
    pub command: &'a [String],
}
