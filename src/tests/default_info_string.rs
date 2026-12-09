use ntest::test_case;
use pretty_assertions::assert_eq;

use super::*;

#[test]
fn default_info_string_is_trimmed() {
    html_opts!(
        [parse.default_info_string = Some(" \trust ignore \n".into())],
        "```\nx\n```\n",
        "<pre><code class=\"language-rust\">x\n</code></pre>\n",
    );
}

#[test]
fn default_info_string_only_whitespace() {
    html_opts!(
        [parse.default_info_string = Some("  ".into())],
        "```\nx\n```\n",
        "<pre><code>x\n</code></pre>\n",
    );
}

#[test]
fn default_info_string_is_verbatim() {
    html_opts!(
        [
            parse.default_info_string = Some("a&amp;\\*`\nb".into()),
            render.full_info_string = true
        ],
        "```\nx\n```\n",
        "<pre><code class=\"language-a&amp;amp;\\*`\" data-meta=\"b\">x\n</code></pre>\n",
    );
}

#[test_case("    x\n", "    x\n", "<pre><code>x\n</code></pre>\n")]
#[test_case("     x\n", "     x\n", "<pre><code> x\n</code></pre>\n")]
#[test_case(
    "-     x\n      y\n",
    "-     x\n      y\n",
    "<ul>\n<li>\n<pre><code>x\ny\n</code></pre>\n</li>\n</ul>\n"
)]
#[test_case(
    "```\nx\n```\n\n    y\n",
    "```rust\nx\n```\n\n    y\n",
    "<pre><code class=\"language-rust\">x\n</code></pre>\n<pre><code>y\n</code></pre>\n"
)]
fn default_info_string_keeps_indented_code_indented(input: &str, cm: &str, expected: &str) {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    commonmark(input, cm, Some(&options));
    html_opts_w(input, expected, true, &options);
}

#[test]
fn default_info_string_keeps_adjacent_indented_code_blocks_apart() {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    let input = "    a\n\n[x]: y\n\n    b\n";
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);
    let literals: Vec<String> = reparsed
        .children()
        .filter_map(|block| match block.data().value {
            NodeValue::CodeBlock(ref ncb) => Some(ncb.literal.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(literals, ["a\n", "b\n"]);
}

#[test_case("*     --\n")]
#[test_case("-     * *\n      a\n")]
#[test_case("- -     -\n")]
#[test_case("1.     --\n")]
#[test_case("- a\n  -     --\n")]
#[test_case("-     --\n- b\n")]
fn default_info_string_keeps_indented_code_of_dashes_from_a_thematic_break(input: &str) {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test]
fn default_info_string_keeps_indented_code_out_of_the_description_list_before_it() {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    options.extension.description_lists = true;
    let input = "a\n: b\n\n[x]: y\n\n    c\n";
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(node_matches!(
        root.last_child().unwrap(),
        NodeValue::CodeBlock(..)
    ));
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);
    assert!(node_matches!(
        reparsed.last_child().unwrap(),
        NodeValue::CodeBlock(..)
    ));
}

#[test_case("- > a\n  >\n      b\n")]
#[test_case("- > > a\n  >\n      b\n- c\n")]
#[test_case("- > [!note]\n  > a\n  >\n      b\n")]
fn default_info_string_keeps_indented_code_out_of_the_quote_before_it_in_a_tight_item(input: &str) {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    options.extension.alerts = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("-     a\n\n  <b>\n")]
#[test_case("1.     a\n\n   <b>\n")]
#[test_case("- c\n  -     a\n\n    <b>\n")]
fn default_info_string_keeps_indented_html_block_out_of_an_item_opening_with_indented_code(
    input: &str,
) {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    options.render.r#unsafe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("1.     a\n")]
#[test_case("b\n\n1)     a\n2) c\n")]
fn default_info_string_keeps_indented_code_opening_a_padded_ordered_item(input: &str) {
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    options.render.ol_width = 5;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    crate::cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}
