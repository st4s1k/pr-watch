//! Removes what dead test processes left in the temp folder, and says how many folders went. nextest runs it before
//! the first test, and the dev runner at the end of each run (`run-queue.sh test-sweep <folder>`).
use std::env;
use testkit::{processes, sweep};

fn main() {
    let swept = sweep(&env::temp_dir(), processes);
    println!("swept {} leftover folders", swept.len());
}
