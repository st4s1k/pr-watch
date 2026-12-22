use prw_dev::loops::pack::PlanPack;
use std::collections::HashMap;

fn lines(n: usize) -> String {
    (1..=n)
        .map(|i| format!("line-{i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn pack_slices_ranges_dedups_and_rejects_traversal() {
    let mut files = HashMap::new();
    files.insert("src/a.rs", "one\ntwo\nthree\nfour\nfive\n");
    files.insert("src/b.rs", "alpha\nbeta\ngamma\n");
    let plan = "\
## Files read
- `src/a.rs:2-4`
- `src/a.rs:2-4`
- `../secret.rs:1-2`
- `/etc/passwd:1-2`
- `src/missing.rs:1-3`
- `src/b.rs:1-2`
";
    let mut reads = vec![];
    let packed = PlanPack::pack(plan, &mut |rel| {
        reads.push(rel.to_string());
        files.get(rel).copied().unwrap_or("").to_string()
    });
    assert_eq!(reads, ["src/a.rs", "src/missing.rs", "src/b.rs"]);
    assert!(packed.contains("### src/a.rs:2-4"), "{packed}");
    assert!(packed.contains("2: two\n3: three\n4: four"), "{packed}");
    assert!(
        !packed.contains("1: one") && !packed.contains("5: five"),
        "{packed}"
    );
    assert!(
        packed.contains("### src/b.rs:1-2\n1: alpha\n2: beta"),
        "{packed}"
    );
    assert!(
        !packed.contains("secret") && !packed.contains("passwd"),
        "{packed}"
    );
}

#[test]
fn pack_caps_per_slice_and_total_lines() {
    let big = lines(200);
    let plan = "`a.rs:1-200` `b.rs:1-200` `c.rs:1-200` `d.rs:1-200`";
    let packed = PlanPack::pack(plan, &mut |_| big.clone());
    assert!(packed.contains("120: line-120"), "{packed}");
    assert!(!packed.contains("121: line-121"), "{packed}");
    assert!(packed.contains("... (truncated)"), "{packed}");
    let body_lines = packed.lines().filter(|l| l.contains(": line-")).count();
    assert_eq!(body_lines, 400, "{packed}");
}

#[test]
fn pack_is_empty_when_no_range_is_readable() {
    let packed = PlanPack::pack("no ranges here `missing.rs:1-5`", &mut |_| String::new());
    assert_eq!(packed, "");
}

#[test]
fn pack_strips_trailing_colon_and_backticks() {
    let mut files = HashMap::new();
    files.insert("src/a.rs", "one\ntwo\nthree\nfour\n");
    files.insert("src/b.rs", "alpha\nbeta\ngamma\n");
    let plan = "- `src/a.rs:2-4`: note about a\n- src/b.rs:1-2: note about b\n";
    let packed = PlanPack::pack(plan, &mut |rel| {
        files.get(rel).copied().unwrap_or("").to_string()
    });
    assert!(
        packed.contains("### src/a.rs:2-4\n2: two\n3: three\n4: four"),
        "{packed}"
    );
    assert!(
        packed.contains("### src/b.rs:1-2\n1: alpha\n2: beta"),
        "{packed}"
    );
}
