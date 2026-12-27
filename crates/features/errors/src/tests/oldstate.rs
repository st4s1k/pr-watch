use super::*;
use prw_core::programs::MockPrograms;
use serde_json::json;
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
            folder: HostPath::canonical(&folder).unwrap(),
        }
    }

    fn old(&self) -> PathBuf {
        self.made("Library/Application Support/PR Watch/state")
    }

    fn made(&self, inside: &str) -> PathBuf {
        let folder = self.folder.join(inside);
        fs::create_dir_all(&folder).unwrap();
        HostPath::canonical(&folder).unwrap()
    }

    fn old_folders_with(&self, setting: &str, value: &str) -> Vec<PathBuf> {
        fs::write(self.state.config(), json!({ setting: value }).to_string()).unwrap();
        let programs = programs_answering(|_| Ok(String::new()));
        OldState {
            state_dir: &self.state,
            home: Some(self.folder.clone()),
            programs: &programs,
            system: System::Mac,
        }
        .old_folders()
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
        system: System::Mac,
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
        system: System::Mac,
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
        system: System::Mac,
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
        system: System::Mac,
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

#[test]
fn the_old_folder_in_a_tickets_folder_written_with_a_tilde_is_found() {
    let home = Home::new("tilde-tickets");
    let old = home.made("tickets/.pr-watch");
    assert_eq!(home.old_folders_with("tickets_dir", "~/tickets"), vec![old]);
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn an_old_state_folder_written_with_a_tilde_is_found() {
    let home = Home::new("tilde-state");
    let old = home.made("old-state");
    assert_eq!(home.old_folders_with("state_dir", "~/old-state"), vec![old]);
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn the_old_folder_in_a_tickets_folder_written_as_a_whole_path_is_found() {
    let home = Home::new("whole-tickets");
    let old = home.made("tickets/.pr-watch");
    assert_eq!(
        home.old_folders_with("tickets_dir", home.folder.join("tickets").to_str().unwrap()),
        vec![old]
    );
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn an_empty_tickets_folder_names_no_old_folder() {
    let home = Home::new("no-tickets");
    home.made("run-from/.pr-watch");
    std::env::set_current_dir(home.folder.join("run-from")).unwrap();
    assert_eq!(
        home.old_folders_with("tickets_dir", ""),
        Vec::<PathBuf>::new()
    );
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn the_current_state_folder_is_not_an_old_one_when_the_tickets_folder_is_home() {
    let home = Home::new("home-tickets");
    assert_eq!(
        home.old_folders_with("tickets_dir", "~"),
        Vec::<PathBuf>::new()
    );
    let _ = fs::remove_dir_all(&home.folder);
}

#[test]
fn non_macos_skips_bsd_ps_and_emits_os_neutral_fix_hint() {
    for system in [System::Linux, System::Windows] {
        let home = Home::new(&format!("non-mac-{system:?}"));
        let folder = home.old();
        let programs = programs_answering(|_| panic!("ps must not run on non-macOS"));
        let old = OldState {
            state_dir: &home.state,
            home: Some(home.folder.clone()),
            programs: &programs,
            system,
        };

        assert!(old.name(&folder), "{system:?} must succeed without ps");

        let records = open_lines(&home);
        assert_eq!(records.len(), 1, "{system:?}: {records:?}");
        assert_eq!(
            records[0].fix_hint.as_deref(),
            Some(format!("Delete the folder {}.", folder.display()).as_str())
        );
        let _ = fs::remove_dir_all(&home.folder);
    }
}
