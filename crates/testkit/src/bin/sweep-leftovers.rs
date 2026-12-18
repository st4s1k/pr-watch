use std::env;
use testkit::{processes, sweep, RunHome};

fn main() {
    let mut swept = sweep(&env::temp_dir(), processes);
    swept.extend(sweep(&RunHome::root(), processes));
    println!("swept {} leftover folders", swept.len());
}
