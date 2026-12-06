#![cfg(feature = "shortcodes")]

use super::*;

#[test]
fn emojis() {
    // Test match
    html_opts!(
        [extension.shortcodes],
        "Hello, happy days! :smile:\n",
        "<p>Hello, happy days! 😄</p>\n",
    );

    // Test match
    html_opts!(
        [extension.shortcodes],
        ":smile::smile::smile::smile:\n",
        "<p>😄😄😄😄</p>\n",
    );

    // Test match
    html_opts!(
        [extension.shortcodes],
        ":smile:::smile:::smile:::smile:\n",
        "<p>😄:😄:😄:😄</p>\n",
    );

    // Test no match
    html_opts!(
        [extension.shortcodes],
        "Hello, happy days! :diego:\n",
        "<p>Hello, happy days! :diego:</p>\n",
    );
}

#[test]
fn emojis_with_autolink_sourcepos() {
    html_opts!(
        [extension.shortcodes, extension.autolink],
        "x :dog: y http://a.b/c z :// w\n",
        "<p>x 🐶 y <a href=\"http://a.b/c\">http://a.b/c</a> z :// w</p>\n",
    );
}

#[test]
fn emojis_in_image_description() {
    html_opts!(
        [extension.shortcodes],
        "![:smile: *a* :+1:](/u)\n",
        "<p><img src=\"/u\" alt=\"😄 a 👍\" /></p>\n",
    );
}

#[test]
fn emojis_specials() {
    // Take a quick trip to https://raw.githubusercontent.com/github/gemoji/master/db/emoji.json
    // with `jq -r .[].aliases[] | sort | grep -E '[^a-z_-]'` to see what else there is to see.
    html_opts!(
        [extension.shortcodes],
        ":+1: :-1: :clock12::1234: :1st_place_medal: :e-mail: :non-potable_water:",
        "<p>👍 👎 🕛🔢 🥇 📧 🚱</p>\n",
    );
}

#[test]
fn literal_shortcodes_round_trip() {
    html_opts!(
        [extension.shortcodes],
        "\\:smile: :smile\\: &#58;+1&#58; \\:smile:+1: \\:smile\\:+1\\:\n",
        "<p>:smile: :smile: :+1: :smile👍 :smile:+1:</p>\n",
    );
}

#[test]
fn literal_shortcodes_escape_only_their_opening_colon() {
    let mut options = Options::default();
    options.extension.shortcodes = true;
    commonmark(
        "1:2:3 10\\:100: \\:diego: \\:smile:+1: \\:smile\\:+1\\:\n",
        "1:2:3 10\\:100: :diego: \\:smile:+1: \\:smile\\:+1:\n",
        Some(&options),
    );
}
