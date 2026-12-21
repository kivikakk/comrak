---
title: Inline footnotes
---

An inline footnote is a [footnote](footnotes.html) written where it's referred to.  Its content goes between `^[` and `]`, in the middle of the text.  Comrak numbers it and lists it at the end of the document, like any other footnote.  Use inline footnotes for short notes, where stopping to pick a label and write a definition elsewhere would get in the way.

The syntax comes from [Pandoc](https://pandoc.org/MANUAL.html#extension-inline_notes), and note-taking apps like [Obsidian](https://obsidian.md/) support it too.  This document describes Comrak's inline footnotes, and [Differences from markdown-it-footnote](#differences-from-markdown-it-footnote) lists where they differ from markdown-it's footnote plugin.  It assumes you've read [Footnotes](footnotes.html), since inline footnotes are numbered and output the same way as other footnotes.

Inline footnotes need the footnotes extension, so to enable them, pass `-e footnotes -e inline-footnotes` on the command line, or set both `extension.footnotes` and `extension.inline_footnotes` in the options struct.

Here's a typical inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes
Comrak is a Markdown parser^[It's written in Rust.].
.
<p>Comrak is a Markdown parser<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup>.</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>It's written in Rust. <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

## Syntax

An [inline footnote](@) is `^[`, followed by its [note content](@), followed by the `]` that closes it.  Comrak finds the closing `]` the same way it finds the end of a link's text: brackets in the note content must be balanced, and a `]` in a [code span], an [autolink] or [raw HTML] doesn't count.

### Opening

The `^` must be directly followed by `[`:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^ [b]
.
<p>a^ [b]</p>
````````````````````````````````

A [backslash escape] of either character means there's no inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes
a\^[b] and c^\[d]
.
<p>a^[b] and c^[d]</p>
````````````````````````````````

An inline footnote may appear anywhere inline content may, such as at the start of a paragraph, in a heading, or in emphasis:

```````````````````````````````` example -e footnotes -e inline-footnotes
^[a] b

# c^[d]

*e^[f]*
.
<p><sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> b</p>
<h1>c<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup></h1>
<p><em>e<sup class="footnote-ref"><a href="#fn-__inline_3" id="fnref-__inline_3" data-footnote-ref>3</a></sup></em></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>a <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_2">
<p>d <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li id="fn-__inline_3">
<p>f <a href="#fnref-__inline_3" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

### Content

The [note content] is inline content.  It may contain emphasis, links, code spans, and anything else a paragraph's text may:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[*b*, [c](/u) and `d`.]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p><em>b</em>, <a href="/u">c</a> and <code>d</code>. <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

The note content may continue onto later lines:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b
c] d
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b
c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

A blank line ends the paragraph, though, and with it any inline footnote that isn't closed yet:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b

c] d
.
<p>a^[b</p>
<p>c] d</p>
````````````````````````````````

Comrak removes [spaces][space], [tabs][tab] and line breaks from the start and end of the note content, as CommonMark does for a paragraph:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[ b\
] c^[
 *d* ] e
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> c<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup> e</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_2">
<p><em>d</em> <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

The note content may be empty.  An inline footnote with empty note content is rendered like an empty footnote definition, with only its backlink:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[] b^[ ] c
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> b<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup> c</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a>
</li>
<li id="fn-__inline_2">
<a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a>
</li>
</ol>
</section>
````````````````````````````````

### Closing

Brackets in the note content must be balanced.  The first `]` that doesn't close a `[` in the note content closes the inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b [c] d] e]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> e]</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b [c] d <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

If the note content has a `[` that's never closed, there's no inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b [c d]
.
<p>a^[b [c d]</p>
````````````````````````````````

A backslash-escaped `]` doesn't close the inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b \] c]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b ] c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

Nor does a `]` in a [code span], an [autolink] or [raw HTML], since they take precedence over the brackets of an inline footnote, as they do over link text.  A `[` in them doesn't need closing either:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b `]` c] d^[e `[` f]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <code>]</code> c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_2">
<p>e <code>[</code> f <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b <https://example.com/]> c]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="https://example.com/%5D">https://example.com/]</a> c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

Comrak doesn't pair emphasis delimiters across the brackets.  A delimiter in the note content can only be paired with another in the note content:

```````````````````````````````` example -e footnotes -e inline-footnotes
*a ^[b* c] d*
.
<p><em>a <sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d</em></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b* c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

An inline footnote takes precedence over an [inline link] that would begin at its `[`:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b](/u)
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup>(/u)</p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

### Nesting

Inline footnotes may be nested to any depth:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b^[c^[d]]]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup> <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_2">
<p>c<sup class="footnote-ref"><a href="#fn-__inline_3" id="fnref-__inline_3" data-footnote-ref>3</a></sup> <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li id="fn-__inline_3">
<p>d <a href="#fnref-__inline_3" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

A [footnote reference](footnotes.html#footnote-references) may appear in the note content:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[See[^1].]

[^1]: b
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>See<sup class="footnote-ref"><a href="#fn-1" id="fnref-1" data-footnote-ref>2</a></sup>. <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-1">
<p>b <a href="#fnref-1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

An inline footnote may appear in link text, which puts its footnote reference's link inside the outer link:

```````````````````````````````` example -e footnotes -e inline-footnotes
[a^[b] c](/u)
.
<p><a href="/u">a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> c</a></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

A link in the note content doesn't prevent the outer link, as a link in the outer link's text would:

```````````````````````````````` example -e footnotes -e inline-footnotes
[a ^[[b](/c)] d](/e)
.
<p><a href="/e">a <sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d</a></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p><a href="/c">b</a> <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

An inline footnote in an image description is numbered and listed as usual, but its footnote reference doesn't appear, since the description becomes the `alt` attribute's text:

```````````````````````````````` example -e footnotes -e inline-footnotes
![a^[b] c](/i.png)
.
<p><img src="/i.png" alt="a c" /></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

## Numbering

Inline footnotes and other footnotes share one sequence, numbered in [reading order](footnotes.html#reading-order):

```````````````````````````````` example -e footnotes -e inline-footnotes
a[^x] b^[c] d[^y]

[^y]: y
[^x]: x
.
<p>a<sup class="footnote-ref"><a href="#fn-x" id="fnref-x" data-footnote-ref>1</a></sup> b<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>2</a></sup> d<sup class="footnote-ref"><a href="#fn-y" id="fnref-y" data-footnote-ref>3</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-x">
<p>x <a href="#fnref-x" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_1">
<p>c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li id="fn-y">
<p>y <a href="#fnref-y" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

A nested inline footnote is referred to from its enclosing footnote's content, so it comes after the footnotes referred to from the text:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[b^[c]] d^[e]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d<sup class="footnote-ref"><a href="#fn-__inline_3" id="fnref-__inline_3" data-footnote-ref>2</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>3</a></sup> <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_3">
<p>e <a href="#fnref-__inline_3" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li id="fn-__inline_2">
<p>c <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

## Output

Comrak makes each inline footnote into a footnote reference and a footnote definition, and outputs them as it does other footnotes.  [Output](footnotes.html#output) on the footnotes page describes the formats.

Comrak generates a label for each inline footnote: `__inline_1` for the first `^[` in the document, `__inline_2` for the next, and so on.  HTML output uses the label in `id` and `href` attributes, as usual.  A generated label skips any label that a footnote definition in the document already has:

```````````````````````````````` example -e footnotes -e inline-footnotes
a^[x] b[^__inline_1] c^[y]

[^__inline_1]: z
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>1</a></sup> b<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>2</a></sup> c<sup class="footnote-ref"><a href="#fn-__inline_3" id="fnref-__inline_3" data-footnote-ref>3</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_2">
<p>x <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li id="fn-__inline_1">
<p>z <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li id="fn-__inline_3">
<p>y <a href="#fnref-__inline_3" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

CommonMark output writes each inline footnote as a footnote reference with its generated label, and writes its definition at the end of the document with the other footnotes.  Parsing the output again produces the same HTML, with or without inline footnotes enabled.  A `^` directly before a link or a footnote reference is backslash-escaped, so that it doesn't form `^[`.

In XML output, an inline footnote is a `footnote_reference` element, and a `footnote_definition` element at the end of the document.  Both have the generated label.

In the AST, an inline footnote is a [`NodeValue::FootnoteReference`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.FootnoteReference) whose `texts` is empty, and a [`NodeValue::FootnoteDefinition`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.FootnoteDefinition) whose child is a paragraph holding the note content.  With empty note content, the definition has no children.  With `parse.leave_footnote_definitions`, inline footnotes' definitions go at the end of the document, after the rest of its content.

The footnote reference and the footnote definition both cover the inline footnote from its `^` to its `]`.  The paragraph covers the note content, without the whitespace that Comrak removes from either end:

```````````````````````````````` example -e footnotes -e inline-footnotes --sourcepos
a^[b
c] d
.
<p data-sourcepos="1:1-2:4">a<sup data-sourcepos="1:2-2:2" class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d</p>
<section data-sourcepos="1:2-2:2" class="footnotes" data-footnotes>
<ol>
<li data-sourcepos="1:2-2:2" id="fn-__inline_1">
<p data-sourcepos="1:4-2:1">b
c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

## Interactions

Without the footnotes extension, `^[` is plain text:

```````````````````````````````` example -e inline-footnotes
a^[b]
.
<p>a^[b]</p>
````````````````````````````````

With [superscript](superscript-subscript.html), `^[` always begins an inline footnote, never superscript:

```````````````````````````````` example -e footnotes -e inline-footnotes -e superscript
a^[b]^ c^d^
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup>^ c<sup>d</sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

With [autolinks](autolink.html), an autolink in the note content ends before the closing `]`:

```````````````````````````````` example -e footnotes -e inline-footnotes -e autolink
a^[www.example.com]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p><a href="http://www.example.com">www.example.com</a> <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

An autolink directly before `^[` takes the inline footnote into its URL, since `^`, `[` and `]` may all appear in a URL.  Put a space between them, or use a CommonMark [autolink] in angle brackets:

```````````````````````````````` example -e footnotes -e inline-footnotes -e autolink
www.example.com^[a] and <https://example.com>^[b]
.
<p><a href="http://www.example.com%5E%5Ba%5D">www.example.com^[a]</a> and <a href="https://example.com">https://example.com</a><sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

In a [table](table.html) cell, write `\|` for a pipe in the note content:

```````````````````````````````` example -e footnotes -e inline-footnotes -e table
| a |
| --- |
| b^[c \| d] |
.
<table>
<thead>
<tr>
<th>a</th>
</tr>
</thead>
<tbody>
<tr>
<td>b<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></td>
</tr>
</tbody>
</table>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>c | d <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

With [wikilinks](wikilinks.html), a wikilink may appear in the note content:

```````````````````````````````` example -e footnotes -e inline-footnotes -e wikilinks-title-after-pipe
a^[See [[Page]].]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p>See <a href="Page" data-wikilink="true">Page</a>. <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

With [maths](math.html), a `]` in maths doesn't close the inline footnote:

```````````````````````````````` example -e footnotes -e inline-footnotes -e math-dollars
a^[$x]$ b]
.
<p>a<sup class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-__inline_1">
<p><span data-math-style="inline">x]</span> b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

## Differences from markdown-it-footnote

[markdown-it-footnote](https://github.com/markdown-it/markdown-it-footnote) is a footnote plugin for [markdown-it](https://github.com/markdown-it/markdown-it), a CommonMark implementation in JavaScript, and it supports inline footnotes.  This section compares Comrak with markdown-it 14.1.0 and markdown-it-footnote 4.0.0, using markdown-it's `commonmark` preset.  Since markdown-it's other extensions differ from Comrak's, the examples under [Interactions](#interactions) aren't comparable, and nor are the examples that show source positions.

markdown-it-footnote writes its own footnote HTML: a reference's number is in brackets, and the `id` and `class` attributes differ from Comrak's.  Setting that aside, the two implementations have the same output on every other example above, except that markdown-it-footnote:

* keeps spaces, tabs and line breaks at the start and end of the note content, and renders empty note content as an empty paragraph ([example 8](#example-8) and [example 9](#example-9)); and,
* renders a footnote reference in the note content, including the reference of a nested inline footnote, as a link to the first footnote with the number 1, and doesn't list the footnote it refers to ([example 17](#example-17), [example 18](#example-18) and [example 23](#example-23)).

[Pandoc](https://pandoc.org/), where the syntax comes from, supports inline footnotes only in its `markdown` reader, which isn't a CommonMark implementation, so this document doesn't compare with it.

## Regressions

The following examples guard against regressions.

Inline footnotes across lines, in a block quote, and nested ([#895](https://github.com/kivikakk/comrak/pull/895)):

```````````````````````````````` example -e footnotes -e inline-footnotes --sourcepos
> a^[b
> c] d^[e ^[f
> g] h]
.
<blockquote data-sourcepos="1:1-3:7">
<p data-sourcepos="1:3-3:7">a<sup data-sourcepos="1:4-2:4" class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> d<sup data-sourcepos="2:7-3:7" class="footnote-ref"><a href="#fn-__inline_2" id="fnref-__inline_2" data-footnote-ref>2</a></sup></p>
</blockquote>
<section data-sourcepos="1:4-2:4" class="footnotes" data-footnotes>
<ol>
<li data-sourcepos="1:4-2:4" id="fn-__inline_1">
<p data-sourcepos="1:6-2:3">b
c <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
<li data-sourcepos="2:7-3:7" id="fn-__inline_2">
<p data-sourcepos="2:9-3:6">e <sup data-sourcepos="2:11-3:4" class="footnote-ref"><a href="#fn-__inline_3" id="fnref-__inline_3" data-footnote-ref>3</a></sup> h <a href="#fnref-__inline_2" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="2" aria-label="Back to reference 2">↩</a></p>
</li>
<li data-sourcepos="2:11-3:4" id="fn-__inline_3">
<p data-sourcepos="2:13-3:3">f
g <a href="#fnref-__inline_3" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="3" aria-label="Back to reference 3">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

A closing bracket on its own line ([#908](https://github.com/kivikakk/comrak/pull/908)):

```````````````````````````````` example -e footnotes -e inline-footnotes --sourcepos
^[a
] b
.
<p data-sourcepos="1:1-2:3"><sup data-sourcepos="1:1-2:1" class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup> b</p>
<section data-sourcepos="1:1-2:1" class="footnotes" data-footnotes>
<ol>
<li data-sourcepos="1:1-2:1" id="fn-__inline_1">
<p data-sourcepos="1:3-1:3">a <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

An inline footnote in a table cell, beginning with an escaped pipe ([#911](https://github.com/kivikakk/comrak/pull/911)):

```````````````````````````````` example -e footnotes -e inline-footnotes -e table --sourcepos
| a |
| - |
| ^[\|b] |
.
<table data-sourcepos="1:1-3:10">
<thead>
<tr data-sourcepos="1:1-1:5">
<th data-sourcepos="1:2-1:4">a</th>
</tr>
</thead>
<tbody>
<tr data-sourcepos="3:1-3:10">
<td data-sourcepos="3:2-3:9"><sup data-sourcepos="3:3-3:8" class="footnote-ref"><a href="#fn-__inline_1" id="fnref-__inline_1" data-footnote-ref>1</a></sup></td>
</tr>
</tbody>
</table>
<section data-sourcepos="3:3-3:8" class="footnotes" data-footnotes>
<ol>
<li data-sourcepos="3:3-3:8" id="fn-__inline_1">
<p data-sourcepos="3:5-3:7">|b <a href="#fnref-__inline_1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
</li>
</ol>
</section>
````````````````````````````````

[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-spans
[inline link]: https://spec.commonmark.org/0.31.2/#inline-link
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
[space]: https://spec.commonmark.org/0.31.2/#space
[tab]: https://spec.commonmark.org/0.31.2/#tab
