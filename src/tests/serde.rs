use pretty_assertions::assert_eq;

use super::*;

fn mixed_input() -> String {
    [
        include_str!("../../docs/extensions/alerts.md"),
        include_str!("../../docs/extensions/math.md"),
        include_str!("../../docs/extensions/cjk-friendly-emphasis.md"),
        "Some *emphasis*, **strong**, `code`, ~~strike~~, ||spoiler||, and a [link](https://example.com \"title\").\n",
        "- [x] www.example.com[^1] ^[inline *note*]\n  - é **ü** \"smart\" --- ok\n\n",
    ]
    .concat()
}

fn many_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.superscript = true;
    options.extension.footnotes = true;
    options.extension.inline_footnotes = true;
    options.extension.description_lists = true;
    options.extension.multiline_block_quotes = true;
    options.extension.alerts = true;
    options.extension.math_dollars = true;
    options.extension.math_code = true;
    options.extension.underline = true;
    options.extension.spoiler = true;
    options.extension.cjk_friendly_emphasis = true;
    options.parse.smart = true;
    options.parse.relaxed_autolinks = true;
    options
}

#[test]
fn serde_ast_nodes_roundtrip() {
    let input = mixed_input();
    let options = many_options();

    let arena = Arena::new();
    let root = parse_document(&arena, &input, &options);

    for n in root.descendants() {
        let ast = n.data();
        let json = serde_json::to_string(&*ast).unwrap();
        let output: nodes::Ast = serde_json::from_str(&json).unwrap();
        assert_eq!(ast.value, output.value, "{json}");
        assert_eq!(ast.sourcepos, output.sourcepos, "{json}");
    }
}

#[test]
fn serde_text_and_escaped_tag_roundtrip() {
    let cases = [
        NodeValue::Text("Line 1".into()),
        NodeValue::EscapedTag("~~"),
        NodeValue::EscapedTag("|"),
    ];
    for value in cases {
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(value, serde_json::from_str::<NodeValue>(&json).unwrap());
    }
}

#[test]
fn serde_unknown_escaped_tag_errors() {
    let json = serde_json::to_string(&NodeValue::EscapedTag("~")).unwrap();
    let bad_json = json.replace('~', "?");
    assert!(serde_json::from_str::<NodeValue>(&bad_json).is_err());
}

#[test]
fn serde_deserializes_node_value_to_owned_data() {
    // `value` must not borrow from `json`, which is dropped at the end of the block.
    let value: NodeValue = {
        let json = String::from(r#"{"Text":"short-lived"}"#);
        serde_json::from_str(&json).expect("valid JSON input")
    };
    assert_eq!(value, NodeValue::Text("short-lived".into()));
}
