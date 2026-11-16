// How a doctor session ended (doctor.rs).

/// How a doctor ended: done (its words, the commit to ship first), again (the usage limit or the login stopped it), held
/// (Doctors is paused by you: none started), left (for the maintainer), stopped (Stop)
#[derive(Clone, Debug, PartialEq)]
pub enum Cure {
    Done { words: String, sha: String },
    Again,
    Held,
    Left,
    Stopped,
}
