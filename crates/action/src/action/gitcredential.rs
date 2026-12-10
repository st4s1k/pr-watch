#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitCredential {
    Get,
    Store,
    Erase,
}

pub fn parse(rest: &[&str]) -> Option<GitCredential> {
    match rest {
        ["get"] => Some(GitCredential::Get),
        ["store"] => Some(GitCredential::Store),
        ["erase"] => Some(GitCredential::Erase),
        _ => None,
    }
}
