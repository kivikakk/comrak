---
title: CommonMark wrap width
---

`--width` (`render.width`) wraps CommonMark output, so that its lines are no longer than the given number of characters where possible.  The default, 0, turns wrapping off.  The option applies to CommonMark output only (`-t commonmark`).

By default, CommonMark output writes a paragraph's lines as they are in the input:

```````````````````````````````` example -t commonmark
The quick brown fox jumps over the lazy dog.  The quick
brown fox jumps over the lazy dog.
.
The quick brown fox jumps over the lazy dog.  The quick
brown fox jumps over the lazy dog.
````````````````````````````````

With `--width 20`, it fills each line with as many words as fit in 20 characters:

```````````````````````````````` example -t commonmark --width 20
The quick brown fox jumps over the lazy dog.  The quick
brown fox jumps over the lazy dog.
.
The quick brown fox
jumps over the lazy
dog. The quick brown
fox jumps over the
lazy dog.
````````````````````````````````

HTML and XML output don't change, and neither does the AST.  [cmark-gfm](https://github.com/github/cmark-gfm) has the same option.  Comrak has had `--width` since its first release, 0.1.0.

## Wrapping

With the option, CommonMark output writes each [soft line break] as a space.  It then breaks lines at spaces: when a line would be longer than the width, Comrak breaks it at the last space before that point.  A run of spaces in text is written as a single space.  The result is a paragraph whose lines are filled again, even when they were shorter than the width in the input:

```````````````````````````````` example -t commonmark --width 80
This is a
paragraph with
short   lines.
.
This is a paragraph with short lines.
````````````````````````````````

The width counts characters, as Unicode code points.  A character that's displayed wide, like a CJK character, still counts as one:

```````````````````````````````` example -t commonmark --width 10
é é é é é é é é

日本 語の テキ スト です
.
é é é é é
é é é

日本 語の テキ
スト です
````````````````````````````````

The width includes the prefixes CommonMark output writes for [container blocks][container block], like `> ` for a [block quote] and the indentation of a [list item]:

```````````````````````````````` example -t commonmark --width 20
- a list item that goes on and on and on

> a block quote that also goes on and on
.
- a list item that
  goes on and on and
  on

> a block quote that
> also goes on and
> on
````````````````````````````````

A word longer than the width isn't broken.  Its line is longer than the width:

```````````````````````````````` example -t commonmark --width 10
a-long-word-without-spaces a b
.
a-long-word-without-spaces
a b
````````````````````````````````

A [hard line break] remains, and is written as a backslash followed by a line ending:

```````````````````````````````` example -t commonmark --width 10
aaa bbb ccc ddd\
eee fff ggg hhh
.
aaa bbb
ccc ddd\
eee fff
ggg hhh
````````````````````````````````

## Break points

Comrak doesn't break a line at a space where the new line would start a block, or otherwise mean something different.  For example, a new line can't start with a [list marker] like `-` or `1.`, or with `<`, which could start an HTML block.  The line is then longer than the width:

```````````````````````````````` example -t commonmark --width 10
aaaaaaa - b aaaaaaa 1. b aaaaaaa <div> b
.
aaaaaaa -
b
aaaaaaa 1.
b aaaaaaa <div> b
````````````````````````````````

Comrak doesn't break a line inside some inlines.  The spaces in a [code span], an [autolink], a [link destination] or a [raw HTML] tag aren't break points, and neither are the spaces next to an autolink or a raw HTML tag:

```````````````````````````````` example -t commonmark --width 10
`a code span` and <https://example.com/a> and <span title="b c">d</span>
.
`a code span`
and <https://example.com/a> and <span title="b c">d</span>
````````````````````````````````

Link text and a [link title] can be broken, and so can the space between a link's destination and its title:

```````````````````````````````` example -t commonmark --width 10
[link text that is long](https://example.com "a link title")
.
[link text
that is
long](https://example.com
"a link title")
````````````````````````````````

## Unwrapped blocks

Comrak only wraps the inline content of paragraphs and [setext headings][setext heading], in whichever [container block] they're in.  An [ATX heading] stays on one line:

```````````````````````````````` example -t commonmark --width 10
# a heading that is long

a heading
that is long
===
.
# a heading that is long

a heading
that is
long
===
````````````````````````````````

[Code blocks][indented code block] and [HTML blocks][HTML block] aren't wrapped either.

## Interactions

With [tables](../extensions/table.html), table rows aren't wrapped, since a row must stay on one line:

```````````````````````````````` example -t commonmark --width 10 -e table
| a b c d e f |
| --- |
.
| a b c d e f |
| --- |
````````````````````````````````

The same goes for [grid tables](../extensions/grid-table.html).

With [alerts](../extensions/alerts.html), an alert's title isn't wrapped, but its content is:

```````````````````````````````` example -t commonmark --width 20 -e alerts
> [!NOTE] A title that is long and goes on
> alert content that goes on and on
.
> [!NOTE] A title that is long and goes on
> alert content that
> goes on and on
````````````````````````````````

With [maths](../extensions/math.html), the spaces in a maths span aren't break points:

```````````````````````````````` example -t commonmark --width 10 -e math-dollars
aaa $a + b + c$ bbb
.
aaa
$a + b + c$
bbb
````````````````````````````````

With [`--hardbreaks`](hardbreaks.html), CommonMark output isn't wrapped, since a line ending added by wrapping would become a hard line break if the output were read with that option.

With [`--experimental-minimize-commonmark`](experimental-minimize-commonmark.html), Comrak wraps the output before it removes any backslashes.

With [front matter](front-matter-delimiter.html), the front matter isn't wrapped.

## Differences from cmark-gfm

[cmark-gfm](https://github.com/github/cmark-gfm), the reference implementation of GitHub Flavored Markdown, has the same option.  On some examples above, the two implementations write different CommonMark output:

* cmark-gfm indents list items differently, so lines in them break at different points ([example 5](#example-5)).
* cmark-gfm writes a hard line break as two spaces followed by a line ending ([example 7](#example-7)).
* cmark-gfm breaks a line before a `<div>` tag, which then starts an HTML block when the output is read ([example 8](#example-8)).
* cmark-gfm breaks lines at the spaces in a code span, and next to an autolink or raw HTML tag ([example 9](#example-9)).
* cmark-gfm doesn't break a line between a link's destination and its title ([example 10](#example-10)).
* cmark-gfm writes every heading as an ATX heading, so it doesn't wrap headings ([example 11](#example-11)).
* cmark-gfm wraps table rows, which breaks the table ([example 12](#example-12)).

[ATX heading]: https://spec.commonmark.org/0.31.2/#atx-headings
[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[code span]: https://spec.commonmark.org/0.31.2/#code-spans
[container block]: https://spec.commonmark.org/0.31.2/#container-blocks
[hard line break]: https://spec.commonmark.org/0.31.2/#hard-line-breaks
[HTML block]: https://spec.commonmark.org/0.31.2/#html-blocks
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[link destination]: https://spec.commonmark.org/0.31.2/#link-destination
[link title]: https://spec.commonmark.org/0.31.2/#link-title
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[list marker]: https://spec.commonmark.org/0.31.2/#list-marker
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
[setext heading]: https://spec.commonmark.org/0.31.2/#setext-headings
[soft line break]: https://spec.commonmark.org/0.31.2/#soft-line-breaks
