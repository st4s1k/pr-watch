use std::io;

pub trait ScreenLines: Send {
    fn next_lines(&mut self) -> io::Result<Option<Vec<String>>>;
}
