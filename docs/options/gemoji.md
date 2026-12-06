---
title: Gemoji shortcodes
---

`--gemoji` (`extension.shortcodes`) replaces each emoji [shortcode](@), like `:smile:`, with the corresponding emoji.  The shortcodes are from [gemoji](https://github.com/github/gemoji), the emoji library github.com uses.  In the library, the option needs the `shortcodes` Cargo feature.

By default, a shortcode is plain text:

```````````````````````````````` example
Happy Friday! :smile:
.
<p>Happy Friday! :smile:</p>
````````````````````````````````

With `--gemoji`, it's replaced with its emoji:

```````````````````````````````` example --gemoji
Happy Friday! :smile:
.
<p>Happy Friday! 😄</p>
````````````````````````````````

Comrak added shortcodes in 0.16.0 ([#260](https://github.com/kivikakk/comrak/pull/260)).  The flag was `--gemojis` until 0.45.0 ([#641](https://github.com/kivikakk/comrak/pull/641)).

## Shortcodes

A [shortcode] is a colon, the name of an emoji, and another colon.  The names are those recognised by gemoji 4.1.0, which Comrak gets from the [`emojis`](https://crates.io/crates/emojis) crate.  Names consist of lowercase ASCII letters, digits, `+`, `-` and `_`.  Some emoji have more than one name:

```````````````````````````````` example --gemoji
:+1: :thumbsup: :-1: :clock12::1234: :1st_place_medal: :e-mail: :non-potable_water:
.
<p>👍 👍 👎 🕛🔢 🥇 📧 🚱</p>
````````````````````````````````

Names are case-sensitive, and can't contain spaces.  A word between colons that isn't one of gemoji's names is left as-is:

```````````````````````````````` example --gemoji
:diego: :Smile: :smile : :smi le:
.
<p>:diego: :Smile: :smile : :smi le:</p>
````````````````````````````````

Comrak recognises shortcodes anywhere in text, including inside words and numbers:

```````````````````````````````` example --gemoji
a:smile:b 10:100:5
.
<p>a😄b 10💯5</p>
````````````````````````````````

Shortcodes may follow one another directly:

```````````````````````````````` example --gemoji
:smile::smile::smile::smile:

:smile:::smile:::smile:::smile:
.
<p>😄😄😄😄</p>
<p>😄:😄:😄:😄</p>
````````````````````````````````

Comrak looks for a shortcode at each colon in turn.  A shortcode's closing colon is part of it, and can't also begin the next one.  If a word between colons isn't a shortcode, though, its closing colon may begin one:

```````````````````````````````` example --gemoji
:foo:smile: :smile:+1:
.
<p>:foo😄 😄+1:</p>
````````````````````````````````

Comrak recognises shortcodes wherever it parses inline content, like headings, emphasis and link text:

```````````````````````````````` example --gemoji
# :tada: *:smile:* [:+1:](/u)
.
<h1>🎉 <em>😄</em> <a href="/u">👍</a></h1>
````````````````````````````````

Comrak doesn't recognise them in [code spans], link destinations or titles, [autolinks], or [raw HTML].  Text between two raw HTML tags is ordinary text, though:

```````````````````````````````` example --gemoji --unsafe
`:smile:` [a](/:smile: ":smile:") <http://a.com/:smile:> <span title=":smile:">:smile:</span>
.
<p><code>:smile:</code> <a href="/:smile:" title=":smile:">a</a> <a href="http://a.com/:smile:">http://a.com/:smile:</a> <span title=":smile:">😄</span></p>
````````````````````````````````

A [backslash escape] or an [entity reference] for either colon stops a shortcode from being recognised, so either one is a way to write a shortcode literally:

```````````````````````````````` example --gemoji
\:smile: :smile\: &#58;smile&#58;
.
<p>:smile: :smile: :smile:</p>
````````````````````````````````

## Output

HTML output writes the emoji as text.  Comrak doesn't wrap the emoji in an element, and doesn't give it a `data-sourcepos` attribute, even with [`--sourcepos`](sourcepos.html).

An [image description] is written as plain text in the `alt` attribute, and a shortcode in it is written as its emoji:

```````````````````````````````` example --gemoji
![:smile: Smile](/u)
.
<p><img src="/u" alt="😄 Smile" /></p>
````````````````````````````````

CommonMark output writes a shortcode back with its name.  A colon in text that would begin a shortcode when the output is read back is written with a backslash, like the opening colons in the CommonMark view of [example 10](#example-10).

If the options used for writing don't include `--gemoji`, a shortcode is written as its emoji instead.  So is a `NodeShortCode` built in code whose name doesn't correspond to its emoji.

XML output writes a `shortcode` element with its name in the `id`.  It doesn't include the emoji.

In the AST, a shortcode is a [`NodeValue::ShortCode`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.ShortCode).  Its [`NodeShortCode`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeShortCode.html) holds the name in `code` and the emoji in `emoji`. `NodeShortCode::resolve` looks up a shortcode.

## Interactions

With [autolinks](../extensions/autolink.html), an extended autolink is recognised first, and includes a shortcode's opening colon and name.  The closing colon is trailing punctuation, which the autolink leaves out:

```````````````````````````````` example --gemoji -e autolink
http://a.com/:smile: and www.a.com/:smile:
.
<p><a href="http://a.com/:smile">http://a.com/:smile</a>: and <a href="http://www.a.com/:smile">www.a.com/:smile</a>:</p>
````````````````````````````````

An `_` in a shortcode's name isn't an emphasis delimiter:

```````````````````````````````` example --gemoji
_a :smile_cat: b_
.
<p><em>a 😸 b</em></p>
````````````````````````````````

With [maths](../extensions/math.html), Comrak doesn't recognise shortcodes in a maths span:

```````````````````````````````` example --gemoji -e math-dollars
$:smile:$ :smile:
.
<p><span data-math-style="inline">:smile:</span> 😄</p>
````````````````````````````````

With [`--sourcepos`](sourcepos.html), XML output's `shortcode` element has a [source position](sourcepos.html#source-position), which covers both colons:

```````````````````````````````` example --gemoji --sourcepos
:smile: x
.
<p data-sourcepos="1:1-1:9">😄 x</p>
````````````````````````````````

With [header IDs](header-id-prefix.html), a heading's slug doesn't include its shortcodes' emoji ([example 20 on that page](header-id-prefix.html#example-20)).  Neither does the heading text in the anchor's `aria-label` and `data-heading-content` attributes.

[autolinks]: https://spec.commonmark.org/0.31.2/#autolinks
[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code spans]: https://spec.commonmark.org/0.31.2/#code-spans
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[image description]: https://spec.commonmark.org/0.31.2/#image-description
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
