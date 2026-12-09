use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versioned<T> {
    pub version: i64,
    pub value: T,
}

impl<T> Versioned<T> {
    pub fn new(version: i64, value: T) -> Self {
        Self { version, value }
    }

    pub fn check(&self, current: i64) -> Result<(), StoreError> {
        if self.version == current {
            Ok(())
        } else {
            Err(StoreError::Stale)
        }
    }

    pub fn into_value(self) -> T {
        self.value
    }
}

#[cfg(test)]
#[path = "tests/versioned.rs"]
mod tests;
