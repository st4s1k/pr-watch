fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::process::exit(prw_dev::githooks::GitHooks::main(&args[0], &args[1..]));
}
