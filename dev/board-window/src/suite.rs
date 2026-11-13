// The tests job's suite log under its card: read by the window itself on a thread of its own (the item "The devboard reads
// the tests job itself in Rust", part 9; it ran `progress --suite` through node before), and the header's count of what the
// window could not read, with the log's reason when it cannot be shown.
use crate::reader::suitelog;
use crate::{read, Board, Error};

impl Board {
    /// Reads the suite log of the release `tag` on a thread of its own (a log is up to 4000 lines); its answer is opened under the
    /// tests card at the next frame. It runs no command
    pub fn read_suite(&mut self, tag: &str) {
        let Some(tools) = self.tools.clone() else {
            self.suite = Some(Err(Error::Unread("the tools folder is not known".into())));
            return;
        };
        let (tag, send, again) = (tag.to_string(), self.logs.0.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(suitelog::read(&tools, &tag));
            if let Some(ctx) = again.lock().unwrap().as_ref() {
                ctx.request_repaint();
            }
        });
    }

    /// What the reader could not read, one line each: the read's, and the reason the open suite log cannot be shown
    pub fn unread(&self) -> Vec<String> {
        let mut lines = read::unread(&self.read);
        lines.extend(self.suite.as_ref().and_then(|s| s.as_ref().err()).map(|why| format!("Suite log: {why}")));
        lines
    }
}
