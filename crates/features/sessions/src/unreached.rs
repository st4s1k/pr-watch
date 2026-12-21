use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreached {
    pub session: String,
    pub first: i64,
    pub last: i64,
}

impl Unreached {
    pub fn read(text: &str) -> Option<Unreached> {
        let mut parts = text.splitn(3, ':');
        let first = parts.next()?.parse().ok()?;
        let last = parts.next()?.parse().ok()?;
        let session = parts.next()?.to_string();
        Some(Unreached {
            session,
            first,
            last,
        })
    }
}

impl fmt::Display for Unreached {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}:{}:{}", self.first, self.last, self.session)
    }
}
