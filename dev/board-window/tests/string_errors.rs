//! The devboard's functions that return `Result<_, String>` hold a ratchet per part of `src` (DECISIONS "Errors are
//! typed inside a crate and carried with context at the edge"): `string_errors.json` holds the counts, which only go
//! down. A part is the first folder under `src`; a file right in `src` is part `src`.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use syn::visit::Visit;

const BASELINE: &str = include_str!("string_errors.json");

/// The `.rs` files under `dir`, tests left out.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("src is readable").flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() && name != "tests" {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") && name != "tests.rs" {
            found.push(path);
        }
    }
    found
}

/// The places (`file name`) of one file whose return type is `Result<_, String>`.
struct StringErrors {
    file: String,
    found: Vec<String>,
}

fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .meta
                .require_list()
                .is_ok_and(|list| list.tokens.to_string().contains("test"))
    })
}

fn returns_string_error(ret: &syn::ReturnType) -> bool {
    let syn::ReturnType::Type(_, ty) = ret else {
        return false;
    };
    let syn::Type::Path(path) = &**ty else {
        return false;
    };
    let Some(last) = path.path.segments.last() else {
        return false;
    };
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return false;
    };
    let types: Vec<&syn::Type> = args
        .args
        .iter()
        .filter_map(|arg| match arg {
            syn::GenericArgument::Type(ty) => Some(ty),
            _ => None,
        })
        .collect();
    last.ident == "Result"
        && types.len() == 2
        && matches!(types[1], syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident("String"))
}

impl<'ast> Visit<'ast> for StringErrors {
    fn visit_signature(&mut self, sig: &'ast syn::Signature) {
        if returns_string_error(&sig.output) {
            self.found.push(format!("{} {}", self.file, sig.ident));
        }
        syn::visit::visit_signature(self, sig);
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !is_test_only(&item.attrs) {
            syn::visit::visit_item_mod(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !is_test_only(&item.attrs) {
            syn::visit::visit_item_fn(self, item);
        }
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if !is_test_only(&item.attrs) {
            syn::visit::visit_item_impl(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if !is_test_only(&item.attrs) {
            syn::visit::visit_impl_item_fn(self, item);
        }
    }
}

fn count(file: &str, text: &str) -> Vec<String> {
    let parsed = syn::parse_file(text).unwrap_or_else(|why| panic!("{file} does not parse: {why}"));
    let mut scan = StringErrors {
        file: file.to_string(),
        found: Vec::new(),
    };
    scan.visit_file(&parsed);
    scan.found
}

#[test]
fn a_planted_string_error_is_counted() {
    let text = r#"
fn e() -> Result<(), String> {}
fn f(
    x: u8,
) -> Result<Vec<u8>, String> {}
fn g() -> Result<(), Vec<String>> {}
fn h() -> io::Result<String> {}
impl Thing { fn m(&self) -> Result<u8, String> {} }
#[cfg(test)]
mod t { fn x() -> Result<(), String> {} }
"#;
    assert_eq!(count("x.rs", text), vec!["x.rs e", "x.rs f", "x.rs m"]);
}

#[test]
fn each_part_holds_its_baseline() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in sources(&src) {
        let relative = path.strip_prefix(&src).unwrap();
        let part = match relative.components().count() {
            1 => "src".to_string(),
            _ => relative
                .components()
                .next()
                .unwrap()
                .as_os_str()
                .to_string_lossy()
                .into_owned(),
        };
        let file = relative.to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        found.entry(part).or_default().extend(count(&file, &text));
    }
    let baseline: BTreeMap<String, usize> = serde_json::from_str(BASELINE).unwrap();
    let mut lines = Vec::new();
    for (part, places) in &found {
        let was = baseline.get(part).copied().unwrap_or(0);
        if places.len() > was {
            let first: Vec<&str> = places.iter().take(3).map(String::as_str).collect();
            lines.push(format!(
                "`{part}` has {} `string_errors`, baseline {was}: {}",
                places.len(),
                first.join(", ")
            ));
        } else if places.len() < was {
            lines.push(format!(
                "lower `{part}` to {} in string_errors.json in this change",
                places.len()
            ));
        }
    }
    let now: BTreeMap<&String, usize> = found.iter().map(|(p, v)| (p, v.len())).collect();
    assert!(
        lines.is_empty(),
        "{}\nThe baseline now:\n{}",
        lines.join("\n"),
        serde_json::to_string_pretty(&now).unwrap()
    );
}
