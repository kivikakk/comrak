use super::*;

#[test]
fn no_empty_link() {
    html_opts!(
        [parse.ignore_empty_links],
        "[](https://example.com/evil-link-for-seo-spam)",
        "<p>[](https://example.com/evil-link-for-seo-spam)</p>\n",
    );

    html_opts!(
        [parse.ignore_empty_links],
        "[    ](https://example.com/evil-link-for-seo-spam)",
        "<p>[    ](https://example.com/evil-link-for-seo-spam)</p>\n",
    );
}

#[test]
fn empty_image_allowed() {
    html_opts!(
        [parse.ignore_empty_links],
        "![   ](https://example.com/evil-link-for-seo-spam)",
        "<p><img src=\"https://example.com/evil-link-for-seo-spam\" alt=\"   \" /></p>\n",
    );
}

#[test]
fn image_inside_link_allowed() {
    html_opts!(
        [parse.ignore_empty_links],
        "[![](https://example.com/image.png)](https://example.com/)",
        "<p><a href=\"https://example.com/\"><img src=\"https://example.com/image.png\" alt=\"\" /></a></p>\n",
    );
}

#[test]
fn link_of_line_breaks_ignored() {
    html_opts!(
        [parse.ignore_empty_links],
        "[\n](https://example.com/)",
        "<p>[\n](https://example.com/)</p>\n",
    );

    html_opts!(
        [parse.ignore_empty_links],
        "[ \n\t](https://example.com/)",
        "<p>[\n](https://example.com/)</p>\n",
    );

    html_opts!(
        [parse.ignore_empty_links],
        "[\\\n](https://example.com/)",
        "<p>[<br />\n](https://example.com/)</p>\n",
    );

    html_opts!(
        [parse.ignore_empty_links],
        "[&#10;](https://example.com/)",
        "<p>[\n](https://example.com/)</p>\n",
    );
}

#[test]
fn link_of_line_break_and_text_allowed() {
    html_opts!(
        [parse.ignore_empty_links],
        "[\na](https://example.com/) [&#10;a](https://example.com/)",
        "<p><a href=\"https://example.com/\">\na</a> <a href=\"https://example.com/\">\na</a></p>\n",
    );
}

#[test]
#[allow(deprecated)]
fn deprecated_render_option_still_applies() {
    html_opts!(
        [render.ignore_empty_links],
        "[](https://example.com/evil-link-for-seo-spam)",
        "<p>[](https://example.com/evil-link-for-seo-spam)</p>\n",
    );
}
