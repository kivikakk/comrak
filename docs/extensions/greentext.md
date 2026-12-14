---
title: Greentext
---

With greentext, a `>` at the start of a line is paragraph text, unless a space or tab follows it.  A line like `>implying implications` is then left as-is, instead of becoming a block quote.  A block quote begins with `> ` instead:

```````````````````````````````` example -e greentext
>implying implications

> a block quote
.
<p>&gt;implying implications</p>
<blockquote>
<p>a block quote</p>
</blockquote>
````````````````````````````````

The name comes from image boards, which show a line beginning with `>` in green.  Comrak added the extension in 0.25.0 ([#421](https://github.com/kivikakk/comrak/pull/421)), one of several ported from Philomena's fork of Comrak ([#420](https://github.com/kivikakk/comrak/issues/420)).  It's often used with [`--hardbreaks`](#hard-line-breaks), so each line of greentext is kept on its own line, and with [`--ignore-setext`](#setext-headings).

To enable greentext, pass `-e greentext` on the command line, or set `extension.greentext` in the options struct.

## Syntax

The extension changes two of CommonMark's rules for [block quotes][block quote]:

* a [block quote marker] must be followed by a [space] or a [tab] to begin a block quote; and,
* paragraphs don't take [lazy continuation lines][lazy continuation line], in any container.

### Opening block quotes

A `>` followed by a [space] or a [tab] begins a block quote, as in CommonMark:

```````````````````````````````` example -e greentext
> a

>→b
.
<blockquote>
<p>a</p>
</blockquote>
<blockquote>
<p>b</p>
</blockquote>
````````````````````````````````

A `>` followed by anything else is paragraph text, including a second `>`:

```````````````````````````````` example -e greentext
>a

>>b

>> c
.
<p>&gt;a</p>
<p>&gt;&gt;b</p>
<p>&gt;&gt; c</p>
````````````````````````````````

A `>` alone on a line is paragraph text too:

```````````````````````````````` example -e greentext
>
.
<p>&gt;</p>
````````````````````````````````

Up to three spaces of indentation are allowed, as with a block quote marker.  Four begin an [indented code block]:

```````````````````````````````` example -e greentext
 >a

    >b
.
<p>&gt;a</p>
<pre class="syntax-highlighting"><code><span class="text plain">&gt;b
</span></code></pre>
````````````````````````````````

A line of greentext may begin a paragraph, or continue one:

```````````````````````````````` example -e greentext
>a
b

c
>d
.
<p>&gt;a
b</p>
<p>c
&gt;d</p>
````````````````````````````````

The rules apply inside a block quote as well.  Here, the second `>` is paragraph text:

```````````````````````````````` example -e greentext
> >a

> > b
.
<blockquote>
<p>&gt;a</p>
</blockquote>
<blockquote>
<blockquote>
<p>b</p>
</blockquote>
</blockquote>
````````````````````````````````

### Continuing block quotes

The extension only changes how a block quote begins.  Once a block quote is open, a `>` at the start of a line continues it, whatever follows the `>`, as in CommonMark.  A `>` alone on a line separates the block quote's paragraphs:

```````````````````````````````` example -e greentext
> a
>
> b
.
<blockquote>
<p>a</p>
<p>b</p>
</blockquote>
````````````````````````````````

A line of greentext directly after a block quote continues it too, and its `>` is the block quote marker:

```````````````````````````````` example -e greentext
> a
>implying
.
<blockquote>
<p>a
implying</p>
</blockquote>
````````````````````````````````

After the block quote marker, the rest of the line follows the extension's rules.  Here, `>b` is greentext inside the block quote:

```````````````````````````````` example -e greentext
> a
>>b
.
<blockquote>
<p>a
&gt;b</p>
</blockquote>
````````````````````````````````

### Lazy continuation

In CommonMark, a paragraph inside a container may continue on a line without the container's markers, called a [lazy continuation line].  The extension turns lazy continuation off, so such a line begins a new paragraph after the container:

```````````````````````````````` example -e greentext
> a
b
.
<blockquote>
<p>a</p>
</blockquote>
<p>b</p>
````````````````````````````````

This applies to every container, not only block quotes.  It includes list items, footnote definitions and description details:

```````````````````````````````` example -e greentext
- a
b
.
<ul>
<li>a</li>
</ul>
<p>b</p>
````````````````````````````````

Without lazy continuation, a line of a block quote can return to an outer block quote from a nested one:

```````````````````````````````` example -e greentext
> one
> > two
> three
.
<blockquote>
<p>one</p>
<blockquote>
<p>two</p>
</blockquote>
<p>three</p>
</blockquote>
````````````````````````````````

A line indented to continue a list item still continues the list item, but not a block quote inside it:

```````````````````````````````` example -e greentext
- > a
  b
.
<ul>
<li>
<blockquote>
<p>a</p>
</blockquote>
b</li>
</ul>
````````````````````````````````

## Output

Greentext is paragraph text.  HTML output writes its `>` as `&gt;`, and in XML output and the AST, the `>` is part of the paragraph's text.

CommonMark output escapes a `>` at the start of a line (`\>`) whether or not the extension is on.  The output is parsed the same with or without the extension.  See the CommonMark view of [example 1](#example-1).

## Interactions

### Hard line breaks

With [`--hardbreaks`](../options/hardbreaks.html), each line of greentext is written on its own line:

```````````````````````````````` example -e greentext --hardbreaks
>implying
>>implying
.
<p>&gt;implying<br />
&gt;&gt;implying</p>
````````````````````````````````

### Setext headings

A line of greentext followed by a [setext heading underline] is a setext heading:

```````````````````````````````` example -e greentext
>a
---
.
<h2>&gt;a</h2>
````````````````````````````````

With [`--ignore-setext`](../options/ignore-setext.html), the underline is a [thematic break] instead:

```````````````````````````````` example -e greentext --ignore-setext
>a
---
.
<p>&gt;a</p>
<hr />
````````````````````````````````

### Alerts and callouts

[Alerts](alerts.html) and [OFM callouts](ofm-callouts.html) are block quotes, so the `>` that begins one must be followed by a [space] or a [tab] as well:

```````````````````````````````` example -e greentext -e alerts
>[!NOTE]
>a

> [!NOTE]
> b
.
<p>&gt;[!NOTE]
&gt;a</p>
<div class="markdown-alert markdown-alert-note">
<p class="markdown-alert-title">Note</p>
<p>b</p>
</div>
````````````````````````````````

```````````````````````````````` example -e greentext -e ofm-callouts
>[!note] a

> [!note] b
.
<p>&gt;[!note] a</p>
<div class="callout" data-callout="note" data-callout-fold="none">
<div class="callout-title">
b
</div>
<div class="callout-content">
</div>
</div>
````````````````````````````````

### Multi-line block quotes

[Multi-line block quotes](multiline-block-quotes.html) begin and end with a fence of three or more `>`, which the extension doesn't change.  Lines inside one don't begin with a block quote marker, so a `>` there is greentext unless a space or tab follows it:

```````````````````````````````` example -e greentext -e multiline-block-quotes
>>>
>a
> b
>>>
.
<blockquote>
<p>&gt;a</p>
<blockquote>
<p>b</p>
</blockquote>
</blockquote>
````````````````````````````````

### Tables

A [table](table.html) continues on any line that doesn't begin another block.  A line of greentext doesn't, so it becomes a row:

```````````````````````````````` example -e greentext -e table
| a |
| --- |
>b
.
<table>
<thead>
<tr>
<th>a</th>
</tr>
</thead>
<tbody>
<tr>
<td>&gt;b</td>
</tr>
</tbody>
</table>
````````````````````````````````

### Autolinks

With [autolinks](autolink.html), a URL directly after `>` is linked.  A `www.` one isn't, since a [www autolink](autolink.html#www-autolinks) must begin a line, or follow whitespace or one of a few punctuation characters, and `>` isn't one of them:

```````````````````````````````` example -e greentext -e autolink
>https://example.com

>www.example.com
.
<p>&gt;<a href="https://example.com">https://example.com</a></p>
<p>&gt;www.example.com</p>
````````````````````````````````

## Regressions

The following examples guard against regressions.

A `>` alone on a line separates paragraphs in an alert ([#786](https://github.com/kivikakk/comrak/issues/786)):

```````````````````````````````` example -e greentext -e alerts
> [!Note]
> This is the first line.
>
> Second line.
.
<div class="markdown-alert markdown-alert-note">
<p class="markdown-alert-title">Note</p>
<p>This is the first line.</p>
<p>Second line.</p>
</div>
````````````````````````````````

[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[block quote marker]: https://spec.commonmark.org/0.31.2/#block-quote-marker
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-block
[lazy continuation line]: https://spec.commonmark.org/0.31.2/#lazy-continuation-line
[setext heading underline]: https://spec.commonmark.org/0.31.2/#setext-heading-underline
[space]: https://spec.commonmark.org/0.31.2/#space
[tab]: https://spec.commonmark.org/0.31.2/#tab
[thematic break]: https://spec.commonmark.org/0.31.2/#thematic-breaks
