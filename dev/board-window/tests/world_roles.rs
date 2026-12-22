use std::path::{Path, PathBuf};
use syn::visit::Visit;

const ALLOWLIST: &[(&str, &str)] = &[];

fn rust_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
        let child = entry.path();
        let name = entry.file_name();
        if child.is_dir() && name != "tests" {
            found.extend(rust_files(&child));
        } else if child.extension().is_some_and(|ext| ext == "rs") && name != "tests.rs" {
            found.push(child);
        }
    }
    found
}

struct TraitCounts {
    module: String,
    file: String,
    found: Vec<(String, String, usize)>,
}

impl<'ast> Visit<'ast> for TraitCounts {
    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            let methods = item
                .items
                .iter()
                .filter(|entry| matches!(entry, syn::TraitItem::Fn(_)))
                .count();
            self.found.push((
                self.module.clone(),
                format!("{}:{}", self.file, item.ident),
                methods,
            ));
        }
        syn::visit::visit_item_trait(self, item);
    }
}

#[test]
fn fat_worlds_stay_at_most_fifteen_methods() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let scopes = [
        ("watchdog", src.join("watchdog")),
        ("toolsland", src.join("toolsland")),
        ("loops", src.join("loops/build.rs")),
        ("loops", src.join("loops/build")),
        ("session", src.join("session")),
        ("ship", src.join("ship")),
    ];
    let mut violations = Vec::new();
    for (module, path) in scopes {
        for file in rust_files(&path) {
            let text = std::fs::read_to_string(&file).expect("source file is readable");
            let parsed = syn::parse_file(&text).expect("source file parses");
            let rel = file
                .strip_prefix(&src)
                .expect("under src")
                .to_string_lossy()
                .into_owned();
            let mut scan = TraitCounts {
                module: module.to_string(),
                file: rel,
                found: Vec::new(),
            };
            scan.visit_file(&parsed);
            for (scope, label, methods) in scan.found {
                let trait_name = label.rsplit(':').next().unwrap_or("");
                let allowed = ALLOWLIST
                    .iter()
                    .any(|(m, t)| *m == scope && *t == trait_name);
                if methods > 15 && !allowed {
                    violations.push(format!("{label} has {methods} methods (limit 15)"));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "traits over 15 methods:\n{}",
        violations.join("\n")
    );
}

#[test]
fn clock_only_fake_drives_wait() {
    use crate::watchkit::{with_cell, world};
    use prw_dev::watchdog::clock::Clock;
    use prw_dev::watchdog::watch::{Watch, LOOK};
    use std::cell::Cell;

    struct FakeClock {
        now: i64,
        slept: Cell<u64>,
    }

    impl Clock for FakeClock {
        fn seconds(&self) -> i64 {
            self.now
        }
        fn sleep(&self, seconds: u64) {
            self.slept.set(self.slept.get() + seconds);
        }
        fn nap(&self, _seconds: u64) {}
    }

    let clock = FakeClock {
        now: 1_800_000_000,
        slept: Cell::new(0),
    };
    let mut made = world();
    made.stop_at = 1;
    made.looks = 1;
    with_cell(&mut made, |roles| {
        Watch::new(&clock, roles, roles, roles, roles, roles).run();
    });
    assert_eq!(clock.slept.get(), LOOK);
}
