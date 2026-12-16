use std::any::Any;
use std::sync::mpsc::{channel, Sender};

type Old = Box<dyn Any + Send>;

pub struct Discard(Sender<Old>);

impl Default for Discard {
    fn default() -> Self {
        let (send, old) = channel::<Old>();
        std::thread::spawn(move || old.into_iter().for_each(drop));
        Discard(send)
    }
}

impl Discard {
    pub fn later(&self, old: impl Any + Send) {
        let _ = self.0.send(Box::new(old));
    }
}
