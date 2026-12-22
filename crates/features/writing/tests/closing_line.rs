use prw_types::failure::Failure;
use prw_writing::Check;

const TEXT_FAULT: &str =
    "a sentence is over 25 words or a line has an AI tell or a pronoun: fix the lines listed";
const SKILL_HEAD: &str = "---\nname: a\ndescription: b\n---\n# A\n\n";

fn long_sentence() -> String {
    format!("Open{}.\n", " the door".repeat(15))
}

fn too_many_lines() -> String {
    "Open the door.\n".repeat(502)
}

fn refusal(files: &[(&str, String)]) -> Option<Failure> {
    let folder = std::env::temp_dir().join(format!("prw-closing-line-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temp folder");
    let paths: Vec<String> = files
        .iter()
        .map(|(name, text)| {
            let path = folder.join(name);
            std::fs::write(&path, text).expect("the text is written");
            path.to_string_lossy().into_owned()
        })
        .collect();
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let refusal = Check::run(&paths).err();
    std::fs::remove_dir_all(&folder).expect("the temp folder goes");
    refusal
}

fn refused_line(files: &[(&str, String)]) -> String {
    let refusal = refusal(files).expect("the check refuses");
    assert_eq!(refusal.code, 1, "{}", refusal.line);
    assert_eq!(refusal.line.lines().count(), 1, "{}", refusal.line);
    refusal.line
}

#[test]
fn a_skill_file_that_is_only_too_long_is_refused_for_its_shape() {
    let line = refused_line(&[("SKILL.md", format!("{SKILL_HEAD}{}", too_many_lines()))]);
    assert!(line.contains("shape"), "{line}");
    assert!(line.contains("fix the lines listed"), "{line}");
    assert!(!line.contains("25 words"), "{line}");
}

#[test]
fn a_long_sentence_is_refused_with_the_words_other_tools_quote() {
    assert_eq!(refused_line(&[("note.md", long_sentence())]), TEXT_FAULT);
}

#[test]
fn an_ai_tell_or_a_pronoun_alone_is_refused_with_the_same_words() {
    for text in ["We utilize the cache.\n", "He fixed the cache.\n"] {
        assert_eq!(refused_line(&[("note.md", text.into())]), TEXT_FAULT);
    }
}

#[test]
fn a_skill_file_with_both_kinds_of_fault_is_refused_for_both() {
    let text = format!("{SKILL_HEAD}{}\n{}", long_sentence(), too_many_lines());
    let line = refused_line(&[("SKILL.md", text)]);
    assert!(line.contains("25 words"), "{line}");
    assert!(line.contains("shape"), "{line}");
}

#[test]
fn faults_of_two_files_are_both_named_in_the_one_closing_line() {
    let line = refused_line(&[
        ("SKILL.md", format!("{SKILL_HEAD}{}", too_many_lines())),
        ("note.md", long_sentence()),
        ("clean.md", "Open the door.\n".into()),
    ]);
    assert!(line.contains("25 words"), "{line}");
    assert!(line.contains("shape"), "{line}");
}

#[test]
fn clean_files_are_not_refused() {
    let skill = ("SKILL.md", format!("{SKILL_HEAD}Open the door.\n"));
    let note = ("note.md", "Open the door.\n".to_string());
    assert!(refusal(&[skill, note]).is_none());
}
