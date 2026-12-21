use ntest::test_case;
use pretty_assertions::assert_eq;

use super::*;

#[test]
fn spoiler() {
    html_opts!(
        [extension.spoiler],
        "The ||dog dies at the end of Marley and Me||.\n",
        "<p>The <span class=\"spoiler\">dog dies at the end of Marley and Me</span>.</p>\n",
    );
}

#[test]
fn spoiler_in_table() {
    html_opts!(
        [extension.table, extension.spoiler],
        "Text | Result\n--- | ---\n`||some clever text||` | ||some clever text||\n",
        concat!(
            "<table>\n",
            "<thead>\n",
            "<tr>\n",
            "<th>Text</th>\n",
            "<th>Result</th>\n",
            "</tr>\n",
            "</thead>\n",
            "<tbody>\n",
            "<tr>\n",
            "<td><code>||some clever text||</code></td>\n",
            "<td><span class=\"spoiler\">some clever text</span></td>\n",
            "</tr>\n",
            "</tbody>\n",
            "</table>\n"
        ),
    );
}

#[test]
fn spoiler_regressions() {
    html_opts!(
        [extension.spoiler],
        "|should not be spoiler|\n||should be spoiler||\n|||should be spoiler surrounded by pipes|||",
        concat!(
            "<p>|should not be spoiler|\n",
            "<span class=\"spoiler\">should be spoiler</span>\n",
            "|<span class=\"spoiler\">should be spoiler surrounded by pipes</span>|</p>\n"
        ),
    );
}

#[test]
fn mismatched_spoilers() {
    html_opts!(
        [extension.spoiler],
        "|||this is a spoiler with pipe in front||\n||this is a spoiler with pipe after|\n||this is not a spoiler|||",
        concat!(
            "<p>|<span class=\"spoiler\">this is a spoiler with pipe in front</span>\n",
            "<span class=\"spoiler\">this is a spoiler with pipe after|\n",
            "</span>this is not a spoiler|||</p>\n"
        ),
    );
}

#[test]
fn spoiler_is_not_flanking() {
    html_opts!(
        [extension.spoiler],
        "|| test ||",
        "<p><span class=\"spoiler\"> test </span></p>\n"
    );
    html_opts!(
        [extension.spoiler],
        "|| test ||.",
        "<p><span class=\"spoiler\"> test </span>.</p>\n"
    );
    html_opts!(
        [extension.spoiler],
        "|| test ||, test",
        "<p><span class=\"spoiler\"> test </span>, test</p>\n"
    );
    html_opts!(
        [extension.spoiler],
        "(|| test ||)",
        "<p>(<span class=\"spoiler\"> test </span>)</p>\n"
    );
    html_opts!(
        [extension.spoiler],
        "|| test ||test",
        "<p><span class=\"spoiler\"> test </span>test</p>\n"
    );
}

#[test]
fn escaped_tag_delimiters_are_collected_as_text() {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.subscript = true;
    let root = parse_document(&arena, "# ~~a~~ b\n", &options);
    let heading = root.first_child().unwrap();

    assert!(
        heading
            .children()
            .any(|child| node_matches!(child, NodeValue::EscapedTag(..)))
    );
    assert_eq!(heading.collect_text(), "~~a~~ b");
}

#[test_case("# ~~a~~ b\n", "# \\~\\~a\\~\\~ b\n")]
#[test_case("![~~a~~ b](c)\n", "![\\~\\~a\\~\\~ b](c)\n")]
#[test_case("![*~~a~~* b](c)\n", "![*\\~\\~a\\~\\~* b](c)\n")]
fn escaped_tag_renders_as_its_literal_text_would(tagged: &str, literal: &str) {
    let mut options = Options::default();
    options.extension.subscript = true;
    options.extension.header_id_prefix = Some("h-".to_string());
    assert_eq!(
        markdown_to_html(tagged, &options),
        markdown_to_html(literal, &options)
    );
}

#[test_case("|a|\n", "<p>|a|</p>\n")]
#[test_case("a|b *c|d e*\n", "<p>a|b <em>c|d e</em></p>\n")]
#[test_case("||a *b| c*\n", "<p>||a <em>b| c</em></p>\n")]
#[test_case("|||a|||\n", "<p>|<span class=\"spoiler\">a</span>|</p>\n")]
fn single_pipes_are_text(input: &str, expected: &str) {
    html_opts!([extension.spoiler], input, expected);
}

#[test]
fn spoiler_at_table_row_start() {
    html_opts!(
        [extension.table, extension.spoiler],
        "||a|| | b\n--- | ---\n|| c | d |\n||| e | f |\n|||g|| | h |\n",
        concat!(
            "<table>\n",
            "<thead>\n",
            "<tr>\n",
            "<th><span class=\"spoiler\">a</span></th>\n",
            "<th>b</th>\n",
            "</tr>\n",
            "</thead>\n",
            "<tbody>\n",
            "<tr>\n",
            "<td>|| c</td>\n",
            "<td>d</td>\n",
            "</tr>\n",
            "<tr>\n",
            "<td>|| e</td>\n",
            "<td>f</td>\n",
            "</tr>\n",
            "<tr>\n",
            "<td><span class=\"spoiler\">g</span></td>\n",
            "<td>h</td>\n",
            "</tr>\n",
            "</tbody>\n",
            "</table>\n"
        ),
    );
}
