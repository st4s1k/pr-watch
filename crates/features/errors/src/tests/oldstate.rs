use super::*;
use std::cell::RefCell;
use std::fs;

struct Asked {
    said: String,
    asks: RefCell<Vec<Vec<String>>>,
}

impl Lister for Asked {
    fn ask(&self, program: &str, args: &[&str]) -> String {
        let mut ask = vec![program.to_string()];
        ask.extend(args.iter().map(ToString::to_string));
        self.asks.borrow_mut().push(ask);
        self.said.clone()
    }
}

struct Home {
    folder: PathBuf,
    state: StateDir,
}

impl Home {
    fn new(name: &str) -> Home {
        let folder =
            std::env::temp_dir().join(format!("prw-oldstate-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for inside in ["Desktop", "Music", "Pictures", ".pr-watch"] {
            fs::create_dir_all(folder.join(inside)).unwrap();
        }
        Home {
            state: StateDir::new(folder.join(".pr-watch")),
            folder: folder.canonicalize().unwrap(),
        }
    }

    fn old(&self) -> PathBuf {
        let old = self
            .folder
            .join("Library/Application Support/PR Watch/state");
        fs::create_dir_all(&old).unwrap();
        old.canonicalize().unwrap()
    }

    fn protected(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.folder.clone()];
        roots.extend(
            ["Desktop", "Music", "Pictures"]
                .iter()
                .map(|inside| self.folder.join(inside)),
        );
        roots
    }
}

#[test]
fn the_old_folder_check_reads_no_other_apps_open_files() {
    let home = Home::new("scan");
    home.old();
    let asked = Asked {
        said: String::new(),
        asks: RefCell::new(Vec::new()),
    };
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        lister: &asked,
    };
    for folder in old.old_folders() {
        old.name(&folder);
    }
    let asks = asked.asks.into_inner();
    assert!(!asks.is_empty(), "the old folder was not looked at");
    for ask in &asks {
        assert_ne!(ask[0], "lsof", "{ask:?} reads every app's open files");
        for root in home.protected() {
            assert!(
                !ask.iter().any(|arg| Path::new(arg) == root),
                "{ask:?} walks {}",
                root.display()
            );
        }
    }
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn a_program_whose_command_names_the_old_folder_still_uses_it() {
    let home = Home::new("named");
    let folder = home.old();
    let asked = Asked {
        said: format!(
            "  41 /Applications/Docker.app/com.docker.backend --mount src={}\n  42 /bin/zsh\n",
            folder.display()
        ),
        asks: RefCell::new(Vec::new()),
    };
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        lister: &asked,
    };
    assert_eq!(
        old.users(&folder.display().to_string()),
        vec![(41, DOCKER.to_string())]
    );
    let _ = fs::remove_dir_all(&home.folder);
}
