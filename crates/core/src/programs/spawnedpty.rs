use std::io::{self, Write};
use std::sync::Arc;

use crate::session::ScreenLines;

pub struct SpawnedPty {
    pub screen: Option<Box<dyn ScreenLines>>,
    pub writer: Option<Box<dyn Write + Send>>,
    pub killer: Arc<dyn Fn() + Send + Sync>,
    try_wait: Box<dyn FnMut() -> io::Result<Option<bool>> + Send>,
    wait: Option<Box<dyn FnOnce() -> io::Result<bool> + Send>>,
    close: Option<Box<dyn FnOnce() + Send>>,
}

impl SpawnedPty {
    pub fn new(
        screen: Box<dyn ScreenLines>,
        writer: Box<dyn Write + Send>,
        killer: Arc<dyn Fn() + Send + Sync>,
        try_wait: Box<dyn FnMut() -> io::Result<Option<bool>> + Send>,
        wait: Box<dyn FnOnce() -> io::Result<bool> + Send>,
        close: Box<dyn FnOnce() + Send>,
    ) -> Self {
        Self {
            screen: Some(screen),
            writer: Some(writer),
            killer,
            try_wait,
            wait: Some(wait),
            close: Some(close),
        }
    }

    pub fn try_wait(&mut self) -> io::Result<Option<bool>> {
        (self.try_wait)()
    }

    pub fn wait(&mut self) -> io::Result<bool> {
        match self.wait.take() {
            Some(wait) => wait(),
            None => Err(io::Error::other("pty already waited")),
        }
    }

    pub fn close(&mut self) {
        if let Some(close) = self.close.take() {
            close();
        }
    }
}
