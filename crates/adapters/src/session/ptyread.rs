use std::io::{self, Read};
use std::sync::mpsc::SyncSender;

use super::cursorreply::CursorReply;

pub(crate) struct PtyRead {
    inner: Box<dyn Read + Send>,
    reply: CursorReply,
    writer: SyncSender<Vec<u8>>,
}

impl PtyRead {
    pub(crate) fn new(inner: Box<dyn Read + Send>, writer: SyncSender<Vec<u8>>) -> Self {
        Self {
            inner,
            reply: CursorReply::new(),
            writer,
        }
    }
}

impl Read for PtyRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        if cfg!(windows) && n > 0 {
            for _ in 0..self.reply.feed(&buf[..n]) {
                if let Err(why) = self.writer.try_send(super::cursorreply::ANSWER.to_vec()) {
                    tracing::debug!(%why, "could not send cursor reply");
                }
            }
        }
        Ok(n)
    }
}
