---
title: Subtext
---

Subtext is a line of small print, such as for a caption or an aside.  To write subtext, begin a line with `-#` and a space:

```````````````````````````````` example -e subtext
The 9:15 service is cancelled.
-# Updated at 8:40 am.
.
<p>The 9:15 service is cancelled.</p>
<p><sub>Updated at 8:40 am.</sub></p>
````````````````````````````````

The syntax comes from Discord.  Comrak added the extension in 0.46.0 ([#648](https://github.com/kivikakk/comrak/pull/648)), at the request of [#647](https://github.com/kivikakk/comrak/issues/647).  Comrak's subtext closely follows the rules for an [ATX heading]: a subtext is a single line, and can interrupt a paragraph.

To enable subtext, pass `-e subtext` on the command line, or set `extension.subtext` in the options struct.

## Syntax

A [subtext marker](@) is `-#`, followed by a [space], a [tab], or the end of the line.

A [subtext](@) is a line that begins with a [subtext marker], after up to three spaces of indentation.  The rest of the line is the subtext's content.

### Subtext markers

Any number of spaces or tabs may follow `-#`:

```````````````````````````````` example -e subtext
-# a

-#→b
.
<p><sub>a</sub></p>
<p><sub>b</sub></p>
````````````````````````````````

A `-#` followed by anything else is paragraph text, including a second `#`:

```````````````````````````````` example -e subtext
-#a

-## b
.
<p>-#a</p>
<p>-## b</p>
````````````````````````````````

A space between the `-` and the `#` begins a [list item] containing an [ATX heading], as in CommonMark:

```````````````````````````````` example -e subtext
- # a
.
<ul>
<li>
<h1>a</h1>
</li>
</ul>
````````````````````````````````

A [subtext marker] alone on a line begins an empty subtext:

```````````````````````````````` example -e subtext
-#
.
<p><sub></sub></p>
````````````````````````````````

Up to three spaces of indentation are allowed.  Four begin an [indented code block]:

```````````````````````````````` example -e subtext
   -# a

    -# b
.
<p><sub>a</sub></p>
<pre class="syntax-highlighting"><code><span class="text plain">-# b
</span></code></pre>
````````````````````````````````

A [backslash escape] before either character makes the line paragraph text:

```````````````````````````````` example -e subtext
\-# a

-\# b
.
<p>-# a</p>
<p>-# b</p>
````````````````````````````````

### Content

A subtext's content is the rest of the line, without its leading and trailing spaces and tabs.  Comrak parses the content as inlines, like a paragraph's:

```````````````````````````````` example -e subtext
-#   a *b* `c`
.
<p><sub>a <em>b</em> <code>c</code></sub></p>
````````````````````````````````

A `#` at the end of a subtext is part of its content.  An ATX heading would treat it as a closing sequence:

```````````````````````````````` example -e subtext
-# a #

# b #
.
<p><sub>a #</sub></p>
<h1>b</h1>
````````````````````````````````

A backslash at the end of a subtext is a literal backslash, as at the end of an ATX heading, since a [hard line break] can't end a block:

```````````````````````````````` example -e subtext
-# a\
.
<p><sub>a\</sub></p>
````````````````````````````````

### Lines around a subtext

A subtext is a single line.  The next line begins a new block:

```````````````````````````````` example -e subtext
-# a
b
.
<p><sub>a</sub></p>
<p>b</p>
````````````````````````````````

A subtext can interrupt a paragraph, without a blank line before it.  A subtext marker indented four or more spaces continues the paragraph instead:

```````````````````````````````` example -e subtext
a
-# b

c
    -# d
.
<p>a</p>
<p><sub>b</sub></p>
<p>c
-# d</p>
````````````````````````````````

A subtext can't be the content of a [setext heading].  A [setext heading underline] after a subtext is a [thematic break] if it's made of `-`, and paragraph text if it's made of `=`:

```````````````````````````````` example -e subtext
-# a
---
-# b
===
.
<p><sub>a</sub></p>
<hr />
<p><sub>b</sub></p>
<p>===</p>
````````````````````````````````

### Containers

A subtext may appear in any container that holds blocks, like a [block quote] or a [list item]:

```````````````````````````````` example -e subtext
> -# a

- -# b
.
<blockquote>
<p><sub>a</sub></p>
</blockquote>
<ul>
<li>
<p><sub>b</sub></p>
</li>
</ul>
````````````````````````````````

A subtext isn't a [lazy continuation line].  It ends a paragraph in a container, and the container with it:

```````````````````````````````` example -e subtext
> a
-# b

- c
-# d
.
<blockquote>
<p>a</p>
</blockquote>
<p><sub>b</sub></p>
<ul>
<li>c</li>
</ul>
<p><sub>d</sub></p>
````````````````````````````````

## Output

HTML output writes a subtext as a `<sub>` element inside a `<p>` element.  It keeps the `<p>` element in a [tight list], where it omits a paragraph's:

```````````````````````````````` example -e subtext
- -# a
  b
.
<ul>
<li>
<p><sub>a</sub></p>
b</li>
</ul>
````````````````````````````````

CommonMark output writes a subtext as `-# `, followed by its content and a blank line.  It escapes `-#` at the start of a line of paragraph text (`\-\#`) whether or not the extension is on, so the text isn't read back as a subtext.  See the CommonMark view of [example 7](#example-7).

In XML output, a subtext is a `subtext` element.

In the AST, a subtext is a [`NodeValue::Subtext`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.Subtext), with its content as children.

A subtext's [source position](../options/sourcepos.html#source-position) begins at its marker and ends at the end of the line.  HTML output puts it on the `<sub>` element:

```````````````````````````````` example -e subtext --sourcepos
  -# a *b*
.
<p><sub data-sourcepos="1:3-1:10">a <em data-sourcepos="1:8-1:10">b</em></sub></p>
````````````````````````````````

## Interactions

### Subscript

With [subscript](superscript-subscript.html), subscript in a subtext is a `<sub>` element inside the subtext's own:

```````````````````````````````` example -e subtext -e subscript
-# H~2~O
.
<p><sub>H<sub>2</sub>O</sub></p>
````````````````````````````````

### Heading attributes

[Attributes on headings](attributes.html#headings) don't apply to a subtext.  An [attribute block](attributes.html#attribute-block) at the end of a subtext is part of its content:

```````````````````````````````` example -e subtext -e header-attributes --attributes --unsafe
# a {#b}
-# c {#d}
.
<h1 id="b">a</h1>
<p><sub>c {#d}</sub></p>
````````````````````````````````

### Block IDs

A [block ID](ofm-block-ids.html#block-id) at the end of a subtext labels its `<sub>` element.

### Task lists

A [task list item marker](tasklist.html#task-list-item-marker) must begin a paragraph, and a subtext isn't a paragraph.  After a marker, `-#` is paragraph text, and a subtext's content can't begin a [task list item](tasklist.html#task-list-item):

```````````````````````````````` example -e subtext -e tasklist
- [ ] -# a
- -# [ ] b
.
<ul>
<li><input type="checkbox" disabled="" /> -# a</li>
<li>
<p><sub>[ ] b</sub></p>
</li>
</ul>
````````````````````````````````

### Tables

A subtext ends a [table](table.html), as other blocks do:

```````````````````````````````` example -e subtext -e table
| a |
| --- |
| b |
-# c
.
<table>
<thead>
<tr>
<th>a</th>
</tr>
</thead>
<tbody>
<tr>
<td>b</td>
</tr>
</tbody>
</table>
<p><sub>c</sub></p>
````````````````````````````````

## Regressions

The following examples guard against regressions.

From the pull request that added subtext ([#648](https://github.com/kivikakk/comrak/pull/648)):

```````````````````````````````` example -e subtext
-# Some Subtext
.
<p><sub>Some Subtext</sub></p>
````````````````````````````````

[ATX heading]: https://spec.commonmark.org/0.31.2/#atx-headings
[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[hard line break]: https://spec.commonmark.org/0.31.2/#hard-line-break
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[lazy continuation line]: https://spec.commonmark.org/0.31.2/#lazy-continuation-line
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[setext heading]: https://spec.commonmark.org/0.31.2/#setext-headings
[setext heading underline]: https://spec.commonmark.org/0.31.2/#setext-heading-underline
[space]: https://spec.commonmark.org/0.31.2/#space
[tab]: https://spec.commonmark.org/0.31.2/#tab
[thematic break]: https://spec.commonmark.org/0.31.2/#thematic-breaks
[tight list]: https://spec.commonmark.org/0.31.2/#tight
