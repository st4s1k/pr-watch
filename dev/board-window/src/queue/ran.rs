// What one git call gave (`Branch::run` makes it).

/// What a git call gave
pub struct Ran {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn ok(&self) -> bool {
        self.status == 0
    }

    pub(super) fn failed(why: String) -> Ran {
        Ran {
            status: 1,
            stdout: String::new(),
            stderr: why,
        }
    }
}
