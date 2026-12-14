use super::*;

#[test]
fn greentext_preserved() {
    html_opts!(
        [extension.greentext, render.hardbreaks],
        ">implying\n>>implying",
        "<p>&gt;implying<br />\n&gt;&gt;implying</p>\n"
    );
}

#[test]
fn empty_line() {
    html_opts!([extension.greentext], ">", "<p>&gt;</p>\n");
}

#[test]
fn separate_quotes_on_line_end() {
    html_opts!(
        [extension.greentext],
        "> 1\n>\n> 2",
        "<blockquote>\n<p>1</p>\n<p>2</p>\n</blockquote>\n"
    );
}

#[test]
fn unnest_quotes_on_line_end() {
    html_opts!(
        [extension.greentext],
        "> 1\n> > 2\n> 1",
        "<blockquote>\n<p>1</p>\n<blockquote>\n<p>2</p>\n</blockquote>\n<p>1</p>\n</blockquote>\n"
    );
}

#[test]
fn unnest_quotes_on_line_end_commonmark() {
    html_opts!(
        [extension.greentext],
        "> 1\n> > 2\n> \n> 1",
        "<blockquote>\n<p>1</p>\n<blockquote>\n<p>2</p>\n</blockquote>\n<p>1</p>\n</blockquote>\n"
    );
}

#[test]
fn greentext_disabled_blockquote() {
    assert_ast_match!(
        [],
        "> First line.\n> The second sentence in the first line.\n>\n> Second line.",
        (document (1:1-4:14) [
            (block_quote (1:1-4:14) [
                (paragraph (1:3-2:40) [
                    (text (1:3-1:13) "First line.")
                    (softbreak (1:14-1:14))
                    (text (2:3-2:40) "The second sentence in the first line.")
                ])
                (paragraph (4:3-4:14) [
                    (text (4:3-4:14) "Second line.")
                ])
            ])
        ])
    );
}

#[test]
fn greentext_enabled_blockquote() {
    assert_ast_match!(
        [extension.greentext],
        "> First line.\n> The second sentence in the first line.\n>\n> Second line.",
        (document (1:1-4:14) [
            (block_quote (1:1-4:14) [
                (paragraph (1:3-2:40) [
                    (text (1:3-1:13) "First line.")
                    (softbreak (1:14-1:14))
                    (text (2:3-2:40) "The second sentence in the first line.")
                ])
                (paragraph (4:3-4:14) [
                    (text (4:3-4:14) "Second line.")
                ])
            ])
        ])
    );
}

#[test]
fn greentext_disabled_blockquote_alerts() {
    html_opts!(
        [extension.alerts],
        "> [!Note]\n> This is the first line.\n>\n> Second line.",
        concat!(
            "<div class=\"markdown-alert markdown-alert-note\">\n",
            "<p class=\"markdown-alert-title\">Note</p>\n",
            "<p>This is the first line.</p>\n",
            "<p>Second line.</p>\n",
            "</div>\n",
        ),
    );
}

#[test]
fn greentext_enabled_blockquote_alerts() {
    html_opts!(
        [extension.greentext, extension.alerts],
        "> [!Note]\n> This is the first line.\n>\n> Second line.",
        concat!(
            "<div class=\"markdown-alert markdown-alert-note\">\n",
            "<p class=\"markdown-alert-title\">Note</p>\n",
            "<p>This is the first line.</p>\n",
            "<p>Second line.</p>\n",
            "</div>\n",
        ),
    );
}

#[test]
fn no_lazy_continuation_inside_other_containers() {
    html_opts!(
        [extension.greentext],
        "- > a\n  b\n",
        "<ul>\n<li>\n<blockquote>\n<p>a</p>\n</blockquote>\nb</li>\n</ul>\n"
    );
    html_opts!(
        [extension.greentext],
        "> - a\n> b\n",
        "<blockquote>\n<ul>\n<li>a</li>\n</ul>\n<p>b</p>\n</blockquote>\n"
    );
}

#[test]
fn greentext_continues_quote() {
    html_opts!(
        [extension.greentext],
        "> a\n>implying\n>\n>>b\n",
        "<blockquote>\n<p>a\nimplying</p>\n<p>&gt;b</p>\n</blockquote>\n"
    );
}

#[test]
fn greentext_alerts_and_callouts_need_space() {
    html_opts!(
        [extension.greentext, extension.alerts],
        ">[!NOTE]\n>a\n",
        "<p>&gt;[!NOTE]\n&gt;a</p>\n"
    );
    html_opts!(
        [extension.greentext, extension.alerts],
        ">\t[!NOTE]\n> a\n",
        concat!(
            "<div class=\"markdown-alert markdown-alert-note\">\n",
            "<p class=\"markdown-alert-title\">Note</p>\n",
            "<p>a</p>\n",
            "</div>\n",
        ),
    );
    html_opts!(
        [
            extension.greentext,
            extension.alerts,
            extension.multiline_block_quotes
        ],
        ">>>[!NOTE]\na\n>>>\n",
        concat!(
            "<div class=\"markdown-alert markdown-alert-note\">\n",
            "<p class=\"markdown-alert-title\">Note</p>\n",
            "<p>a</p>\n",
            "</div>\n",
        ),
    );
    html_opts!(
        [extension.greentext, extension.ofm_callouts],
        ">[!note] Title\n",
        "<p>&gt;[!note] Title</p>\n"
    );
}
