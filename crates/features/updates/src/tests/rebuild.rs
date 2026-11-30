use super::*;
use std::cell::RefCell;
use std::fs;

#[derive(Default)]
struct Built {
    apps: RefCell<Vec<PathBuf>>,
    fails: bool,
}

impl Builder for Built {
    fn build(&self, _checkout: &Path, app: &Path) -> Result<(), Error> {
        self.apps.borrow_mut().push(app.into());
        if self.fails {
            return Err(Error::Build("cargo failed".into()));
        }
        Ok(())
    }
}

fn state(name: &str) -> StateDir {
    let state = StateDir::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target")
            .join(format!("rebuild-{name}-{}", std::process::id())),
    );
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    state
}

fn matched(state: &StateDir, built_for: Option<&str>, builder: &Built) -> bool {
    Rebuild::new(state).matched(
        Path::new("/checkout"),
        Path::new("/PR Watch.app"),
        built_for,
        "v1.1.0",
        builder,
    )
}

#[test]
fn a_program_of_another_release_than_the_checkout_is_rebuilt() {
    let state = state("stale");
    let builder = Built::default();
    let current = matched(&state, Some("v1.1.0"), &builder);
    let older = matched(&state, Some("v1.0.0"), &builder);
    let _ = fs::remove_dir_all(&state);
    assert!(!current);
    assert!(older);
    assert_eq!(*builder.apps.borrow(), [PathBuf::from("/PR Watch.app")]);
}

#[test]
fn a_failed_rebuild_restarts_nothing_and_is_not_tried_again_at_once() {
    let state = state("failed");
    let builder = Built {
        fails: true,
        ..Built::default()
    };
    let first = matched(&state, None, &builder);
    let second = matched(&state, None, &builder);
    let _ = fs::remove_dir_all(&state);
    assert!(!first && !second);
    assert_eq!(builder.apps.borrow().len(), 1);
}
