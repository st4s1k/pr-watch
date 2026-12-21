use crate::prw::Prw;
use crate::reading::Reading;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub struct FileOpens {
    waiting: Vec<Receiver<Result<String, String>>>,
    note: String,
}

impl FileOpens {
    pub fn open(&mut self, prw: &dyn Prw, path: PathBuf) {
        self.waiting.push(prw.open_path(path));
    }

    pub fn poll(&mut self) -> bool {
        let mut answered = false;
        let note = &mut self.note;
        self.waiting.retain(|receiver| {
            match Reading::<Result<String, String>>::recv_raw(receiver) {
                Some(outcome) => {
                    *note = match outcome {
                        Some(Ok(_)) => String::new(),
                        Some(Err(why)) => why,
                        None => "prw did not answer".into(),
                    };
                    answered = true;
                    false
                }
                None => true,
            }
        });
        answered
    }

    pub fn note(&self) -> &str {
        &self.note
    }
}
