use crate::nodes::{Ast, LineColumn, NodeLink, NodeWikiLink};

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
