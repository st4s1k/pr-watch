use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNT: AtomicUsize = AtomicUsize::new(0);

pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new() -> Temp {
        let name = format!(
            "ticketboard-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temp folder");
        Temp(path)
    }

    pub fn put(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, text).expect("a file");
    }

    #[allow(dead_code)]
    pub fn text(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.0.join(name)).ok()
    }

    pub fn repo(&self, name: &str, branch: &str) -> PathBuf {
        let repo = self.0.join(name);
        fs::create_dir_all(&repo).expect("a repo folder");
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let steps: [&[&str]; 3] = [
            &["init", "-q"],
            &["checkout", "-q", "-b", branch],
            &["commit", "-q", "--allow-empty", "-m", "start"],
        ];
        for step in steps {
            let done = Command::new("git")
                .args(who)
                .args(step)
                .current_dir(&repo)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .status();
            assert!(done.expect("git runs").success(), "git {step:?}");
        }
        repo
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
