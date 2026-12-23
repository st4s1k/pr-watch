use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;

use super::*;

const TODAY: &str = "2026-12-09";

fn events(state_dir: &StateDir) -> Vec<String> {
    let log = LogFile {
        state_dir,
        name: "events",
    };
    log.all(7, clock::parse(TODAY).unwrap())
}

fn state(test: &str) -> StateDir {
    let state = StateDir::new(prw_types::fresh_dir(&format!("prw-lines-{test}")));
    fs::create_dir_all(state.archive()).unwrap();
    state
}

fn packed(text: &[u8]) -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(text).unwrap();
    gz.finish().unwrap()
}

#[test]
fn an_archive_with_a_cut_end_shows_the_lines_before_it() {
    let state = state("cut");
    let good = packed(b"2026-12-08T10:00:00Z a\n");
    let cut = packed(b"2026-12-08T11:00:00Z b\n");
    for (cut_end, shown) in [
        (&cut[..5], &["2026-12-08T10:00:00Z a"][..]),
        (
            &cut[..cut.len() - 4],
            &["2026-12-08T10:00:00Z a", "2026-12-08T11:00:00Z b"],
        ),
    ] {
        fs::write(
            state.archive().join("events-2026-12-08.log.gz"),
            [&good, cut_end].concat(),
        )
        .unwrap();
        assert_eq!(events(&state), shown);
    }
}

#[test]
fn a_byte_that_is_no_text_hides_no_other_line_of_its_day() {
    let state = state("bad-byte");
    fs::write(
        state.archive().join("events-2026-12-08.log.gz"),
        packed(b"2026-12-08T10:00:00Z a\n\xff\xff\xff\xff no log line of any kind\n"),
    )
    .unwrap();
    fs::write(
        state.log("events"),
        b"2026-12-09T10:00:00Z b \xff\n2026-12-09T11:00:00Z c\n",
    )
    .unwrap();
    assert_eq!(
        events(&state),
        [
            "2026-12-08T10:00:00Z a",
            "2026-12-09T10:00:00Z b \u{fffd}",
            "2026-12-09T11:00:00Z c",
        ]
    );
}
