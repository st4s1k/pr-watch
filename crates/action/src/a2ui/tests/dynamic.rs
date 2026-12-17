use super::*;
use crate::a2ui::Message;

fn surface(data: Value) -> Surface {
    let mut line = json!({"version": "1.0", "createSurface": {
        "surfaceId": "form", "catalogId": "basic",
        "components": [
            {"id": "root", "component": "List",
             "children": {"componentId": "item", "path": "/items"}},
            {"id": "item", "component": "Text", "text": {"@path": "name"}},
            {"id": "title", "component": "TextField", "label": "Title",
             "value": {"@path": "/form/title"},
             "@checks": [
                {"condition": {"@call": "required", "args": {"value": {"@path": "/form/title"}}},
                 "message": "Write a title."},
                {"condition": {"@call": "length", "args": {"value": {"@path": "/form/title"}, "max": 3}}}
             ]}
        ],
        "dataModel": null}});
    line["createSurface"]["dataModel"] = data;
    let created = Message::of(line).unwrap_or_else(|why| panic!("{why}"));
    Surface::of(&[created])
}

fn at<'a>(surface: &'a Surface, scope: &'a str) -> Dynamic<'a> {
    Dynamic { surface, scope }
}

fn call(name: &str, args: Value) -> Value {
    let mut call = json!({"@call": name});
    call["args"] = args;
    call
}

#[test]
fn a_binding_reads_its_path_and_a_relative_one_reads_under_its_scope() {
    let form =
        surface(json!({"form": {"title": "Void"}, "items": [{"name": "Ana"}, {"name": "Bo"}]}));
    let top = at(&form, "");
    assert_eq!(top.string(&json!({"@path": "/form/title"})), "Void");
    assert_eq!(top.string(&json!("as typed")), "as typed");
    let second = at(&form, "/items/1");
    assert_eq!(second.string(&json!({"@path": "name"})), "Bo");
    assert_eq!(second.pointer("name"), "/items/1/name");
    assert_eq!(second.pointer("/form/title"), "/form/title");
}

#[test]
fn format_string_fills_paths_and_a_nested_call_and_keeps_an_escaped_one() {
    let form =
        surface(json!({"user": {"name": "Ana"}, "count": 1234.5, "items": [{"name": "Bo"}]}));
    let top = at(&form, "");
    let said = top.string(&call(
        "formatString",
        json!({"value": "Hi ${/user/name}, ${formatNumber(value:${/count}, decimals:1)} and \\${kept}"}),
    ));
    assert_eq!(said, "Hi Ana, 1,234.5 and ${kept}");
    let item = at(&form, "/items/0");
    assert_eq!(
        item.string(&call("formatString", json!({"value": "Name: ${name}"}))),
        "Name: Bo"
    );
    assert_eq!(
        top.string(&call("formatString", json!({"value": "Broken ${nope(}"}))),
        "Broken ${nope(}"
    );
}

#[test]
fn each_check_function_passes_and_fails() {
    let form = surface(json!({"empty": "", "name": "Ana", "mail": "ana@acme.io", "age": 7}));
    let d = at(&form, "");
    let path = |p: &str| json!({"@path": p});
    let cases = [
        (call("required", json!({"value": path("/name")})), true),
        (call("required", json!({"value": path("/empty")})), false),
        (
            call("regex", json!({"value": path("/name"), "pattern": "^A.a$"})),
            true,
        ),
        (
            call("regex", json!({"value": path("/name"), "pattern": "^B"})),
            false,
        ),
        (
            call("regex", json!({"value": path("/name"), "pattern": "("})),
            false,
        ),
        (
            call(
                "length",
                json!({"value": path("/name"), "min": 2, "max": 3}),
            ),
            true,
        ),
        (
            call("length", json!({"value": path("/name"), "max": 2})),
            false,
        ),
        (
            call(
                "numeric",
                json!({"value": path("/age"), "min": 1, "max": 9}),
            ),
            true,
        ),
        (
            call("numeric", json!({"value": path("/age"), "min": 8})),
            false,
        ),
        (call("email", json!({"value": path("/mail")})), true),
        (call("email", json!({"value": path("/name")})), false),
        (call("and", json!({"values": [true, true]})), true),
        (call("and", json!({"values": [true, false]})), false),
        (call("or", json!({"values": [false, true]})), true),
        (call("or", json!({"values": [false, false]})), false),
        (call("not", json!({"value": false})), true),
        (call("not", json!({"value": true})), false),
    ];
    for (check, holds) in cases {
        assert_eq!(d.flag(&check), holds, "{check}");
    }
}

#[test]
fn pluralize_and_format_number_give_their_text() {
    let form = surface(json!({"one": 1, "many": 3}));
    let d = at(&form, "");
    let plural = |p: &str| {
        call(
            "pluralize",
            json!({"value": {"@path": p}, "one": "1 file", "other": "files"}),
        )
    };
    assert_eq!(d.string(&plural("/one")), "1 file");
    assert_eq!(d.string(&plural("/many")), "files");
    assert_eq!(
        d.string(&call("formatNumber", json!({"value": 1_234_567}))),
        "1,234,567"
    );
    assert_eq!(
        d.string(&call(
            "formatNumber",
            json!({"value": -1234.567, "decimals": 2, "grouping": false})
        )),
        "-1234.57"
    );
}

#[test]
fn format_number_holds_its_decimals_to_twenty() {
    let form = surface(json!({"many": 70000}));
    let d = at(&form, "");
    let shown = d.string(&call(
        "formatNumber",
        json!({"value": 1.5, "decimals": {"@path": "/many"}, "grouping": false}),
    ));
    assert_eq!(shown, format!("1.5{}", "0".repeat(19)));
}

#[test]
fn a_template_gives_one_child_per_item_with_its_index() {
    let form = surface(json!({"items": [{"name": "Ana"}, {"name": "Bo"}]}));
    let d = at(&form, "");
    let root = form.root().cloned().unwrap_or_default();
    assert_eq!(
        d.children(&root),
        vec![
            ("item".to_owned(), "/items/0".to_owned()),
            ("item".to_owned(), "/items/1".to_owned())
        ]
    );
    let second = at(&form, "/items/1");
    assert_eq!(second.number(&call("@index", json!({}))), 1.0);
    assert_eq!(second.number(&call("@index", json!({"offset": 1}))), 2.0);
    assert_eq!(
        d.children(&json!({"children": ["a", "b"]})),
        vec![
            ("a".to_owned(), String::new()),
            ("b".to_owned(), String::new())
        ]
    );
}

#[test]
fn the_first_failing_check_gives_its_message() {
    let field = |title: &str| {
        let form = surface(json!({"form": {"title": title}}));
        let component = form.component("title").cloned().unwrap_or_default();
        at(&form, "").fault(&component)
    };
    assert_eq!(field(""), "Write a title.");
    assert_eq!(field("Much too long"), "Not valid");
    assert_eq!(field("Ok"), "");
}

#[test]
fn a_wrong_type_or_a_missing_path_gives_the_empty_value() {
    let form = surface(json!({"name": "Ana", "list": "not a list"}));
    let d = at(&form, "");
    assert_eq!(d.string(&json!({"@path": "/nowhere"})), "");
    assert_eq!(d.number(&json!({"@path": "/name"})), 0.0);
    assert!(!d.flag(&json!({"@path": "/name"})));
    assert_eq!(d.strings(&json!({"@path": "/list"})), Vec::<String>::new());
    assert_eq!(
        d.children(&json!({"children": {"componentId": "x", "path": "/list"}})),
        Vec::<(String, String)>::new()
    );
    assert_eq!(d.string(&call("unknown", json!({}))), "");
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::*;

    fn templates() -> BoxedStrategy<String> {
        Texts::new()
            .pieces(&[
                "${",
                "}",
                "${/user/name}",
                "${formatNumber(value:",
                ", decimals:",
                "\\${",
                "(",
                ")",
                "'",
                ",",
                ":",
                "${pluralize(value:1, one:'a', other:'b')}",
                "${nope(}",
            ])
            .samples(&[
                "Hi ${/user/name}, ${formatNumber(value:${/count}, decimals:1)} and \\${kept}",
                "${formatNumber(value:${/count}, grouping:false)} \u{e9}${/user/name}\u{2014}",
            ])
            .strategy()
    }

    proptest! {
        #[test]
        fn a_template_is_filled_or_left_as_written_without_stopping(text in templates()) {
            let form = surface(json!({"user": {"name": "Ana"}, "count": 1234.5}));
            let top = at(&form, "");
            let filled = top.string(&call("formatString", json!({"value": text.clone()})));
            if !text.contains("${") {
                prop_assert_eq!(filled, text);
            }
        }

        #[test]
        fn a_text_is_checked_by_every_function_without_stopping(text in templates()) {
            let form = surface(json!({"name": text.clone()}));
            let d = at(&form, "");
            for name in ["required", "length", "numeric", "email", "regex", "formatNumber", "pluralize", "not"] {
                let _ = d.value(&call(name, json!({"value": text.clone(), "pattern": text.clone()})));
                let _ = d.value(&call(name, json!({"value": {"@path": "/name"}, "pattern": {"@path": "/name"}})));
            }
        }
    }
}
