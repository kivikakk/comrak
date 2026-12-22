use std::sync::Arc;

use pretty_assertions::assert_eq;

use crate::nodes::NodeLinkReferenceDefinition;
use crate::options::BrokenLinkReference;

use super::*;

fn leave() -> Options<'static> {
    let mut options = Options::default();
    options.parse.leave_link_reference_definitions = true;
    options
}

fn definitions(input: &str, options: &Options) -> Vec<NodeLinkReferenceDefinition> {
    let arena = Arena::new();
    let root = parse_document(&arena, input, options);
    root.descendants()
        .filter_map(|node| match node.data().value {
            NodeValue::LinkReferenceDefinition(ref nlrd) => Some((**nlrd).clone()),
            _ => None,
        })
        .collect()
}

fn references(input: &str, options: &Options) -> Vec<Option<String>> {
    let arena = Arena::new();
    let root = parse_document(&arena, input, options);
    root.descendants()
        .filter_map(|node| match node.data().value {
            NodeValue::Link(ref nl) | NodeValue::Image(ref nl) => Some(nl.reference.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn absent_by_default() {
    assert_eq!(definitions("[a]: /b\n\n[a]\n", &Options::default()), vec![]);
}

#[test]
fn fields() {
    assert_eq!(
        definitions(
            "[Foo\n  Bar]: /url 'the title'\n[FOO BAR]: /duplicate\n[ẞ]: <>\n",
            &leave()
        ),
        vec![
            NodeLinkReferenceDefinition {
                label: "Foo Bar".into(),
                normalized_label: "foo bar".into(),
                url: "/url".into(),
                title: "the title".into(),
            },
            NodeLinkReferenceDefinition {
                label: "FOO BAR".into(),
                normalized_label: "foo bar".into(),
                url: "/duplicate".into(),
                title: "".into(),
            },
            NodeLinkReferenceDefinition {
                label: "ẞ".into(),
                normalized_label: "ss".into(),
                url: "".into(),
                title: "".into(),
            },
        ]
    );
}

#[test]
fn constructor_normalizes_label() {
    assert_eq!(
        NodeLinkReferenceDefinition::new("  Foo\n Bar ", "/url", "title"),
        NodeLinkReferenceDefinition {
            label: "Foo Bar".into(),
            normalized_label: "foo bar".into(),
            url: "/url".into(),
            title: "title".into(),
        }
    );
}

#[test]
fn link_references() {
    let input =
        "[Foo]: /url\n\n[a][FOO] [b][foo  ] [Foo][] [foo] ![FOO] [c](/inline) <http://auto>\n";
    let expected = vec![
        Some("foo".to_string()),
        Some("foo".to_string()),
        Some("foo".to_string()),
        Some("foo".to_string()),
        Some("foo".to_string()),
        None,
        None,
    ];
    assert_eq!(references(input, &Options::default()), expected);
    assert_eq!(references(input, &leave()), expected);
}

#[test]
fn broken_link_callback_reference() {
    let mut options = leave();
    let callback = |link_ref: BrokenLinkReference| {
        Some(ResolvedReference::new(
            format!("/{}", link_ref.normalized),
            "",
        ))
    };
    options.parse.broken_link_callback = Some(Arc::new(callback));
    assert_eq!(
        references("[Missing]\n", &options),
        vec![Some("missing".to_string())]
    );
    assert_eq!(definitions("[Missing]\n", &options), vec![]);
}

#[test]
fn tree() {
    assert_ast_match!(
        [parse.leave_link_reference_definitions],
        "[a]: /a\n"
        "para\n"
        "\n"
        "> [b]:\n"
        "> /b\n"
        "> 'title'\n"
        "\n"
        "[c]: /c\n"
        "Setext\n"
        "======\n"
        "\n"
        "- # h\n"
        "  [d]: /d\n"
        "\n"
        "  [e]: /e\n"
        "- x\n"
        "\n"
        "  [f]: /f\n",
        (document (1:1-18:9) [
            (link_reference_definition (1:1-1:7))
            (paragraph (2:1-2:4) [
                (text (2:1-2:4) "para")
            ])
            (block_quote (4:1-6:9) [
                (link_reference_definition (4:3-6:9))
            ])
            (link_reference_definition (8:1-8:7))
            (heading (9:1-10:6) [
                (text (9:1-9:6) "Setext")
            ])
            (list (12:1-18:9) [
                (item (12:1-15:9) [
                    (heading (12:3-12:5) [
                        (text (12:5-12:5) "h")
                    ])
                    (link_reference_definition (13:3-13:9))
                    (link_reference_definition (15:3-15:9))
                ])
                (item (16:1-18:9) [
                    (paragraph (16:3-16:3) [
                        (text (16:3-16:3) "x")
                    ])
                    (link_reference_definition (18:3-18:9))
                ])
            ])
        ])
    );
}

#[test]
fn moves_with_footnote_definition() {
    assert_ast_match!(
        [extension.footnotes, parse.leave_link_reference_definitions],
        "x[^1]\n"
        "\n"
        "[^1]: [a]: /b\n"
        "    [a]\n"
        "\n"
        "after\n",
        (document (1:1-6:5) [
            (paragraph (1:1-1:5) [
                (text (1:1-1:1) "x")
                (footnote_reference (1:2-1:5))
            ])
            (paragraph (6:1-6:5) [
                (text (6:1-6:5) "after")
            ])
            (footnote_definition (3:1-4:7) [
                (link_reference_definition (3:7-3:13))
                (paragraph (4:5-4:7) [
                    (link (4:5-4:7) "/b" [
                        (text (4:6-4:6) "a")
                    ])
                ])
            ])
        ])
    );
}

#[test]
fn before_description_term() {
    assert_ast_match!(
        [extension.description_lists, parse.leave_link_reference_definitions],
        "[r]: /u\n"
        "d\n"
        "\n"
        ": e\n",
        (document (1:1-4:3) [
            (link_reference_definition (1:1-1:7))
            (description_list (2:1-4:3) [
                (description_item (2:1-4:3) [
                    (description_term (2:1-2:1) [
                        (paragraph (2:1-2:1) [
                            (text (2:1-2:1) "d")
                        ])
                    ])
                    (description_details (4:1-4:3) [
                        (paragraph (4:3-4:3) [
                            (text (4:3-4:3) "e")
                        ])
                    ])
                ])
            ])
        ])
    );
}

#[test]
fn between_description_items() {
    assert_ast_match!(
        [extension.description_lists, parse.leave_link_reference_definitions],
        "d\n"
        ": e\n"
        "\n"
        "[r]: /u\n"
        "\n"
        "f\n"
        ": g\n",
        (document (1:1-7:3) [
            (description_list (1:1-7:3) [
                (description_item (1:1-2:3) [
                    (description_term (1:1-1:1) [
                        (paragraph (1:1-1:1) [
                            (text (1:1-1:1) "d")
                        ])
                    ])
                    (description_details (2:1-2:3) [
                        (paragraph (2:3-2:3) [
                            (text (2:3-2:3) "e")
                        ])
                    ])
                ])
                (link_reference_definition (4:1-4:7))
                (description_item (6:1-7:3) [
                    (description_term (6:1-6:1) [
                        (paragraph (6:1-6:1) [
                            (text (6:1-6:1) "f")
                        ])
                    ])
                    (description_details (7:1-7:3) [
                        (paragraph (7:3-7:3) [
                            (text (7:3-7:3) "g")
                        ])
                    ])
                ])
            ])
        ])
    );
}

#[cfg(feature = "grid_table")]
#[test]
fn grid_table_cell() {
    assert_ast_match!(
        [extension.grid_table, parse.leave_link_reference_definitions],
        "+------------+\n"
        "| [b]: /u    |\n"
        "| [b]        |\n"
        "+------------+\n",
        (document (1:1-4:14) [
            (grid_table (1:1-4:14) [
                (grid_table_row (2:1-3:14) [
                    (grid_table_cell (2:2-3:13) [
                        (link_reference_definition (2:3-2:9))
                        (paragraph (3:3-3:5) [
                            (link (3:3-3:5) "/u" [
                                (text (3:4-3:4) "b")
                            ])
                        ])
                    ])
                ])
            ])
        ])
    );
}

#[test]
fn html_unaffected() {
    for input in [
        "- [a]: /b\n\n  c\n- d\n",
        "- # h\n  [a]: /b\n\n  c\n- d\n",
        "- a\n\n  [b]: /c\n- d\n",
        "> [a]: /b\n",
        "[a]: /b\n\n- a\n\n[x]: /y\n\n- [a]\n",
    ] {
        let arena = Arena::new();
        let mut without = String::new();
        html::format_document(
            parse_document(&arena, input, &Options::default()),
            &Options::default(),
            &mut without,
        )
        .unwrap();
        html_opts_w(input, &without, true, &leave());
    }
}

#[test]
fn commonmark_output() {
    for (input, expected) in [
        (
            "[Foo  Bar]: /url \"t\"\n[x]: <>\n\n[foo bar]\n",
            "[Foo Bar]: /url \"t\"\n\n[x]: <>\n\n[foo bar](/url \"t\")\n",
        ),
        ("> [a]:\n> /b\n", "> [a]: /b\n"),
        ("- a\n\n[x]: /y\n\n- b\n", "- a\n\n[x]: /y\n\n- b\n"),
        ("- # h\n  [a]: /b\n- c\n", "- # h\n  [a]: /b\n- c\n"),
        ("- foo\n\n  [a]: /b\n", "- foo\n  \n  [a]: /b\n"),
        ("- > foo\n\n  [a]: /b\n", "- > foo\n  \n  [a]: /b\n"),
        ("- [a]: /b\n\n  \"c\"\n- d\n", "- [a]: /b\n  \\\"c\"\n- d\n"),
        (
            "- [a]: /b \"t\"\n\n  \"c\"\n- d\n",
            "- [a]: /b \"t\"\n  \"c\"\n- d\n",
        ),
        ("[a]: /b\n\n\"c\"\n", "[a]: /b\n\n\"c\"\n"),
    ] {
        commonmark(input, expected, Some(&leave()));
    }
}

#[test]
fn commonmark_round_trip() {
    for input in [
        "- foo\n\n  [a]: /b\n",
        "- > foo\n\n  [a]: /b\n",
        "- <div>\n\n  [a]: /b\n",
        "- | a |\n  |---|\n\n  [a]: /b\n",
        "- # h\n  [a]: /b\n\n  c\n- d\n",
        "- [a]: /b\n\n  \"c\"\n- d\n",
        "- [a]: /b\n\n  'c'\n- d\n",
        "- [a]: /b\n\n  (c)\n- d\n",
        "- [a]: /b\n\n  \"c\n  d\"\n- e\n",
        "- a\n\n[x]: /y\n\n- b\n",
        "[r]: /u\nd\n\n: e\n",
        "d\n: e\n\n[r]: /u\n\nf\n: g\n",
        "d\n\n[r]: /u\n\n: e\n",
    ] {
        let mut options = leave();
        options.extension.table = true;
        options.extension.description_lists = true;
        let arena = Arena::new();
        let root = parse_document(&arena, input, &options);
        let mut xml = String::new();
        crate::xml::format_document(root, &options, &mut xml).unwrap();
        let mut md = String::new();
        cm::format_document(root, &options, &mut md).unwrap();
        let reparsed = parse_document(&arena, &md, &options);
        let mut xml_rt = String::new();
        crate::xml::format_document(reparsed, &options, &mut xml_rt).unwrap();
        compare_strs(&xml_rt, &xml, "roundtrip", &md);
    }
}

#[test]
fn xml_output() {
    xml_opts(
        "[A]: /u \"t&\"\n",
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE document SYSTEM \"CommonMark.dtd\">\n",
            "<document xmlns=\"http://commonmark.org/xml/1.0\">\n",
            "  <link_reference_definition label=\"A\" destination=\"/u\" title=\"t&amp;\" />\n",
            "</document>\n",
        ),
        |options| options.parse.leave_link_reference_definitions = true,
    );
}
