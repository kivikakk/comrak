---
title: Ignore setext headings
---

`--ignore-setext` (`parse.ignore_setext`) stops Comrak from recognising [setext headings][setext heading].  [ATX headings][ATX heading], which start with `#`, are the only headings left.  A line of `=` or `-` under a paragraph doesn't turn the paragraph into a heading.

By default, a [setext heading underline] makes the paragraph above it a heading:

```````````````````````````````` example
Heading
=======

Subheading
----------
.
<h1>Heading</h1>
<h2>Subheading</h2>
````````````````````````````````

With the option, it doesn't:

```````````````````````````````` example --ignore-setext
Heading
=======

Subheading
----------
.
<p>Heading
=======</p>
<p>Subheading</p>
<hr />
````````````````````````````````

Comrak added `--ignore-setext` in 0.25.0 ([#421](https://github.com/kivikakk/comrak/pull/421)) as `render.ignore_setext`, and moved it to `parse.ignore_setext` in 0.45.0 ([#623](https://github.com/kivikakk/comrak/pull/623)).

## Underlines

Without setext headings, a line that would have been a setext heading underline is read by the usual rules for a line after a paragraph.

A line of `=` continues the paragraph, as a [paragraph continuation text] line:

```````````````````````````````` example --ignore-setext
Foo *bar
baz*
====
.
<p>Foo <em>bar
baz</em>
====</p>
````````````````````````````````

A line of three or more `-` is a [thematic break], which can interrupt a paragraph:

```````````````````````````````` example --ignore-setext
Foo
---
.
<p>Foo</p>
<hr />
````````````````````````````````

A line of one or two `-` continues the paragraph.  It isn't a thematic break, and an empty [list item] can't interrupt a paragraph:

```````````````````````````````` example --ignore-setext
Foo
--
-
.
<p>Foo
--
-</p>
````````````````````````````````

ATX headings don't change:

```````````````````````````````` example --ignore-setext
# Foo
## Bar
.
<h1>Foo</h1>
<h2>Bar</h2>
````````````````````````````````

## Output

The option doesn't change how anything is written.  Since every heading in the AST is an ATX heading, `NodeHeading::setext` is always `false`.

CommonMark output escapes a line of `=` that continues a paragraph, so the output means the same whether it's read with the option or not:

```````````````````````````````` example --ignore-setext -t commonmark
Foo
===
.
Foo
\===
````````````````````````````````

## Interactions

With [tables](../extensions/table.html), a line of `-` can also be a [delimiter row](../extensions/table.html#delimiter-row).  Without the option, a setext heading takes precedence over a table:

```````````````````````````````` example -e table
a
-
.
<h2>a</h2>
````````````````````````````````

With the option, the lines form a table with one column:

```````````````````````````````` example -e table --ignore-setext
a
-
.
<table>
<thead>
<tr>
<th>a</th>
</tr>
</thead>
</table>
````````````````````````````````

With [greentext](../extensions/greentext.html), the underline under a greentext line is a thematic break ([example 17 on that page](../extensions/greentext.html#example-17)).

[ATX heading]: https://spec.commonmark.org/0.31.2/#atx-headings
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[paragraph continuation text]: https://spec.commonmark.org/0.31.2/#paragraph-continuation-text
[setext heading]: https://spec.commonmark.org/0.31.2/#setext-headings
[setext heading underline]: https://spec.commonmark.org/0.31.2/#setext-heading-underline
[thematic break]: https://spec.commonmark.org/0.31.2/#thematic-breaks
