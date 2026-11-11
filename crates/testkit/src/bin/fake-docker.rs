//! The fake docker. `context inspect` (any call but the next) answers with the text of `FAKE_DOCKER_HOST`, as the
//! current context's endpoint. `image prune -f` works on the images file `FAKE_DOCKER_IMAGES`, a line each:
//! `<id> <name or <none>> <used|free>`; it removes the unnamed free ones and says so as Docker does, with the GB
//! freed taken as 1.5 each. `FAKE_DOCKER_FAIL=1` makes it fail, `FAKE_DOCKER_LOG` collects each call's words and the
//! `DOCKER_HOST` it got.
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(log) = std::env::var("FAKE_DOCKER_LOG") {
        let host = std::env::var("DOCKER_HOST").unwrap_or_default();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .expect("the call log opens");
        writeln!(file, "{} host={host}", args.join(" ")).expect("the call log is written");
    }
    if args.first().map(String::as_str) == Some("image") {
        prune();
        return;
    }
    println!("{}", std::env::var("FAKE_DOCKER_HOST").unwrap_or_default());
}

fn prune() {
    if std::env::var_os("FAKE_DOCKER_FAIL").is_some() {
        eprintln!("Cannot connect to the Docker daemon");
        std::process::exit(1);
    }
    let Some(file) = std::env::var_os("FAKE_DOCKER_IMAGES") else {
        return;
    };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let (mut kept, mut gone) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [id, "<none>", "free"] => gone.push(id),
            _ => kept.push(line),
        }
    }
    std::fs::write(&file, kept.join("\n")).expect("the images are kept");
    if gone.is_empty() {
        println!("Total reclaimed space: 0B");
        return;
    }
    println!("Deleted Images:");
    for id in &gone {
        println!("deleted: sha256:{id}");
    }
    println!("\nTotal reclaimed space: {:.1}GB", gone.len() as f64 * 1.5);
}
