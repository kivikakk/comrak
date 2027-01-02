use ntest::test_case;
use pretty_assertions::assert_eq;

use crate::nodes::{
    AlertType, Ast, CalloutFold, LineColumn, NodeAlert, NodeBlockDirective, NodeBlockId,
    NodeCallout, NodeCode, NodeCodeBlock, NodeComment, NodeCommentBlock, NodeEmph,
    NodeFootnoteDefinition, NodeFootnoteReference, NodeHeading, NodeHtmlBlock, NodeLink, NodeList,
    NodeMath, NodeMathBlock, NodeTable, NodeTableRow, NodeTaskItem, NodeThematicBreak,
    NodeWikiLink, TableAlignment,
};

#[cfg(feature = "attributes")]
use crate::nodes::Attributes;
#[cfg(feature = "shortcodes")]
use crate::nodes::NodeShortCode;
#[cfg(feature = "grid_table")]
use crate::nodes::{GridTableColumn, GridTableSection, NodeGridTable, NodeGridTableCell};
#[cfg(feature = "phoenix_heex")]
use crate::parser::phoenix_heex::{HeexNode, NodeHeexBlock};

use super::*;

fn node<'a>(arena: &'a Arena<'a>, value: NodeValue) -> Node<'a> {
    arena.alloc(Ast::new(value, LineColumn { line: 0, column: 0 }).into())
}

fn tree<'a>(arena: &'a Arena<'a>, value: NodeValue, children: Vec<Node<'a>>) -> Node<'a> {
    let parent = node(arena, value);
    for child in children {
        parent.append(child);
    }
    parent
}

fn text<'a>(arena: &'a Arena<'a>, s: &str) -> Node<'a> {
    node(arena, NodeValue::Text(s.to_string().into()))
}

fn document_paragraph<'a>(arena: &'a Arena<'a>, inlines: Vec<Node<'a>>) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(arena, NodeValue::Paragraph, inlines)],
    )
}

fn link<'a>(arena: &'a Arena<'a>, url: &str, title: &str, label: &str) -> Node<'a> {
    tree(
        arena,
        NodeValue::Link(Box::new(NodeLink::new(url, title))),
        vec![text(arena, label)],
    )
}

fn image<'a>(arena: &'a Arena<'a>, url: &str, title: &str, alt: &str) -> Node<'a> {
    tree(
        arena,
        NodeValue::Image(Box::new(NodeLink::new(url, title))),
        vec![text(arena, alt)],
    )
}

fn at<'a>(root: Node<'a>, location: &[usize]) -> Node<'a> {
    location
        .iter()
        .fold(root, |node, &n| node.children().nth(n).unwrap())
}

#[track_caller]
fn assert_kinds(root: Node<'_>, location: &[usize], kinds: &[&str]) {
    let actual = at(root, location)
        .children()
        .map(|child| child.data().value.xml_node_name())
        .collect::<Vec<_>>();
    assert_eq!(actual, kinds);
}

#[track_caller]
fn assert_block_literal(root: Node<'_>, location: &[usize], expected: &str) {
    let node = at(root, location);
    let ast = node.data();
    let actual = match ast.value {
        NodeValue::CodeBlock(ref ncb) => &ncb.literal,
        NodeValue::HtmlBlock(ref nhb) => &nhb.literal,
        NodeValue::MathBlock(ref nmb) => &nmb.literal,
        ref value => panic!("unexpected {value:?}"),
    };
    assert_eq!(actual, expected);
}

#[track_caller]
fn reparse<'a>(arena: &'a Arena<'a>, root: Node<'a>, options: &Options, cm: &str) -> Node<'a> {
    let mut output = String::new();
    cm::format_document(root, options, &mut output).unwrap();
    compare_strs(&output, cm, "rendered", "<synthetic>");
    parse_document(arena, &output, options)
}

#[test]
fn link_url_entity_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "javascript&#58;alert(1)", "", "t")],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[t](javascript&amp;#58;alert\\(1\\))\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("javascript&#58;alert(1)", ""))),
    );
}

#[test]
fn link_url_named_entity_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "javascript&colon;alert(1)?a=1&b=2&", "", "t")],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[t](javascript&amp;colon;alert\\(1\\)?a=1&amp;b=2&)\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new(
            "javascript&colon;alert(1)?a=1&b=2&",
            "",
        ))),
    );
}

#[test]
fn link_url_entity_after_backslash_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![link(&arena, "\\&#92;(", "", "t")]);

    let reparsed = reparse(&arena, root, &options, "[t](\\\\&amp;#92;\\()\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("\\&#92;(", ""))),
    );
}

#[test]
fn image_url_entity_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![image(&arena, "javascript&#x3a;x", "", "i")]);

    let reparsed = reparse(&arena, root, &options, "![i](javascript&amp;#x3a;x)\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Image(Box::new(NodeLink::new("javascript&#x3a;x", ""))),
    );
}

#[test]
fn link_title_entity_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![link(&arena, "u", "&quot;&amp; & x", "t")]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[t](u \"&amp;quot;&amp;amp; & x\")\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("u", "&quot;&amp; & x"))),
    );
}

#[test]
fn image_title_entity_stays_literal() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![image(&arena, "u", "&lt;", "i")]);

    let reparsed = reparse(&arena, root, &options, "![i](u \"&amp;lt;\")\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Image(Box::new(NodeLink::new("u", "&lt;"))),
    );
}

#[test]
fn image_alt_opening_with_caret_stays_image() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![image(&arena, "b", "", "^a")]);

    let reparsed = reparse(&arena, root, &options, "![\\^a](b)\n");

    assert_kinds(reparsed, &[0], &["image"]);
    assert_kinds(reparsed, &[0, 0], &["text"]);
}

#[test]
fn link_title_stays_title_without_url() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![link(&arena, "", "javascript:x", "t")]);

    let reparsed = reparse(&arena, root, &options, "[t](<> \"javascript:x\")\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("", "javascript:x"))),
    );
}

#[test]
fn image_title_stays_title_without_url() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![image(&arena, "", "u", "i")]);

    let reparsed = reparse(&arena, root, &options, "![i](<> \"u\")\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Image(Box::new(NodeLink::new("", "u"))),
    );
}

#[test]
fn link_url_control_characters_stay_in_url() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![link(&arena, "*\u{3}*\u{7f}", "", "t")]);

    let reparsed = reparse(&arena, root, &options, "[t](*%03*%7F)\n");

    assert_kinds(reparsed, &[0], &["link"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("*%03*%7F", ""))),
    );
}

#[test]
fn link_title_line_endings_stay_in_title() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![link(
            &arena,
            "u",
            "a\n\n[x](javascript:alert(1))\rb\r\n",
            "t",
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[t](u \"a&#10;&#10;[x](javascript:alert(1))&#13;b&#13;&#10;\")\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new(
            "u",
            "a\n\n[x](javascript:alert(1))\rb\r\n",
        ))),
    );
}

#[test]
fn link_title_line_endings_stay_in_title_in_block_quote() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockQuote,
            vec![tree(
                &arena,
                NodeValue::Paragraph,
                vec![image(&arena, "u", "a\r<b", "i")],
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "> ![i](u \"a&#13;\\<b\")\n");

    assert_node_eq(
        reparsed,
        &[0, 0, 0],
        &NodeValue::Image(Box::new(NodeLink::new("u", "a\r<b"))),
    );
}

fn wikilink<'a>(arena: &'a Arena<'a>, url: &str, label: &str) -> Node<'a> {
    tree(
        arena,
        NodeValue::WikiLink(NodeWikiLink::new(url, false)),
        vec![text(arena, label)],
    )
}

#[test]
fn wikilink_url_line_endings_stay_in_url() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    let root = document_paragraph(
        &arena,
        vec![wikilink(&arena, "a\n\n<script>alert(1)</script>\rb", "t")],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[[a&#10;&#10;<script>alert(1)</script>&#13;b|t]]\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new(
            "a\n\n<script>alert(1)</script>\rb",
            false,
        )),
    );
}

#[test]
fn wikilink_url_matching_title_line_endings_stay_in_url() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_before_pipe = true;
    let root = document_paragraph(&arena, vec![wikilink(&arena, "a\n\n# b", "a\n\n# b")]);

    let reparsed = reparse(&arena, root, &options, "[[a&#10;&#10;# b]]\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new("a\n\n# b", false)),
    );
    assert_node_eq(reparsed, &[0, 0, 0], &NodeValue::Text("a\n\n# b".into()));
}

#[test_case("\t", "t", "[[&#9;|t]]\n")]
#[test_case(" a\t", "t", "[[&#32;a&#9;|t]]\n")]
#[test_case(" a", " a", "[[&#32;a|&#32;a]]\n")]
fn wikilink_url_edge_whitespace_stays_in_url(url: &str, label: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    let root = document_paragraph(&arena, vec![wikilink(&arena, url, label)]);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new(url, false)),
    );
}

#[test]
fn code_block_lone_cr_stays_in_block_quote() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockQuote,
            vec![node(
                &arena,
                NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced(
                    "",
                    "x\r<img src=x onerror=alert(1)>\n",
                ))),
            )],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> \n> \n>     x\n>     <img src=x onerror=alert(1)>\n",
    );

    assert_kinds(reparsed, &[], &["block_quote"]);
    assert_kinds(reparsed, &[0], &["code_block"]);
    assert_block_literal(reparsed, &[0, 0], "x\n<img src=x onerror=alert(1)>\n");
}

#[test]
fn indented_code_block_lone_cr_stays_indented() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![node(
            &arena,
            NodeValue::CodeBlock(Box::new(NodeCodeBlock::indented(
                "xyz\r<img src=x onerror=alert(1)>\n",
            ))),
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "    xyz\n    <img src=x onerror=alert(1)>\n",
    );

    assert_kinds(reparsed, &[], &["code_block"]);
    assert_block_literal(reparsed, &[0], "xyz\n<img src=x onerror=alert(1)>\n");
}

#[test]
fn code_block_crlf_stays_in_list_item() {
    let arena = Arena::new();
    let options = Options::default();
    let list = NodeList::bullet(b'-', false);
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::List(list.clone()),
            vec![tree(
                &arena,
                NodeValue::Item(list),
                vec![node(
                    &arena,
                    NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced("", "a\r\n\r\nb\r"))),
                )],
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "- ```\n  a\n  \n  b\n  ```\n");

    assert_kinds(reparsed, &[], &["list"]);
    assert_kinds(reparsed, &[0, 0], &["code_block"]);
    assert_block_literal(reparsed, &[0, 0, 0], "a\n\nb\n");
}

#[test]
fn html_block_lone_cr_stays_in_block_quote() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockQuote,
            vec![node(
                &arena,
                NodeValue::HtmlBlock(NodeHtmlBlock::new("<div>\r\r# x\n")),
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "> <div>\n> \n> # x\n");

    assert_kinds(reparsed, &[], &["block_quote"]);
    assert_kinds(reparsed, &[0], &["html_block", "heading"]);
}

#[test]
fn math_block_lone_cr_stays_in_block_quote() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockQuote,
            vec![node(
                &arena,
                NodeValue::MathBlock(Box::new(NodeMathBlock::new(
                    "x\r<script>alert(1)</script>\r",
                ))),
            )],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> \n> \n> $$\n> x\n> <script>alert(1)</script>\n> $$\n",
    );

    assert_kinds(reparsed, &[], &["block_quote"]);
    assert_kinds(reparsed, &[0], &["math_block"]);
    assert_block_literal(reparsed, &[0, 0], "x\n<script>alert(1)</script>\n");
}

#[test_case("    a", "&#32;   a\n")]
#[test_case(" - a", "&#32;- a\n")]
#[test_case("\ta", "&#9;a\n")]
#[test_case("a  ", "a &#32;\n")]
#[test_case(" ", "&#32;\n")]
fn text_edge_whitespace_stays_in_paragraph(literal: &str, cm: &str) {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![text(&arena, literal)]);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Text(literal.to_string().into()),
    );
}

#[test]
fn text_whitespace_around_line_break_stays_in_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a  "),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, " -"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a &#32;\n&#32;-\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
    assert_node_eq(reparsed, &[0, 0], &NodeValue::Text("a  ".into()));
    assert_node_eq(reparsed, &[0, 2], &NodeValue::Text(" -".into()));
}

fn emph<'a>(arena: &'a Arena<'a>, children: Vec<Node<'a>>) -> Node<'a> {
    tree(arena, NodeValue::Emph(NodeEmph {}), children)
}

fn strong<'a>(arena: &'a Arena<'a>, children: Vec<Node<'a>>) -> Node<'a> {
    tree(arena, NodeValue::Strong(Default::default()), children)
}

#[test]
fn empty_emphasis_is_left_out() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            strong(&arena, vec![text(&arena, "")]),
            emph(&arena, vec![]),
            strong(&arena, vec![emph(&arena, vec![text(&arena, "")])]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "");

    assert_kinds(reparsed, &[], &[]);
}

#[test]
fn inline_html_after_line_break_in_nested_emphasis_stays_inline() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            emph(
                &arena,
                vec![
                    strong(
                        &arena,
                        vec![node(&arena, NodeValue::LineBreak), text(&arena, "")],
                    ),
                    html_inline(&arena, "<??>"),
                    text(&arena, "b"),
                ],
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "&#97;*\\\n    <??>b*\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test_case("t\n: a\n\n- \n", "&#32;\n: a\n\n- \n", "description_list,list")]
#[test_case("t\n:\n\n- \n", "&#32;\n: \n- \n", "description_list,list")]
#[test_case(
    "t\n\n: <?\n\na\n",
    "&#32;\n\n: <?\n  \na\n",
    "description_list,paragraph"
)]
#[test_case(
    "u\n: b\n\nt\n: a\n: c\n",
    "u\n: b\n\n&#32;\n: a\n: c\n",
    "description_list"
)]
fn description_details_without_term_keep_their_item(source: &str, cm: &str, kinds: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.description_lists = true;
    let root = parse_document(&arena, source, &options);
    let term = root
        .descendants()
        .find(|node| matches!(node.data().value, NodeValue::Text(ref text) if text == "t"))
        .unwrap();
    term.data_mut().value = NodeValue::Text("".into());

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &kinds.split(',').collect::<Vec<_>>());
}

#[test]
fn code_block_after_description_list_past_empty_paragraph_stays_code() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.description_lists = true;
    let root = parse_document(&arena, "a\n: b\n\nt\n\n    **c*\n", &options);
    let gap = root
        .descendants()
        .find(|node| matches!(node.data().value, NodeValue::Text(ref text) if text == "t"))
        .unwrap();
    gap.data_mut().value = NodeValue::Text("".into());

    let reparsed = reparse(&arena, root, &options, "a\n: b\n\n```\n**c*\n```\n");

    assert_kinds(reparsed, &[], &["description_list", "code_block"]);
}

#[test]
fn description_term_of_lone_tag_stays_term() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.description_lists = true;
    options.render.r#unsafe = true;
    let root = parse_document(&arena, "t<v>\n: a\n", &options);
    let term = root
        .descendants()
        .find(|node| matches!(node.data().value, NodeValue::Text(ref text) if text == "t"))
        .unwrap();
    term.data_mut().value = NodeValue::Text("".into());

    let reparsed = reparse(&arena, root, &options, "\\<v\\>\n: a\n");

    assert_kinds(reparsed, &[], &["description_list"]);
}

#[test_case("g^g^g@.A", "gg[g\\@.A](mailto:g@.A)\n")]
#[test_case("^a^[b](c)", "a[b](c)\n")]
#[test_case("^a^ [b](c)", "^a^ [b](c)\n")]
#[test_case("^^a^^[b](c)", "a[b](c)\n")]
#[test_case("^^a^ d^[b](c)", "^a^ d[b](c)\n")]
#[test_case("\\^^a^ d\\^[b](c)", "\\^^a^ d\\^[b](c)\n")]
fn superscript_beside_link_never_notes_inline(source: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.superscript = true;
    options.extension.autolink = true;
    let root = parse_document(&arena, source, &options);
    options.extension.inline_footnotes = true;
    options.extension.footnotes = true;

    let reparsed = reparse(&arena, root, &options, cm);

    assert!(
        reparsed
            .descendants()
            .all(|node| !matches!(node.data().value, NodeValue::FootnoteReference(..)))
    );
}

#[test]
fn emphasis_never_reads_back_as_underline() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.underline = true;
    let source = "*********\u{6}*\u{2}* \u{2}*\n\u{6}*N* \u{2}*\n\u{6}*N*\u{6}*N";
    let root = parse_document(&arena, source, &options);
    let mut output = String::new();
    cm::format_document(root, &options, &mut output).unwrap();

    let reparsed = parse_document(&arena, &output, &options);

    assert!(
        reparsed
            .descendants()
            .all(|node| !matches!(node.data().value, NodeValue::Underline))
    );
}

#[test]
fn emphasis_around_empty_text_keeps_nesting() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![emph(
            &arena,
            vec![
                text(&arena, ""),
                emph(&arena, vec![text(&arena, "a")]),
                text(&arena, ""),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "*_a_*\n");

    assert_kinds(reparsed, &[0], &["emph"]);
    assert_kinds(reparsed, &[0, 0], &["emph"]);
}

#[test]
fn emphasis_edge_soft_breaks_stay_in_emphasis() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![emph(
            &arena,
            vec![
                text(&arena, ""),
                node(&arena, NodeValue::SoftBreak),
                text(&arena, "a"),
                node(&arena, NodeValue::SoftBreak),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "*&#10;a&#10;*\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["emph"]);
    assert_node_eq(reparsed, &[0, 0, 0], &NodeValue::Text("\na\n".into()));
}

#[test]
fn heading_of_line_breaks_alone_is_not_a_thematic_break() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Heading(NodeHeading::new(2)),
            vec![text(&arena, ""), node(&arena, NodeValue::SoftBreak)],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "## \n");

    assert_kinds(reparsed, &[], &["heading"]);
}

fn html_inline<'a>(arena: &'a Arena<'a>, literal: &str) -> Node<'a> {
    node(arena, NodeValue::HtmlInline(literal.to_string()))
}

#[test]
fn html_inline_after_line_break_stays_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            html_inline(&arena, "<!-- b -->"),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a\n    <!-- b -->c\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(
        reparsed,
        &[0],
        &["text", "softbreak", "html_inline", "text"],
    );
}

#[test]
fn html_inline_after_line_break_stays_in_paragraph_in_list_item() {
    let arena = Arena::new();
    let options = Options::default();
    let root = parse_document(&arena, "- a\n      <?b?>c\n", &options);

    let reparsed = reparse(&arena, root, &options, "- a\n      <?b?>c\n");

    assert_kinds(
        reparsed,
        &[0, 0, 0],
        &["text", "softbreak", "html_inline", "text"],
    );
}

#[test]
fn html_inline_after_line_break_opening_emphasis_stays_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            emph(
                &arena,
                vec![
                    node(&arena, NodeValue::LineBreak),
                    html_inline(&arena, "<?b?>"),
                    text(&arena, "c"),
                ],
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "&#97;*\\\n    <?b?>c*\n");

    assert_kinds(reparsed, &[0], &["text", "emph"]);
    assert_kinds(reparsed, &[0, 1], &["linebreak", "html_inline", "text"]);
}

#[test]
fn html_inline_after_emphasis_of_line_break_alone_stays_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            emph(&arena, vec![node(&arena, NodeValue::SoftBreak)]),
            html_inline(&arena, "<?b?>"),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\<?b?\\>c\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn strikethrough_of_empty_text_is_not_a_code_fence() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.strikethrough = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::Strikethrough(crate::nodes::NodeStrikethrough::default()),
            vec![text(&arena, "")],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "");

    assert_kinds(reparsed, &[], &[]);
}

#[test_case(":-", "a\n\\:-\n")]
#[test_case("-|-", "a\n\\-|-\n")]
#[test_case("|-", "a\n\\|-\n")]
fn text_line_of_table_delimiters_stays_in_paragraph(line: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, line),
        ],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
}

#[test_case("a www.b.cc", "a www\\.b.cc\n")]
#[test_case("a http://b.cc", "a http\\://b.cc\n")]
#[test_case("a c@b.cc", "a c\\@b.cc\n")]
fn text_reading_as_extended_autolink_stays_text(literal: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.autolink = true;
    let root = document_paragraph(&arena, vec![text(&arena, literal)]);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test_case("||a||", "\\|\\|a\\|\\|\n")]
#[test_case("a ==b== c", "a \\=\\=b\\=\\= c\n")]
#[test_case("a ++b++ c", "a \\+\\+b\\+\\+ c\n")]
fn text_reading_as_delimited_span_stays_text(literal: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.spoiler = true;
    options.extension.highlight = true;
    options.extension.insert = true;
    let root = document_paragraph(&arena, vec![text(&arena, literal)]);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn subscript_beside_strikethrough_delimiters_is_not_a_code_fence() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.subscript = true;
    let strikethrough = || NodeValue::Strikethrough(crate::nodes::NodeStrikethrough::default());
    let subscript = |literal| tree(&arena, NodeValue::Subscript, vec![text(&arena, literal)]);
    let root = document_paragraph(
        &arena,
        vec![
            tree(
                &arena,
                strikethrough(),
                vec![subscript("a"), text(&arena, "b"), subscript("c")],
            ),
            subscript("d"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "~~abc~~d\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn strikethrough_opening_strikethrough_is_not_a_code_fence() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.strikethrough = true;
    let strikethrough = || NodeValue::Strikethrough(crate::nodes::NodeStrikethrough::default());
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            strikethrough(),
            vec![
                tree(&arena, strikethrough(), vec![text(&arena, "a")]),
                text(&arena, "b"),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "~~ab~~\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["strikethrough"]);
}

#[test]
fn html_inline_tag_after_line_break_is_not_indented() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            html_inline(&arena, "<b>"),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a\n<b>c\n");

    assert_kinds(
        reparsed,
        &[0],
        &["text", "softbreak", "html_inline", "text"],
    );
}

#[test]
fn html_inline_line_endings_stay_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            html_inline(&arena, "<!--\n>\r\n- b\rc\n=-->"),
        ],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "a<!--\n    >\n    - b\nc\n    =-->\n",
    );

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_node_eq(
        reparsed,
        &[0, 1],
        &NodeValue::HtmlInline("<!--\n>\n- b\nc\n=-->".to_string()),
    );
}

#[test]
fn html_inline_opening_block_becomes_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![html_inline(&arena, "<p>"), text(&arena, "<script>")],
    );

    let reparsed = reparse(&arena, root, &options, "\\<p\\>\\<script\\>\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn html_inline_after_empty_text_opening_block_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, ""),
            html_inline(&arena, "<?"),
            text(&arena, "a"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\<?a\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn html_inline_tag_alone_on_first_line_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            html_inline(&arena, "<a>"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "b"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\<a\\>\nb\n");

    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
}

#[test]
fn html_inline_tag_over_lines_opening_paragraph_is_kept() {
    let arena = Arena::new();
    let options = Options::default();
    let input = "<a\nb>\nc\n";
    let root = parse_document(&arena, input, &options);

    let reparsed = reparse(&arena, root, &options, input);

    assert_kinds(reparsed, &[0], &["html_inline", "softbreak", "text"]);
}

#[test]
fn html_inline_after_leading_line_break_opening_block_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            node(&arena, NodeValue::SoftBreak),
            html_inline(&arena, "<!-- a -->"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\<\\!-- a --\\>\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn html_inline_tag_opening_paragraph_is_kept() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![html_inline(&arena, "<a>"), text(&arena, "b")]);

    let reparsed = reparse(&arena, root, &options, "<a>b\n");

    assert_kinds(reparsed, &[0], &["html_inline", "text"]);
}

#[test]
fn empty_code_span_renders() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![node(&arena, NodeValue::Code(NodeCode::new("")))],
    );

    let reparsed = reparse(&arena, root, &options, "`  `\n");

    assert_kinds(reparsed, &[0], &["code"]);
}

#[test]
fn empty_code_math_renders() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.math_code = true;
    let root = document_paragraph(
        &arena,
        vec![node(
            &arena,
            NodeValue::Math(NodeMath {
                dollar_math: false,
                ..NodeMath::new("", false)
            }),
        )],
    );

    let reparsed = reparse(&arena, root, &options, "$`  `$\n");

    assert_kinds(reparsed, &[0], &["math"]);
}

#[test]
fn dollar_math_before_digit_past_empty_text_stays_math() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.math_dollars = true;
    let root = document_paragraph(
        &arena,
        vec![
            node(&arena, NodeValue::Math(NodeMath::new("*~*", false))),
            text(&arena, ""),
            text(&arena, "0"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "$*~*$&#48;\n");

    assert_kinds(reparsed, &[0], &["math", "text"]);
}

#[test]
fn code_span_line_endings_become_spaces() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(
                &arena,
                NodeValue::Code(NodeCode::new("x\n<script>alert(1)</script>\r# y\r\n\r\nz")),
            ),
        ],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "a`x <script>alert(1)</script> # y  z`\n",
    );

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_node_eq(
        reparsed,
        &[0, 1],
        &NodeValue::Code(NodeCode {
            num_backticks: 1,
            literal: "x <script>alert(1)</script> # y  z".into(),
        }),
    );
}

#[test]
fn code_span_edge_line_endings_keep_padding() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockQuote,
            vec![tree(
                &arena,
                NodeValue::Paragraph,
                vec![node(&arena, NodeValue::Code(NodeCode::new("\n- x\r")))],
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "> `  - x  `\n");

    assert_kinds(reparsed, &[0], &["paragraph"]);
    assert_node_eq(
        reparsed,
        &[0, 0, 0],
        &NodeValue::Code(NodeCode {
            num_backticks: 1,
            literal: " - x ".into(),
        }),
    );
}

#[test]
fn wrapped_line_after_adjacent_soft_breaks_ends_without_hard_break() {
    let mut options = Options::default();
    options.render.width = 10;
    let arena = Arena::new();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "aaaa bbbb"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, ""),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, ""),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "cccc"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "aaaa bbbb\ncccc\n");

    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
}

#[test]
fn code_span_does_not_wrap() {
    let mut options = Options::default();
    options.render.width = 20;
    options.render.r#unsafe = true;

    commonmark(
        "`aaaaaaaaaaaaaaaaaa <script>alert(1)</script>` b\n",
        "`aaaaaaaaaaaaaaaaaa <script>alert(1)</script>`\nb\n",
        Some(&options),
    );
    commonmark(
        "> `aaaaaaaaaaaaaaaaaa # foo`\n",
        "> `aaaaaaaaaaaaaaaaaa # foo`\n",
        Some(&options),
    );
}

fn math_paragraph<'a>(arena: &'a Arena<'a>, math: NodeMath) -> Node<'a> {
    document_paragraph(
        arena,
        vec![text(arena, "a "), node(arena, NodeValue::Math(math))],
    )
}

fn latex_math(literal: &str, display_math: bool) -> NodeMath {
    NodeMath {
        latex: true,
        ..NodeMath::new(literal, display_math)
    }
}

#[track_caller]
fn assert_math_survives(options: &Options, math: NodeMath, cm: &str, reparsed_math: NodeMath) {
    let arena = Arena::new();
    let root = math_paragraph(&arena, math);

    let reparsed = reparse(&arena, root, options, cm);

    assert_kinds(reparsed, &[0], &["text", "math"]);
    assert_node_eq(reparsed, &[0, 1], &NodeValue::Math(reparsed_math));
}

#[track_caller]
fn assert_math_becomes_text(
    options: &Options,
    literal: &str,
    display_math: bool,
    cm: &str,
    reparsed_text: &str,
) {
    let arena = Arena::new();
    let root = math_paragraph(&arena, NodeMath::new(literal, display_math));

    let reparsed = reparse(&arena, root, options, cm);

    assert_kinds(reparsed, &[0], &["text"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Text(reparsed_text.to_string().into()),
    );
}

#[test]
fn math_with_unescaped_dollar_becomes_text_without_latex() {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.render.r#unsafe = true;

    assert_math_becomes_text(
        &options,
        "x$<img src=x onerror=alert(1)>",
        false,
        "a \\$x\\$\\<img src=x onerror=alert(1)\\>\\$\n",
        "a $x$<img src=x onerror=alert(1)>$",
    );
    assert_math_becomes_text(
        &options,
        "x$$<img src=x onerror=alert(1)>",
        true,
        "a \\$\\$x\\$\\$\\<img src=x onerror=alert(1)\\>\\$\\$\n",
        "a $$x$$<img src=x onerror=alert(1)>$$",
    );
}

#[test]
fn math_with_unescaped_dollar_uses_latex() {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_latex = true;

    assert_math_survives(
        &options,
        NodeMath::new("x$y", false),
        "a \\(x$y\\)\n",
        latex_math("x$y", false),
    );
    assert_math_survives(
        &options,
        NodeMath::new("x$$y", true),
        "a \\[x$$y\\]\n",
        latex_math("x$$y", true),
    );
}

#[test]
fn math_with_latex_closer_becomes_text_without_dollars() {
    let mut options = Options::default();
    options.extension.math_latex = true;
    options.render.r#unsafe = true;

    assert_math_becomes_text(
        &options,
        "x\\)<img src=x onerror=alert(1)>",
        false,
        "a $x\\\\)\\<img src=x onerror=alert(1)\\>$\n",
        "a $x\\)<img src=x onerror=alert(1)>$",
    );
    assert_math_becomes_text(&options, "x\\", true, "a $$x\\\\$$\n", "a $$x\\$$");
}

#[test]
fn math_with_latex_closer_uses_dollars() {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_latex = true;

    assert_math_survives(
        &options,
        latex_math("x\\)y", false),
        "a $x\\)y$\n",
        NodeMath::new("x\\)y", false),
    );
}

#[test_case(false, false, "a $x$\n")]
#[test_case(false, true, "a $$x$$\n")]
#[test_case(true, false, "a \\(x\\)\n")]
#[test_case(true, true, "a \\[x\\]\n")]
fn math_keeps_its_delimiters(latex: bool, display_math: bool, cm: &str) {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_latex = true;
    let math = NodeMath {
        latex,
        ..NodeMath::new("x", display_math)
    };

    assert_math_survives(&options, math.clone(), cm, math);
}

#[test]
fn math_becomes_text_without_math_extensions() {
    let mut options = Options::default();
    options.render.r#unsafe = true;

    assert_math_becomes_text(
        &options,
        "<img src=x onerror=alert(1)>",
        false,
        "a $\\<img src=x onerror=alert(1)\\>$\n",
        "a $<img src=x onerror=alert(1)>$",
    );
}

#[test]
fn math_line_endings_become_spaces() {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.render.r#unsafe = true;

    assert_math_survives(
        &options,
        NodeMath::new("x\n<script>alert(1)</script>\r# y", false),
        "a $x <script>alert(1)</script> # y$\n",
        NodeMath::new("x <script>alert(1)</script> # y", false),
    );
    assert_math_survives(
        &options,
        NodeMath::new("\r\n- x\n\n", true),
        "a $$ - x  $$\n",
        NodeMath::new(" - x  ", true),
    );
}

#[test]
fn display_math_with_escaped_dollar_pair_survives() {
    let mut options = Options::default();
    options.extension.math_dollars = true;

    assert_math_survives(
        &options,
        NodeMath::new("\\$$x", true),
        "a $$\\$$x$$\n",
        NodeMath::new("\\$$x", true),
    );
}

#[test]
fn math_does_not_wrap() {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.render.width = 20;
    options.render.r#unsafe = true;

    commonmark(
        "$aaaaaaaaaaaaaaaaaa <script>alert(1)</script>$ b\n",
        "$aaaaaaaaaaaaaaaaaa <script>alert(1)</script>$\nb\n",
        Some(&options),
    );
}

#[test]
fn autolink_form_kept_when_it_reads_back() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            link(&arena, "http://a?b=1&c=2", "", "http://a?b=1&c=2"),
            text(&arena, " "),
            link(&arena, "mailto:a@b.c", "", "a@b.c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "<http://a?b=1&c=2> <a@b.c>\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("http://a?b=1&c=2", ""))),
    );
    assert_node_eq(
        reparsed,
        &[0, 2],
        &NodeValue::Link(Box::new(NodeLink::new("mailto:a@b.c", ""))),
    );
}

#[test]
fn autolink_form_not_used_when_url_ends_early() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let url = "http://a><img src=x onerror=alert(1)";
    let root = document_paragraph(&arena, vec![link(&arena, url, "", url)]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[http://a\\>\\<img src=x onerror=alert(1)](http://a\\>\\<img%20src=x%20onerror=alert\\(1\\))\n",
    );

    assert_kinds(reparsed, &[0], &["link"]);
    assert_kinds(reparsed, &[0, 0], &["text"]);
    assert_node_eq(reparsed, &[0, 0, 0], &NodeValue::Text(url.into()));
}

#[test]
fn autolink_form_not_used_when_url_has_line_ending() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let url = "http://a\r<script>alert(1)</script>";
    let root = document_paragraph(&arena, vec![link(&arena, url, "", url)]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[http://a&#13;\\<script\\>alert(1)\\</script\\>](http://a%0D\\<script\\>alert\\(1\\)\\</script\\>)\n",
    );

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["link"]);
    assert_node_eq(reparsed, &[0, 0, 0], &NodeValue::Text(url.into()));
}

#[test]
fn autolink_form_not_used_when_url_has_entity() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "http://a&amp;b", "", "http://a&amp;b")],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[http://a\\&amp;b](http://a&amp;amp;b)\n",
    );

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("http://a&amp;b", ""))),
    );
    assert_node_eq(
        reparsed,
        &[0, 0, 0],
        &NodeValue::Text("http://a&amp;b".into()),
    );
}

#[test]
fn autolink_form_not_used_when_mailto_drops() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![link(&arena, "mailto:x:y", "", "x:y")]);

    let reparsed = reparse(&arena, root, &options, "[x:y](mailto:x:y)\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("mailto:x:y", ""))),
    );
}

fn footnote_reference<'a>(arena: &'a Arena<'a>, name: &str) -> Node<'a> {
    node(
        arena,
        NodeValue::FootnoteReference(Box::new(NodeFootnoteReference::new(name))),
    )
}

fn footnote_document<'a>(
    arena: &'a Arena<'a>,
    inlines: Vec<Node<'a>>,
    definition_name: &str,
) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![
            tree(arena, NodeValue::Paragraph, inlines),
            tree(
                arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new(definition_name)),
                vec![tree(arena, NodeValue::Paragraph, vec![text(arena, "d")])],
            ),
        ],
    )
}

fn footnotes_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.render.r#unsafe = true;
    options
}

#[track_caller]
fn assert_footnote_reference(root: Node<'_>, location: &[usize], name: &str) {
    match at(root, location).data().value {
        NodeValue::FootnoteReference(ref nfr) => assert_eq!(nfr.name, name),
        ref value => panic!("unexpected {value:?}"),
    }
}

#[test]
fn footnote_name_with_bracket_becomes_text() {
    let arena = Arena::new();
    let options = footnotes_options();
    let name = "a]<img src=x onerror=alert(1)>";
    let root = footnote_document(&arena, vec![footnote_reference(&arena, name)], name);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\[^a\\]\\<img src=x onerror=alert(1)\\>\\]\n\nd\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Text(format!("[^{name}]").into()),
    );
}

#[test]
fn footnote_reference_without_definition_becomes_text() {
    let arena = Arena::new();
    let options = footnotes_options();
    let name = "a<img/src=x/onerror=alert(1)>";
    let root = document_paragraph(&arena, vec![footnote_reference(&arena, name)]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\[^a\\<img/src=x/onerror=alert(1)\\>\\]\n",
    );

    assert_kinds(reparsed, &[0], &["text"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Text(format!("[^{name}]").into()),
    );
}

#[test]
fn footnotes_become_text_and_blocks_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let name = "<img/src=x/onerror=alert(1)>";
    let root = footnote_document(&arena, vec![footnote_reference(&arena, name)], name);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\[^\\<img/src=x/onerror=alert(1)\\>\\]\n\nd\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn footnote_name_with_spanning_characters_is_escaped() {
    let arena = Arena::new();
    let mut options = footnotes_options();
    options.extension.math_dollars = true;
    let name = "a`b<?c[d$e\\";
    let root = footnote_document(
        &arena,
        vec![footnote_reference(&arena, name), text(&arena, " ` ?> $ x")],
        name,
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^a\\`b\\<?c\\[d\\$e\\\\] \\` ?\\> \\$ x\n\n[^a\\`b\\<?c\\[d\\$e\\\\]:\n    d\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "footnote_definition"]);
    assert_kinds(reparsed, &[0], &["footnote_reference", "text"]);
    assert_footnote_reference(reparsed, &[0, 0], "a\\`b\\<?c\\[d\\$e\\\\");
}

#[test]
fn footnote_name_with_whitespace_stays_footnote() {
    let arena = Arena::new();
    let options = footnotes_options();
    let name = " a b\tc";
    let root = footnote_document(&arena, vec![footnote_reference(&arena, name)], name);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^\u{a0}a\u{a0}b\u{a0}c]\n\n[^\u{a0}a\u{a0}b\u{a0}c]:\n    d\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "footnote_definition"]);
    assert_footnote_reference(reparsed, &[0, 0], " a b c");
}

#[test]
fn footnote_name_opening_a_span_is_escaped_before_its_closer() {
    let arena = Arena::new();
    let options = footnotes_options();
    let name = "a<?b`c";
    let root = footnote_document(
        &arena,
        vec![
            footnote_reference(&arena, name),
            tree(
                &arena,
                NodeValue::Emph(Default::default()),
                vec![text(&arena, "` ?>")],
            ),
        ],
        name,
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^a\\<?b\\`c]*\\` ?\\>*\n\n[^a\\<?b\\`c]:\n    d\n",
    );

    assert_kinds(reparsed, &[0], &["footnote_reference", "emph"]);
}

#[test]
fn unnamed_footnote_definition_stays_out_of_open_html_block() {
    let arena = Arena::new();
    let options = footnotes_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            node(
                &arena,
                NodeValue::HtmlBlock(NodeHtmlBlock {
                    block_type: 3,
                    literal: "  <?\n>".to_string(),
                }),
            ),
            tree(
                &arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new("")),
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "d")])],
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "  <?\n>\n?>\n\nd\n");

    assert_kinds(reparsed, &[], &["html_block", "paragraph"]);
}

#[test]
fn unnamed_footnote_definition_ending_in_open_html_block_follows_named_definitions() {
    let arena = Arena::new();
    let options = footnotes_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            tree(
                &arena,
                NodeValue::Paragraph,
                vec![footnote_reference(&arena, "a")],
            ),
            tree(
                &arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new("")),
                vec![
                    node(
                        &arena,
                        NodeValue::HtmlBlock(NodeHtmlBlock {
                            block_type: 4,
                            literal: "<!X\n".to_string(),
                        }),
                    ),
                    node(&arena, NodeValue::Paragraph),
                ],
            ),
            tree(
                &arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new("a")),
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "d")])],
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "[^a]\n\n[^a]:\n    d\n\n<!X\n");

    assert_kinds(
        reparsed,
        &[],
        &["paragraph", "html_block", "footnote_definition"],
    );
}

#[test]
fn footnote_name_with_bracket_is_text_under_latex_math() {
    let arena = Arena::new();
    let mut options = footnotes_options();
    options.extension.math_latex = true;
    let name = "a[b";
    let root = footnote_document(
        &arena,
        vec![footnote_reference(&arena, name), text(&arena, "]")],
        name,
    );

    let reparsed = reparse(&arena, root, &options, "&#91;^a&#91;b\\]\\]\n\nd\n");

    assert_kinds(reparsed, &[], &["paragraph", "paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn footnote_name_with_paired_backticks_is_kept() {
    let arena = Arena::new();
    let options = footnotes_options();
    let name = "`a`b``c``";
    let root = footnote_document(&arena, vec![footnote_reference(&arena, name)], name);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^`a`b``c``]\n\n[^`a`b``c``]:\n    d\n",
    );

    assert_footnote_reference(reparsed, &[0, 0], name);
}

#[test]
fn footnote_reference_does_not_join_following_text() {
    let arena = Arena::new();
    let options = footnotes_options();
    let root = footnote_document(
        &arena,
        vec![
            footnote_reference(&arena, "x"),
            text(&arena, ": (javascript:alert(1))"),
            footnote_reference(&arena, "x"),
            text(&arena, "(javascript:alert(1))"),
            footnote_reference(&arena, "x"),
            text(&arena, "[x]"),
        ],
        "x",
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^x]\\: (javascript:alert(1))[^x]\\(javascript:alert(1))[^x]\\[x\\]\n\n[^x]:\n    d\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "footnote_definition"]);
    assert_kinds(
        reparsed,
        &[0],
        &[
            "footnote_reference",
            "text",
            "footnote_reference",
            "text",
            "footnote_reference",
            "text",
        ],
    );
}

#[test]
fn footnote_reference_escape_avoids_latex_math() {
    let arena = Arena::new();
    let mut options = footnotes_options();
    options.extension.math_latex = true;
    let root = footnote_document(
        &arena,
        vec![
            footnote_reference(&arena, "x"),
            text(&arena, "(javascript:alert(1)\\)"),
        ],
        "x",
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[^x]&#40;javascript:alert(1)\\\\)\n\n[^x]:\n    d\n",
    );

    assert_kinds(reparsed, &[0], &["footnote_reference", "text"]);
    assert_node_eq(
        reparsed,
        &[0, 1],
        &NodeValue::Text("(javascript:alert(1)\\)".into()),
    );
}

#[test]
fn footnote_name_angle_brackets_escaped_only_when_they_may_span() {
    let arena = Arena::new();
    let options = footnotes_options();
    let names = [
        "\"><script>alert(1)</script>",
        "a<b@c.d",
        "a<http:x>y",
        "a<http:x",
        "a<!x",
    ];
    let labels = [
        "\"><script>alert(1)</script>",
        "a<b@c.d",
        "a<http:x>y",
        "a\\<http:x",
        "a\\<!x",
    ];
    for (name, label) in names.iter().zip(labels) {
        let root = footnote_document(
            &arena,
            vec![footnote_reference(&arena, name), text(&arena, "x>")],
            name,
        );

        let reparsed = reparse(
            &arena,
            root,
            &options,
            &format!("[^{label}]x\\>\n\n[^{label}]:\n    d\n"),
        );

        assert_kinds(reparsed, &[0], &["footnote_reference", "text"]);
        assert_footnote_reference(reparsed, &[0, 0], label);
    }
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn footnote_name_angle_brackets_escaped_with_heex() {
    let arena = Arena::new();
    let mut options = footnotes_options();
    options.extension.phoenix_heex = true;
    let root = footnote_document(&arena, vec![footnote_reference(&arena, "a<b>")], "a<b>");

    let reparsed = reparse(&arena, root, &options, "[^a\\<b>]\n\n[^a\\<b>]:\n    d\n");

    assert_footnote_reference(reparsed, &[0, 0], "a\\<b>");
}

#[test]
fn wikilink_becomes_link_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let url = "<img src=x onerror=alert(1)>";
    let root = document_paragraph(
        &arena,
        vec![wikilink(&arena, url, "t"), wikilink(&arena, url, url)],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[t](\\<img%20src=x%20onerror=alert\\(1\\)\\>)[\\<img src=x onerror=alert(1)\\>](\\<img%20src=x%20onerror=alert\\(1\\)\\>)\n",
    );

    assert_kinds(reparsed, &[0], &["link", "link"]);
    assert_node_eq(reparsed, &[0, 1, 0], &NodeValue::Text(url.into()));
}

#[test]
fn embedded_wikilink_becomes_image_when_disabled() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::WikiLink(NodeWikiLink::new("u", true)),
            vec![text(&arena, "t")],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "![t](u)\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Image(Box::new(NodeLink::new("u", ""))),
    );
}

#[test]
fn wikilink_label_with_non_text_children_becomes_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::WikiLink(NodeWikiLink::new("u", false)),
            vec![
                node(
                    &arena,
                    NodeValue::Code(NodeCode::new("a]]<img src=x onerror=alert(1)>")),
                ),
                tree(
                    &arena,
                    NodeValue::Emph(Default::default()),
                    vec![text(&arena, "b|c")],
                ),
            ],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[[u|a\\]\\]\\<img src=x onerror=alert(1)\\>b\\|c]]\n",
    );

    assert_kinds(reparsed, &[0], &["wikilink"]);
    let label = at(reparsed, &[0, 0]).collect_text();
    assert_eq!(label, "a]]<img src=x onerror=alert(1)>b|c");
}

#[test]
fn wikilink_label_with_non_text_children_becomes_text_in_table() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_before_pipe = true;
    options.extension.table = true;
    options.render.r#unsafe = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Table(Box::new(NodeTable::new(vec![TableAlignment::None]))),
            vec![tree(
                &arena,
                NodeValue::TableRow(NodeTableRow::new(true)),
                vec![tree(
                    &arena,
                    NodeValue::TableCell,
                    vec![tree(
                        &arena,
                        NodeValue::WikiLink(NodeWikiLink::new("u", false)),
                        vec![node(
                            &arena,
                            NodeValue::Code(NodeCode::new("a]]<img src=x onerror=alert(1)>")),
                        )],
                    )],
                )],
            )],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "| [[a\\]\\]\\<img src=x onerror=alert(1)\\>\\|u]] |\n| --- |\n",
    );

    assert_kinds(reparsed, &[0, 0, 0], &["wikilink"]);
    assert_node_eq(
        reparsed,
        &[0, 0, 0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new("u", false)),
    );
}

fn comments_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.ofm_comments = true;
    options.render.r#unsafe = true;
    options
}

#[track_caller]
fn assert_inline_comment(options: &Options, literal: &str, cm: &str, kinds: &[&str]) {
    let arena = Arena::new();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a "),
            node(&arena, NodeValue::CommentInline(NodeComment::new(literal))),
            text(&arena, " b"),
        ],
    );

    let reparsed = reparse(&arena, root, options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], kinds);
}

#[test]
fn inline_comment_kept_when_it_reads_back() {
    assert_inline_comment(
        &comments_options(),
        "x % y",
        "a %%x % y%% b\n",
        &["text", "comment", "text"],
    );
}

#[test]
fn inline_comment_omitted_when_it_cannot_read_back() {
    let options = comments_options();
    for literal in [
        "a%%<img src=x onerror=alert(1)>",
        "x\n<script>alert(1)</script>",
        "x\r<script>alert(1)</script>",
        "x%",
    ] {
        assert_inline_comment(&options, literal, "a  b\n", &["text"]);
    }
}

#[test]
fn inline_comment_omitted_when_disabled() {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    assert_inline_comment(
        &options,
        "<img src=x onerror=alert(1)>",
        "a  b\n",
        &["text"],
    );
}

#[track_caller]
fn assert_multiline_comment(
    options: &Options,
    comment: NodeCommentBlock,
    cm: &str,
    kinds: &[&str],
) {
    let arena = Arena::new();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            node(&arena, NodeValue::MultilineComment(comment)),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")]),
        ],
    );

    let reparsed = reparse(&arena, root, options, cm);

    assert_kinds(reparsed, &[], kinds);
}

#[test]
fn multiline_comment_kept_when_it_reads_back() {
    let options = comments_options();
    assert_multiline_comment(
        &options,
        NodeCommentBlock::new("\na % b\n"),
        "%%\na % b\n%%p\n",
        &["comment", "paragraph"],
    );
    assert_multiline_comment(
        &options,
        NodeCommentBlock {
            closed: false,
            ..NodeCommentBlock::new("\na\n")
        },
        "%%\na\n%%p\n",
        &["comment", "paragraph"],
    );
}

#[test_case("-", "%%\na\n%%\\-\n")]
#[test_case("1. b", "%%\na\n%%1\\. b\n")]
#[test_case("=", "%%\na\n%%\\=\n")]
fn paragraph_glued_to_multiline_comment_stays_paragraph(literal: &str, cm: &str) {
    let arena = Arena::new();
    let options = comments_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            node(
                &arena,
                NodeValue::MultilineComment(NodeCommentBlock::new("\na\n")),
            ),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, literal)]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["comment", "paragraph"]);
}

#[test]
fn spaces_before_omitted_inline_comment_never_break_the_line() {
    let arena = Arena::new();
    let options = comments_options();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "b  "),
            node(&arena, NodeValue::CommentInline(NodeComment::new("\n"))),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a\nb &#32;\nc\n");

    assert_kinds(
        reparsed,
        &[0],
        &["text", "softbreak", "text", "softbreak", "text"],
    );
}

#[test]
fn multiline_comment_omitted_when_it_cannot_read_back() {
    let options = comments_options();
    for literal in [
        "\na%%\n<script>alert(1)</script>\n",
        "%\n<script>alert(1)</script>\n",
        "\na%",
    ] {
        assert_multiline_comment(
            &options,
            NodeCommentBlock::new(literal),
            "p\n",
            &["paragraph"],
        );
    }
}

#[test]
fn multiline_comment_omitted_when_disabled() {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    assert_multiline_comment(
        &options,
        NodeCommentBlock::new("\n<script>alert(1)</script>\n"),
        "p\n",
        &["paragraph"],
    );
}

fn directive_document<'a>(arena: &'a Arena<'a>, info: &str) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(
            arena,
            NodeValue::BlockDirective(Box::new(NodeBlockDirective::new(info))),
            vec![tree(arena, NodeValue::Paragraph, vec![text(arena, "p")])],
        )],
    )
}

#[test]
fn block_directive_info_is_encoded() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.block_directive = true;
    options.render.r#unsafe = true;
    let info = ":x\n<script>alert(1)</script>\r&#58;\\";
    let root = directive_document(&arena, info);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "::: :x&#10;<script>alert(1)</script>&#13;&amp;#58;\\\\\np\n\n:::\n",
    );

    assert_kinds(reparsed, &[], &["block_directive"]);
    assert_kinds(reparsed, &[0], &["paragraph"]);
    assert_node_eq(
        reparsed,
        &[0],
        &NodeValue::BlockDirective(Box::new(NodeBlockDirective {
            fence_length: 3,
            ..NodeBlockDirective::new(info)
        })),
    );
}

#[test]
fn block_directive_becomes_its_children_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = directive_document(&arena, "<img src=x onerror=alert(1)>");

    let reparsed = reparse(&arena, root, &options, "p\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn block_directive_without_info_becomes_its_children() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.block_directive = true;

    for info in ["", " \t", "\n"] {
        let root = directive_document(&arena, info);

        let reparsed = reparse(&arena, root, &options, "p\n");

        assert_kinds(reparsed, &[], &["paragraph"]);
    }
}

#[test]
fn block_directive_without_info_in_callout_title_becomes_its_children() {
    let arena = Arena::new();
    let mut options = callouts_options();
    options.extension.block_directive = true;

    for info in ["", " \t", "\n"] {
        let root = titled_callout_document(
            &arena,
            vec![tree(
                &arena,
                NodeValue::BlockDirective(Box::new(NodeBlockDirective::new(info))),
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "t")])],
            )],
        );

        let reparsed = reparse(&arena, root, &options, "> [!note] t\n> p\n");

        assert_kinds(reparsed, &[0], &["callout_title", "paragraph"]);
        assert_kinds(reparsed, &[0, 0], &["paragraph"]);
    }
}

#[test_case(":", "::d", "\\:::d\n")]
#[test_case("::", ":", "\\:::\n")]
fn colon_run_split_across_texts_reads_back_alike(first: &str, second: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.block_directive = true;
    let root = document_paragraph(&arena, vec![text(&arena, first), text(&arena, second)]);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
}

fn directive_or_children<'a>(
    arena: &'a Arena<'a>,
    info: Option<&str>,
    children: Vec<Node<'a>>,
) -> Vec<Node<'a>> {
    match info {
        Some(info) => vec![tree(
            arena,
            NodeValue::BlockDirective(Box::new(NodeBlockDirective::new(info))),
            children,
        )],
        None => children,
    }
}

fn paragraph<'a>(arena: &'a Arena<'a>, s: &str) -> Node<'a> {
    tree(arena, NodeValue::Paragraph, vec![text(arena, s)])
}

fn open_html_comment<'a>(arena: &'a Arena<'a>) -> Node<'a> {
    node(
        arena,
        NodeValue::HtmlBlock(NodeHtmlBlock {
            block_type: 2,
            literal: "<!--\n".to_string(),
        }),
    )
}

fn tight_items<'a>(arena: &'a Arena<'a>, items: Vec<Vec<Node<'a>>>) -> Node<'a> {
    tree(
        arena,
        NodeValue::List(NodeList {
            tight: true,
            bullet_char: b'-',
            ..Default::default()
        }),
        items
            .into_iter()
            .map(|children| tree(arena, NodeValue::Item(NodeList::default()), children))
            .collect(),
    )
}

#[track_caller]
fn assert_unwritten_directive_writes_its_children(
    build: for<'a> fn(&'a Arena<'a>, Option<&str>) -> Node<'a>,
) {
    for (block_directive, info) in [(true, ""), (true, " \t"), (false, "d")] {
        let mut options = Options::default();
        options.extension.block_directive = block_directive;
        options.extension.ofm_comments = true;
        options.extension.table = true;
        options.render.r#unsafe = true;
        let arena = Arena::new();
        let mut wrapped = String::new();
        cm::format_document(build(&arena, Some(info)), &options, &mut wrapped).unwrap();
        let mut hoisted = String::new();
        cm::format_document(build(&arena, None), &options, &mut hoisted).unwrap();

        assert_eq!(wrapped, hoisted);
    }
}

#[test]
fn unwritten_block_directive_closes_no_raw_block() {
    assert_unwritten_directive_writes_its_children(|arena, info| {
        tree(
            arena,
            NodeValue::Document,
            directive_or_children(arena, info, vec![open_html_comment(arena)]),
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        tree(
            arena,
            NodeValue::Document,
            directive_or_children(
                arena,
                info,
                vec![node(
                    arena,
                    NodeValue::MultilineComment(NodeCommentBlock {
                        closed: false,
                        ..NodeCommentBlock::new("x")
                    }),
                )],
            ),
        )
    });
}

#[test]
fn unwritten_block_directive_ends_list_items() {
    assert_unwritten_directive_writes_its_children(|arena, info| {
        tree(
            arena,
            NodeValue::Document,
            vec![tight_items(
                arena,
                vec![
                    [
                        vec![paragraph(arena, "a")],
                        directive_or_children(arena, info, vec![open_html_comment(arena)]),
                    ]
                    .concat(),
                    vec![paragraph(arena, "b")],
                ],
            )],
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        tree(
            arena,
            NodeValue::Document,
            vec![
                tight_items(
                    arena,
                    vec![
                        [
                            vec![paragraph(arena, "a")],
                            directive_or_children(arena, info, vec![open_html_comment(arena)]),
                        ]
                        .concat(),
                    ],
                ),
                paragraph(arena, "q"),
            ],
        )
    });
}

fn item_leading<'a>(
    arena: &'a Arena<'a>,
    item: NodeValue,
    info: Option<&str>,
    lead: Node<'a>,
) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(
            arena,
            NodeValue::List(NodeList {
                tight: true,
                bullet_char: b'-',
                ..Default::default()
            }),
            vec![tree(
                arena,
                item,
                directive_or_children(arena, info, vec![lead]),
            )],
        )],
    )
}

#[test]
fn unwritten_block_directive_follows_item_marker() {
    assert_unwritten_directive_writes_its_children(|arena, info| {
        item_leading(
            arena,
            NodeValue::TaskItem(NodeTaskItem::new(None)),
            info,
            paragraph(arena, "a"),
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        item_leading(
            arena,
            NodeValue::TaskItem(NodeTaskItem::new(None)),
            info,
            node(arena, NodeValue::ThematicBreak(NodeThematicBreak {})),
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        item_leading(
            arena,
            NodeValue::Item(NodeList::default()),
            info,
            node(arena, NodeValue::ThematicBreak(NodeThematicBreak {})),
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        item_leading(
            arena,
            NodeValue::Item(NodeList::default()),
            info,
            tree(
                arena,
                NodeValue::Table(Box::new(NodeTable::new(vec![TableAlignment::None]))),
                vec![tree(
                    arena,
                    NodeValue::TableRow(NodeTableRow::new(true)),
                    vec![tree(arena, NodeValue::TableCell, vec![text(arena, "a")])],
                )],
            ),
        )
    });
    assert_unwritten_directive_writes_its_children(|arena, info| {
        item_leading(
            arena,
            NodeValue::Item(NodeList::default()),
            info,
            node(
                arena,
                NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                    literal: "-\n".into(),
                    ..NodeCodeBlock::default()
                })),
            ),
        )
    });
}

#[test]
fn unwritten_block_directive_does_not_lengthen_fences() {
    assert_unwritten_directive_writes_its_children(|arena, info| {
        tree(
            arena,
            NodeValue::Document,
            vec![tree(
                arena,
                NodeValue::BlockDirective(Box::new(NodeBlockDirective::new("o"))),
                directive_or_children(
                    arena,
                    info,
                    vec![tree(
                        arena,
                        NodeValue::BlockDirective(Box::new(NodeBlockDirective::new("i"))),
                        vec![paragraph(arena, "p")],
                    )],
                ),
            )],
        )
    });
}

fn callout_document<'a>(arena: &'a Arena<'a>, callout: NodeCallout) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(
            arena,
            NodeValue::Callout(Box::new(callout)),
            vec![
                tree(
                    arena,
                    NodeValue::CalloutTitle,
                    vec![tree(arena, NodeValue::Paragraph, vec![text(arena, "t")])],
                ),
                tree(arena, NodeValue::Paragraph, vec![text(arena, "p")]),
            ],
        )],
    )
}

#[track_caller]
fn assert_callout_falls_back(options: &Options, callout: NodeCallout) {
    let arena = Arena::new();
    let root = callout_document(&arena, callout);

    let reparsed = reparse(&arena, root, options, "> t\n> \n> p\n");

    assert_kinds(reparsed, &[], &["block_quote"]);
    assert_kinds(reparsed, &[0], &["paragraph", "paragraph"]);
}

fn callouts_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.ofm_callouts = true;
    options.render.r#unsafe = true;
    options
}

#[test]
fn callout_header_kept_when_it_reads_back() {
    let arena = Arena::new();
    let options = callouts_options();
    let callout = NodeCallout::new("note", Some("m&#58;".into()), CalloutFold::Collapsed);
    let root = callout_document(&arena, callout.clone());

    let reparsed = reparse(&arena, root, &options, "> [!note|m&#58;]- t\n> p\n");

    assert_kinds(reparsed, &[], &["callout"]);
    assert_kinds(reparsed, &[0], &["callout_title", "paragraph"]);
    assert_node_eq(reparsed, &[0], &NodeValue::Callout(Box::new(callout)));
}

#[test]
fn callout_title_opening_with_inline_html_stays_a_paragraph() {
    let arena = Arena::new();
    let options = callouts_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Callout(Box::new(NodeCallout::new("note", None, CalloutFold::None))),
            vec![tree(
                &arena,
                NodeValue::CalloutTitle,
                vec![tree(
                    &arena,
                    NodeValue::Paragraph,
                    vec![
                        node(&arena, NodeValue::HtmlInline("<div>".into())),
                        text(&arena, "b"),
                    ],
                )],
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "> [!note] \\<div\\>b\n");

    assert_kinds(reparsed, &[0], &["callout_title"]);
    assert_kinds(reparsed, &[0, 0], &["paragraph"]);
    assert_kinds(reparsed, &[0, 0, 0], &["text"]);
}

#[test]
fn callout_type_closing_bracket_falls_back() {
    assert_callout_falls_back(
        &callouts_options(),
        NodeCallout::new("x]<img src=x onerror=alert(1)>", None, CalloutFold::None),
    );
}

#[test]
fn callout_metadata_closing_bracket_falls_back() {
    assert_callout_falls_back(
        &callouts_options(),
        NodeCallout::new(
            "note",
            Some("x]<img src=x onerror=alert(1)>".into()),
            CalloutFold::None,
        ),
    );
}

#[test]
fn callout_metadata_line_ending_falls_back() {
    for metadata in ["a\nb", "a\rb"] {
        assert_callout_falls_back(
            &callouts_options(),
            NodeCallout::new("note", Some(metadata.into()), CalloutFold::None),
        );
    }
}

#[test]
fn callout_becomes_block_quote_when_disabled() {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    assert_callout_falls_back(&options, NodeCallout::new("note", None, CalloutFold::None));
}

#[test]
fn alert_becomes_block_quote_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Alert(Box::new(NodeAlert::new(
                AlertType::Note,
                Some("<img src=x onerror=alert(1)>".into()),
            ))),
            vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")])],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> \\<img src=x onerror=alert(1)\\>\n> \n> p\n",
    );

    assert_kinds(reparsed, &[], &["block_quote"]);
    assert_kinds(reparsed, &[0], &["paragraph", "paragraph"]);
    assert_kinds(reparsed, &[0, 0], &["text"]);
}

#[test]
fn alert_default_title_used_when_disabled() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Alert(Box::new(NodeAlert::new(AlertType::Warning, None))),
            vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")])],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "> Warning\n> \n> p\n");

    assert_kinds(reparsed, &[], &["block_quote"]);
}

#[test]
fn callout_title_indented_code_stays_on_one_line() {
    let arena = Arena::new();
    let options = callouts_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Callout(Box::new(NodeCallout::new("note", None, CalloutFold::None))),
            vec![
                tree(
                    &arena,
                    NodeValue::CalloutTitle,
                    vec![node(
                        &arena,
                        NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                            literal: "a\n<script>alert(1)</script>\n".into(),
                            ..NodeCodeBlock::default()
                        })),
                    )],
                ),
                tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")]),
            ],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> [!note]     a <script>alert(1)</script>\n> p\n",
    );

    assert_kinds(reparsed, &[], &["callout"]);
    assert_kinds(reparsed, &[0], &["callout_title", "paragraph"]);
    assert_kinds(reparsed, &[0, 0], &["code_block"]);
}

fn front_matter_document<'a>(arena: &'a Arena<'a>, front_matter: &str) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![
            node(arena, NodeValue::FrontMatter(front_matter.into())),
            tree(arena, NodeValue::Paragraph, vec![text(arena, "p")]),
        ],
    )
}

fn front_matter_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".into());
    options.render.r#unsafe = true;
    options
}

#[test]
fn front_matter_kept_when_it_reads_back() {
    for (front_matter, cm) in [
        ("---\na: 1\n---\n", "---\na: 1\n---\np\n"),
        ("---\na: 1\n---\n\n", "---\na: 1\n---\n\np\n"),
        ("---\n---\n", "---\n---\np\n"),
    ] {
        let arena = Arena::new();
        let options = front_matter_options();
        let root = front_matter_document(&arena, front_matter);

        let reparsed = reparse(&arena, root, &options, cm);

        assert_kinds(reparsed, &[], &["frontmatter", "paragraph"]);
        assert_node_eq(reparsed, &[0], &NodeValue::FrontMatter(front_matter.into()));
    }
}

#[test]
fn front_matter_without_line_ending_ends_its_line() {
    let arena = Arena::new();
    let options = front_matter_options();
    let root = front_matter_document(&arena, "---\na: 1\n---");

    let reparsed = reparse(&arena, root, &options, "---\na: 1\n---\np\n");

    assert_kinds(reparsed, &[], &["frontmatter", "paragraph"]);
    assert_node_eq(
        reparsed,
        &[0],
        &NodeValue::FrontMatter("---\na: 1\n---\n".into()),
    );
}

#[test]
fn front_matter_omitted_when_it_cannot_read_back() {
    for front_matter in [
        "---\na\n---\n<script>alert(1)</script>\n",
        "<script>alert(1)</script>\n",
        "---\n<script>alert(1)</script>\n",
        "+++\na\n+++\n",
        "\u{feff}---\na\n---\n",
    ] {
        let arena = Arena::new();
        let options = front_matter_options();
        let root = front_matter_document(&arena, front_matter);

        let reparsed = reparse(&arena, root, &options, "p\n");

        assert_kinds(reparsed, &[], &["paragraph"]);
    }
}

#[test]
fn front_matter_omitted_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = front_matter_document(&arena, "---\n<script>alert(1)</script>\n---\n");

    let reparsed = reparse(&arena, root, &options, "p\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

fn front_matter_delimiter_options(delimiter: &str) -> Options<'static> {
    let mut options = front_matter_options();
    options.extension.front_matter_delimiter = Some(delimiter.into());
    options
}

#[test]
fn leading_thematic_breaks_do_not_become_front_matter() {
    let arena = Arena::new();
    let options = front_matter_delimiter_options("-----");
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            node(&arena, NodeValue::ThematicBreak(NodeThematicBreak {})),
            node(&arena, NodeValue::ThematicBreak(NodeThematicBreak {})),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\n-----\n\n-----\n\np\n");

    assert_kinds(
        reparsed,
        &[],
        &["thematic_break", "thematic_break", "paragraph"],
    );
}

#[test]
fn leading_paragraph_does_not_become_front_matter() {
    let arena = Arena::new();
    let options = front_matter_delimiter_options("abc");
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "abc"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "abc"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\nabc\na\nabc\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(
        reparsed,
        &[0],
        &["text", "softbreak", "text", "softbreak", "text"],
    );
}

#[test]
fn leading_empty_fence_does_not_become_front_matter() {
    let arena = Arena::new();
    let options = front_matter_delimiter_options("```");
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![node(
            &arena,
            NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced("", ""))),
        )],
    );

    let reparsed = reparse(&arena, root, &options, "\n```\n```\n");

    assert_kinds(reparsed, &[], &["code_block"]);
}

#[test]
fn front_matter_omitted_when_not_first() {
    let arena = Arena::new();
    let options = front_matter_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "p")]),
            node(
                &arena,
                NodeValue::FrontMatter("---\n<script>alert(1)</script>\n---\n".into()),
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "p\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

fn block_id_document<'a>(arena: &'a Arena<'a>, name: &str) -> Node<'a> {
    document_paragraph(
        arena,
        vec![
            text(arena, "a "),
            node(arena, NodeValue::BlockId(Box::new(NodeBlockId::new(name)))),
        ],
    )
}

fn block_ids_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.ofm_block_ids = true;
    options.render.r#unsafe = true;
    options
}

#[test]
fn block_id_kept_when_it_reads_back() {
    let arena = Arena::new();
    let options = block_ids_options();
    let root = block_id_document(&arena, "x-1");

    let reparsed = reparse(&arena, root, &options, "a ^x-1\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text", "block_id"]);
    assert_node_eq(
        reparsed,
        &[0, 1],
        &NodeValue::BlockId(Box::new(NodeBlockId::new("x-1"))),
    );
}

#[test]
fn block_id_becomes_text_when_it_cannot_read_back() {
    let arena = Arena::new();
    let options = block_ids_options();
    let root = block_id_document(&arena, "x <img src=x onerror=alert(1)>");

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "a \\^x \\<img src=x onerror=alert(1)\\>\n",
    );

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn block_id_becomes_text_when_empty() {
    let arena = Arena::new();
    let options = block_ids_options();
    let root = block_id_document(&arena, "");

    let reparsed = reparse(&arena, root, &options, "a \\^\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn block_id_becomes_text_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = block_id_document(&arena, "x <img src=x onerror=alert(1)>");

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "a \\^x \\<img src=x onerror=alert(1)\\>\n",
    );

    assert_kinds(reparsed, &[0], &["text"]);
}

#[cfg(feature = "shortcodes")]
fn shortcodes_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.shortcodes = true;
    options.render.r#unsafe = true;
    options
}

#[cfg(feature = "shortcodes")]
#[test]
fn shortcode_kept_when_it_reads_back() {
    let arena = Arena::new();
    let options = shortcodes_options();
    let shortcode = NodeShortCode::resolve("rabbit").unwrap();
    let root = document_paragraph(
        &arena,
        vec![node(
            &arena,
            NodeValue::ShortCode(Box::new(shortcode.clone())),
        )],
    );

    let reparsed = reparse(&arena, root, &options, ":rabbit:\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::ShortCode(Box::new(shortcode)),
    );
}

#[cfg(feature = "shortcodes")]
#[test]
fn shortcode_becomes_emoji_text_when_it_cannot_read_back() {
    for code in ["x:<img src=x onerror=alert(1)>", "rabbit"] {
        let arena = Arena::new();
        let options = shortcodes_options();
        let root = document_paragraph(
            &arena,
            vec![node(
                &arena,
                NodeValue::ShortCode(Box::new(NodeShortCode::new(
                    code,
                    "<img src=x onerror=alert(1)>",
                ))),
            )],
        );

        let reparsed = reparse(&arena, root, &options, "\\<img src=x onerror=alert(1)\\>\n");

        assert_kinds(reparsed, &[0], &["text"]);
    }
}

#[cfg(feature = "shortcodes")]
#[test]
fn shortcode_becomes_emoji_text_when_disabled() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![node(
            &arena,
            NodeValue::ShortCode(Box::new(NodeShortCode::resolve("rabbit").unwrap())),
        )],
    );

    let reparsed = reparse(&arena, root, &options, "🐰\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn escaped_tag_becomes_text_when_known() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.spoiler = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::EscapedTag("|"),
            vec![text(&arena, "a")],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "\\|a\\|\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn escaped_tag_becomes_text_when_unknown() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::EscapedTag("<img src=x onerror=alert(1)>"),
            vec![text(&arena, "a")],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\<img src=x onerror=alert(1)\\>a\\<img src=x onerror=alert(1)\\>\n",
    );

    assert_kinds(reparsed, &[0], &["text"]);
}

fn escaped<'a>(arena: &'a Arena<'a>, children: Vec<Node<'a>>) -> Node<'a> {
    tree(arena, NodeValue::Escaped, children)
}

#[test]
fn escaped_kept_when_it_reads_back() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.escaped_char_spans = true;
    let root = document_paragraph(&arena, vec![escaped(&arena, vec![text(&arena, "*")])]);

    let reparsed = reparse(&arena, root, &options, "\\*\n");

    assert_kinds(reparsed, &[0], &["escaped"]);
    assert_kinds(reparsed, &[0, 0], &["text"]);
}

#[test]
fn escaped_becomes_text_when_it_cannot_read_back() {
    for (children, cm) in [
        (
            vec!["x<img src=x onerror=alert(1)>"],
            "a\\&x\\<img src=x onerror=alert(1)\\>\n",
        ),
        (
            vec!["<", "img src=x onerror=alert(1)>"],
            "a&\\<img src=x onerror=alert(1)\\>\n",
        ),
        (vec!["amp;"], "a\\&amp;\n"),
        (vec![], "a&\n"),
    ] {
        let arena = Arena::new();
        let mut options = Options::default();
        options.render.r#unsafe = true;
        let children = children.into_iter().map(|s| text(&arena, s)).collect();
        let root = document_paragraph(&arena, vec![text(&arena, "a&"), escaped(&arena, children)]);

        let reparsed = reparse(&arena, root, &options, cm);

        assert_kinds(reparsed, &[0], &["text"]);
    }
}

#[test]
fn escaped_in_wikilink_label_keeps_pipes_escaped() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::WikiLink(NodeWikiLink::new("u", false)),
            vec![escaped(&arena, vec![text(&arena, "x|javascript:alert(1)")])],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "[[u|x\\|javascript:alert(1)]]\n");

    assert_kinds(reparsed, &[0], &["wikilink"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new("u", false)),
    );
}

#[test]
fn escaped_in_wikilink_url_label_becomes_url_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.wikilinks_title_after_pipe = true;
    let root = document_paragraph(
        &arena,
        vec![tree(
            &arena,
            NodeValue::WikiLink(NodeWikiLink::new("a]]b", false)),
            vec![escaped(&arena, vec![text(&arena, "a]]b")])],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "[[a\\]\\]b]]\n");

    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::WikiLink(NodeWikiLink::new("a]]b", false)),
    );
}

#[cfg(feature = "attributes")]
fn attributed_link<'a>(arena: &'a Arena<'a>, attrs: Attributes) -> Node<'a> {
    let link = link(arena, "/u", "", "a");
    link.data_mut().attrs = Some(Box::new(attrs));
    document_paragraph(arena, vec![link])
}

#[cfg(feature = "attributes")]
fn link_attributes_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.link_attributes = true;
    options.render.r#unsafe = true;
    options
}

#[cfg(feature = "attributes")]
#[test]
fn attribute_pairs_dropped_when_their_keys_cannot_read_back() {
    let arena = Arena::new();
    let options = link_attributes_options();
    let root = attributed_link(
        &arena,
        Attributes {
            id: None,
            classes: vec![String::new(), "c".into()],
            pairs: vec![
                ("x}<img src=x onerror=alert(1)>".into(), "v".into()),
                ("".into(), "v".into()),
                ("1k".into(), "v".into()),
                ("ID".into(), "v".into()),
                ("class".into(), "v".into()),
                ("k".into(), "<v>".into()),
            ],
        },
    );

    let reparsed = reparse(&arena, root, &options, "[a](/u){.c k=\"<v>\"}\n");

    assert_kinds(reparsed, &[0], &["link"]);
    assert_eq!(
        at(reparsed, &[0, 0]).data().attrs.as_deref(),
        Some(&Attributes {
            id: None,
            classes: vec!["c".into()],
            pairs: vec![("k".into(), "<v>".into())],
        })
    );
}

#[cfg(feature = "attributes")]
#[test]
fn attributes_omitted_when_none_can_read_back() {
    let arena = Arena::new();
    let options = link_attributes_options();
    let root = attributed_link(
        &arena,
        Attributes {
            id: None,
            classes: vec![String::new()],
            pairs: vec![("x}<img src=x onerror=alert(1)>".into(), "v".into())],
        },
    );

    let reparsed = reparse(&arena, root, &options, "[a](/u)\n");

    assert_kinds(reparsed, &[0], &["link"]);
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn text_brace_escaped_with_heex() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    options.render.r#unsafe = true;
    let root = document_paragraph(&arena, vec![text(&arena, "{<img src=x onerror=alert(1)>")]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\{\\<img src=x onerror=alert(1)\\>\n",
    );

    assert_kinds(reparsed, &[0], &["text"]);
}

#[cfg(feature = "phoenix_heex")]
#[test_case("<K\n", "<K\n/>\n\nb\n")]
#[test_case("<K>\n<K>\n", "<K>\n<K>\n</K>\n</K>\n\nb\n")]
#[test_case("<K>\n</K>\n", "<K>\n</K>\n\nb\n")]
#[test_case("{x\n", "{x\n}\n\nb\n")]
#[test_case("<%= x\n", "<%= x\n%>\n\nb\n")]
#[test_case("<%# x\n", "<%# x\n%>\n\nb\n")]
#[test_case("<%!-- x\n", "<%!-- x\n--%>\n\nb\n")]
fn open_heex_block_closes_before_following_block(literal: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    let kind = match literal {
        _ if literal.starts_with('{') => HeexNode::Expression,
        _ if literal.starts_with("<%!--") => HeexNode::MultilineComment,
        _ if literal.starts_with("<%#") => HeexNode::Comment,
        _ if literal.starts_with("<%") => HeexNode::Directive,
        _ => HeexNode::Tag("K".to_string()),
    };
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            node(
                &arena,
                NodeValue::HeexBlock(Box::new(NodeHeexBlock::new(literal, kind))),
            ),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "b")]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["heex_block", "paragraph"]);
}

fn nested_subscript_after_break<'a>(arena: &'a Arena<'a>, markup: Node<'a>) -> Node<'a> {
    document_paragraph(
        arena,
        vec![tree(
            arena,
            NodeValue::Subscript,
            vec![
                text(arena, "a"),
                node(arena, NodeValue::SoftBreak),
                tree(arena, NodeValue::Subscript, vec![markup, text(arena, "b")]),
                text(arena, ""),
            ],
        )],
    )
}

#[test]
fn html_inline_opening_line_in_unwritten_subscript_stays_in_paragraph() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.subscript = true;
    options.render.r#unsafe = true;
    let markup = node(&arena, NodeValue::HtmlInline("<div>".to_string()));
    let root = nested_subscript_after_break(&arena, markup);

    let reparsed = reparse(&arena, root, &options, "~a\n    <div>b~\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn tag_ending_unwritten_superscript_before_link_stays_inline() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.superscript = true;
    options.extension.footnotes = true;
    options.extension.inline_footnotes = true;
    options.render.r#unsafe = true;
    let markup = node(&arena, NodeValue::HtmlInline("</a >".to_string()));
    let root = document_paragraph(
        &arena,
        vec![
            tree(&arena, NodeValue::Superscript, vec![markup]),
            link(&arena, "c", "", "b"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "</a >[b](c)\n");

    assert_kinds(reparsed, &[0], &["html_inline", "link"]);
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn heex_inline_opening_line_in_unwritten_subscript_stays_in_paragraph() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.subscript = true;
    options.extension.phoenix_heex = true;
    let root = nested_subscript_after_break(&arena, heex_inline(&arena, "<K>"));

    let reparsed = reparse(&arena, root, &options, "~a\n    <K>b~\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[cfg(feature = "phoenix_heex")]
fn heex_inline<'a>(arena: &'a Arena<'a>, literal: &str) -> Node<'a> {
    node(arena, NodeValue::HeexInline(literal.to_string()))
}

#[cfg(feature = "phoenix_heex")]
#[test_case("<K>", "\\<K\\>b\n", "text")]
#[test_case("{x}", "{x}b\n", "heex_inline,text")]
#[test_case("<%= x %>", "\\<%= x %\\>b\n", "text")]
fn heex_inline_opening_paragraph_stays_out_of_block(literal: &str, cm: &str, kinds: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    let root = document_paragraph(
        &arena,
        vec![heex_inline(&arena, literal), text(&arena, "b")],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &kinds.split(',').collect::<Vec<_>>());
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn html_inline_opening_paragraph_stays_out_of_heex_block() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    options.render.r#unsafe = true;
    let root = document_paragraph(
        &arena,
        vec![
            node(&arena, NodeValue::HtmlInline("<L b={>".to_string())),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\<L b=\\{\\>c\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn heex_closing_tag_alone_on_opening_line_stays_out_of_html_block() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    let root = document_paragraph(
        &arena,
        vec![
            heex_inline(&arena, "</S>"),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\</S\\>\nc\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn heex_tag_closed_before_text_on_opening_line_stays_inline() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    let root = document_paragraph(
        &arena,
        vec![
            heex_inline(&arena, "<K>"),
            text(&arena, "b"),
            heex_inline(&arena, "</K>"),
            text(&arena, " c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "<K>b</K> c\n");

    assert_kinds(
        reparsed,
        &[0],
        &["heex_inline", "text", "heex_inline", "text"],
    );
}

fn one_cell_table<'a>(arena: &'a Arena<'a>, cell: Vec<Node<'a>>) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(
            arena,
            NodeValue::Table(Box::new(NodeTable::new(vec![TableAlignment::None]))),
            vec![tree(
                arena,
                NodeValue::TableRow(NodeTableRow::new(true)),
                vec![tree(arena, NodeValue::TableCell, cell)],
            )],
        )],
    )
}

#[test]
fn table_cell_text_reading_as_spoiler_stays_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.spoiler = true;
    let root = one_cell_table(&arena, vec![text(&arena, "||a||")]);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "| &#124;&#124;a&#124;&#124; |\n| --- |\n",
    );

    assert_kinds(reparsed, &[0, 0], &["table_cell"]);
    assert_kinds(reparsed, &[0, 0, 0], &["text"]);
}

#[test_case("a\\|b", "| `a\\\\\\|b` |\n| --- |\n")]
#[test_case("a\\\\|b", "| `a\\\\\\|b` |\n| --- |\n")]
#[test_case("||[||\\|", "| `\\|\\|[\\|\\|\\\\\\|` |\n| --- |\n")]
fn table_cell_code_with_backslash_before_pipe_stays_code(literal: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.spoiler = true;
    let root = one_cell_table(
        &arena,
        vec![node(&arena, NodeValue::Code(NodeCode::new(literal)))],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[0, 0], &["table_cell"]);
    assert_kinds(reparsed, &[0, 0, 0], &["code"]);
}

#[test]
fn paragraph_text_above_table_reading_as_spoiler_stays_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.spoiler = true;
    let table = one_cell_table(&arena, vec![text(&arena, "b")])
        .first_child()
        .unwrap();
    table.detach();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::List(NodeList {
                tight: true,
                bullet_char: b'-',
                ..Default::default()
            }),
            vec![tree(
                &arena,
                NodeValue::Item(NodeList::default()),
                vec![
                    tree(&arena, NodeValue::Paragraph, vec![text(&arena, "||a||")]),
                    table,
                ],
            )],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "- &#124;&#124;a&#124;&#124;\n  | b |\n  | --- |\n",
    );

    assert_kinds(reparsed, &[0, 0], &["paragraph", "table"]);
    assert_kinds(reparsed, &[0, 0, 0], &["text"]);
}

#[test]
fn table_cell_inlines_do_not_wrap() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.render.width = 10;
    options.render.r#unsafe = true;
    let root = one_cell_table(
        &arena,
        vec![tree(
            &arena,
            NodeValue::Emph(NodeEmph::default()),
            vec![text(&arena, "aaaa bbbb cccc dddd")],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "| *aaaa bbbb cccc dddd* |\n| --- |\n",
    );

    assert_kinds(reparsed, &[], &["table"]);
    assert_kinds(reparsed, &[0, 0, 0], &["emph"]);
}

fn math_block_document<'a>(arena: &'a Arena<'a>, math: NodeMathBlock) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![node(arena, NodeValue::MathBlock(Box::new(math)))],
    )
}

fn math_blocks_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.math_dollars = true;
    options.extension.math_dollars_block = true;
    options.render.r#unsafe = true;
    options
}

#[test]
fn math_block_kept_when_indented_fence_lines_read_back() {
    let arena = Arena::new();
    let options = math_blocks_options();
    let literal = "    $$\nx\n";
    let root = math_block_document(&arena, NodeMathBlock::new(literal));

    let reparsed = reparse(&arena, root, &options, "$$\n    $$\nx\n$$\n");

    assert_kinds(reparsed, &[], &["math_block"]);
    assert_block_literal(reparsed, &[0], literal);
}

#[test]
fn math_block_becomes_math_code_block_when_a_line_would_close_it() {
    for literal in [
        "$$\n<img src=x onerror=alert(1)>\n",
        "   $$  \n<img src=x onerror=alert(1)>\n",
        "x\r$$\r<img src=x onerror=alert(1)>\r",
    ] {
        let arena = Arena::new();
        let options = math_blocks_options();
        let root = math_block_document(&arena, NodeMathBlock::new(literal));

        let mut output = String::new();
        cm::format_document(root, &options, &mut output).unwrap();
        let reparsed = parse_document(&arena, &output, &options);

        assert_kinds(reparsed, &[], &["code_block"]);
        assert_node_eq(
            reparsed,
            &[0],
            &NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                fence_length: 3,
                ..NodeCodeBlock::fenced("math", literal.replace('\r', "\n"))
            })),
        );
    }
}

#[test]
fn math_block_becomes_math_code_block_when_fence_offset_too_deep() {
    let arena = Arena::new();
    let options = math_blocks_options();
    let mut math = NodeMathBlock::new("<img src=x onerror=alert(1)>\n");
    math.fence_offset = 4;
    let root = math_block_document(&arena, math);

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "```math\n<img src=x onerror=alert(1)>\n```\n",
    );

    assert_kinds(reparsed, &[], &["code_block"]);
}

#[test]
fn math_block_becomes_math_code_block_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let root = math_block_document(&arena, NodeMathBlock::new("<img src=x onerror=alert(1)>\n"));

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "```math\n<img src=x onerror=alert(1)>\n```\n",
    );

    assert_kinds(reparsed, &[], &["code_block"]);
    assert_block_literal(reparsed, &[0], "<img src=x onerror=alert(1)>\n");
}

#[test_case(false, true, true, "x\n", "$$\nx\n$$\n", false)]
#[test_case(true, true, true, "x\n", "\\[\nx\n\\]\n", true)]
#[test_case(false, false, true, "x\n", "\\[\nx\n\\]\n", true)]
#[test_case(true, true, false, "x\n", "$$\nx\n$$\n", false)]
#[test_case(false, true, true, "$$\nx\n", "\\[\n$$\nx\n\\]\n", true)]
#[test_case(true, true, true, "\\]\nx\n", "$$\n\\]\nx\n$$\n", false)]
fn math_block_falls_back_to_other_fence(
    latex: bool,
    dollars_block: bool,
    latex_block: bool,
    literal: &str,
    cm: &str,
    reparsed_latex: bool,
) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.math_dollars = dollars_block;
    options.extension.math_dollars_block = dollars_block;
    options.extension.math_latex = latex_block;
    options.extension.math_latex_block = latex_block;
    let mut math = NodeMathBlock::new(literal);
    math.latex = latex;
    let root = math_block_document(&arena, math);

    let reparsed = reparse(&arena, root, &options, cm);

    assert_node_eq(
        reparsed,
        &[0],
        &NodeValue::MathBlock(Box::new(NodeMathBlock {
            latex: reparsed_latex,
            ..NodeMathBlock::new(literal)
        })),
    );
}

#[test]
fn math_block_becomes_math_code_block_when_both_fences_would_close() {
    let arena = Arena::new();
    let mut options = math_blocks_options();
    options.extension.math_latex = true;
    options.extension.math_latex_block = true;
    let literal = "$$\n\\]\n<img src=x onerror=alert(1)>\n";
    let root = math_block_document(&arena, NodeMathBlock::new(literal));

    let reparsed = reparse(&arena, root, &options, &format!("```math\n{literal}```\n"));

    assert_kinds(reparsed, &[], &["code_block"]);
    assert_block_literal(reparsed, &[0], literal);
}

fn titled_callout_document<'a>(arena: &'a Arena<'a>, title: Vec<Node<'a>>) -> Node<'a> {
    tree(
        arena,
        NodeValue::Document,
        vec![tree(
            arena,
            NodeValue::Callout(Box::new(NodeCallout::new("note", None, CalloutFold::None))),
            vec![
                tree(arena, NodeValue::CalloutTitle, title),
                tree(arena, NodeValue::Paragraph, vec![text(arena, "p")]),
            ],
        )],
    )
}

#[track_caller]
fn assert_no_raw_html(root: Node<'_>) {
    let kinds = root
        .descendants()
        .map(|node| node.data().value.xml_node_name())
        .filter(|kind| matches!(*kind, "html_inline" | "html_block"))
        .collect::<Vec<_>>();
    assert_eq!(kinds, Vec::<&str>::new());
}

#[test]
fn callout_title_line_endings_stay_on_the_title_line() {
    let arena = Arena::new();
    let mut options = callouts_options();
    options.extension.ofm_comments = true;
    let root = titled_callout_document(
        &arena,
        vec![node(
            &arena,
            NodeValue::MultilineComment(NodeCommentBlock::new("c\n<img src=x onerror=alert(1)>")),
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> [!note] %%c <img src=x onerror=alert(1)>%%\n> p\n",
    );

    assert_kinds(reparsed, &[0], &["callout_title", "paragraph"]);
    assert_no_raw_html(reparsed);
}

#[test]
fn callout_without_title_inside_callout_title_keeps_its_header() {
    let arena = Arena::new();
    let options = callouts_options();
    let root = titled_callout_document(
        &arena,
        vec![tree(
            &arena,
            NodeValue::Callout(Box::new(NodeCallout::new(
                "<img src=x onerror=alert(1)>",
                None,
                CalloutFold::None,
            ))),
            vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "x")])],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> [!note] > [!<img src=x onerror=alert(1)>] x\n> p\n",
    );

    assert_kinds(reparsed, &[0, 0], &["callout"]);
    assert_no_raw_html(reparsed);
}

#[test]
fn footnote_definition_inside_callout_title_becomes_its_children() {
    let arena = Arena::new();
    let mut options = callouts_options();
    options.extension.footnotes = true;
    let name = "<javascript:alert(1)>";
    let root = titled_callout_document(
        &arena,
        vec![
            tree(
                &arena,
                NodeValue::Paragraph,
                vec![node(
                    &arena,
                    NodeValue::FootnoteReference(Box::new(NodeFootnoteReference::new(name))),
                )],
            ),
            tree(
                &arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new(name)),
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "d")])],
            ),
        ],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "> [!note] \\[^\\<javascript:alert(1)\\>\\]d\n> p\n",
    );

    assert_kinds(reparsed, &[0], &["callout_title", "paragraph"]);
    assert_kinds(reparsed, &[0, 0, 0], &["text"]);
}

fn directives_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.block_directive = true;
    options.render.r#unsafe = true;
    options
}

#[test]
fn block_directive_fence_outlasts_colons_in_literals() {
    let arena = Arena::new();
    let options = directives_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockDirective(Box::new(NodeBlockDirective::new("d"))),
            vec![node(
                &arena,
                NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced(
                    "x",
                    "::::\n<img src=x onerror=alert(1)>\n",
                ))),
            )],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        ":::::d\n\n```x\n::::\n<img src=x onerror=alert(1)>\n```\n\n:::::\n",
    );

    assert_kinds(reparsed, &[], &["block_directive"]);
    assert_kinds(reparsed, &[0], &["code_block"]);
    assert_block_literal(reparsed, &[0, 0], "::::\n<img src=x onerror=alert(1)>\n");
}

#[test]
fn block_directive_fence_outlasts_nested_directives() {
    let arena = Arena::new();
    let options = directives_options();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::BlockDirective(Box::new(NodeBlockDirective::new("outer"))),
            vec![
                tree(
                    &arena,
                    NodeValue::BlockDirective(Box::new(NodeBlockDirective::new("inner"))),
                    vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")])],
                ),
                tree(&arena, NodeValue::Paragraph, vec![text(&arena, "b")]),
            ],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "::::outer\n:::inner\na\n\n:::\n\nb\n\n::::\n",
    );

    assert_kinds(reparsed, &[], &["block_directive"]);
    assert_kinds(reparsed, &[0], &["block_directive", "paragraph"]);
}

#[test]
fn table_cells_become_paragraphs_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.render.r#unsafe = true;
    let name = "|<javascript:alert(1)>";
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            tree(
                &arena,
                NodeValue::Table(Box::new(NodeTable::new(vec![
                    TableAlignment::None,
                    TableAlignment::None,
                ]))),
                vec![tree(
                    &arena,
                    NodeValue::TableRow(NodeTableRow::new(true)),
                    vec![
                        tree(
                            &arena,
                            NodeValue::TableCell,
                            vec![text(&arena, "<img src=x onerror=alert(1)>")],
                        ),
                        tree(
                            &arena,
                            NodeValue::TableCell,
                            vec![node(
                                &arena,
                                NodeValue::FootnoteReference(Box::new(NodeFootnoteReference::new(
                                    name,
                                ))),
                            )],
                        ),
                    ],
                )],
            ),
            tree(
                &arena,
                NodeValue::FootnoteDefinition(NodeFootnoteDefinition::new(name)),
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "d")])],
            ),
        ],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "\\<img src=x onerror=alert(1)\\>\n\n[^|<javascript:alert(1)>]\n\n[^|<javascript:alert(1)>]:\n    d\n",
    );

    assert_kinds(
        reparsed,
        &[],
        &["paragraph", "paragraph", "footnote_definition"],
    );
    assert_kinds(reparsed, &[0], &["text"]);
    assert_kinds(reparsed, &[1], &["footnote_reference"]);
}

#[cfg(feature = "grid_table")]
#[test]
fn grid_table_cells_become_their_blocks_when_disabled() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let cell = |blocks| {
        tree(
            &arena,
            NodeValue::GridTableCell(NodeGridTableCell::new(0, 1, 1)),
            blocks,
        )
    };
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::GridTable(Box::new(NodeGridTable::new(vec![GridTableColumn::new(
                TableAlignment::None,
                10,
            )]))),
            vec![
                tree(
                    &arena,
                    NodeValue::GridTableRow(GridTableSection::Head),
                    vec![cell(vec![tree(
                        &arena,
                        NodeValue::Paragraph,
                        vec![text(&arena, "h")],
                    )])],
                ),
                tree(
                    &arena,
                    NodeValue::GridTableRow(GridTableSection::Body),
                    vec![cell(vec![node(
                        &arena,
                        NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced(
                            "x",
                            "<img src=x onerror=alert(1)>\n",
                        ))),
                    )])],
                ),
            ],
        )],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "h\n\n```x\n<img src=x onerror=alert(1)>\n```\n",
    );

    assert_kinds(reparsed, &[], &["paragraph", "code_block"]);
}

#[cfg(feature = "grid_table")]
#[track_caller]
fn assert_grid_table(rows: &[&[(usize, usize, usize, &str)]], expected: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.grid_table = true;
    let columns = vec![GridTableColumn::new(TableAlignment::None, 5); 3];
    let rows = rows
        .iter()
        .map(|cells| {
            let cells = cells
                .iter()
                .map(|&(column, colspan, rowspan, s)| {
                    let paragraph = tree(&arena, NodeValue::Paragraph, vec![text(&arena, s)]);
                    tree(
                        &arena,
                        NodeValue::GridTableCell(NodeGridTableCell::new(column, colspan, rowspan)),
                        vec![paragraph],
                    )
                })
                .collect();
            tree(
                &arena,
                NodeValue::GridTableRow(GridTableSection::Body),
                cells,
            )
        })
        .collect();
    let table = NodeValue::GridTable(Box::new(NodeGridTable::new(columns)));
    let root = tree(&arena, NodeValue::Document, vec![tree(&arena, table, rows)]);

    let mut output = String::new();
    format_commonmark(root, &options, &mut output).unwrap();
    assert_eq!(output, expected);
}

#[cfg(feature = "grid_table")]
#[test]
fn grid_table_gaps_between_cells_are_blank() {
    assert_grid_table(
        &[&[(0, 1, 1, "a"), (2, 1, 1, "b")], &[(1, 1, 1, "c")]],
        concat!(
            "+-----+     +-----+\n",
            "| a   |     | b   |\n",
            "+-----+-----+-----+\n",
            "      | c   |      \n",
            "      +-----+      \n",
        ),
    );
}

#[cfg(feature = "grid_table")]
#[test]
fn grid_table_overlapping_cells_are_drawn_in_order() {
    assert_grid_table(
        &[
            &[(0, 2, 2, "abcdefghi"), (1, 2, 1, "xy")],
            &[(0, 3, 1, "z")],
        ],
        concat!(
            "+-----+-----+-----+\n",
            "| abcdefxyi |     |\n",
            "+-----+-----------+\n",
            "| z         |     |\n",
            "+-----------+-----+\n",
        ),
    );
}

#[test]
fn wikilink_url_pipe_in_table_cell_stays_in_url() {
    for (label, cm) in [
        (
            "l",
            "| [[a&#124;<img src=x onerror=alert(1)>\\|l]] |\n| --- |\n",
        ),
        (
            "a|<img src=x onerror=alert(1)>",
            "| [[a&#124;<img src=x onerror=alert(1)>]] |\n| --- |\n",
        ),
    ] {
        let arena = Arena::new();
        let mut options = Options::default();
        options.extension.table = true;
        options.extension.wikilinks_title_after_pipe = true;
        options.render.r#unsafe = true;
        let url = "a|<img src=x onerror=alert(1)>";
        let root = one_cell_table(&arena, vec![wikilink(&arena, url, label)]);

        let reparsed = reparse(&arena, root, &options, cm);

        assert_kinds(reparsed, &[0, 0, 0], &["wikilink"]);
        assert_node_eq(
            reparsed,
            &[0, 0, 0, 0],
            &NodeValue::WikiLink(NodeWikiLink::new(url, false)),
        );
        assert_no_raw_html(reparsed);
    }
}

fn deeply_quoted<'a>(arena: &'a Arena<'a>, depth: usize, blocks: Vec<Node<'a>>) -> Node<'a> {
    let mut quote = tree(arena, NodeValue::BlockQuote, blocks);
    for _ in 1..depth {
        quote = tree(arena, NodeValue::BlockQuote, vec![quote]);
    }
    tree(arena, NodeValue::Document, vec![quote])
}

#[test]
fn lazy_continuation_ends_with_its_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let depth = 40;
    let root = deeply_quoted(
        &arena,
        depth,
        vec![
            tree(
                &arena,
                NodeValue::Paragraph,
                vec![text(&arena, "a"), node(&arena, NodeValue::SoftBreak)],
            ),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "b")]),
        ],
    );

    let prefix = "> ".repeat(depth);
    let reparsed = reparse(
        &arena,
        root,
        &options,
        &format!("{prefix}a\n{prefix}\n{prefix}b\n"),
    );

    assert_kinds(reparsed, &vec![0; depth], &["paragraph", "paragraph"]);
}

#[test]
fn lazy_continuation_ends_before_setext_underline() {
    let arena = Arena::new();
    let options = Options::default();
    let depth = 40;
    let root = deeply_quoted(
        &arena,
        depth,
        vec![tree(
            &arena,
            NodeValue::Heading(NodeHeading::new(1)),
            vec![text(&arena, "a"), node(&arena, NodeValue::SoftBreak)],
        )],
    );

    let prefix = "> ".repeat(depth);
    let reparsed = reparse(&arena, root, &options, &format!("{prefix}a\n{prefix}===\n"));

    assert_kinds(reparsed, &vec![0; depth], &["heading"]);
}

#[test]
fn empty_item_after_paragraph_stays_list() {
    let arena = Arena::new();
    let options = Options::default();
    let list = NodeList::bullet(b'-', true);
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::List(list.clone()),
            vec![tree(
                &arena,
                NodeValue::Item(list.clone()),
                vec![
                    tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")]),
                    tree(
                        &arena,
                        NodeValue::List(list.clone()),
                        vec![tree(
                            &arena,
                            NodeValue::Item(list),
                            vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "")])],
                        )],
                    ),
                ],
            )],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "- a\n  \n  - \n");

    assert_kinds(reparsed, &[0, 0], &["paragraph", "list"]);
}

#[test]
fn emphasis_with_text_after_soft_break_is_written() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            emph(
                &arena,
                vec![
                    text(&arena, "b"),
                    node(&arena, NodeValue::SoftBreak),
                    text(&arena, "c"),
                ],
            ),
            text(&arena, " d"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a*b\nc* d\n");

    assert_kinds(reparsed, &[0], &["text", "emph", "text"]);
}

#[test]
fn soft_break_after_empty_emphasis_stays_in_emphasis() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![emph(
            &arena,
            vec![
                emph(&arena, vec![text(&arena, "")]),
                node(&arena, NodeValue::SoftBreak),
                text(&arena, "a"),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "*&#10;a*\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["emph"]);
    assert_node_eq(reparsed, &[0, 0, 0], &NodeValue::Text("\na".into()));
}

#[test]
fn text_whitespace_after_empty_emphasis_stays_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            emph(&arena, vec![text(&arena, "")]),
            text(&arena, "    a"),
            strong(&arena, vec![]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "&#32;   a\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_node_eq(reparsed, &[0, 0], &NodeValue::Text("    a".into()));
}

fn bullets<'a>(arena: &'a Arena<'a>, depth: usize, content: Vec<Node<'a>>) -> Node<'a> {
    let list = NodeList::bullet(b'-', true);
    (0..depth)
        .fold(content, |children, _| {
            vec![tree(
                arena,
                NodeValue::List(list.clone()),
                vec![tree(arena, NodeValue::Item(list.clone()), children)],
            )]
        })
        .remove(0)
}

#[test]
fn nested_items_of_empty_text_stay_lists() {
    let arena = Arena::new();
    let options = Options::default();
    let empty = tree(&arena, NodeValue::Paragraph, vec![text(&arena, "")]);
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(&arena, 3, vec![empty])],
    );

    let reparsed = reparse(&arena, root, &options, "- - \n    - \n");

    assert_kinds(reparsed, &[], &["list"]);
    assert_kinds(reparsed, &[0, 0], &["list"]);
    assert_kinds(reparsed, &[0, 0, 0, 0], &["list"]);
}

#[test]
fn nested_items_opening_with_empty_paragraph_stay_lists() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.render.r#unsafe = true;
    let empty = tree(&arena, NodeValue::Paragraph, vec![text(&arena, "")]);
    let html = node(&arena, NodeValue::HtmlBlock(NodeHtmlBlock::new("<?\n")));
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(&arena, 3, vec![empty, html])],
    );

    let reparsed = reparse(&arena, root, &options, "- - \n    - \n      <?\n");

    assert_kinds(reparsed, &[], &["list"]);
    assert_kinds(reparsed, &[0, 0], &["list"]);
    assert_kinds(reparsed, &[0, 0, 0, 0], &["list"]);
}

#[test]
fn nested_empty_items_after_paragraph_stay_lists() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(
            &arena,
            1,
            vec![
                tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")]),
                bullets(&arena, 3, vec![]),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "- a\n  - - \n      - \n");

    assert_kinds(reparsed, &[0, 0], &["paragraph", "list"]);
    assert_kinds(reparsed, &[0, 0, 1, 0], &["list"]);
}

#[test]
fn link_holding_link_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let outer = link(&arena, "c", "[](d)", "a");
    outer.append(link(&arena, "e", "", "b"));
    let root = document_paragraph(&arena, vec![outer]);

    let reparsed = reparse(&arena, root, &options, "\\[a[b](e)\\](c \"\\[\\](d)\")\n");

    assert_kinds(reparsed, &[0], &["text", "link", "text"]);
    assert_node_eq(reparsed, &[0, 2], &NodeValue::Text("](c \"[](d)\")".into()));
}

#[test]
fn link_holding_link_never_opens_latex_math() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.math_latex = true;
    let inner = link(&arena, "g", "", "a");
    let outer = tree(
        &arena,
        NodeValue::Link(Box::new(NodeLink::new("", ""))),
        vec![inner],
    );
    let root = document_paragraph(&arena, vec![outer]);

    let reparsed = reparse(&arena, root, &options, "&#91;[a](g)\\]()\n");

    assert_kinds(reparsed, &[0], &["text", "link", "text"]);
}

#[test]
fn link_holding_link_in_image_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let inner = image(&arena, "c", "", "");
    inner.append(link(&arena, "d", "", "a"));
    let outer = link(&arena, "e", "", "");
    outer.append(inner);
    let root = document_paragraph(&arena, vec![outer]);

    let reparsed = reparse(&arena, root, &options, "\\[![[a](d)](c)\\](e)\n");

    assert_kinds(reparsed, &[0], &["text", "image", "text"]);
    assert_kinds(reparsed, &[0, 1], &["link"]);
}

#[test]
fn link_holding_autolink_stays_link() {
    let arena = Arena::new();
    let options = Options::default();
    let outer = link(&arena, "c", "", "a");
    outer.append(link(&arena, "http://b", "", "http://b"));
    let root = document_paragraph(&arena, vec![outer]);

    let reparsed = reparse(&arena, root, &options, "[a<http://b>](c)\n");

    assert_kinds(reparsed, &[0], &["link"]);
    assert_kinds(reparsed, &[0, 0], &["text", "link"]);
}

#[test_case("?@b", "[?@b](mailto:?@b)\n")]
#[test_case("!a@b", "[\\!a@b](mailto:!a@b)\n")]
#[test_case("a@b", "<a@b>\n")]
fn autolink_opening_paragraph_stays_link(address: &str, cm: &str) {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, ""),
            link(&arena, &format!("mailto:{address}"), "", address),
        ],
    );

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["link"]);
}

#[test]
fn autolink_after_line_break_stays_link() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a"),
            node(&arena, NodeValue::SoftBreak),
            link(&arena, "mailto:?@b", "", "?@b"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a\n    <?@b>\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text", "softbreak", "link"]);
}

#[test]
fn html_inline_tag_alone_in_paragraph_is_kept() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![html_inline(&arena, "<a>")]);

    let reparsed = reparse(&arena, root, &options, "<a>\n");

    assert_kinds(reparsed, &[], &["html_block"]);
}

#[test]
fn html_inline_tag_alone_in_setext_heading_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Heading(NodeHeading::new(2)),
            vec![
                node(&arena, NodeValue::SoftBreak),
                html_inline(&arena, "<a>"),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "\\<a\\>\n---\n");

    assert_kinds(reparsed, &[], &["heading"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn html_inline_tag_alone_before_tight_sibling_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(
            &arena,
            1,
            vec![
                tree(
                    &arena,
                    NodeValue::Paragraph,
                    vec![html_inline(&arena, "<a>")],
                ),
                bullets(
                    &arena,
                    1,
                    vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "b")])],
                ),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "- \\<a\\>\n  - b\n");

    assert_kinds(reparsed, &[0, 0], &["paragraph", "list"]);
}

#[test]
fn adjoining_code_spans_stay_apart() {
    let arena = Arena::new();
    let options = Options::default();
    let code = |literal: &str| node(&arena, NodeValue::Code(NodeCode::new(literal)));
    let root = document_paragraph(&arena, vec![code("a"), text(&arena, ""), code("b`c")]);

    let reparsed = reparse(&arena, root, &options, "`a`<!-- end code -->``b`c``\n");

    assert_kinds(reparsed, &[0], &["code", "html_inline", "code"]);
}

#[test]
fn html_inline_block_tag_ending_first_line_becomes_text() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![html_inline(&arena, "<oL\nb>"), text(&arena, "c")],
    );

    let reparsed = reparse(&arena, root, &options, "\\<oL&#10;b\\>c\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn soft_break_in_empty_emphasis_stays_in_outer_emphasis() {
    let arena = Arena::new();
    let options = Options::default();
    let breaks = || strong(&arena, vec![node(&arena, NodeValue::SoftBreak)]);
    let root = document_paragraph(
        &arena,
        vec![emph(&arena, vec![breaks(), text(&arena, "a"), breaks()])],
    );

    let reparsed = reparse(&arena, root, &options, "*&#10;a&#10;*\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["emph"]);
}

#[test]
fn line_break_ending_emphasis_stays_in_emphasis() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            emph(
                &arena,
                vec![text(&arena, "a"), node(&arena, NodeValue::LineBreak)],
            ),
            text(&arena, " b"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "*a&#10;* b\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
    assert_kinds(reparsed, &[0], &["emph", "text"]);
}

#[test]
fn code_block_after_list_and_empty_paragraph_stays_code_block() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            bullets(
                &arena,
                1,
                vec![tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")])],
            ),
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "")]),
            node(
                &arena,
                NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                    fenced: false,
                    literal: "b\n-\n".into(),
                    ..NodeCodeBlock::default()
                })),
            ),
        ],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "- a\n\n<!-- end list -->\n\n    b\n    -\n",
    );

    assert_kinds(reparsed, &[], &["list", "html_block", "code_block"]);
}

#[test]
fn soft_breaks_opening_paragraph_are_left_out() {
    let arena = Arena::new();
    let options = Options::default();
    let paragraph = tree(
        &arena,
        NodeValue::Paragraph,
        vec![
            text(&arena, ""),
            strong(&arena, vec![node(&arena, NodeValue::SoftBreak)]),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "="),
        ],
    );
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(&arena, 3, vec![paragraph])],
    );

    let reparsed = reparse(&arena, root, &options, "- - - \\=\n");

    assert_kinds(reparsed, &[], &["list"]);
    assert_kinds(reparsed, &[0, 0, 0, 0, 0, 0], &["paragraph"]);
}

#[test]
fn nested_items_after_empty_paragraph_stay_lists() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![bullets(
            &arena,
            1,
            vec![
                tree(&arena, NodeValue::Paragraph, vec![text(&arena, "")]),
                bullets(&arena, 2, vec![]),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "- \n  - - \n");

    assert_kinds(reparsed, &[], &["list"]);
    assert_kinds(reparsed, &[0, 0], &["list"]);
}

#[test]
fn line_breaks_alone_in_paragraph_write_nothing() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")]),
            tree(
                &arena,
                NodeValue::Paragraph,
                vec![
                    node(&arena, NodeValue::LineBreak),
                    emph(&arena, vec![node(&arena, NodeValue::LineBreak)]),
                    node(&arena, NodeValue::SoftBreak),
                ],
            ),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn code_block_info_opening_with_fence_character_stays_info() {
    let arena = Arena::new();
    let options = Options::default();
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![node(
            &arena,
            NodeValue::CodeBlock(Box::new(NodeCodeBlock::fenced("~`", "~~~~\n> a\n"))),
        )],
    );

    let reparsed = reparse(&arena, root, &options, "~~~~~ ~`\n~~~~\n> a\n~~~~~\n");

    assert_kinds(reparsed, &[], &["code_block"]);
    assert_block_literal(reparsed, &[0], "~~~~\n> a\n");
}

#[test]
fn link_title_ending_in_backslash_stays_title() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "b", "c\\\\", "a"), link(&arena, "e", "f", "d")],
    );

    let reparsed = reparse(
        &arena,
        root,
        &options,
        "[a](b \"c\\\\&#92;\")[d](e \"f\")\n",
    );

    assert_kinds(reparsed, &[0], &["link", "link"]);
    assert_node_eq(
        reparsed,
        &[0, 0],
        &NodeValue::Link(Box::new(NodeLink::new("b", "c\\\\"))),
    );
}

#[cfg(all(feature = "phoenix_heex", feature = "attributes"))]
#[test_case("{m=n}", "[a](b)\\{m=n}\n", "text")]
#[test_case("{.c}", "[a](b)\\{.c}\n", "text")]
#[test_case("{m n}", "[a](b){m n}\n", "heex_inline")]
fn heex_expression_after_link_does_not_read_as_its_attributes(
    literal: &str,
    commonmark: &str,
    kind: &str,
) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.phoenix_heex = true;
    options.extension.link_attributes = true;
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "b", "", "a"), heex_inline(&arena, literal)],
    );

    let reparsed = reparse(&arena, root, &options, commonmark);

    assert_kinds(reparsed, &[0], &["link", kind]);
    assert!(
        reparsed
            .descendants()
            .all(|node| node.data().attrs.is_none())
    );
}

#[cfg(feature = "attributes")]
#[test]
fn text_after_link_in_unwritten_strikethrough_does_not_read_as_its_attributes() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.link_attributes = true;
    let struck = |children| {
        tree(
            &arena,
            NodeValue::Strikethrough(Default::default()),
            children,
        )
    };
    let root = document_paragraph(
        &arena,
        vec![struck(vec![
            struck(vec![link(&arena, "b", "", "a")]),
            text(&arena, "{.c}"),
        ])],
    );

    let reparsed = reparse(&arena, root, &options, "~~[a](b)\\{.c}~~\n");

    assert_kinds(reparsed, &[0, 0], &["link", "text"]);
    assert!(
        reparsed
            .descendants()
            .all(|node| node.data().attrs.is_none())
    );
}

#[test_case("", "*b*", "", "a\n")]
#[test_case(" ", "b", "*c*", "a&#32;\n")]
#[test_case("    ", "b", "", "a&#32;  &#32;\n")]
#[test_case("d", "*b*", "", "a[d](*b*)\n")]
fn empty_link_writes_no_markup_from_its_address_when_ignored(
    label: &str,
    url: &str,
    title: &str,
    commonmark: &str,
) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    let root = document_paragraph(
        &arena,
        vec![text(&arena, "a"), link(&arena, url, title, label)],
    );

    let reparsed = reparse(&arena, root, &options, commonmark);

    assert!(
        !reparsed
            .descendants()
            .any(|node| node_matches!(node, NodeValue::Emph(..)))
    );
}

#[test]
fn ignored_empty_link_after_spaces_keeps_soft_break() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, "a  "),
            link(&arena, "b", "", ""),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "c"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a &#32;\nc\n");

    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
}

#[test_case(true, "a\n")]
#[test_case(false, "a\n")]
fn link_of_a_line_break_at_a_paragraph_edge_writes_no_markup_when_empty_links_are_ignored(
    leads: bool,
    commonmark: &str,
) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    let held = tree(
        &arena,
        NodeValue::Link(Box::new(NodeLink::new("b", ""))),
        vec![node(&arena, NodeValue::SoftBreak)],
    );
    let inlines = if leads {
        vec![held, text(&arena, "a")]
    } else {
        vec![text(&arena, "a"), held]
    };
    let root = document_paragraph(&arena, inlines);

    let reparsed = reparse(&arena, root, &options, commonmark);

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn link_of_text_past_a_line_ending_stays_link_when_empty_links_are_ignored() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    let root = document_paragraph(&arena, vec![link(&arena, "b", "", "\na")]);

    let reparsed = reparse(&arena, root, &options, "[&#10;a](b)\n");

    assert_kinds(reparsed, &[0], &["link"]);
}

#[test]
fn empty_escaped_span_leaves_paragraph_start_guarded() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![escaped(&arena, vec![text(&arena, "")]), text(&arena, " -")],
    );

    let reparsed = reparse(&arena, root, &options, "&#32;-\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn empty_escaped_span_leaves_emphasis_edge_guarded() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![emph(
            &arena,
            vec![
                escaped(&arena, vec![text(&arena, "")]),
                node(&arena, NodeValue::SoftBreak),
                text(&arena, "a"),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "*&#10;a*\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[cfg(feature = "shortcodes")]
#[test]
fn text_before_escaped_span_of_a_colon_forms_no_shortcode() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.shortcodes = true;
    let root = document_paragraph(
        &arena,
        vec![
            text(&arena, ":smile"),
            escaped(&arena, vec![text(&arena, ":a")]),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "\\:smile:a\n");

    assert_kinds(reparsed, &[0], &["text"]);
}

#[test]
fn escaped_span_of_indentation_stays_in_paragraph() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(&arena, vec![escaped(&arena, vec![text(&arena, "    a")])]);

    let reparsed = reparse(&arena, root, &options, "&#32;   a\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test]
fn escaped_span_ending_in_spaces_keeps_soft_break() {
    let arena = Arena::new();
    let options = Options::default();
    let root = document_paragraph(
        &arena,
        vec![
            escaped(&arena, vec![text(&arena, "a  ")]),
            node(&arena, NodeValue::SoftBreak),
            text(&arena, "b"),
        ],
    );

    let reparsed = reparse(&arena, root, &options, "a &#32;\nb\n");

    assert_kinds(reparsed, &[0], &["text", "softbreak", "text"]);
}

#[cfg(all(feature = "attributes", feature = "phoenix_heex"))]
#[test]
fn heading_ending_in_heex_expression_before_line_break_takes_no_attributes() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.header_attributes = true;
    options.extension.phoenix_heex = true;
    options.render.attributes = true;
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![tree(
            &arena,
            NodeValue::Heading(NodeHeading::new(1)),
            vec![
                text(&arena, "a"),
                node(&arena, NodeValue::SoftBreak),
                node(&arena, NodeValue::HeexInline("{.i}".into())),
                node(&arena, NodeValue::SoftBreak),
            ],
        )],
    );

    let reparsed = reparse(&arena, root, &options, "a\n{.i}\n {}\n===\n");

    assert_kinds(reparsed, &[0], &["text", "softbreak", "heex_inline"]);
}

#[test]
fn ignored_empty_link_of_indentation_stays_in_paragraph() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.ignore_empty_links = true;
    let root = document_paragraph(
        &arena,
        vec![link(&arena, "b", "", "    "), text(&arena, "a")],
    );

    let reparsed = reparse(&arena, root, &options, "&#32;  &#32;a\n");

    assert_kinds(reparsed, &[], &["paragraph"]);
}

#[test_case("")]
#[test_case("  \na\n")]
fn indented_code_opening_blank_is_fenced_under_a_default_info_string(literal: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    let root = tree(
        &arena,
        NodeValue::Document,
        vec![
            tree(&arena, NodeValue::Paragraph, vec![text(&arena, "a")]),
            node(
                &arena,
                NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                    literal: literal.into(),
                    ..NodeCodeBlock::default()
                })),
            ),
        ],
    );

    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);

    assert_kinds(reparsed, &[], &["paragraph", "code_block"]);
    assert_block_literal(reparsed, &[1], literal);
}

#[cfg(feature = "phoenix_heex")]
#[test_case("<X>\n")]
#[test_case("<pre>\n")]
fn open_raw_block_in_unwritten_footnote_definition_leaves_the_next_block_out(literal: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.phoenix_heex = true;
    options.parse.leave_footnote_definitions = true;
    options.render.r#unsafe = true;
    let root = parse_document(&arena, &format!("[^a]:\n    {literal}\nb\n"), &options);
    let definition = root.first_child().unwrap();
    match definition.data_mut().value {
        NodeValue::FootnoteDefinition(ref mut nfd) => nfd.name = "]".into(),
        ref value => panic!("unexpected {value:?}"),
    }

    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);

    assert_kinds(reparsed.last_child().unwrap(), &[], &["text"]);
}

#[cfg(feature = "phoenix_heex")]
#[test]
fn footnote_definition_past_an_empty_paragraph_is_written_before_an_open_raw_block() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.extension.phoenix_heex = true;
    options.parse.leave_footnote_definitions = true;
    options.render.r#unsafe = true;
    let root = parse_document(&arena, "[^x]:\n    <P>\n\na\n\n[^b]: c\n", &options);
    let definition = root.first_child().unwrap();
    match definition.data_mut().value {
        NodeValue::FootnoteDefinition(ref mut nfd) => nfd.name = "]".into(),
        ref value => panic!("unexpected {value:?}"),
    }
    let paragraph = definition.next_sibling().unwrap();
    paragraph.first_child().unwrap().detach();

    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);

    assert_kinds(reparsed, &[], &["footnote_definition", "heex_block"]);
}

#[test]
fn list_ending_an_unwritten_footnote_definition_leaves_the_indented_html_block_out() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.footnotes = true;
    options.parse.leave_footnote_definitions = true;
    options.render.r#unsafe = true;
    let root = parse_document(&arena, "[^x]:\n    - a\n\n  <?\n#\n", &options);
    assert_kinds(root, &[], &["footnote_definition", "html_block"]);
    match root.first_child().unwrap().data_mut().value {
        NodeValue::FootnoteDefinition(ref mut nfd) => nfd.name = "]".into(),
        ref value => panic!("unexpected {value:?}"),
    }

    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);

    assert_kinds(reparsed, &[], &["list", "html_block"]);
}

#[test_case("-\r")]
#[test_case("- -\r\na\n")]
fn indented_code_of_dashes_before_a_carriage_return_opens_no_thematic_break(literal: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.parse.default_info_string = Some("rust".into());
    let root = parse_document(&arena, "-     a\n", &options);
    let code = at(root, &[0, 0, 0]);
    match code.data_mut().value {
        NodeValue::CodeBlock(ref mut ncb) => ncb.literal = literal.into(),
        ref value => panic!("unexpected {value:?}"),
    }

    let mut written = String::new();
    cm::format_document(root, &options, &mut written).unwrap();
    let reparsed = parse_document(&arena, &written, &options);

    assert_kinds(reparsed, &[], &["list"]);
}

#[test_case("`", "- [`] &#96;\n")]
#[test_case("a`b`", "- [`] a&#96;b&#96;\n")]
fn text_backtick_after_a_backtick_task_marker_closes_no_code_span(literal: &str, cm: &str) {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.tasklist = true;
    options.parse.relaxed_tasklist_matching = true;
    let root = parse_document(&arena, "- [`] a\n", &options);
    let content = at(root, &[0, 0, 0, 0]);
    match content.data_mut().value {
        NodeValue::Text(ref mut text) => *text = literal.into(),
        ref value => panic!("unexpected {value:?}"),
    }

    let reparsed = reparse(&arena, root, &options, cm);

    assert_kinds(reparsed, &[0], &["taskitem"]);
}
