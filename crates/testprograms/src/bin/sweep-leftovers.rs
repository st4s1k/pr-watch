use std::env;
use testprograms::{sweep, RunHome, Running};

fn main() {
    let mut swept = sweep(&env::temp_dir(), Running::read);
    swept.extend(sweep(&RunHome::root(), Running::read));
    println!("swept {} leftover folders", swept.len());
}
