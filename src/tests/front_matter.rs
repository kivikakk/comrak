use pretty_assertions::assert_eq;

use crate::{Arena, Options, format_commonmark, parse_document};

use super::*;

#[test]
fn round_trip_one_field() {
    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let input = "---\nlayout: post\n---\nText\n";
    let root = parse_document(&arena, input, &options);
    let mut buf = String::new();
    format_commonmark(root, &options, &mut buf).unwrap();
    assert_eq!(buf, input);
}

#[test]
fn round_trip_wide_delimiter() {
    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("\u{04fc}".to_owned());
    let arena = Arena::new();
    let input = "\u{04fc}\nlayout: post\n\u{04fc}\nText\n";
    let root = parse_document(&arena, input, &options);
    let mut buf = String::new();
    format_commonmark(root, &options, &mut buf).unwrap();
    assert_eq!(buf, input);
}

#[test]
fn ast() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("q".to_owned())],
        "q\nlayout: post\nq\nText\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-3:1) "q\nlayout: post\nq\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn ast_blank_line() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        r#"---
a: b
---

hello world
"#,
        (document (1:1-5:11) [
            (frontmatter (1:1-3:3) "---\na: b\n---\n\n")
            (paragraph (5:1-5:11) [
                (text (5:1-5:11) "hello world")
            ])
        ])
    );
}

#[test]
fn ast_carriage_return() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("q".to_owned())],
        "q\r\nlayout: post\r\nq\r\nText\r\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-3:1) "q\r\nlayout: post\r\nq\r\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn ast_lone_carriage_returns() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n\r\r\r\u{fffd}\n---\n<details>\n<d\u{fffd}\u{fffd}\u{fffd}\n\r\r</details>",
        (document (1:1-11:10) [
            (frontmatter (1:1-6:3) "---\n\r\r\r\u{fffd}\n---\n")
            (html_block (7:1-8:11) "<details>\n<d\u{fffd}\u{fffd}\u{fffd}\n")
            (html_block (11:1-11:10) "</details>")
        ])
    );
}

#[test]
fn ast_mixed_line_endings_with_blank_line() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\none\rtwo\nthree\r\n---\r\n\r\n# 中文\n\nTail\n",
        (document (1:1-9:4) [
            (frontmatter (1:1-5:3) "---\r\none\rtwo\nthree\r\n---\r\n\r\n")
            (heading (7:1-7:8) [
                (text (7:3-7:8) "中文")
            ])
            (paragraph (9:1-9:4) [
                (text (9:1-9:4) "Tail")
            ])
        ])
    );
}

#[test]
fn ast_wide_delimiter() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("\u{04fc}".to_owned())],
        "\u{04fc}\nlayout: post\n\u{04fc}\nText\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-3:2) "\u{04fc}\nlayout: post\n\u{04fc}\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn xml() {
    xml_opts(
        "---\nlayout: <post> & more\n---\n\nText\n",
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE document SYSTEM \"CommonMark.dtd\">\n",
            "<document xmlns=\"http://commonmark.org/xml/1.0\">\n",
            "  <frontmatter xml:space=\"preserve\">---\nlayout: &lt;post&gt; &amp; more\n---\n\n</frontmatter>\n",
            "  <paragraph>\n",
            "    <text xml:space=\"preserve\">Text</text>\n",
            "  </paragraph>\n",
            "</document>\n",
        ),
        |opts| opts.extension.front_matter_delimiter = Some("---".to_owned()),
    );
}

#[test]
fn trailing_whitespace_open() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "--- \t\nlayout: post\n---\nText\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-3:3) "--- \t\nlayout: post\n---\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn leading_space_open() {
    let input = " ---\nlayout: post\n---\nText\n";

    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);

    let found = root
        .descendants()
        .find(|n| node_matches!(n, NodeValue::FrontMatter(..)));

    assert!(found.is_none(), "no FrontMatter expected");
}

#[test]
fn leading_space_close() {
    let input = "---\nlayout: post\n ---\nText\n";

    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);

    let found = root
        .descendants()
        .find(|n| node_matches!(n, NodeValue::FrontMatter(..)));

    assert!(found.is_none(), "no FrontMatter expected");
}

#[test]
fn trailing_whitespace_close() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\nlayout: post\n---\t \n\nText\n",
        (document (1:1-5:4) [
            (frontmatter (1:1-3:5) "---\nlayout: post\n---\t \n\n")
            (paragraph (5:1-5:4) [
                (text (5:1-5:4) "Text")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\nlayout: post\r\n---  ",
        (document (1:1-3:5) [
            (frontmatter (1:1-3:5) "---\r\nlayout: post\r\n---  ")
        ])
    );
}

#[test]
fn trailing_non_whitespace() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "--- x\na\n---\n",
        (document (1:1-3:3) [
            (heading (1:1-3:3) [
                (text (1:1-1:5) "--- x")
                (softbreak (1:6-1:6))
                (text (2:1-2:1) "a")
            ])
        ])
    );
}

#[test]
fn whitespace_delimiter() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("\t".to_owned())],
        "\t\na\n\t \nText\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-3:2) "\t\na\n\t \n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn round_trip_trailing_whitespace() {
    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let input = "--- \nlayout: post\n---\t\nText\n";
    let root = parse_document(&arena, input, &options);
    let mut buf = String::new();
    format_commonmark(root, &options, &mut buf).unwrap();
    assert_eq!(buf, input);
}

#[test]
fn second_line() {
    let input = "\n---\nlayout: post\n ---\nText\n";

    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);

    let found = root
        .descendants()
        .find(|n| node_matches!(n, NodeValue::FrontMatter(..)));

    assert!(found.is_none(), "no FrontMatter expected");
}

#[test]
fn fm_only_with_trailing_newline() {
    let input = "---\nfoo: bar\n---\n";

    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);

    let found = root
        .descendants()
        .find(|n| node_matches!(n, NodeValue::FrontMatter(..)));

    assert!(found.is_some(), "front matter expected");
}

#[test]
fn fm_only_without_trailing_newline() {
    let input = "---\nfoo: bar\n---";

    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".to_owned());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);

    let found = root
        .descendants()
        .find(|n| node_matches!(n, NodeValue::FrontMatter(..)));

    assert!(found.is_some(), "front matter expected");
}

#[test]
fn document_end_with_only_front_matter() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\na: b\n---",
        (document (1:1-3:3) [
            (frontmatter (1:1-3:3) "---\na: b\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\na: b\n---\n",
        (document (1:1-3:3) [
            (frontmatter (1:1-3:3) "---\na: b\n---\n")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\na: b\r\n---\r\n",
        (document (1:1-3:3) [
            (frontmatter (1:1-3:3) "---\r\na: b\r\n---\r\n")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\na: b\n---\n\n",
        (document (1:1-4:0) [
            (frontmatter (1:1-3:3) "---\na: b\n---\n\n")
        ])
    );
}

#[test]
fn closer_at_eof_after_line_starting_with_delimiter() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\nkey: a\n---extra\n---",
        (document (1:1-4:3) [
            (frontmatter (1:1-4:3) "---\nkey: a\n---extra\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\nkey: a\n---x\nbody\n---",
        (document (1:1-5:3) [
            (frontmatter (1:1-5:3) "---\nkey: a\n---x\nbody\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\nkey: a\n---x\n---y\n---",
        (document (1:1-5:3) [
            (frontmatter (1:1-5:3) "---\nkey: a\n---x\n---y\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\nkey: a\r\n---extra\r\n---",
        (document (1:1-4:3) [
            (frontmatter (1:1-4:3) "---\r\nkey: a\r\n---extra\r\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\na\n---x \n---",
        (document (1:1-4:3) [
            (frontmatter (1:1-4:3) "---\na\n---x \n---")
        ])
    );
}

#[test]
fn earliest_closer_taken_across_line_endings() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\na\n---\nbody\n\n---\r\nrest",
        (document (1:1-7:4) [
            (frontmatter (1:1-3:3) "---\na\n---\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "body")
            ])
            (thematic_break (6:1-6:3))
            (paragraph (7:1-7:4) [
                (text (7:1-7:4) "rest")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\na\r\n---\nbody\r\n\r\n---\r\nrest",
        (document (1:1-7:4) [
            (frontmatter (1:1-3:3) "---\r\na\r\n---\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "body")
            ])
            (thematic_break (6:1-6:3))
            (paragraph (7:1-7:4) [
                (text (7:1-7:4) "rest")
            ])
        ])
    );
}

#[test]
fn line_starting_with_delimiter_without_closer_is_not_front_matter() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n\n---x\n",
        (document (1:1-3:4) [
            (thematic_break (1:1-1:3))
            (paragraph (3:1-3:4) [
                (text (3:1-3:4) "---x")
            ])
        ])
    );
}

#[test]
fn empty() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n---\n# H\n",
        (document (1:1-3:3) [
            (frontmatter (1:1-2:3) "---\n---\n")
            (heading (3:1-3:3) [
                (text (3:3-3:3) "H")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r\n---\r\n# H\r\n",
        (document (1:1-3:3) [
            (frontmatter (1:1-2:3) "---\r\n---\r\n")
            (heading (3:1-3:3) [
                (text (3:3-3:3) "H")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\r---\r# H\r",
        (document (1:1-3:3) [
            (frontmatter (1:1-2:3) "---\r---\r")
            (heading (3:1-3:3) [
                (text (3:3-3:3) "H")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n---",
        (document (1:1-2:3) [
            (frontmatter (1:1-2:3) "---\n---")
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n---\n\nText\n",
        (document (1:1-4:4) [
            (frontmatter (1:1-2:3) "---\n---\n\n")
            (paragraph (4:1-4:4) [
                (text (4:1-4:4) "Text")
            ])
        ])
    );
}

#[test]
fn empty_followed_by_delimiter_line() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\n---\n---\n",
        (document (1:1-3:3) [
            (frontmatter (1:1-2:3) "---\n---\n")
            (thematic_break (3:1-3:3))
        ])
    );
}

#[test]
fn lone_carriage_return_line_endings() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\rfoo\r---\r\r# H\r",
        (document (1:1-5:3) [
            (frontmatter (1:1-3:3) "---\rfoo\r---\r\r")
            (heading (5:1-5:3) [
                (text (5:3-5:3) "H")
            ])
        ])
    );

    assert_ast_match!(
        [extension.front_matter_delimiter = Some("---".to_owned())],
        "---\nfoo\r---\n# H\n",
        (document (1:1-4:3) [
            (frontmatter (1:1-3:3) "---\nfoo\r---\n")
            (heading (4:1-4:3) [
                (text (4:3-4:3) "H")
            ])
        ])
    );
}

#[test]
fn empty_delimiter_disables() {
    assert_ast_match!(
        [extension.front_matter_delimiter = Some("".to_owned())],
        "\nx\n\ny\n",
        (document (1:1-4:1) [
            (paragraph (2:1-2:1) [
                (text (2:1-2:1) "x")
            ])
            (paragraph (4:1-4:1) [
                (text (4:1-4:1) "y")
            ])
        ])
    );
}
