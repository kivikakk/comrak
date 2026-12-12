use super::*;

#[test]
fn superscript() {
    html_opts!(
        [extension.superscript],
        "e = mc^2^.\n",
        "<p>e = mc<sup>2</sup>.</p>\n",
    );
}

#[test]
fn superscript_negative_exponents_are_real() {
    html_opts!(
        [extension.superscript],
        "i^-2^ = -1.\n",
        "<p>i<sup>-2</sup> = -1.</p>\n",
    );
}

#[test]
fn subscript() {
    html_opts!(
        [extension.subscript],
        "f~i~ = f~i - 2~ + f~i - 1~.\n",
        "<p>f<sub>i</sub> = f<sub>i - 2</sub> + f<sub>i - 1</sub>.</p>\n",
    );
}

#[test]
fn subscript_negative_terms_are_real() {
    html_opts!(
        [extension.subscript],
        "f~i~ = f~-2 + i~ + f~-1 + i~.\n",
        "<p>f<sub>i</sub> = f<sub>-2 + i</sub> + f<sub>-1 + i</sub>.</p>\n",
    );
}

#[test]
fn superscript_inside_brackets() {
    html_opts!(
        [extension.superscript],
        "[a^2^](/u) and ![b^2^](/i) and [c^2^] and [ d^2^\n",
        concat!(
            "<p><a href=\"/u\">a<sup>2</sup></a> and <img src=\"/i\" alt=\"b2\" /> ",
            "and [c<sup>2</sup>] and [ d<sup>2</sup></p>\n"
        ),
    );
}

#[test]
fn superscript_beside_footnote_references() {
    html_opts!(
        [extension.superscript, extension.footnotes],
        "a[^1] b^c^ [^1]^d^ [^x] e^f^\n\n[^1]: one\n",
        concat!(
            "<p>a<sup class=\"footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1\" data-footnote-ref>1</a></sup> ",
            "b<sup>c</sup> ",
            "<sup class=\"footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1-2\" data-footnote-ref>1</a></sup><sup>d</sup> ",
            "[<sup>x] e</sup>f^</p>\n",
            "<section class=\"footnotes\" data-footnotes>\n",
            "<ol>\n",
            "<li id=\"fn-1\">\n",
            "<p>one <a href=\"#fnref-1\" class=\"footnote-backref\" data-footnote-backref data-footnote-backref-idx=\"1\" aria-label=\"Back to reference 1\">↩</a> ",
            "<a href=\"#fnref-1-2\" class=\"footnote-backref\" data-footnote-backref data-footnote-backref-idx=\"1-2\" aria-label=\"Back to reference 1-2\">↩<sup class=\"footnote-ref\">2</sup></a></p>\n",
            "</li>\n",
            "</ol>\n",
            "</section>\n"
        ),
    );
}

#[test]
fn punctuation_does_not_affect_flanking() {
    html_opts!(
        [extension.superscript, extension.subscript],
        "a^b.^c a~b.~c 「^a」^b 「~a」~b x^(1)^y\n",
        concat!(
            "<p>a<sup>b.</sup>c a<sub>b.</sub>c 「<sup>a」</sup>b 「<sub>a」</sub>b ",
            "x<sup>(1)</sup>y</p>\n"
        ),
    );
}

#[test]
fn whitespace_still_affects_flanking() {
    html_opts!(
        [extension.superscript, extension.subscript],
        "a^ b^ a^b ^ a~ b~ a~b ~\n",
        "<p>a^ b^ a^b ^ a~ b~ a~b ~</p>\n",
    );
}

#[test]
fn subscript_leaves_strikethrough_flanking_alone() {
    html_opts!(
        [extension.strikethrough],
        "a~~(b)~~ c\n",
        "<p>a~~(b)~~ c</p>\n",
    );
    html_opts!(
        [extension.strikethrough, extension.subscript],
        "a~~(b)~~ c and a~(b)~ c\n",
        "<p>a~~(b)~~ c and a<sub>(b)</sub> c</p>\n",
    );
}

#[test]
fn carets_pair_one_at_a_time() {
    html_opts!(
        [extension.superscript],
        "^^a^^ ^^^b^^^ ^^c^\n",
        concat!(
            "<p><sup><sup>a</sup></sup> <sup><sup><sup>b</sup></sup></sup> ",
            "^<sup>c</sup></p>\n"
        ),
    );
}

#[test]
fn carets_pair_whatever_their_lengths() {
    html_opts!(
        [extension.superscript],
        "x^^y^z^ and a^b^^c^\n",
        "<p>x<sup><sup>y</sup>z</sup> and a<sup>b</sup><sup>c</sup></p>\n",
    );
}

#[test]
fn escaped_carets_beside_superscript_read_back_alike() {
    html_opts!(
        [extension.superscript],
        "^^^a^b^\n",
        "<p>^<sup><sup>a</sup>b</sup></p>\n",
    );
    html_opts!(
        [extension.superscript],
        "^^b ^ab^^\n",
        "<p>^<sup>b <sup>ab</sup></sup></p>\n",
    );
    html_opts!(
        [extension.superscript],
        "^b ^a^^^\n",
        "<p><sup>b <sup>a</sup></sup>^</p>\n",
    );
    html_opts!(
        [extension.superscript],
        "^^^b^ b^\n",
        "<p>^<sup><sup>b</sup> b</sup></p>\n",
    );
}

#[test]
fn commonmark_escapes_literal_carets() {
    let mut options = Options::default();
    options.extension.superscript = true;
    commonmark(
        "\\^a^ b^c^ d ^ e\n",
        "\\^a\\^ b^c^ d \\^ e\n",
        Some(&options),
    );
    commonmark("a^b\n", "a^b\n", None);
}
