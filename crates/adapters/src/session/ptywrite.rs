use std::io::{self, Write};
use std::sync::mpsc::SyncSender;

pub(crate) struct PtyWrite {
    tx: SyncSender<Vec<u8>>,
}

impl PtyWrite {
    pub(crate) fn new(tx: SyncSender<Vec<u8>>) -> Self {
        Self { tx }
    }
}

impl Write for PtyWrite {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.tx
            .send(buf.to_vec())
            .map(|()| buf.len())
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "pty writer closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
