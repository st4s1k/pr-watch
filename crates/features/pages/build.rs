//! Packs `templates/` into the binary (a release serves this copy) and stops the build, with minijinja's own message,
//! at a template that does not parse.
use std::fs;

fn main() {
    let mut env = minijinja::Environment::new();
    for entry in fs::read_dir("templates").expect("the templates folder") {
        let path = entry.expect("a template").path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap();
        let source = fs::read_to_string(&path).expect("a template reads");
        if let Err(why) = env.add_template_owned(name.to_string(), source) {
            panic!("template {name} does not parse: {why:#}");
        }
    }
    minijinja_embed::embed_templates!("templates");
}
