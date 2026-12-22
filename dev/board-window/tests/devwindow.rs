use prw_dev::ship::packages::DEV_FILTER;
use std::collections::BTreeSet;
use std::path::Path;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, Item, ItemMod, Lit, Meta, Token};

const DEVELOPER: &str = "developer";

fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("test"))
}

fn needs_dev(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("cfg"))
        .any(|attr| holds_only_with_dev(&attr.parse_args().expect("a condition in cfg")))
}

fn holds_only_with_dev(condition: &Meta) -> bool {
    match condition {
        Meta::NameValue(one) => {
            one.path.is_ident("feature") && text(&one.value) == Some("dev".into())
        }
        Meta::List(list) => {
            let parts = list
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .expect("the parts of a condition in cfg");
            if list.path.is_ident("all") {
                parts.iter().any(holds_only_with_dev)
            } else {
                list.path.is_ident("any") && parts.iter().all(holds_only_with_dev)
            }
        }
        Meta::Path(_) => false,
    }
}

fn text(value: &Expr) -> Option<String> {
    match value {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}

fn parsed(file: &Path) -> Vec<Item> {
    let shown = file.display();
    let text = std::fs::read_to_string(file).unwrap_or_else(|why| panic!("{shown}: {why}"));
    syn::parse_file(&text)
        .unwrap_or_else(|why| panic!("{shown}: {why}"))
        .items
}

fn items_of(module: &ItemMod, folder: &Path) -> Vec<Item> {
    if let Some((_, items)) = &module.content {
        return items.clone();
    }
    let named = module.attrs.iter().find_map(|attr| match &attr.meta {
        Meta::NameValue(path) if path.path.is_ident("path") => text(&path.value),
        _ => None,
    });
    let file = folder.join(named.unwrap_or_else(|| format!("{}.rs", module.ident)));
    if file.is_file() {
        parsed(&file)
    } else {
        parsed(&folder.join(module.ident.to_string()).join("mod.rs"))
    }
}

fn dev_only_tests(items: &[Item], within: &str, dev_only: bool, folder: &Path) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Fn(test) if is_test(&test.attrs) && (dev_only || needs_dev(&test.attrs)) => {
                vec![format!("{within}{}", test.sig.ident)]
            }
            Item::Mod(module) => {
                let name = module.ident.to_string();
                dev_only_tests(
                    &items_of(module, folder),
                    &format!("{within}{name}::"),
                    dev_only || needs_dev(&module.attrs),
                    &folder.join(&name),
                )
            }
            _ => vec![],
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
struct DevTests {
    modules: BTreeSet<String>,
    strays: Vec<String>,
}

impl DevTests {
    fn of(items: &[Item], folder: &Path) -> Self {
        let gated: BTreeSet<String> = items
            .iter()
            .filter_map(|item| match item {
                Item::Mod(module) if needs_dev(&module.attrs) => Some(module.ident.to_string()),
                _ => None,
            })
            .collect();
        let mut found = Self {
            modules: BTreeSet::new(),
            strays: vec![],
        };
        for test in dev_only_tests(items, "", false, folder) {
            let mut path: Vec<&str> = test.split("::").collect();
            path.pop();
            match path.first() {
                Some(first) if gated.contains(*first) => {
                    found.modules.insert((*first).to_string());
                }
                _ if path.contains(&DEVELOPER) => {}
                _ => found.strays.push(test),
            }
        }
        found
    }

    fn of_the_window() -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/window/tests");
        Self::of(&parsed(&folder.join("all.rs")), &folder)
    }
}

fn names_in_the_window_part_of_the_filter() -> BTreeSet<String> {
    let (_, window) = DEV_FILTER.split_once("package(=prw-window) & ").unwrap();
    let (window, _) = window.split_once(" | not (").unwrap();
    window
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
        .map(|name| name.trim_matches(':'))
        .filter(|name| !name.is_empty() && *name != "test")
        .map(String::from)
        .collect()
}

#[test]
fn a_dev_only_test_is_found_wherever_it_stands() {
    let items = syn::parse_file(
        r#"
#[cfg(feature = "dev")] mod whole { #[test] fn a() {} mod deeper { #[test] fn b() {} } }
#[cfg(feature = "dev")] mod helpers { fn no_test() {} }
mod both {
    #[test] fn plain() {}
    #[cfg(not(feature = "dev"))] #[test] fn without() {}
    #[cfg(any(feature = "dev", unix))] #[test] fn sometimes() {}
    #[cfg(feature = "dev")] #[test] fn alone() {}
    #[test] #[cfg(all(feature = "plus", feature = "dev"))] fn with_plus() {}
    #[cfg(feature = "dev")] mod other { #[test] fn inside() {} }
    #[cfg(feature = "dev")] mod developer { #[test] fn kept() {} }
}
"#,
    )
    .unwrap()
    .items;
    assert_eq!(
        DevTests::of(&items, Path::new("")),
        DevTests {
            modules: BTreeSet::from(["whole".to_string()]),
            strays: vec![
                "both::alone".to_string(),
                "both::with_plus".to_string(),
                "both::other::inside".to_string(),
            ],
        }
    );
}

#[test]
fn every_dev_only_window_test_stands_where_the_filter_takes_it() {
    let strays = DevTests::of_the_window().strays;
    assert!(
        strays.is_empty(),
        "no landing runs these tests: move each into a `#[cfg(feature = \"dev\")] mod {DEVELOPER}` of its file: {strays:#?}"
    );
}

#[test]
fn the_filter_names_the_dev_only_window_modules_and_nothing_else() {
    let mut wanted = DevTests::of_the_window().modules;
    wanted.insert(DEVELOPER.to_string());
    let named = names_in_the_window_part_of_the_filter();
    let missing: Vec<&String> = wanted.difference(&named).collect();
    let extra: Vec<&String> = named.difference(&wanted).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "DEV_FILTER misses the dev-only modules {missing:#?} and names what is none of them {extra:#?}"
    );
}
