use prw_dev::dockpath::DockPath;

const USAGE: &str = "usage: prw-dev run <command> | tray | progress | settle | worker | topics  (the commands: prw-dev run help)";

fn refuse_other(word: Option<&String>) {
    if let Some(word) = word.filter(|w| prw_dev::cmds::own_folder(w).is_none()) {
        eprintln!("{word} is not this program's tools folder");
        std::process::exit(2);
    }
}

fn main() {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let nvm_bin = std::env::var("NVM_BIN").ok();
    std::env::set_var("PATH", DockPath::fixed(&path, &home, nvm_bin.as_deref()));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = args.first().map(String::as_str);
    let code = match word {
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            0
        }
        Some("progress") => {
            refuse_other(
                args.get(1)
                    .filter(|w| !matches!(w.as_str(), "--help" | "-h")),
            );
            prw_dev::progress::Progress::main(&args[1..])
        }
        Some("settle") => {
            refuse_other(args.get(2));
            prw_dev::settle::main(&args[1..])
        }
        Some("worker") => {
            refuse_other(args.get(2));
            prw_dev::workertab::main(&args[1..])
        }
        Some("run") => prw_dev::cmds::main(&args[1..]),
        Some("tray") => prw_dev::tray::main(&args[1..]),
        Some("topics") => {
            refuse_other(args.get(2));
            prw_dev::topics::main(&args[1..])
        }
        Some(other) => {
            eprintln!("unknown command {other}");
            eprintln!("{USAGE}");
            2
        }
        None => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}
