use super::*;
use std::path::{Path, PathBuf};

fn a2ui() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("a2ui")
}

fn ours() -> &'static Check {
    Check::ours().unwrap_or_else(|fault| panic!("{}", fault.line()))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
}

#[test]
fn every_a2ui_case_file_passes() {
    let mut cases: Vec<PathBuf> = std::fs::read_dir(a2ui().join("test/cases"))
        .map(|files| files.flatten().map(|file| file.path()).collect())
        .unwrap_or_default();
    cases.sort();
    let mut wrong = Vec::new();
    let mut ran = 0;
    for case in cases
        .iter()
        .filter(|case| case.extension().is_some_and(|ext| ext == "json"))
    {
        let suite: Value = serde_json::from_str(&read(case)).unwrap_or_default();
        let catalog = suite["catalog"].as_str().map_or_else(
            || BASIC.to_string(),
            |name| read(&a2ui().join("test").join(name)),
        );
        let check = Check::with(&catalog).unwrap_or_else(|why| panic!("{}: {why}", case.display()));
        let schema = suite["schema"].as_str().unwrap_or(TO_RENDERER);
        for test in suite["tests"].as_array().map_or(&[][..], Vec::as_slice) {
            ran += 1;
            let held = check.holds(schema, &test["data"]);
            if held.is_ok() != test["valid"].as_bool().unwrap_or(true) {
                wrong.push(format!(
                    "{}: {} ({held:?})",
                    case.display(),
                    test["description"]
                ));
            }
        }
    }
    let basic = Check::with(BASIC).unwrap_or_else(|why| panic!("the basic catalog: {why}"));
    for (at, line) in read(&a2ui().join("test/cases/contact_form_example.jsonl"))
        .lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
    {
        ran += 1;
        let value: Value = serde_json::from_str(line).unwrap_or_default();
        if let Err(why) = basic.holds(TO_RENDERER, &value) {
            wrong.push(format!(
                "contact_form_example.jsonl line {}: {why:?}",
                at + 1
            ));
        }
    }
    assert_eq!(cases.len(), 18);
    assert!(ran > 150, "{ran} cases ran");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn our_catalog_holds_only_what_the_window_draws_and_is_a_valid_catalog() {
    let catalog: Value = serde_json::from_str(ours().catalog()).unwrap_or_default();
    let names = |key: &str| -> Vec<String> {
        catalog[key]
            .as_object()
            .map(|named| named.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut components: Vec<&str> = Drawn::COMPONENTS.to_vec();
    components.sort_unstable();
    let mut functions: Vec<&str> = Drawn::FUNCTIONS.to_vec();
    functions.sort_unstable();

    assert_eq!(ours().holds(CATALOG, &catalog), Ok(()));
    assert_eq!(catalog["protocolVersion"], "1.0");
    assert_eq!(names("components"), components);
    assert_eq!(names("functions"), functions);
    assert_eq!(catalog["instructions"], INSTRUCTIONS);
}

#[test]
fn a_component_the_window_does_not_draw_is_refused_and_the_error_lists_the_rest() {
    let line = r#"{"version":"1.0","updateComponents":{"surfaceId":"clip","components":[{"id":"root","component":"Video","url":"https://example.com/a.mp4"}]}}"#;

    let fault = ours()
        .message(line)
        .err()
        .unwrap_or_else(|| panic!("Video is refused"));

    assert_eq!(fault.path, "/updateComponents/components/0/component");
    let mut drawn: Vec<&str> = Drawn::COMPONENTS.to_vec();
    drawn.sort_unstable();
    assert_eq!(
        fault.message,
        format!(
            "Video is not in the catalog. Its components: {}.",
            drawn.join(", ")
        )
    );
}

#[test]
fn every_instructions_example_passes_our_check() {
    let examples: Vec<&str> = INSTRUCTIONS
        .split("```json")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .collect();

    assert_eq!(examples.len(), 2);
    for example in examples {
        let lines: Vec<Value> = serde_json::from_str(example).unwrap_or_default();
        assert_ne!(lines, Vec::<Value>::new(), "{example}");
        for line in lines {
            assert!(ours().message(&line.to_string()).is_ok(), "{line}");
        }
    }
}

#[test]
fn an_unknown_component_is_refused_and_the_error_names_the_catalogs_components() {
    let line = r#"{"version":"1.0","updateComponents":{"surfaceId":"draft","components":[{"id":"root","component":"Chart"}]}}"#;

    let fault = ours().message(line).err();

    let fault = fault.unwrap_or_else(|| panic!("Chart is refused"));
    assert_eq!(fault.code, "VALIDATION_FAILED");
    assert_eq!(fault.surface_id, "draft");
    assert_eq!(fault.path, "/updateComponents/components/0/component");
    assert!(
        fault
            .message
            .starts_with("Chart is not in the catalog. Its components: "),
        "{}",
        fault.message
    );
    for name in [
        "Button",
        "Card",
        "Column",
        "Modal",
        "Row",
        "Text",
        "TextField",
    ] {
        assert!(fault.message.contains(name), "{name}: {}", fault.message);
    }
}

#[test]
fn a_wrong_property_is_named_by_its_path() {
    let line = r#"{"version":"1.0","createSurface":{"surfaceId":"draft","components":[{"id":"root","component":"Column","children":["title"]},{"id":"title","component":"Text","text":"Hi","variant":"huge"}]}}"#;

    let fault = ours()
        .message(line)
        .err()
        .unwrap_or_else(|| panic!("huge is refused"));

    assert_eq!(fault.path, "/createSurface/components/1/variant");
    assert_eq!(fault.surface_id, "draft");
}

#[test]
fn a_function_call_message_is_refused() {
    let calls = [
        r#"{"version":"1.0","callRendererFunction":{"surfaceId":"draft","functionCallId":"one","callFunction":{"@call":"openUrl","catalogId":"basic","args":{"url":"https://example.com"}}}}"#,
        r#"{"version":"1.0","createSurface":{"surfaceId":"draft","sendDataModel":true}}"#,
    ];

    let paths: Vec<String> = calls
        .iter()
        .map(|line| {
            ours()
                .message(line)
                .err()
                .map(|fault| fault.path)
                .unwrap_or_default()
        })
        .collect();

    assert_eq!(
        paths,
        ["/callRendererFunction", "/createSurface/sendDataModel"]
    );
    let fault = ours().message(calls[0]).err().map(|fault| fault.message);
    assert_eq!(fault.as_deref(), Some(IN_CONTEXT));
}

#[test]
fn a_good_line_reads_as_its_message_and_an_action_is_checked() {
    let line = r#"{"version":"1.0","deleteSurface":{"surfaceId":"draft"}}"#;
    let action = UserAction {
        name: "create".into(),
        surface_id: "draft".into(),
        source_component_id: "create".into(),
        timestamp: "2026-12-01T10:00:00Z".into(),
        context: json!({"key": "PRJ-1"}),
    };
    let late = UserAction {
        timestamp: "yesterday".into(),
        ..action.clone()
    };

    assert_eq!(
        ours()
            .message(line)
            .map(|message| message.surface_id().to_string()),
        Ok("draft".to_string())
    );
    assert_eq!(ours().action(&action), Ok(()));
    assert_eq!(
        ours().action(&late).map_err(|fault| fault.path),
        Err("/action/timestamp".to_string())
    );
}
