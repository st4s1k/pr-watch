use prw_types::PrNumber;
use sha2::{Digest, Sha256};

const HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadSign {
    pub id: String,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub comments_total: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommentSign {
    pub id: String,
    pub is_minimized: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReviewSign {
    pub id: String,
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContextSign {
    pub kind: String,
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrSign {
    pub number: PrNumber,
    pub updated_at: String,
    pub head_ref_oid: String,
    pub base_ref_name: String,
    pub base_ref_oid: String,
    pub is_draft: bool,
    pub closed: bool,
    pub merged: bool,
    pub mergeable: String,
    pub merge_state_status: String,
    pub review_decision: String,
    pub review_requests_total: u64,
    pub timeline_total: u64,
    pub threads_total: u64,
    pub threads: Vec<ThreadSign>,
    pub comments_total: u64,
    pub comments: Vec<CommentSign>,
    pub reviews_total: u64,
    pub reviews: Vec<ReviewSign>,
    pub commit_oid: String,
    pub rollup_state: String,
    pub contexts_total: u64,
    pub contexts: Vec<ContextSign>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainRunsSign {
    pub oid: String,
    pub rollup_state: String,
    pub contexts_total: u64,
    pub contexts: Vec<ContextSign>,
}

struct HashWriter(Sha256);

impl HashWriter {
    fn new() -> Self {
        Self(Sha256::new())
    }

    fn str(&mut self, value: &str) {
        self.u64(u64::try_from(value.len()).unwrap_or(u64::MAX));
        self.0.update(value.as_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.0.update(value.to_le_bytes());
    }

    fn bool(&mut self, value: bool) {
        self.0.update([u8::from(value)]);
    }

    fn contexts(&mut self, contexts: &[ContextSign]) {
        let mut sorted = contexts.to_vec();
        sorted.sort();
        self.u64(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for ctx in sorted {
            self.str(&ctx.kind);
            self.str(&ctx.name);
            self.str(&ctx.status);
            self.str(&ctx.conclusion);
            self.str(&ctx.state);
        }
    }

    fn hex(self) -> String {
        let digest = self.0.finalize();
        let mut out = String::with_capacity(digest.len() * 2);
        for byte in digest {
            out.push(HEX[usize::from(byte >> 4)]);
            out.push(HEX[usize::from(byte & 0x0f)]);
        }
        out
    }

    fn threads(&mut self, threads: &[ThreadSign]) {
        let mut sorted = threads.to_vec();
        sorted.sort();
        self.u64(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for thread in sorted {
            self.str(&thread.id);
            self.bool(thread.is_resolved);
            self.bool(thread.is_outdated);
            self.u64(thread.comments_total);
        }
    }

    fn comments(&mut self, comments: &[CommentSign]) {
        let mut sorted = comments.to_vec();
        sorted.sort();
        self.u64(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for comment in sorted {
            self.str(&comment.id);
            self.bool(comment.is_minimized);
        }
    }

    fn reviews(&mut self, reviews: &[ReviewSign]) {
        let mut sorted = reviews.to_vec();
        sorted.sort();
        self.u64(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for review in sorted {
            self.str(&review.id);
            self.str(&review.state);
        }
    }
}

impl PrSign {
    pub fn fingerprint(&self) -> String {
        let mut h = HashWriter::new();
        h.u64(self.number.get());
        h.str(&self.updated_at);
        h.str(&self.head_ref_oid);
        h.str(&self.base_ref_name);
        h.str(&self.base_ref_oid);
        h.bool(self.is_draft);
        h.bool(self.closed);
        h.bool(self.merged);
        h.str(&self.review_decision);
        h.u64(self.review_requests_total);
        h.u64(self.timeline_total);
        h.u64(self.threads_total);
        h.threads(&self.threads);
        h.u64(self.comments_total);
        h.comments(&self.comments);
        h.u64(self.reviews_total);
        h.reviews(&self.reviews);
        h.str(&self.commit_oid);
        h.str(&self.rollup_state);
        h.u64(self.contexts_total);
        h.contexts(&self.contexts);
        h.hex()
    }

    pub fn ran(&self) -> Vec<String> {
        self.contexts
            .iter()
            .map(|ctx| ctx.name.trim())
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }
}

impl MainRunsSign {
    pub fn fingerprint(&self) -> String {
        let mut h = HashWriter::new();
        h.str(&self.oid);
        h.str(&self.rollup_state);
        h.u64(self.contexts_total);
        h.contexts(&self.contexts);
        h.hex()
    }
}
