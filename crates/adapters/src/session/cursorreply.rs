pub(crate) const QUERY: &[u8] = b"\x1b[6n";
pub(crate) const ANSWER: &[u8] = b"\x1b[1;1R";

pub(crate) struct CursorReply {
    tail: [u8; 3],
    len: usize,
}

impl CursorReply {
    pub(crate) fn new() -> Self {
        Self {
            tail: [0; 3],
            len: 0,
        }
    }

    pub(crate) fn feed(&mut self, chunk: &[u8]) -> usize {
        if chunk.is_empty() {
            return 0;
        }
        let mut buf = Vec::with_capacity(self.len + chunk.len());
        buf.extend_from_slice(&self.tail[..self.len]);
        buf.extend_from_slice(chunk);
        let mut count = 0;
        let mut pos = 0;
        while let Some(offset) = buf[pos..].windows(QUERY.len()).position(|w| w == QUERY) {
            count += 1;
            pos += offset + QUERY.len();
        }
        let keep_from = buf.len().saturating_sub(3).max(pos);
        let keep = &buf[keep_from..];
        self.len = keep.len();
        self.tail[..self.len].copy_from_slice(keep);
        count
    }
}

#[cfg(test)]
#[path = "tests/cursorreply.rs"]
mod tests;
