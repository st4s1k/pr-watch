use std::env;
use testkit::{processes, sweep};

fn main() {
    let swept = sweep(&env::temp_dir(), processes);
    println!("swept {} leftover folders", swept.len());
}
