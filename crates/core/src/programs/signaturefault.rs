#[derive(Debug)]
pub enum SignatureFault {
    Unverified(Option<String>),
    NotRun(String),
}
