use super::*;

#[test]
fn the_watchdog_finds_the_check_this_loop_starts() {
    let check = HealthLoop {
        tools: Path::new("/t/dev"),
    }
    .command();
    let words: Vec<String> = check
        .get_args()
        .map(|word| word.to_string_lossy().to_string())
        .collect();
    let line = format!(
        "{} {}",
        check.get_program().to_string_lossy(),
        words.join(" ")
    ); // as ps shows it
    assert!(
        crate::watchdog::look::Look::is_health_check(&line),
        "{line}"
    );
}
