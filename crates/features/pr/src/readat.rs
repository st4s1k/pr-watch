use prw_types::CommitSha;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadAt<T> {
    pub head: CommitSha,
    pub version: i64,
    pub value: T,
}

impl<T> ReadAt<T> {
    pub fn of(head: Option<CommitSha>, version: i64, value: T) -> Option<Self> {
        head.map(|head| Self {
            head,
            version,
            value,
        })
    }

    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> ReadAt<U> {
        ReadAt {
            head: self.head,
            version: self.version,
            value: change(self.value),
        }
    }

    pub fn matches(&self, current: Option<&CommitSha>) -> bool {
        current == Some(&self.head)
    }

    pub fn head_str(&self) -> &str {
        self.head.as_str()
    }
}
