use super::*;
use prw_core::programs::MockPrograms;
use std::fs;
use std::sync::{Arc, Mutex};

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
            folder: prw_types::hostpath::HostPath::canonical(&folder).unwrap(),
        }
    }

    fn old(&self) -> PathBuf {
        let old = self
            .folder
            .join("Library/Application Support/PR Watch/state");
        fs::create_dir_all(&old).unwrap();
        prw_types::hostpath::HostPath::canonical(&old).unwrap()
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

fn programs_answering(
    ps: impl FnMut(&[String]) -> Result<String, Failed> + Send + 'static,
) -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs.expect_ps().returning(ps);
    programs
}

#[test]
fn the_old_folder_check_reads_no_other_apps_open_files() {
    let home = Home::new("scan");
    home.old();
    let asks: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asks);
    let programs = programs_answering(move |args| {
        seen.lock().unwrap().push(args.to_vec());
        Ok(String::new())
    });
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        programs: &programs,
    };
    for folder in old.old_folders() {
        old.name(&folder);
    }
    let asks = asks.lock().unwrap();
    assert!(!asks.is_empty(), "the old folder was not looked at");
    for ask in asks.iter() {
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
    let said = format!(
        "  41 /Applications/Docker.app/com.docker.backend --mount src={}\n  42 /bin/zsh\n",
        folder.display()
    );
    let programs = programs_answering(move |_| Ok(said.clone()));
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        programs: &programs,
    };
    assert_eq!(
        old.users(&folder.display().to_string()).unwrap(),
        vec![(41, DOCKER.to_string())]
    );
    let _ = fs::remove_dir_all(&home.folder);
}

fn open_lines(home: &Home) -> Vec<Record> {
    let conn = prw_store::store::open(&home.state.db()).unwrap();
    Record::list(&conn, false).unwrap()
}

#[test]
fn a_program_that_quit_leaves_no_warning_that_it_still_uses_the_old_folder() {
    let home = Home::new("quit");
    let folder = home.old();
    let said = format!(
        "  41 /Applications/Docker.app/com.docker.backend --mount src={}\n",
        folder.display()
    );
    let rounds = Arc::new(Mutex::new(0));
    let seen = Arc::clone(&rounds);
    let programs = programs_answering(move |_| {
        let mut round = seen.lock().unwrap();
        *round += 1;
        Ok(if *round == 1 {
            said.clone()
        } else {
            String::new()
        })
    });
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        programs: &programs,
    };

    old.name(&folder);
    old.name(&folder);

    let warnings: Vec<String> = open_lines(&home)
        .into_iter()
        .filter(|record| record.severity == "warning")
        .map(|record| record.message)
        .collect();
    assert!(
        warnings.is_empty(),
        "Docker quit, yet the Errors panel still warns: {warnings:?}"
    );
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn a_folder_whose_users_could_not_be_read_is_not_called_unused() {
    let home = Home::new("psfail");
    let folder = home.old();
    let programs = programs_answering(|_| Err(Failed::TimedOut));
    let old = OldState {
        state_dir: &home.state,
        home: Some(home.folder.clone()),
        programs: &programs,
    };

    old.name(&folder);

    let said: Vec<String> = open_lines(&home)
        .into_iter()
        .map(|record| format!("{} · fix: {:?}", record.message, record.fix_hint))
        .collect();
    assert!(
        !said.iter().any(|line| line.contains("nothing uses it")),
        "ps did not answer, yet the folder is called unused and rm -rf is offered: {said:?}"
    );
    let _ = fs::remove_dir_all(&home.folder);
}
