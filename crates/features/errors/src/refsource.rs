use std::fmt;

pub struct ReferenceSource<'a> {
    pub name: &'a str,
}

impl<'a> ReferenceSource<'a> {
    const PREFIX: &'static str = "reference repos:";

    pub fn of(source: &'a str) -> Option<Self> {
        source
            .strip_prefix(Self::PREFIX)
            .map(|name| ReferenceSource { name })
    }
}

impl fmt::Display for ReferenceSource<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", Self::PREFIX, self.name)
    }
}

#[cfg(test)]
#[path = "tests/refsource.rs"]
mod tests;
