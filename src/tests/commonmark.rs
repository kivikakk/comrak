use ntest::test_case;
use pretty_assertions::assert_eq;

use crate::nodes::{Ast, LineColumn, ListType, NodeList};
use crate::options::ListStyleType;

use super::*;

#[test]
fn commonmark_removes_redundant_strong() {
    let input = "This is **something **even** better**";
    let output = "This is **something even better**\n";
    let mut options = Options::default();
    options.render.gfm_quirks = true;
    commonmark(input, output, Some(&options));
}

#[test_case(
    "This is **something **even** better**",
    "This is **something **even** better**\n",
    "<p>This is <strong>something <strong>even</strong> better</strong></p>\n"
)]
#[test_case(
    "****a****",
    "****a****\n",
    "<p><strong><strong>a</strong></strong></p>\n"
)]
#[test_case(
    "**__a__**",
    "****a****\n",
    "<p><strong><strong>a</strong></strong></p>\n"
)]
fn commonmark_keeps_nested_strong(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test_case("**_a_**", "**_a_**\n", "<p><strong><em>a</em></strong></p>\n")]
#[test_case("_**a**_", "***a***\n", "<p><em><strong>a</strong></em></p>\n")]
#[test_case("*_a_*", "*_a_*\n", "<p><em><em>a</em></em></p>\n")]
#[test_case(
    "**_**a**_**",
    "**_**a**_**\n",
    "<p><strong><em><strong>a</strong></em></strong></p>\n"
)]
#[test_case(
    "***_a_***",
    "***_a_***\n",
    "<p><em><strong><em>a</em></strong></em></p>\n"
)]
#[test_case("**_a_ b**", "***a* b**\n", "<p><strong><em>a</em> b</strong></p>\n")]
#[test_case(
    "foo***bar***baz",
    "foo***bar***baz\n",
    "<p>foo<em><strong>bar</strong></em>baz</p>\n"
)]
#[test_case("*a*_b_", "*a*_b_\n", "<p><em>a</em><em>b</em></p>\n")]
#[test_case(
    "**a**__b__",
    "**a**__b__\n",
    "<p><strong>a</strong><strong>b</strong></p>\n"
)]
#[test_case("*a*__b__", "*a*__b__\n", "<p><em>a</em><strong>b</strong></p>\n")]
#[test_case("*a.*_b_", "*a.*_b_\n", "<p><em>a.</em><em>b</em></p>\n")]
fn commonmark_emphasis_delimiters_remain_apart(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test_case(
    "-   a\n\n  <div>\n",
    "-  a\n\n  <div>\n",
    "<ul>\n<li>a</li>\n</ul>\n  <div>\n"
)]
#[test_case(
    "1.  a\n\n   <!-- x -->\n",
    "1.  a\n\n   <!-- x -->\n",
    "<ol>\n<li>a</li>\n</ol>\n   <!-- x -->\n"
)]
#[test_case(
    "> -   a\n>\n>   <div>\n",
    "> -  a\n> \n>   <div>\n",
    "<blockquote>\n<ul>\n<li>a</li>\n</ul>\n  <div>\n</blockquote>\n"
)]
#[test_case(
    "- a\n-   b\n\n  <div>\n",
    "- a\n-  b\n\n  <div>\n",
    "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n  <div>\n"
)]
fn commonmark_indented_html_block_remains_after_list(input: &str, cm: &str, expected: &str) {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));
    html_opts!([render.r#unsafe], input, expected);
}

#[test_case("a\nb\n-\n", "a\nb\n---\n", "<h2>a\nb</h2>\n")]
#[test_case("a  \nb\n===\n", "a\\\nb\n===\n", "<h1>a<br />\nb</h1>\n")]
#[test_case(
    "> a\n> b\n> ---\n",
    "> a\n> b\n> ---\n",
    "<blockquote>\n<h2>a\nb</h2>\n</blockquote>\n"
)]
#[test_case("a\n===\n", "# a\n", "<h1>a</h1>\n")]
fn commonmark_multiline_heading_stays_setext(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test]
fn commonmark_heading_with_multiline_inline_html_stays_setext() {
    let input = "a <!--\nb\n-->\n===\n";
    commonmark(input, "a <!--\nb\n    -->\n===\n", None);
    html_opts!([render.r#unsafe], input, "<h1>a <!--\nb\n--></h1>\n");
}

#[test_case(
    "-\n\n- a\n",
    "- \n\n- a\n",
    "<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n"
)]
#[test_case(
    "- -\n\n  - a\n",
    "- - \n  \n  - a\n",
    "<ul>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n"
)]
#[test_case(
    "- a\n\n  - b\n",
    "- a\n  \n  - b\n",
    "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n</ul>\n</li>\n</ul>\n"
)]
#[test_case(
    "- - a\n\n  - b\n  c\n",
    "- - a\n  \n  - b\n    c\n",
    "<ul>\n<li>\n<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b\nc</p>\n</li>\n</ul>\n</li>\n</ul>\n"
)]
fn commonmark_list_gaps_after_their_container(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test_case(
    "- a\n  ```\n  code\n  ```\n",
    "- a\n  ```\n  code\n  ```\n",
    "<ul>\n<li>a\n<pre><code>code\n</code></pre>\n</li>\n</ul>\n"
)]
#[test_case(
    "    one\n```\ntwo\n```\n",
    "    one\n\n```\ntwo\n```\n",
    "<pre><code>one\n</code></pre>\n<pre><code>two\n</code></pre>\n"
)]
#[test_case(
    "a\n\n    code\n",
    "a\n\n    code\n",
    "<p>a</p>\n<pre><code>code\n</code></pre>\n"
)]
fn commonmark_code_block_fences_when_indent_would_merge(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test_case(
    "```a&amp;amp;b\nx\n```\n",
    "```a&amp;amp;b\nx\n```\n",
    "<pre><code class=\"language-a&amp;amp;b\">x\n</code></pre>\n"
)]
#[test_case(
    "```a\\\\*b\nx\n```\n",
    "```a\\\\*b\nx\n```\n",
    "<pre><code class=\"language-a\\*b\">x\n</code></pre>\n"
)]
#[test_case(
    "~~~a`b&#10;c\nx\n~~~\n",
    "~~~a`b&#10;c\nx\n~~~\n",
    "<pre><code class=\"language-a`b\">x\n</code></pre>\n"
)]
fn commonmark_code_block_escapes_info_string(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test]
fn commonmark_avoids_spurious_backslash() {
    let arena = Arena::new();
    let options = Options::default();
    let empty = LineColumn { line: 0, column: 0 };

    let ast = |val: NodeValue| arena.alloc(Ast::new(val, empty).into());
    let root = ast(NodeValue::Document);

    let p1 = ast(NodeValue::Paragraph);
    p1.append(ast(NodeValue::Text("Line 1".into())));
    p1.append(ast(NodeValue::LineBreak));
    root.append(p1);

    let p2 = ast(NodeValue::Paragraph);
    p2.append(ast(NodeValue::Text("Line 2".into())));
    root.append(p2);

    let mut output = String::new();
    cm::format_document(root, &options, &mut output).unwrap();

    compare_strs(&output, "Line 1\n\nLine 2\n", "rendered", "<synthetic>");
}

#[test]
fn commonmark_escapes_entity_across_text_nodes() {
    let arena = Arena::new();
    let options = Options::default();
    let empty = LineColumn { line: 0, column: 0 };

    let ast = |val: NodeValue| arena.alloc(Ast::new(val, empty).into());
    let root = ast(NodeValue::Document);

    let p = ast(NodeValue::Paragraph);
    p.append(ast(NodeValue::Text("&".into())));
    p.append(ast(NodeValue::Text("amp;".into())));
    root.append(p);

    let mut output = String::new();
    cm::format_document(root, &options, &mut output).unwrap();

    compare_strs(&output, "\\&amp;\n", "rendered", "<synthetic>");
}

#[test]
fn commonmark_renders_single_list_item() {
    let arena = Arena::new();
    let options = Options::default();
    let empty = LineColumn { line: 0, column: 0 };
    let ast = |val: NodeValue| arena.alloc(Ast::new(val, empty).into());
    let list_options = NodeList {
        list_type: ListType::Ordered,
        start: 1,
        ..Default::default()
    };
    let list = ast(NodeValue::List(list_options.clone()));
    let item = ast(NodeValue::Item(list_options));
    let p = ast(NodeValue::Paragraph);
    p.append(ast(NodeValue::Text("Item 1".into())));
    item.append(p);
    list.append(item);
    let mut output = String::new();
    cm::format_document(item, &options, &mut output).unwrap();
    compare_strs(&output, "1. Item 1\n", "rendered", "<synthetic>");
}

#[test_case("$$x^2$$ and $1 + 2$ and $`y^2`$", "$$x^2$$ and $1 + 2$ and $`y^2`$\n")]
#[test_case("$$\nx^2\n$$", "$$ x^2 $$\n")]
#[test_case("```math\nx^2\n```", "```math\nx^2\n```\n")]
fn commonmark_math(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_code = true;

    commonmark(markdown, cm, Some(&options));
}

#[test_case("\\(x^2\\) and \\[y^2\\]", "\\(x^2\\) and \\[y^2\\]\n")]
#[test_case("\\[\nx^2\n\\]", "\\[ x^2 \\]\n")]
fn commonmark_latex_math(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.math_latex = true;

    commonmark(markdown, cm, Some(&options));
}

#[test_case("\\(x^2\\) and \\[y^2\\]", "\\(x^2\\) and \\[y^2\\]\n")]
#[test_case("$x^2$ and $$y^2$$", "$x^2$ and $$y^2$$\n")]
fn commonmark_latex_math_with_dollars_enabled(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.math_latex = true;
    options.extension.math_dollars = true;

    commonmark(markdown, cm, Some(&options));
}

#[test_case("This [[url]] that", "This [[url]] that\n")]
#[test_case("This [[url|link label]] that", "This [[url|link label]] that\n")]
#[test_case("[[a\\|b|c\\]d]]", "[[a\\|b|c\\]d]]\n")]
#[test_case("[[a&amp;amp;b]] [[a\\b]]", "[[a&amp;amp;b]] [[a\\\\b]]\n")]
#[test_case("[[a\nb|c\nd]]", "[[a&#10;b|c d]]\n")]
#[test_case("![[a|b]]", "![[a|b]]\n")]
fn commonmark_wikilinks(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.wikilinks_title_before_pipe = true;

    commonmark(markdown, cm, Some(&options));
}

#[test_case("This [[url]] that", "This [[url]] that\n")]
#[test_case("[[url|link label]]", "[[url|link label]]\n")]
#[test_case("[[a\\|b|c\\]d]]", "[[a\\|b|c\\]d]]\n")]
#[test_case("[[a\nb|c\nd]]", "[[a b|c&#10;d]]\n")]
#[test_case("[[a|b *c*]]", "[[a|b \\*c\\*]]\n")]
fn commonmark_wikilinks_title_after_pipe(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;

    commonmark(markdown, cm, Some(&options));
}

#[test]
fn commonmark_wikilinks_in_table() {
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    options.extension.table = true;

    commonmark(
        "| a |\n| - |\n| [[b\\|c]] [[d]] |\n",
        "| a |\n| --- |\n| [[b\\|c]] [[d]] |\n",
        Some(&options),
    );
}

#[test]
fn commonmark_link_url_control_character() {
    commonmark("[x](<a\tb>)\n", "[x](a%09b)\n", None);
}
#[test]
fn commonmark_relist() {
    commonmark(
        concat!("3. one\n", "5. two\n",),
        // Note that right now we always include enough room for up to an user
        // defined number of digits. TODO: Ideally we determine the maximum
        // digit length before getting this far.
        concat!("3. one\n", "4. two\n",),
        None,
    );

    let mut options = Options::default();
    options.extension.tasklist = true;
    commonmark(
        concat!("3. [ ] one\n", "5. [ ] two\n",),
        concat!("3. [ ] one\n", "4. [ ] two\n",),
        Some(&options),
    );
}

#[test_case("> [!note]\n> A note", "> [!NOTE]\n> A note\n")]
#[test_case("> [!note] Title\n> A note", "> [!NOTE] Title\n> A note\n")]
fn commonmark_alerts(markdown: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.alerts = true;

    commonmark(markdown, cm, Some(&options));
}

#[test]
fn commonmark_experimental_minimize() {
    let input = r#"This is some text.

It contains [brackets] which could be important.

It contains #hashes# and !exclamation marks! and * asterisks *, _ underscores _,
the < works >.

Let's include some *important\* _ones\_ too.
"#;

    let expected = r#"This is some text.

It contains \[brackets\] which could be important.

It contains \#hashes\# and \!exclamation marks\! and \* asterisks \*, \_ underscores \_,
the \< works \>.

Let's include some \*important\* \_ones\_ too.
"#;

    let mut options = Options::default();
    commonmark(input, expected, Some(&options));

    options.render.experimental_minimize_commonmark = true;
    commonmark(input, input, Some(&options));
}

#[test]
fn dont_create_autolinks() {
    let input = "a_b@c.d_";

    let mut options = Options::default();
    options.extension.autolink = true;

    let expected = "a\\_b\\@c.d\\_\n";
    commonmark(input, expected, Some(&options));

    commonmark(expected, expected, Some(&options));
}

#[test]
fn minimize_keeps_escaped_char_spans() {
    let input = "\\*a \\<b\\> \\\\ c\\_d\n";

    let mut options = Options::default();
    options.render.experimental_minimize_commonmark = true;
    commonmark(input, "*a <b\\> \\ c_d\n", Some(&options));

    options.render.escaped_char_spans = true;
    commonmark(input, input, Some(&options));

    options.render.escaped_char_spans = false;
    options.parse.escaped_char_spans = true;
    commonmark(input, input, Some(&options));
}

#[test]
fn minimize_keeps_escaped_tags() {
    let mut options = Options::default();
    options.extension.subscript = true;
    options.render.experimental_minimize_commonmark = true;
    commonmark("\\~\\~a\\~\\~\n", "~~a~\\~\n", Some(&options));
}

#[test]
fn dont_wrap_table_cell() {
    let input = r#"| option | description |
| --- | --- |
| -o | Write output to FILE instead of stdout |
| --gfm | Use GFM-style quirks in output HTML, such as not nesting <strong> tags, which otherwise breaks CommonMark compatibility |
"#;
    let mut options = Options::default();
    options.extension.table = true;
    options.render.width = 80;
    commonmark(input, input, Some(&options));
}

#[test]
fn ol_marker_wonk() {
    commonmark(">9)\r\u{b}", "> 9) \n\n&#11;\n", None);
}

#[test_case("**Hello&#32;**")]
#[test_case("**Hello &#32;**")]
#[test_case("*&#32;Hello*")]
#[test_case("*&#32; Hello*")]
#[test_case("*&#32;Hello&#32;*")]
#[test_case("*&#32;&#32;Hello&#32;&#32;*")]
#[test_case("~~Hello&#32;~~")]
#[test_case("_&#9;_")]
fn entity_roundtrips_fooled_by_whitespace(markdown: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    if markdown.contains("~") {
        options.extension.strikethrough = true;
    }
    let root = parse_document(&arena, markdown, &options);
    let mut original_html = String::new();
    html::format_document(root, &options, &mut original_html).unwrap();

    let mut roundtripped = String::new();
    cm::format_document(root, &options, &mut roundtripped).unwrap();
    let roundtripped_root = parse_document(&arena, &roundtripped, &options);
    let mut roundtripped_html = String::new();
    html::format_document(roundtripped_root, &options, &mut roundtripped_html).unwrap();

    assert_eq!(original_html, roundtripped_html);
}

#[test]
fn commonmark_keeps_blank_lines_in_containers_in_tight_lists() {
    commonmark(
        "- > a\n  >\n  > b\n- c\n",
        "- > a\n  > \n  > b\n- c\n",
        None,
    );
    commonmark("- a\n  > b\n- c\n", "- a\n  > b\n- c\n", None);

    let mut options = Options::default();
    options.extension.alerts = true;
    commonmark(
        "1. > [!note]\n   > a\n   >\n   > b\n2. c\n",
        "1. > [!NOTE]\n   > a\n   > \n   > b\n2. c\n",
        Some(&options),
    );
}

#[test]
fn commonmark_prefixes_blank_line_after_block_ending_in_newline() {
    commonmark(
        "> a\n>\n>     code\n> e\n",
        "> a\n> \n>     code\n> \n> e\n",
        None,
    );
    commonmark(
        "> a\n>\n> <div>\n> </div>\n>\n> e\n",
        "> a\n> \n> <div>\n> </div>\n> \n> e\n",
        None,
    );
}

#[track_caller]
fn commonmark_reads_back(input: &str, expected: &str, options: &Options) {
    commonmark(input, expected, Some(options));
    assert_eq!(
        markdown_to_html(expected, options),
        markdown_to_html(input, options)
    );
}

#[test]
fn commonmark_indents_lazy_continuations() {
    let options = Options::default();
    let quotes = "> ".repeat(40);

    commonmark_reads_back(
        &format!("{quotes}a\nb\n"),
        &format!("{quotes}a\n    b\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("10. {quotes}a\nb\n"),
        &format!("10. {quotes}a\n        b\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("> - {quotes}a\nb\n"),
        &format!("> - {quotes}a\n    b\n"),
        &options,
    );
}

#[test]
fn commonmark_lazy_continuations_stay_in_their_paragraph() {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let quotes = "> ".repeat(40);

    commonmark_reads_back(
        &format!("{quotes}a\n{quotes}<b>\n"),
        &format!("{quotes}a\n    <b>\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("{quotes}a <!--\n{quotes}*\n{quotes}-->\n"),
        &format!("{quotes}a <!--\n    *\n    -->\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("- {quotes}a <!--\n  {quotes}*\n  {quotes}-->\n"),
        &format!("- {quotes}a <!--\n      *\n      -->\n"),
        &options,
    );
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn commonmark_lazy_continuations_stay_in_their_paragraph_before_heex() {
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    let quotes = "> ".repeat(40);

    commonmark_reads_back(
        &format!("{quotes}a\n{quotes}{{x}}\n"),
        &format!("{quotes}a\n    {{x}}\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("{quotes}a\n{quotes}<%= x %>\n"),
        &format!("{quotes}a\n{quotes}\n{quotes}<%= x %>\n"),
        &options,
    );
    commonmark_reads_back(
        &format!("{quotes}a {{\n{quotes}{{x}}\n{quotes}}}\n"),
        &format!("{quotes}a {{\n    {{x}}\n    }}\n"),
        &options,
    );
}

#[test_case(
    "- a\n  ***\n",
    "- a\n  _____\n",
    "<ul>\n<li>a\n<hr />\n</li>\n</ul>\n"
)]
#[test_case(
    "- a\n  ***\n  b\n",
    "- a\n  _____\n  b\n",
    "<ul>\n<li>a\n<hr />\nb</li>\n</ul>\n"
)]
#[test_case("- ***\n", "- _____\n", "<ul>\n<li>\n<hr />\n</li>\n</ul>\n")]
#[test_case(
    "- a\n\n  ***\n",
    "- a\n  \n  -----\n",
    "<ul>\n<li>\n<p>a</p>\n<hr />\n</li>\n</ul>\n"
)]
fn commonmark_thematic_break_in_list_item(input: &str, cm: &str, expected: &str) {
    commonmark(input, cm, None);
    html(input, expected);
}

#[test_case("-\n  - -\n", "- - \n    - \n")]
#[test_case("* + - *\n", "- - \n    - - \n")]
#[test_case("- - a\n", "- - a\n")]
#[test_case("- -\n", "- - \n")]
#[test_case("- - - a\n", "- - - a\n")]
#[test_case("- 1. -\n", "- 1. - \n")]
#[test_case("- - - ***\n", "- - - _____\n")]
#[test_case("- b\n  + + -\n", "- b\n  - - \n      - \n")]
#[test_case("- - ***\n", "- - _____\n")]
#[test_case("a\n\n- b\n  - ***\n", "a\n\n- b\n  - _____\n")]
fn commonmark_nested_empty_items_stay_lists(input: &str, cm: &str) {
    commonmark(input, cm, None);
    commonmark(cm, cm, None);
}

#[test_case("-  <?\n  <?\n", "-  <?\n  <?\n")]
#[test_case("-\n\n  <?\n", "- \n<!-- end list -->\n\n  <?\n")]
#[test_case("-   a\n\n  <?\n", "-  a\n\n  <?\n")]
fn commonmark_indented_html_block_stays_after_list(input: &str, cm: &str) {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));

    let arena = Arena::new();
    let last_block = |markdown: &str| {
        let root = parse_document(&arena, markdown, &options);
        match root.last_child().unwrap().data().value {
            NodeValue::HtmlBlock(ref block) => block.literal.clone(),
            ref value => panic!("{value:?}"),
        }
    };
    assert!(last_block(cm) == last_block(input));
}

#[test_case(
    "-\n    - -\n    <?\n",
    "- -  \n     - \n  <!-- end list -->\n    <?\n",
    "  <?\n"
)]
#[test_case(
    "-\n    -\n        <?a\n    <?b\n",
    "- - \n    \n      <?a\n  <!-- end list -->\n    <?b\n",
    "  <?a\n"
)]
fn commonmark_indented_html_block_stays_put_by_bare_bullets(input: &str, cm: &str, literal: &str) {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));

    let arena = Arena::new();
    let depth = |markdown: &str| {
        let root = parse_document(&arena, markdown, &options);
        let block = root
            .descendants()
            .find(|node| match node.data().value {
                NodeValue::HtmlBlock(ref block) => block.literal == literal,
                _ => false,
            })
            .unwrap();
        block.ancestors().count()
    };
    assert!(depth(cm) == depth(input));
}

#[test_case("- a\n  b\n--\n  -|\n", "- a\n  b\n  | \\-- |\n  | --- |\n")]
#[test_case("\\|-\n-|\n", "| \\|- |\n| --- |\n")]
fn commonmark_table_header_of_dashes_stays_header(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.table = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("~~a ~b~ c~~\n", "~~a ~b~ c~~\n")]
#[test_case("~a ~~b~~ c~\n", "~~a ~b~ c~~\n")]
#[test_case("~a ~~b ~c~ d~~ e~\n", "~~a ~b ~~c~~ d~ e~~\n")]
fn commonmark_nested_strikethrough_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("a~b@c.dd e~\n", "&#97;~~<b@c.dd> e~~\n")]
#[test_case("~e b@c.dd~f\n", "~~e <b@c.dd>~~&#102;\n")]
fn commonmark_strikethrough_edged_by_autolink_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.autolink = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case(
    "[^a]:\n    <pre>\n\n[^b]: x\n\na[^a][^b]\n",
    "a[^a][^b]\n\n[^a]:\n    <pre>\n    \n[^b]:\n    x\n"
)]
#[test_case(
    "[^a]:\n    - <?\n\n[^b]: x\n\na[^a][^b]\n",
    "a[^a][^b]\n\n[^a]:\n    - <?\n      \n[^b]:\n    x\n"
)]
fn commonmark_html_block_ending_footnote_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("a[^a]\n\n[^a]: x\n\n<pre>\n", "a[^a]\n\n[^a]:\n    x\n\n<pre>\n")]
#[test_case("[^a]:\n\na[^a]\n<?\n", "a[^a]\n\n[^a]:\n<?\n")]
#[test_case(
    "> a[^a]\n>\n> <!--\n\n[^a]: x\n",
    "> a[^a]\n> \n> <!--\n\n[^a]:\n    x\n"
)]
fn commonmark_footnote_after_open_html_block_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("*a~*~T~*a*\n", "*a\\~*~~&#84;~~*a*\n")]
#[test_case("~l~*~a*\n", "~~&#108;~~*\\~a*\n")]
#[test_case("*F~*~F~d\n", "*F\\~*~~&#70;~~&#100;\n")]
#[test_case("a ~~_b_~~ c\n", "a ~~*b*~~ c\n")]
fn commonmark_emphasis_beside_strikethrough_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("[^a\\b]: x\n\n[^a\\b]\n", "[^a\\b]\n\n[^a\\b]:\n    x\n")]
#[test_case("[^a\\[b]: x\n\n[^a\\[b]\n", "[^a\\[b]\n\n[^a\\[b]:\n    x\n")]
#[test_case("[^a`b]: x\n\n[^a`b]\n", "[^a`b]\n\n[^a`b]:\n    x\n")]
#[test_case("[^<?]: x\n\n[^<?] a\n", "[^<?] a\n\n[^<?]:\n    x\n")]
#[test_case("[^`a]:\n\n[^`a]>\n", "[^`a]\\>\n\n[^`a]:\n")]
fn commonmark_footnote_name_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("*a*_b_\n", "*a*_b_\n")]
#[test_case("*a*__b__\n", "*a*__b__\n")]
#[test_case("__a__*b*\n", "__a__*b*\n")]
#[test_case("*__a__ b*\n", "*__a__ b*\n")]
#[test_case("_O_**@***\n", "_O_**@**\\*\n")]
#[test_case("**_U_*U*__*__\n", "\\*\\*_U_*U*__\\*__\n")]
#[test_case("a*K***b**\n", "&#97;_K_**b**\n")]
fn commonmark_emphasis_beside_underline_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.underline = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("r++~a++\n", "&#114;++\\~a++\n")]
#[test_case("r==~a==\n", "&#114;==\\~a==\n")]
#[test_case("*++a++b*\n", "*++a++b*\n")]
fn commonmark_flanking_of_highlight_and_insert_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.highlight = true;
    options.extension.insert = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("||\n/\\\n||\n", "||\n/\\\n||\n")]
#[test_case("||w\\\n||_\n", "||w\\\n||\\_\n")]
#[test_case("||||\n||||\n", "||||\n||||\n")]
#[test_case("||\\\n||\n", "||\\\n||\n")]
fn commonmark_line_breaks_edging_spoilers_read_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.spoiler = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case(
    "- a\n  | b |\n  | - |\n  |\n  c\n",
    "- a\n  \n  | b |\n  | --- |\n  \n  |\n  c\n"
)]
#[test_case(
    "- a\n  | b |\n  | - |\n  |\n  c\n  -\n",
    "- a\n  \n  | b |\n  | --- |\n  \n  |\n  c\n  ---\n"
)]
#[test_case(
    "| a |\n| - |\n\n|  \n|:\n|||b||\n",
    "| a |\n| --- |\n\n\\|\\\n\\|:\n\\|||b||\n"
)]
fn commonmark_lone_pipe_ending_table_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.spoiler = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("a\n: <?\nb\n", "a\n: <?\nb\n")]
#[test_case("a\n: <?\n\nb\n", "a\n: <?\n  \nb\n")]
#[test_case("a\n: b\n\n  <?\n: c\n\nd\n", "a\n\n: b\n  \n  <?\n: c\n\nd\n")]
fn commonmark_open_html_block_ending_description_details_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.description_lists = true;
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("a\n:\n[^?]:\n:\n:\n", "a\n: \n<!-- end list -->\n\n\\:\n: \n")]
#[test_case(
    "a\n: b\n\n<!-- end list -->\n\nc\n: d\n",
    "a\n: b\n\n<!-- end list -->\n\nc\n: d\n"
)]
fn commonmark_adjoining_description_lists_read_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.description_lists = true;
    options.extension.footnotes = true;
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "shortcodes")]
#[test_case(
    "^[c]:a:\n",
    "[^__inline_1]\u{1f170}\u{fe0f}\n\n[^__inline_1]:\n    c\n"
)]
#[test_case("x[^b] :a:\n\n[^b]: c\n", "x[^b] :a:\n\n[^b]:\n    c\n")]
fn commonmark_shortcode_after_footnote_reference_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.shortcodes = true;
    options.extension.footnotes = true;
    options.extension.inline_footnotes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
    assert_eq!(
        markdown_to_html(cm, &options),
        markdown_to_html(input, &options)
    );
}

#[cfg(feature = "shortcodes")]
#[test_case("^[c]:b:_*_\n")]
#[test_case("^[c]:b:*.d*\n")]
#[test_case("*.d*^[c]:b:\n")]
#[test_case("^[c]*:b:*\n")]
#[test_case("^[c]:b:**:b:**\n")]
fn commonmark_emoji_shortcode_beside_emphasis_reads_back_alike(input: &str) {
    let mut options = Options::default();
    options.extension.shortcodes = true;
    options.extension.footnotes = true;
    options.extension.inline_footnotes = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[cfg(feature = "shortcodes")]
#[test_case("a\\:smile:b\n", "a\\:smile:b\n")]
#[test_case("\\:\\:smile:\n", ":\\:smile:\n")]
#[test_case(":smile\\:\n", "\\:smile:\n")]
#[test_case("a:smile:b\n", "a:smile:b\n")]
#[test_case("12:30:45\n", "12:30:45\n")]
#[test_case("a: b\n", "a: b\n")]
#[test_case("a:\\-1:-1:\n", "a\\:-1:-1:\n")]
#[test_case("a:b:-1:\n", "a:b:-1:\n")]
fn commonmark_text_reading_as_shortcode_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.shortcodes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case("[^a]\n[^a]:\n<S\n", "[^a]\n\n[^a]:\n<S\n")]
#[test_case("[^a]\n[^a]:\n{\n", "[^a]\n\n[^a]:\n{\n")]
#[test_case("[^a]\n[^a]:\n<%\n", "[^a]\n\n[^a]:\n<%\n")]
#[test_case("[^a]\n[^a]:\n<S>\n<S>\n</S>\n", "[^a]\n\n[^a]:\n<S>\n<S>\n</S>\n")]
#[test_case("[^a]\n[^a]:\n<S>\n</S>\n", "[^a]\n\n<S>\n</S>\n\n[^a]:\n")]
fn commonmark_footnote_after_open_heex_block_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.phoenix_heex = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case("K\n\t<K>:\n", "K\n    <K>:\n")]
#[test_case("*<L\n\t> x\n", "\\*<L\n    > x\n")]
#[test_case("a\n<K>b</K> c\n", "a\n<K>b</K> c\n")]
#[test_case("a\n<K/> c\n", "a\n<K/> c\n")]
#[test_case("<K>b</K> c\n", "<K>b</K> c\n")]
#[test_case("a <%=\n  |> b\n%>\n", "a <%=\n  |> b\n%>\n")]
#[test_case("a\n\t{x\ny}\n", "a\n    {x\ny}\n")]
#[test_case("a\n\t<L b={>c\n", "a\n    <L b={>c\n")]
#[test_case("<K/>{\n}\n", "<K/>{\n}\n")]
#[test_case("<N </N><\n", "<N </N><\n")]
#[test_case("<I/>\\\nb\n", "<I/>\\\nb\n")]
#[test_case("<K {a/>b\nc}>\n", "<K {a/>b\nc}>\n")]
#[test_case("<K {a</K>b\nc}>\n", "<K {a</K>b\nc}>\n")]
#[test_case("<K {a/>b}>\n", "<K {a/>b}>\n")]
#[test_case("- {a}\n", "- {a}\n")]
#[test_case("> {a}\n> {b}\n", "> {a}\n> \n> {b}\n")]
#[test_case("- <%= a %>\n", "- <%= a %>\n")]
#[test_case("1. {a\n   b}\n", "1. {a\n   b}\n")]
#[test_case("<K/>\x0b\n", "<K/>&#11;\n")]
#[test_case("<K/>&nbsp;\n", "<K/>\u{a0}\n")]
#[test_case("<K/>&#32;\n", "<K/>&#32;\n")]
#[test_case("<K/>&#9;\n", "<K/>&#9;\n")]
#[test_case("<K/>&#10;\n", "<K/>&#10;\n")]
#[test_case("<K/>&#32;\nb\n", "<K/>&#32;\nb\n")]
#[test_case("<K/> &#32;\n", "<K/> &#32;\n")]
#[test_case("<K>b</K>&#32;\n", "<K>b</K>&#32;\n")]
#[test_case("<K/> <b\nc>\n", "<K/> <b\nc>\n")]
fn commonmark_heex_inline_opening_line_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("- :::d\n  a\n  :::\n- b\n", "- :::d\n  a\n  :::\n- b\n")]
#[test_case("- :::d\n  a\n  :::\n  :\n", "- :::d\n  a\n  :::\n  :\n")]
#[test_case(
    "- :::d\n  ```\n  a\n  ```\n  :::\n- b\n",
    "- :::d\n  \n  ```\n  a\n  ```\n  :::\n- b\n"
)]
#[test_case("- :::d\n  - a\n  :::\n- b\n", "- :::d\n  - a\n  :::\n- b\n")]
#[test_case("- a\n\n  :::d\n  b\n  :::\n", "- a\n  \n  :::d\n  b\n  \n  :::\n")]
#[test_case(":::d\na\n:::\n", ":::d\na\n\n:::\n")]
fn commonmark_block_directive_in_tight_list_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.block_directive = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
    assert_eq!(
        markdown_to_html(cm, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case(":::\n", ":::\n")]
#[test_case("a\n::: \nb\n", "a\n:::\nb\n")]
#[test_case("::\n", "::\n")]
#[test_case(":a\n", ":a\n")]
#[test_case("\\:::d\n", "\\:::d\n")]
#[test_case("\\::: *a*\n", "\\::: *a*\n")]
#[test_case(":::d\n\\:::\n:::\n", ":::d\n\\:::\n\n:::\n")]
#[test_case(":::d\na\n\\:::\nb\n:::\n", ":::d\na\n\\:::\nb\n\n:::\n")]
#[test_case(":::d\n:a\n:::\n", ":::d\n:a\n\n:::\n")]
fn commonmark_block_directive_colons_escaped_where_they_fence(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.block_directive = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
    assert_eq!(
        markdown_to_html(cm, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case(
    "- >>>\n  >>>\n  >>>\n  a\n- b\n",
    "- > \n  <!-- end list -->\n  > a\n- b\n"
)]
#[test_case(
    "- >>>\n  a\n  >>>\n  > [!NOTE]\n  > b\n- c\n",
    "- > a\n  <!-- end list -->\n  > [!NOTE]\n  > b\n- c\n"
)]
#[test_case("a\n: >>>\n  >>>\n  >>>\n", "a\n: > \n  <!-- end list -->\n  > \n")]
#[test_case(">>>\na\n>>>\n>>>\nb\n>>>\n", "> a\n\n> b\n")]
fn commonmark_adjoining_quotes_in_tight_container_read_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.multiline_block_quotes = true;
    options.extension.description_lists = true;
    options.extension.alerts = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case(">[!tIp][\n", "> [!TIP][\n> \n")]
#[test_case(">[!tip]\\+ a\n", "> [!TIP]\\+ a\n> \n")]
#[test_case(">[!tip]a b\n> c\n", "> [!TIP]a b\n> c\n")]
fn commonmark_alert_title_beside_callouts_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.alerts = true;
    options.extension.ofm_callouts = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case(">[!ab]\u{b}\t<D\n", "> [!ab] <D\n")]
fn commonmark_indented_heex_block_in_callout_title_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.ofm_callouts = true;
    options.extension.phoenix_heex = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case(">>>[!tip]\na\n>>>\n", "> [!TIP]Tip\n> a\n")]
#[test_case(">>>>[!warning]", "> [!WARNING]Warning\n> \n")]
#[test_case(">>>[!tip]\u{b}a\nb\n>>>\n", "> [!TIP]&#11;a\n> b\n")]
#[test_case(">[!tip]&nbsp;a\n", "> [!TIP]&#160;a\n> \n")]
fn commonmark_untitled_alert_beside_callouts_stays_an_alert(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.alerts = true;
    options.extension.ofm_callouts = true;
    options.extension.multiline_block_quotes = true;
    commonmark(input, cm, Some(&options));
    assert_eq!(
        markdown_to_html(cm, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case(":::d\n%%\na\n", ":::d\n\n%%\na\n%%\n:::\n")]
#[test_case(":::d\n%%a\n", ":::d\n\n%%a\n%%\n:::\n")]
#[test_case(":::d\n%%\na\n%%\n:::\nb\n", ":::d\n\n%%\na\n%%\n:::\n\nb\n")]
#[test_case(":::d\n:::%\n%%\n:\n", "::::d\n:::%\n\n%%\n:\n%%\n:::\n\n::::\n")]
fn commonmark_block_comment_ending_directive_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.block_directive = true;
    options.extension.ofm_comments = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("- %%x\n\nb\n", "- %%x\n  \n  %%\n\nb\n")]
#[test_case("- %%x\n\n- b\n", "- %%x\n  \n  %%\n\n- b\n")]
#[test_case("- %%x\nb\n", "- %%x\n  %%\n\nb\n")]
#[test_case("- a\n\n  %%x\n\nb\n", "- a\n  \n  %%x\n  \n  %%\n\nb\n")]
#[test_case(":::d\n- %%x\n:::\n", ":::d\n- %%x\n  %%\n\n:::\n")]
#[test_case("- %%x\n", "- %%x\n")]
fn commonmark_unclosed_block_comment_closes_before_later_output(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.block_directive = true;
    options.extension.ofm_comments = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case(":::d\n<!--\n", ":::d\n<!--\n-->\n\n:::\n")]
#[test_case(":::d\n<pre>\n", ":::d\n<pre>\n</pre>\n\n:::\n")]
#[test_case(":::d\n<div>\n", ":::d\n<div>\n\n:::\n")]
#[test_case(":::d\n- <!--\n", ":::d\n- <!--\n:::\n")]
fn commonmark_open_html_block_ending_directive_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.block_directive = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case("-  <X\n  <X\n!\n", "- <X\n<X\n!\n")]
#[test_case("> <K>\n> a\n> </K>\n", "> <K>\n> a\n> </K>\n")]
#[test_case("- <K>\n  a\n  </K>\n- b\n", "- <K>\n  a\n  </K>\n- b\n")]
#[test_case("- a\n\n  {y\n", "- a\n  \n  {y\n")]
#[test_case("-\n   <A\n   *\n- b\n", "- \n   <A\n   *\n- b\n")]
#[test_case("- 6\n  - <C\n", "- 6\n  - <C\n")]
#[test_case("- 6\n\n  -\n    {x}\n", "- 6\n  \n  - {x}\n")]
#[test_case(">>>\n{x\ny\n>>>\n", "> {x\n> y\n")]
#[test_case(":::d\n<K\n", ":::d\n<K\n/>\n\n:::\n")]
#[test_case(":::d\n{\n", ":::d\n{\n}\n\n:::\n")]
#[test_case(":::d\n<K/>\n:::\n", ":::d\n<K/>\n\n:::\n")]
#[test_case(":::d\n- <K\n", ":::d\n- <K\n:::\n")]
fn commonmark_heex_block_in_container_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    options.extension.multiline_block_quotes = true;
    options.extension.block_directive = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case("a D@b.c\n", "a [D\\@b.c](mailto:D@b.c)\n")]
#[test_case("a d@b.c\n", "a <d@b.c>\n")]
#[test_case("a Http://b\n", "a [Http\\://b](Http://b)\n")]
#[test_case("a http://b\n", "a <http://b>\n")]
#[test_case("a <%@b.c>\n", "a [%\\@b.c](mailto:%@b.c)\n")]
#[test_case("a\n\t<%@b.c>\n", "a\n[%\\@b.c](mailto:%@b.c)\n")]
#[test_case("[<PP:/{>]()\n", "\\[[PP\\:/\\{](PP:/{)\\]()\n")]
#[test_case("a\n\t<PP:/{>\n", "a\n[PP\\:/\\{](PP:/{)\n")]
#[test_case("-HTTP://Q\"^\"\n", "\\-[HTTP\\://Q\"^](HTTP://Q\"^)\"\n")]
fn commonmark_autolink_reading_as_heex_tag_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.autolink = true;
    options.extension.phoenix_heex = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("\u{c}^a\n", "\u{c}^a\n")]
#[test_case("- \u{b}^a\n", "- \u{b}^a\n")]
#[test_case("\u{c}a ^b\n", "&#12;a ^b\n")]
#[test_case("8\u{c}^a\n", "8\u{c}^a\n")]
#[test_case("9\t^b\n", "9\t^b\n")]
fn commonmark_block_id_after_form_feed_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.ofm_block_ids = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("[^a]\n\n[^a]:\n%%\n", "[^a]\n\n%%\n%%\n\n[^a]:\n")]
#[test_case("%%\na\n%%\n# b\n", "%%\na\n%%\n\n# b\n")]
#[test_case("%%\na\n%%\n- b\n", "%%\na\n%%\n\n- b\n")]
#[test_case("%%\na\n%%\nb\n", "%%\na\n%%b\n")]
fn commonmark_block_after_block_comment_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.ofm_comments = true;
    options.extension.footnotes = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("a\n ~ $$\n  <?\nb\n", "a\n:  $$\n   $$\n\n  <?\nb\n")]
#[test_case("a\n: ```\n  b\n  ```\n", "a\n: ```\n  b\n  ```\n")]
#[test_case("a\n :  b\n  $$\n", "a\n: b\n\n$$\n$$\n")]
#[test_case("-\n    $$\n    $$\n  c\n", "- $$\n  $$\n  c\n")]
#[test_case("- a\n\n $$\n b\n", "- a\n\n$$\nb\n$$\n")]
fn commonmark_indented_math_block_after_list_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    options.extension.description_lists = true;
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("$$\n\t$$\n", "$$\n\t$$\n$$\n")]
#[test_case("$$\n    $$\n", "$$\n    $$\n$$\n")]
#[test_case("$$\na\n   $$\n", "$$\na\n$$\n")]
fn commonmark_math_block_holding_indented_fence_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("> [!a] * * +\n", "> [!a] - * - \n")]
#[test_case("> [!a] * * * +\n", "> [!a] - * - * \n")]
#[test_case("> [!a] * b\n", "> [!a] - b\n")]
fn commonmark_bare_bullets_in_callout_title_read_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.ofm_callouts = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("- [ ]\n  - a\n", "- [ ]\n  - a\n")]
#[test_case("- [x]\n  - [ ]\n    > a\n", "- [x]\n  - [ ]\n    > a\n")]
#[test_case("- [ ]\n  ```\n  a\n  ```\n", "- [ ]\n  ```\n  a\n  ```\n")]
#[test_case("- [ ]\n  # a\n", "- [ ]\n  # a\n")]
#[test_case("- [ ]\n\n      a\n", "- [ ]\n  \n  ```\n  a\n  ```\n")]
#[test_case("- [ ]\n  - -\n", "- [ ]\n  - - \n")]
#[test_case("- [ ]\n\n  2. a\n- b\n", "- [ ]\n  \n  2. a\n\n- b\n")]
#[test_case("- [ ] a\n  - b\n", "- [ ] a\n  - b\n")]
#[test_case("- a\n- [ ]\n  <!--\n", "- a\n- [ ]\n  <!--\n")]
#[test_case("- [ ]\n\t<!--\n- b\n", "- [ ]\n    <!--\n- b\n")]
#[test_case("- a\n- [ ]\n\n  <b>\n", "- a\n\n- [ ]\n  \n  <b>\n")]
#[test_case("- [ ]\n\n  a\n", "- [ ]\n  \n  a\n")]
#[test_case("- [ ] a\n\n- [ ] b\n", "- [ ] a\n\n- [ ] b\n")]
#[test_case("- [ ] a\n\n  b\n", "- [ ] a\n  \n  b\n")]
#[test_case("- [ ]\n", "- [ ] \n")]
#[test_case("- [ ]\n  - [ ]\n- a\n", "- [ ]\n  - [ ] \n- a\n")]
#[test_case("- a\n- [ ]\n  :::d\n  b\n  :::\n", "- a\n- [ ]\n  :::d\n  b\n  :::\n")]
#[test_case("- a\n- [ ]\n  > [!NOTE]\n  > b\n", "- a\n- [ ]\n  > [!note]\n  > b\n")]
#[test_case(
    "- a\n- [ ]\n  > [!info] t\n  > b\n",
    "- a\n- [ ]\n  > [!info] t\n  > b\n"
)]
#[test_case("- a\n- [ ]\n  %%\n  b\n  %%\n", "- a\n- [ ]\n  %%\n  b\n  %%\n")]
#[test_case("- a\n- [ ]\n  $$\n  b\n  $$\n", "- a\n- [ ]\n  $$\n  b\n  $$\n")]
#[test_case("- a\n- [ ]\n  -# b\n", "- a\n- [ ]\n  -# b\n")]
#[test_case("- a\n- [ ]\n  ***\n", "- a\n- [ ]\n  _____\n")]
#[test_case("- [ ]\n  ***\n  b\n", "- [ ]\n  _____\n  b\n")]
#[test_case("- a\n\n- [ ]\n  ***\n", "- a\n\n- [ ]\n  \n  -----\n")]
#[test_case("- a\n- [ ]\n  b\n  :-\n", "- a\n- [ ]\n  | b |\n  | :-- |\n")]
#[cfg_attr(
    feature = "phoenix_heex",
    test_case("- a\n- [ ]\n   <N\n", "- a\n- [ ]\n   <N\n")
)]
#[cfg_attr(
    feature = "phoenix_heex",
    test_case("- a\n- [ ]\n  {x\n", "- a\n- [ ]\n  {x\n")
)]
#[cfg_attr(
    feature = "phoenix_heex",
    test_case("- a\n- [ ]\n\n  {x}\n", "- a\n\n- [ ]\n  \n  {x}\n")
)]
fn commonmark_task_item_opening_without_paragraph_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.extension.block_directive = true;
    options.extension.alerts = true;
    options.extension.ofm_callouts = true;
    options.extension.ofm_comments = true;
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    options.extension.subtext = true;
    options.extension.table = true;
    #[cfg(feature = "phoenix_heex")]
    {
        options.extension.phoenix_heex = true;
    }
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("_\\\na_\n", "*\\\na*\n")]
#[test_case("[a:b\n](a:b)\n", "[a:b\n](a:b)\n")]
#[test_case("[a:b*c*](a:b)\n", "[a:b*c*](a:b)\n")]
#[test_case("a*\0*\n", "a\\*\u{fffd}\\*\n")]
#[test_case("*\0*a\n", "\\*\u{fffd}\\*a\n")]
#[test_case("*\0*\n", "*\u{fffd}*\n")]
#[test_case("\n\u{feff}a\n", "&#65279;a\n")]
#[test_case("a\n\u{feff}b\n", "a\n\u{feff}b\n")]
#[test_case("a**\u{4}**\n", "a**\u{4}**\n")]
#[test_case("*-_b_*\n", "*-_b_*\n")]
#[test_case("_(*(*(_\n", "*(_(_(*\n")]
#[test_case("**a*_b_*\n", "**a*_b_*\n")]
#[test_case("*_a__*&\n", "*_a_\\_*&\n")]
#[test_case("a\tb \u{c}c\n", "a\tb \u{c}c\n")]
#[test_case("*)\t*@**\n", "*)\t_@_*\n")]
#[test_case("a\t\nb\n", "a\nb\n")]
#[test_case("\\\n<b>\nc\n", "\\\n<b>\nc\n")]
#[test_case("* <?\n)\n", "- <?\n)\n")]
#[test_case("- <pre\np\n", "- <pre\np\n")]
#[test_case("- a\n\n  <!--\n\nb\n", "- a\n  \n  <!--\n  \nb\n")]
#[test_case("> <?\n    c\n", "> <?\n\n```\nc\n```\n")]
#[test_case("> <!--\n\n> a\n", "> <!--\n\n> a\n")]
#[test_case("> - <?\n> a\n", "> - <?\n> a\n")]
#[test_case("- > <?\n\n  a\n", "- > <?\n  \n  a\n")]
#[test_case("- p\n  - <p\n", "- p\n  - <p\n")]
#[test_case("[a <bb:c&#3;d> e](f)\n", "[a <bb:c&#3;d> e](f)\n")]
#[test_case("<bb:c&#3;d>\n", "[bb:c\u{3}d](bb:c%03d)\n")]
#[test_case("[a <bb:c\0&#3;d> e](f)\n", "[a <bb:c\u{fffd}&#3;d> e](f)\n")]
#[test_case("<bb:c\0d>\n", "<bb:c\u{fffd}d>\n")]
#[test_case("- > a\n  >\n  b\n", "- > a\n  > \n  b\n")]
#[test_case("- > - a\n  >\n  b\n", "- > - a\n  > \n  b\n")]
#[test_case("- > a\n\n  b\n", "- > a\n  \n  b\n")]
#[test_case("_*a*:_*\n", "*_a_:*\\*\n")]
#[test_case("_*a*b_\0\n", "_*a*b_\u{fffd}\n")]
#[test_case("&#6;*;*\n", "&#6;*;*\n")]
#[test_case("&#97;*(b)*&#99;\n", "&#97;*(b)*&#99;\n")]
#[test_case("a*b*c\n", "a*b*c\n")]
#[test_case("_a*b*c_\n", "_a*b*c_\n")]
#[test_case("*a *b* c*\n", "*a *b* c*\n")]
#[test_case("**a *b* c**\n", "**a *b* c**\n")]
#[test_case("_a*b*_\n", "_a*b*_\n")]
#[test_case("_*a*b_\n", "_*a*b_\n")]
#[test_case("*_a_ b*\n", "**a* b*\n")]
#[test_case("__a **b**__\n", "**a __b__**\n")]
#[test_case("__a**b**__\n", "__a**b**__\n")]
#[test_case("[a\\\n](b)\n", "[a\\\n](b)\n")]
#[test_case("- -\n\n  a\n", "- - \n  \n  a\n")]
#[test_case("- - a\n  - b\n- c\n", "- - a\n  - b\n- c\n")]
#[test_case("**\u{4}**a\n", "**\u{4}**a\n")]
#[test_case("# <a>\n", "# <a>\n")]
#[test_case("<a>\\\nb\n", "<a>\\\nb\n")]
#[test_case("a\n<a>\\\nb\n", "a\n<a>\\\nb\n")]
fn commonmark_reads_back_alike(input: &str, cm: &str) {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("6*1+\u{fe00}*6\n")]
#[test_case("6*1a\u{fe00}*6\n")]
#[test_case("6**1+\u{fe00}**6\n")]
#[test_case("6*1=\u{fe0e}*6\n")]
fn commonmark_emphasis_closing_after_variation_selector_reads_back_alike(input: &str) {
    let mut options = Options::default();
    options.extension.cjk_friendly_emphasis = true;
    options.extension.insert = true;
    options.extension.highlight = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case(true, "[^[b]](c)\n", "[[^__inline_1] ](c)\n\n[^__inline_1]:\n    b\n")]
#[test_case(
    true,
    "![^[b]](c)\n",
    "\\![[^__inline_1] ](c)\n\n[^__inline_1]:\n    b\n"
)]
#[test_case(true, "[^[b]d](c)\n", "[[^__inline_1]d](c)\n\n[^__inline_1]:\n    b\n")]
#[test_case(false, "[^[b]](c)\n", "[[^__inline_1]](c)\n\n[^__inline_1]:\n    b\n")]
fn commonmark_link_holding_only_footnote_reference_stays_a_link(
    wikilinks: bool,
    input: &str,
    cm: &str,
) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.inline_footnotes = true;
    options.extension.wikilinks_title_after_pipe = wikilinks;
    commonmark(input, cm, Some(&options));

    let arena = Arena::new();
    let root = parse_document(&arena, cm, &options);
    assert!(root.descendants().any(|node| {
        node_matches!(node, NodeValue::Link(..) | NodeValue::Image(..))
            && node
                .first_child()
                .is_some_and(|child| node_matches!(child, NodeValue::FootnoteReference(..)))
    }));
}

#[cfg(all(feature = "attributes", feature = "phoenix_heex"))]
#[test_case("a\n{}\n{}\n===\n")]
#[test_case("# a {} {}\n")]
#[test_case("# {} {}\n")]
#[test_case("# a{}\n")]
#[test_case("# a {b=c} {}\n")]
#[test_case("# a {b=c} {.d}\n")]
fn commonmark_heading_ending_in_heex_expression_keeps_it_from_header_attributes(input: &str) {
    let mut options = Options::default();
    options.extension.header_attributes = true;
    options.extension.phoenix_heex = true;
    options.render.attributes = true;
    options.render.r#unsafe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("\\[a]\n")]
#[test_case("\\(a)\n")]
#[test_case("x \\[a] \\(b) y\n")]
#[test_case("\\[a\\]\n")]
fn commonmark_escaped_bracket_under_latex_math_opens_no_math(input: &str) {
    let mut options = Options::default();
    options.extension.math_latex = true;
    options.parse.escaped_char_spans = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("[[u|a\\|b]]\n")]
#[test_case("[[a\\|b]]\n")]
#[test_case("| a \\| b |\n| --- |\n| c \\| d |\n")]
#[test_case("| a \\\\| b |\n| --- | --- |\n")]
fn commonmark_escaped_pipe_span_keeps_one_backslash(input: &str) {
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    options.extension.table = true;
    options.parse.escaped_char_spans = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("**$*$**1****\n")]
#[test_case("**$a$**1****\n")]
fn commonmark_dollar_math_before_merged_strong_opening_with_a_digit_stays_math(input: &str) {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.render.gfm_quirks = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[cfg(feature = "grid_table")]
#[test_case("+--------+\n| ```    |\n| a  \u{b} |\n+--------+\n")]
#[test_case("+--------+\n| ```    |\n| b  \u{c} |\n+--------+\n")]
fn commonmark_grid_table_code_line_keeps_its_trailing_control_character(input: &str) {
    let mut options = Options::default();
    options.extension.grid_table = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("a\\-\\-b\n")]
#[test_case("a\\-\\-\\-b\n")]
#[test_case("a\\.\\.\\.b\n")]
#[test_case("\\'a\\' \\\"b\\\"\n")]
#[test_case("a&#45;- b.&#46;.\n")]
#[test_case("www.a.b/c--d...e'f\n")]
#[test_case("a - b. c -- d... 'e' \"f\"\n")]
fn commonmark_literal_punctuation_stays_literal_under_smart(input: &str) {
    let mut options = Options::default();
    options.parse.smart = true;
    options.extension.autolink = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- a\n- [`]\n\n  `\n")]
#[test_case("- a\n- [`]\n\n  `b` c\n")]
#[test_case("- a\n\n- [`] b\n")]
#[test_case("- [`] a&#96;b&#96;c\n")]
#[test_case("- a\n\n- [`]\n  b\n")]
#[test_case("- [`]\n  b ``c``\n")]
#[test_case("- [`] a ``b`` c\n")]
fn commonmark_task_item_marked_with_a_backtick_opens_no_code_span(input: &str) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.parse.relaxed_tasklist_matching = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::TaskItem(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- [`] $a$\n")]
#[test_case("- [`] $a``b$\n")]
#[test_case("- [`] *$*$\n")]
fn commonmark_task_item_marked_with_a_backtick_keeps_dollar_math_tight(input: &str) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.extension.math_dollars = true;
    options.extension.math_code = true;
    options.parse.relaxed_tasklist_matching = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::Math(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- [`] <a b=\"``\">c\n")]
#[test_case("- [`] [a](b``c)\n")]
#[test_case("- [`] [a](b \"``\")\n")]
#[test_case("- [`] [[a``b|c]]\n")]
#[test_case("- [`] a[^``]\n\n[^``]: b\n")]
#[cfg_attr(feature = "phoenix_heex", test_case("- [`] {``}\n"))]
fn commonmark_task_item_marked_with_a_backtick_stays_tight_around_longer_runs(input: &str) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.wikilinks_title_after_pipe = true;
    #[cfg(feature = "phoenix_heex")]
    {
        options.extension.phoenix_heex = true;
    }
    options.parse.relaxed_tasklist_matching = true;
    options.render.r#unsafe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::TaskItem(..)))
    );
    assert!(
        !root
            .descendants()
            .any(|node| node_matches!(node, NodeValue::Code(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- <pre>\n- [ ]\n\n  a\n")]
#[test_case("- <pre>\n- <pre>\n- [ ]\n\n  a\n")]
#[test_case("- - <pre>\n- [ ]\n\n  a\n")]
#[test_case("- a\n- <pre>\n- [ ]\n\n  b\n")]
#[test_case("- <pre>\n- [ ]\n\n  a\n- b\n")]
#[test_case("- <pre>\n- [ ] a\n")]
fn commonmark_task_item_after_an_open_html_block_keeps_its_list_loose(input: &str) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::TaskItem(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("0)\n    <p\n")]
#[test_case("1.\n    <div>\n2. b\n")]
#[test_case("a\n\n10.\n      <div>\n")]
fn commonmark_ordered_item_opening_below_its_marker_is_not_padded(input: &str) {
    let mut options = Options::default();
    options.render.ol_width = 5;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::HtmlBlock(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- a\n  - | b |\n    | - |\n")]
#[test_case("- | b |\n  | - |\n")]
#[test_case("1. | b |\n   | - |\n   | c |\n")]
#[test_case("- a\n  1. | b |\n     | - |\n")]
#[test_case("- a\n  - [ ]\n    | b |\n    | - |\n")]
#[test_case("- a\n\n  - | b |\n    | - |\n")]
fn commonmark_table_opening_a_list_item_keeps_its_lists_tight(input: &str) {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.tasklist = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::Table(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("[a]: /b\n\n[\n][a]\n")]
#[test_case("[a]: /b\n\ncccc dddd [ \n ][a] eeee ffff\n")]
fn commonmark_wrapping_keeps_links_when_empty_links_are_ignored(input: &str) {
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    options.render.width = 10;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let links = |root: Node<'_>| {
        root.descendants()
            .filter(|node| node_matches!(node, NodeValue::Link(..)))
            .count()
    };
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        links(parse_document(&arena, &written, &options)),
        links(root)
    );
}

#[test_case("aaaa bbbbb - c\n")]
#[test_case("aaaa bbbbb + c d\n")]
#[test_case("aaaa bbbbb ---\n")]
#[test_case("aaaa bbbbb ===\n")]
#[test_case("aaaa bbbbb # ccc\n")]
#[test_case("aaaa bbbbb 1. ccc\n")]
#[test_case("aaaa bbbbb : ccc\n")]
#[test_case("aaaa bbbbb ::: c\n")]
#[test_case("aaaa bbbbb <div> cccc dddd\n")]
#[test_case("aaaa bbbbb | - |\n")]
#[test_case("<b> aaaa bbbbb ccccc\n")]
#[test_case("aaaa bbbbb *c* **d** `e` [f](g) ~h~ -i :j: $k$\n")]
fn commonmark_wrapping_starts_no_block(input: &str) {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.description_lists = true;
    options.extension.block_directive = true;
    options.extension.math_dollars = true;
    options.extension.subscript = true;
    options.render.width = 10;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let kinds = |root: Node<'_>| {
        root.descendants()
            .map(|node| node.data().value.xml_node_name())
            .filter(|kind| !["text", "softbreak"].contains(kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(parse_document(&arena, &written, &options)),
        kinds(root)
    );
    assert!(written.trim_end().contains('\n'));
}

#[test_case("é é é é é é é é\n", "é é é é é\né é é\n")]
#[test_case("日本 語の テキ スト です\n", "日本 語の テキ\nスト です\n")]
#[test_case("> é é é é é é\n", "> é é é é\n> é é\n")]
#[test_case("a\0 a\0 a\0 a\0\n", "a\u{fffd} a\u{fffd} a\u{fffd}\na\u{fffd}\n")]
fn commonmark_wrapping_counts_code_points(input: &str, expected: &str) {
    let mut options = Options::default();
    options.render.width = 10;
    commonmark(input, expected, Some(&options));
}

#[cfg(feature = "phoenix_heex")]
#[test_case("<A> aaaa bbbbb </A> ccccc ddddd\n")]
#[test_case("<A/> aaaa bbbbb ccccc\n")]
#[test_case("<A-> \\ ,<a</A>a>\\\n")]
#[test_case("- <A> aaaa bbbbb </A> ccccc ddddd\n")]
#[test_case("aaaa\n<A> aaaa bbbbb </A> ccccc ddddd\neeee fffff ggggg\n")]
fn commonmark_wrapping_leaves_line_of_heex_tag_closed_inline(input: &str) {
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    options.render.width = 10;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let kinds = |root: Node<'_>| {
        root.descendants()
            .map(|node| node.data().value.xml_node_name())
            .filter(|kind| !["text", "softbreak"].contains(kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(parse_document(&arena, &written, &options)),
        kinds(root)
    );
}

#[test_case("[^[]: a\n")]
#[test_case("[^a[b]:\n    <pre>\n\nc\n")]
#[test_case("a\n\n[^[]:\n")]
#[test_case("[^{]: a\n")]
#[test_case("[^a\\*`<b]: a\n")]
fn commonmark_left_footnote_definition_without_references_keeps_its_name(input: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.math_latex = true;
    options.parse.leave_footnote_definitions = true;
    options.render.r#unsafe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::FootnoteDefinition(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("- [`] a\\``b\n", "- [`] a&#96;&#96;b\n")]
#[test_case("- [`] \\``\n", "- [`] &#96;&#96;\n")]
#[test_case("- [`] [[\\``]]\n", "- [`] [[``]]\n")]
#[test_case("- [`] a\n- \\`\n", "- [`] a\n- \\`\n")]
fn commonmark_escaped_backtick_after_a_backtick_task_marker_closes_no_code_span(
    input: &str,
    cm: &str,
) {
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.extension.wikilinks_title_after_pipe = true;
    options.parse.relaxed_tasklist_matching = true;
    options.parse.escaped_char_spans = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("| a |\n| --- |\n| [`] |\n")]
#[test_case("| a |\n| --- |\n| [`] | b |\n")]
fn commonmark_task_item_marked_with_a_backtick_stays_in_its_table_cell(input: &str) {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.tasklist = true;
    options.parse.relaxed_tasklist_matching = true;
    options.parse.tasklist_in_table = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(
        root.descendants()
            .any(|node| node_matches!(node, NodeValue::TaskItem(..)))
    );
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("%%\n%%\t<div>\n")]
#[test_case("%%\n%%   <div>\n")]
fn commonmark_html_block_indented_past_a_comment_closer_stays_html(input: &str) {
    let mut options = Options::default();
    options.extension.ofm_comments = true;
    options.render.r#unsafe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(node_matches!(
        root.last_child().unwrap(),
        NodeValue::HtmlBlock(..)
    ));
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);
    assert!(node_matches!(
        reparsed.last_child().unwrap(),
        NodeValue::HtmlBlock(..)
    ));
}

#[test_case("[^a]: %%b\n\nc\n", "[^a]:\n    \n    %%b\n    \n    %%\nc\n")]
#[test_case("[^a]: %%b\n\n# c\n", "[^a]:\n    \n    %%b\n    \n    %%\n# c\n")]
#[test_case(
    "[^a]: %%b\n\n[^c]: d\n",
    "[^a]:\n    \n    %%b\n    \n    %%\n[^c]:\n    d\n"
)]
#[test_case(
    "[^a]:\n    %%\n    b\n    %%\n\nc\n",
    "[^a]:\n    \n    %%\n    b\n    %%\nc\n"
)]
fn commonmark_block_after_a_comment_ending_a_left_footnote_definition_stays_out_of_it(
    input: &str,
    cm: &str,
) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.ofm_comments = true;
    options.parse.leave_footnote_definitions = true;
    commonmark(input, cm, Some(&options));
    commonmark(cm, cm, Some(&options));
}

#[test_case("")]
#[test_case("rust")]
fn commonmark_indented_code_after_a_left_footnote_definition_stays_out_of_it(info: &str) {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.parse.leave_footnote_definitions = true;
    options.parse.default_info_string = (!info.is_empty()).then(|| info.to_string());
    let input = "[^a]:\n[b]: c\n\n    d\n";
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    assert!(node_matches!(
        root.last_child().unwrap(),
        NodeValue::CodeBlock(..)
    ));
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);
    assert!(node_matches!(
        reparsed.last_child().unwrap(),
        NodeValue::CodeBlock(..)
    ));
}

#[test_case("[[&#9;]]\n")]
#[test_case("[[a|&#32;b&#32;]]\n")]
#[test_case("[[&#32;a]]\n")]
fn commonmark_wikilink_label_keeps_its_edge_whitespace(input: &str) {
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    let arena = Arena::new();
    let root = parse_document(&arena, input, &options);
    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    assert_eq!(
        markdown_to_html(&written, &options),
        markdown_to_html(input, &options)
    );
}

#[test_case("*", "", "-     * * *\n", "* ```\n  * * *\n  ```\n")]
#[test_case("*", "rust", "-     * * *\n", "-     * * *\n")]
#[test_case("-", "rust", "*     - -\n", "*     - -\n")]
#[test_case("-", "rust", "*     -\n", "-     -\n")]
#[test_case("+", "rust", "*     + + +\n", "+     + + +\n")]
#[test_case("-", "rust", "- +     -\n", "- *     -\n")]
#[test_case("*", "rust", "- +     *\n", "* -     *\n")]
#[test_case("-", "rust", "- + *     -\n", "- - *     -\n")]
#[test_case("-", "rust", "- 1. +     -\n", "- 1. -     -\n")]
fn commonmark_list_style_changes_only_for_thematic_break(
    bullet: &str,
    default_info_string: &str,
    input: &str,
    expected: &str,
) {
    let mut options = Options::default();
    options.render.list_style = match bullet {
        "-" => ListStyleType::Dash,
        "+" => ListStyleType::Plus,
        _ => ListStyleType::Star,
    };
    options.parse.default_info_string =
        (!default_info_string.is_empty()).then(|| default_info_string.to_string());
    commonmark(input, expected, Some(&options));
    assert_eq!(
        markdown_to_html(expected, &options),
        markdown_to_html(input, &options)
    );
}
