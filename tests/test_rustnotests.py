"""A Rust crate with no `#[test]` builds no test program, and a crate with tests keeps its program. macOS checks each
new program at its first start, about 6 min each on 2026-11-04 (about 30 programs held the cargo lock for 15 min), so a
crate whose lib or bins hold no test sets `test = false` (and the lib `doctest = false`); a crate that has a `#[test]`
must not turn tests off, or its tests silently stop running. Decision: "Test programs start without macOS's first-start
check"."""
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUST = os.path.join(REPO, "rust")
HAS_TEST = re.compile(r"#\[(tokio::)?test\b")


def crates():
    for root, dirs, files in os.walk(RUST):
        dirs[:] = [d for d in dirs if d != "target"]
        if "Cargo.toml" in files and root != RUST:
            yield root


def has_test(crate):
    for root, _, files in os.walk(crate):
        for name in files:
            if name.endswith(".rs"):
                with open(os.path.join(root, name), encoding="utf-8") as f:
                    if HAS_TEST.search(f.read()):
                        return True
    return False


def targets(crate):
    """Each [lib] and [[bin]] table of the crate's Cargo.toml as (header, body)."""
    with open(os.path.join(crate, "Cargo.toml"), encoding="utf-8") as f:
        parts = re.split(r"^(?=\[)", f.read(), flags=re.M)
    return [(p.splitlines()[0].strip(), p) for p in parts if re.match(r"\[(lib|\[bin)\]", p)]


def off(body, key):
    return re.search(rf"^{key}\s*=\s*false\s*$", body, re.M) is not None


class RustNoTests(unittest.TestCase):
    def test_a_crate_without_tests_turns_its_test_program_off(self):
        for crate in crates():
            if has_test(crate):
                continue
            name = os.path.relpath(crate, RUST)
            tables = targets(crate)
            if os.path.isfile(os.path.join(crate, "src", "lib.rs")):
                self.assertIn("[lib]", [h for h, _ in tables], f"{name} has a lib and no [lib] table")
            for header, body in tables:
                with self.subTest(crate=name, target=header):
                    self.assertTrue(off(body, "test"), f"{name} {header}: set `test = false`, it has no #[test]")
                    if header == "[lib]":
                        self.assertTrue(off(body, "doctest"), f"{name}: set `doctest = false`")

    def test_a_crate_with_tests_keeps_them_on(self):
        for crate in crates():
            if not has_test(crate):
                continue
            name = os.path.relpath(crate, RUST)
            for header, body in targets(crate):
                with self.subTest(crate=name, target=header):
                    self.assertFalse(off(body, "test"), f"{name} {header}: has #[test] but `test = false`")


if __name__ == "__main__":
    unittest.main()
