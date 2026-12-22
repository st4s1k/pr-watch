use num_traits::ToPrimitive;
use std::path::Path;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(log) = std::env::var("FAKE_DOCKER_LOG") {
        let host = std::env::var("DOCKER_HOST").unwrap_or_default();
        let call = format!("{} host={host}", args.join(" "));
        testprograms::LineLog::at(log)
            .append(call)
            .unwrap_or_else(|why| panic!("the call log is written: {why}"));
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
    if let Some(hold) = std::env::var_os("FAKE_DOCKER_HOLD") {
        let hold = Path::new(&hold);
        while !hold.exists() {
            if !hold.parent().is_some_and(Path::is_dir) {
                eprintln!("the held prune's folder is gone");
                std::process::exit(1);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let Some(file) = std::env::var_os("FAKE_DOCKER_IMAGES") else {
        return;
    };
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|why| panic!("the images are read: {}: {why}", Path::new(&file).display()));
    let (mut kept, mut gone) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [id, "<none>", "free"] => gone.push(id),
            _ => kept.push(line),
        }
    }
    std::fs::write(&file, kept.join("\n"))
        .unwrap_or_else(|why| panic!("the images are kept: {why}"));
    if gone.is_empty() {
        println!("Total reclaimed space: 0B");
        return;
    }
    println!("Deleted Images:");
    for id in &gone {
        println!("deleted: sha256:{id}");
    }
    println!(
        "\nTotal reclaimed space: {:.1}GB",
        gone.len().to_f64().unwrap_or_default() * 1.5
    );
}
