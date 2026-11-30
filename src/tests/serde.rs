use pretty_assertions::assert_eq;

use super::*;
use crate::nodes::{NodeCodeBlock, NodeList};
use serde_json::json;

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

#[test]
fn serde_options_roundtrip() {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.header_id_prefix = Some("user-content-".to_string());
    options.extension.footnotes = true;
    options.extension.front_matter_delimiter = Some("---".to_string());
    options.parse.smart = true;
    options.parse.default_info_string = Some("rust".to_string());
    options.render.hardbreaks = true;
    options.render.r#unsafe = true;
    options.render.list_style = options::ListStyleType::Plus;
    options.render.alert_style = options::AlertStyleType::Semantic;
    let json = serde_json::to_string(&options).unwrap();
    let output: Options = serde_json::from_str(&json).unwrap();

    // `Options` isn't `PartialEq`
    assert_eq!(format!("{options:?}"), format!("{output:?}"));
    assert_eq!(json, serde_json::to_string(&output).unwrap());

    assert!(output.extension.table);
    assert_eq!(
        output.extension.header_id_prefix.as_deref(),
        Some("user-content-")
    );
    assert!(output.extension.footnotes);
    assert_eq!(
        output.extension.front_matter_delimiter.as_deref(),
        Some("---")
    );
    assert!(output.parse.smart);
    assert_eq!(output.parse.default_info_string.as_deref(), Some("rust"));
    assert!(output.render.hardbreaks);
    assert!(output.render.r#unsafe);
    assert!(matches!(
        output.render.list_style,
        options::ListStyleType::Plus
    ));
    assert!(matches!(
        output.render.alert_style,
        options::AlertStyleType::Semantic
    ));
}

#[test]
fn serde_options_use_defaults_when_omitted() {
    let options: Options =
        serde_json::from_str(r#"{"extension":{"table":true},"render":{"hardbreaks":true}}"#)
            .unwrap();
    assert!(options.extension.table);
    assert!(options.render.hardbreaks);
    assert!(!options.extension.strikethrough);
    assert!(!options.parse.smart);
    let empty_options: Options = serde_json::from_str("{}").unwrap();
    assert_eq!(
        format!("{empty_options:?}"),
        format!("{:?}", Options::default())
    );
}

#[test]
fn serde_does_not_serialize_options_callbacks() {
    use std::sync::Arc;

    let mut options = Options::default();
    options.extension.link_url_rewriter = Some(Arc::new(|url: &str| {
        format!("{}{}", "https://example.com/?url=", url)
    }));
    options.extension.image_url_rewriter = Some(Arc::new(|url: &str| {
        format!("{}{}", "https://example.com/cdn-cgi/image/", url)
    }));
    let json = serde_json::to_string(&options).unwrap();
    assert!(!json.contains("rewriter"), "{json}");
    assert!(!json.contains("broken_link_callback"), "{json}");

    let output: Options = serde_json::from_str(&json).unwrap();
    assert!(output.extension.link_url_rewriter.is_none());
    assert!(output.extension.image_url_rewriter.is_none());
    assert!(output.parse.broken_link_callback.is_none());
}

#[test]
fn serde_deserialized_options_used_by_parser() {
    let options: Options = serde_json::from_str(r#"{"extension":{"strikethrough":true}}"#).unwrap();
    assert_eq!(
        markdown_to_html("~~Struckthrough~~", &options),
        "<p><del>Struckthrough</del></p>\n"
    );
}

#[test]
fn serde_serializes_bullet_and_fence_char() {
    for bullet_char in [0, b'-', b'+', b'*'] {
        let json = serde_json::to_value(NodeList::bullet(bullet_char, true)).unwrap();
        let expected = match bullet_char {
            0 => json!(null),
            _ => json!((bullet_char as char).to_string()),
        };
        assert_eq!(json["bullet_char"], expected);
    }
    for fence_char in [0, b'`', b'~'] {
        let mut block = NodeCodeBlock::fenced("rust", "fn main() {}\n");
        block.fence_char = fence_char;
        let json = serde_json::to_value(block).unwrap();
        let expected = match fence_char {
            0 => json!(null),
            _ => json!((fence_char as char).to_string()),
        };
        assert_eq!(json["fence_char"], expected);
    }
}

#[test]
fn serde_deserializes_bullet_and_fence_char() {
    for bullet_char in [0, b'-', b'+', b'*'] {
        let bullet_char_json = match bullet_char {
            0 => json!(null),
            _ => json!((bullet_char as char).to_string()),
        };
        let mut list = serde_json::to_value(NodeList::bullet(bullet_char, true)).unwrap();
        list["bullet_char"] = bullet_char_json;
        assert_eq!(
            serde_json::from_value::<NodeList>(list)
                .unwrap()
                .bullet_char,
            bullet_char
        );
    }
    for fence_char in [0, b'`', b'~'] {
        let fence_char_json = match fence_char {
            0 => json!(null),
            _ => json!((fence_char as char).to_string()),
        };
        let mut code_block =
            serde_json::to_value(NodeCodeBlock::fenced("rust", "fn main() {}\n")).unwrap();
        code_block["fence_char"] = fence_char_json;
        assert_eq!(
            serde_json::from_value::<NodeCodeBlock>(code_block)
                .unwrap()
                .fence_char,
            fence_char
        );
    }
}
