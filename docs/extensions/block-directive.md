---
title: Block directives
---

A block directive wraps a sequence of blocks in a `<div>` element with a class.  Use block directives for notes, warnings, asides, or any other group of blocks that a stylesheet or a later processing step treats as one unit.

The syntax resembles a [fenced code block] with colons in place of backticks, following a [proposal on the CommonMark forum](https://talk.commonmark.org/t/generic-directives-plugins-syntax/444).  The [markdown-it-container](https://github.com/markdown-it/markdown-it-container) plugin for markdown-it uses the same syntax, and VuePress uses that plugin for its custom containers.  This document describes Comrak's block directives, and [Differences from markdown-it-container](#differences-from-markdown-it-container) lists where they differ from the plugin.

To enable block directives, pass `-e block-directive` on the command line, or set `extension.block_directive` in the options struct.

Here's a typical block directive:

```````````````````````````````` example -e block-directive
:::warning
The museum closes at 5 pm.

- Last entry is at 4:30 pm.
- The café closes at 4 pm.
:::
.
<div class="warning">
<p>The museum closes at 5 pm.</p>
<ul>
<li>Last entry is at 4:30 pm.</li>
<li>The café closes at 4 pm.</li>
</ul>
</div>
````````````````````````````````

## Syntax

A [directive fence](@) is a sequence of three or more colons (`:`), indented by up to three spaces.

A block directive begins with an [opening fence](@): a [directive fence] followed by an [info string](@) on the same line.  The info string is the rest of the line after the colons, and it must not be empty.

The block directive ends with a [closing fence](@): a [directive fence] at least as long as the opening fence, followed by nothing but spaces or tabs.  The lines between the two fences are the directive's [content](@), which Comrak parses as blocks.

### Opening fences

A sequence of fewer than three colons isn't a [directive fence].  A longer sequence is:

```````````````````````````````` example -e block-directive
::note
Bring a coat.
::

::::note
Bring a coat.
::::
.
<p>::note
Bring a coat.
::</p>
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

Spaces or tabs may separate the fence from the [info string]:

```````````````````````````````` example -e block-directive
::: note
Bring a coat.
:::
.
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

An [opening fence] may be indented by up to three spaces.  With four spaces, it's an [indented code block]:

```````````````````````````````` example -e block-directive
   :::note
   Bring a coat.
   :::

    :::note
    Bring a coat.
    :::
.
<div class="note">
<p>Bring a coat.</p>
</div>
<pre class="syntax-highlighting"><code><span class="text plain">:::note
Bring a coat.
:::
</span></code></pre>
````````````````````````````````

An [opening fence] can interrupt a [paragraph]:

```````````````````````````````` example -e block-directive
The forecast says:
:::note
Bring a coat.
:::
.
<p>The forecast says:</p>
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

A [directive fence] without an [info string] never opens a block directive.  If it doesn't close one either, it's paragraph text:

```````````````````````````````` example -e block-directive
Intro

:::

Outro
.
<p>Intro</p>
<p>:::</p>
<p>Outro</p>
````````````````````````````````

Such a fence doesn't interrupt a paragraph:

```````````````````````````````` example -e block-directive
Intro
:::
Outro
.
<p>Intro
:::
Outro</p>
````````````````````````````````

### Info strings

Comrak processes the [info string] like a fenced code block's [info string][code info string].  It decodes [entity references][entity reference], removes leading and trailing whitespace, and then processes [backslash escapes][backslash escape].  Other markup is literal text:

```````````````````````````````` example -e block-directive
:::a\*b &amp; *c*
Bring a coat.
:::
.
<div class="a*b &amp; *c*">
<p>Bring a coat.</p>
</div>
````````````````````````````````

If the info string is empty after Comrak removes whitespace, the fence isn't an [opening fence], even if the whitespace comes from an entity reference:

```````````````````````````````` example -e block-directive
:::&#32;
Bring a coat.
.
<p>::: 
Bring a coat.</p>
````````````````````````````````

The info string may contain colons.  If it begins with a colon, a space must separate it from the fence, since the colon would otherwise be part of the fence:

```````````````````````````````` example -e block-directive
::: :note
Bring a coat.
:::

::::note
Bring a coat.
::::
.
<div class=":note">
<p>Bring a coat.</p>
</div>
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

Comrak doesn't recognise any attribute syntax in the info string.  Braces are part of the info string like any other character:

```````````````````````````````` example -e block-directive
:::note {#coat .wide}
Bring a coat.
:::
.
<div class="note {#coat .wide}">
<p>Bring a coat.</p>
</div>
````````````````````````````````

### Directive content

The [content] may consist of any blocks, including other block directives:

```````````````````````````````` example -e block-directive
:::note
> Bring a coat.

# Weather
:::
.
<div class="note">
<blockquote>
<p>Bring a coat.</p>
</blockquote>
<h1>Weather</h1>
</div>
````````````````````````````````

The content may be empty:

```````````````````````````````` example -e block-directive
:::note
:::
.
<div class="note">
</div>
````````````````````````````````

Comrak removes as many spaces from the start of each content line as the [opening fence] is indented by, if they're present.  This works like the indentation of a [fenced code block]'s content:

```````````````````````````````` example -e block-directive
  :::note
    Bring a coat.
  :::
.
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

Content indented by four or more spaces past that point is an [indented code block]:

```````````````````````````````` example -e block-directive
:::note
    Bring a coat.
:::
.
<div class="note">
<pre class="syntax-highlighting"><code><span class="text plain">Bring a coat.
</span></code></pre>
</div>
````````````````````````````````

If no [closing fence] follows, the block directive continues to the end of the document, or to the end of the [container block] that contains it:

```````````````````````````````` example -e block-directive
> :::note
> Bring a coat.

After.
.
<blockquote>
<div class="note">
<p>Bring a coat.</p>
</div>
</blockquote>
<p>After.</p>
````````````````````````````````

### Closing fences

A [closing fence] may be longer than the [opening fence]:

```````````````````````````````` example -e block-directive
:::note
Bring a coat.
:::::
.
<div class="note">
<p>Bring a coat.</p>
</div>
````````````````````````````````

A shorter [directive fence] doesn't close the directive:

```````````````````````````````` example -e block-directive
::::note
Bring a coat.
:::
And a hat.
::::
.
<div class="note">
<p>Bring a coat.
:::
And a hat.</p>
</div>
````````````````````````````````

A directive fence followed by an [info string] is an [opening fence], not a closing fence:

```````````````````````````````` example -e block-directive
:::note
Bring a coat.
::: hat
And a hat.
:::
.
<div class="note">
<p>Bring a coat.</p>
<div class="hat">
<p>And a hat.</p>
</div>
</div>
````````````````````````````````

A closing fence may be indented by up to three spaces.  With four spaces, it's part of the [content]:

```````````````````````````````` example -e block-directive
:::note
Bring a coat.
    :::
And a hat.
:::
.
<div class="note">
<p>Bring a coat.
:::
And a hat.</p>
</div>
````````````````````````````````

A closing fence closes every block that's open in the directive, including a list.  It does so even if the fence is indented to continue a [list item]:

```````````````````````````````` example -e block-directive
:::note
- Coat
  :::
- Hat
:::
.
<div class="note">
<ul>
<li>Coat</li>
</ul>
</div>
<ul>
<li>Hat
:::</li>
</ul>
````````````````````````````````

The same goes for a [fenced code block], an [HTML block], or a [display maths](math.html) block.  A line that would be a closing fence ends both the block and the directive:

```````````````````````````````` example -e block-directive
:::note
```
:::
```
:::
.
<div class="note">
<pre class="syntax-highlighting"><code></code></pre>
</div>
<pre class="syntax-highlighting"><code><span class="text plain">:::
</span></code></pre>
````````````````````````````````

To include such a line in a code block, make the opening fence longer than it:

```````````````````````````````` example -e block-directive
::::note
```
:::
```
::::
.
<div class="note">
<pre class="syntax-highlighting"><code><span class="text plain">:::
</span></code></pre>
</div>
````````````````````````````````

A closing fence must be in the same [container blocks][container block] as its opening fence.  A line outside a [block quote] that contains the directive isn't a closing fence for it, so it continues the paragraph as a [lazy continuation line]:

```````````````````````````````` example -e block-directive
> :::note
> Bring a coat.
:::
.
<blockquote>
<div class="note">
<p>Bring a coat.
:::</p>
</div>
</blockquote>
````````````````````````````````

A line inside a block quote in the directive isn't a closing fence for it either:

```````````````````````````````` example -e block-directive
:::note
> Bring a coat.
> :::

And a hat.
:::
.
<div class="note">
<blockquote>
<p>Bring a coat.
:::</p>
</blockquote>
<p>And a hat.</p>
</div>
````````````````````````````````

## Nesting

A block directive may contain other block directives.  Make the opening fence of the outer directive longer than the fences of the directives inside it:

```````````````````````````````` example -e block-directive
::::outer
:::inner
Bring a coat.
:::
And a hat.
::::
.
<div class="outer">
<div class="inner">
<p>Bring a coat.</p>
</div>
<p>And a hat.</p>
</div>
````````````````````````````````

A [closing fence] closes the outermost open directive that it's long enough to close, along with every directive inside that one.  If the outer and inner fences are the same length, the inner directive's closing fence closes both:

```````````````````````````````` example -e block-directive
:::outer
:::inner
Bring a coat.
:::
And a hat.
:::
.
<div class="outer">
<div class="inner">
<p>Bring a coat.</p>
</div>
</div>
<p>And a hat.
:::</p>
````````````````````````````````

The same happens if the inner directive's fences are longer than the outer directive's:

```````````````````````````````` example -e block-directive
:::outer
::::inner
Bring a coat.
::::
And a hat.
:::
.
<div class="outer">
<div class="inner">
<p>Bring a coat.</p>
</div>
</div>
<p>And a hat.
:::</p>
````````````````````````````````

A block directive may appear in a [block quote]:

```````````````````````````````` example -e block-directive
> :::note
> Bring a coat.
> :::
.
<blockquote>
<div class="note">
<p>Bring a coat.</p>
</div>
</blockquote>
````````````````````````````````

A block directive may appear in a [list item], with its fences and content indented to continue the item:

```````````````````````````````` example -e block-directive
- Pack

  :::note
  Bring a coat.
  :::
- Leave
.
<ul>
<li>
<p>Pack</p>
<div class="note">
<p>Bring a coat.</p>
</div>
</li>
<li>
<p>Leave</p>
</li>
</ul>
````````````````````````````````

## Output

HTML output renders a block directive as a `<div>` element, with the [info string] in the `class` attribute.  An info string that contains spaces sets several classes:

```````````````````````````````` example -e block-directive
:::note wide
Bring a coat.
:::
.
<div class="note wide">
<p>Bring a coat.</p>
</div>
````````````````````````````````

CommonMark output writes each block directive with fences of at least three colons.  It makes a directive's fences longer than any directive fence in its [content], and longer than any sequence of colons at the start of a line in a code block, HTML block, or display maths block in its content.  If the info string begins with a colon, CommonMark output writes a space after the opening fence.

CommonMark output escapes a colon at the start of a paragraph line (`\:`) only if the line would otherwise be read back as a [directive fence].  In this example, the first `:::` would close the directive, but the second can't open one:

```````````````````````````````` example -e block-directive
:::note
Bring a coat.
\:::
:::

Bring a hat.
\:::
.
<div class="note">
<p>Bring a coat.
:::</p>
</div>
<p>Bring a hat.
:::</p>
````````````````````````````````

CommonMark output can't write a block directive whose info string is empty or consists only of whitespace, which an AST constructed by a program may contain.  It writes the directive's content without fences.  It does the same for every block directive if the extension is disabled in the options used for formatting.

In XML output, a block directive is a `block_directive` element, with the info string in the `info` attribute.

In the AST, a block directive is a [`NodeValue::BlockDirective`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.BlockDirective), with its content as children.  Its [`NodeBlockDirective`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeBlockDirective.html) records the processed info string in `info`, the number of colons in the opening fence in `fence_length`, and the fence's indentation in `fence_offset`.

A block directive's [source position](../options/sourcepos.html#source-position) runs from the start of its opening fence to the end of its closing fence:

```````````````````````````````` example -e block-directive --sourcepos
:::note
Bring a coat.
:::
.
<div class="note" data-sourcepos="1:1-3:3">
<p data-sourcepos="2:1-2:13">Bring a coat.</p>
</div>
````````````````````````````````

Without a closing fence, it ends with its content:

```````````````````````````````` example -e block-directive --sourcepos
> :::note
> Bring a coat.

After.
.
<blockquote data-sourcepos="1:1-2:15">
<div class="note" data-sourcepos="1:3-2:15">
<p data-sourcepos="2:3-2:15">Bring a coat.</p>
</div>
</blockquote>
<p data-sourcepos="4:1-4:6">After.</p>
````````````````````````````````

## Interactions

With [OFM block IDs](ofm-block-ids.html), a block ID at the end of a block directive's content labels the directive.  See [Callouts and other containers](ofm-block-ids.html#callouts-and-other-containers).

A block directive may appear in an [alert](alerts.html) or an [OFM callout](ofm-callouts.html), and either may appear in a block directive:

```````````````````````````````` example -e block-directive -e alerts
> [!note]
> :::warning
> Bring a coat.
> :::

:::warning
> [!note]
> Bring a hat.
:::
.
<div class="markdown-alert markdown-alert-note">
<p class="markdown-alert-title">Note</p>
<div class="warning">
<p>Bring a coat.</p>
</div>
</div>
<div class="warning">
<div class="markdown-alert markdown-alert-note">
<p class="markdown-alert-title">Note</p>
<p>Bring a hat.</p>
</div>
</div>
````````````````````````````````

With [description lists](description-lists.html), details may contain a block directive.  A details marker is a colon followed by whitespace, so a [directive fence] is never a details marker:

```````````````````````````````` example -e block-directive -e description-lists
Coat

: :::note
  Bring one.
  :::
.
<dl>
<dt>Coat</dt>
<dd>
<div class="note">
<p>Bring one.</p>
</div>
</dd>
</dl>
````````````````````````````````

With [footnotes](footnotes.html), a footnote definition may contain a block directive:

```````````````````````````````` example -e block-directive -e footnotes
Bring a coat.[^1]

[^1]: :::note
    It's cold.
    :::
.
<p>Bring a coat.<sup class="footnote-ref"><a href="#fn-1" id="fnref-1" data-footnote-ref>1</a></sup></p>
<section class="footnotes" data-footnotes>
<ol>
<li id="fn-1">
<div class="note">
<p>It's cold.</p>
</div>
<a href="#fnref-1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a>
</li>
</ol>
</section>
````````````````````````````````

With [multi-line block quotes](multiline-block-quotes.html), a [closing fence] ends a multi-line block quote that's open in the directive, as it does a fenced code block:

```````````````````````````````` example -e block-directive -e multiline-block-quotes
:::note
>>>
Bring a coat.
:::
And a hat.
.
<div class="note">
<blockquote>
<p>Bring a coat.</p>
</blockquote>
</div>
<p>And a hat.</p>
````````````````````````````````

## Differences from markdown-it-container

[markdown-it-container](https://github.com/markdown-it/markdown-it-container) is a plugin for [markdown-it](https://github.com/markdown-it/markdown-it), a CommonMark implementation in JavaScript.  By default, the plugin opens a container only for a name registered with it, and renders the name as the class.  This section compares Comrak with markdown-it 14.1.0 and markdown-it-container 4.0.0, using markdown-it's `commonmark` preset, with a container registered whose `validate` function accepts any info string that isn't blank, and whose `render` function writes the info string, with leading and trailing whitespace removed, as the class.

Since markdown-it's other extensions differ from Comrak's, the examples under [Interactions](#interactions) aren't comparable, and nor are [example 33](#example-33), [example 34](#example-34), and [example 42](#example-42), which show source positions.  On every other example above, the two implementations have the same HTML output, except in the following cases:

* markdown-it-container doesn't process entity references or backslash escapes in the info string.  The class of `:::a\*b &amp; *c*` contains the backslash and the entity reference as written, and `&#32;` is a valid info string ([example 8](#example-8) and [example 9](#example-9)).
* markdown-it-container doesn't remove indentation from the content of an indented opening fence, so content indented by four spaces is an indented code block ([example 14](#example-14)).
* markdown-it-container ends a directive at the end of the block quote or list item that contains it, so a later line can't continue a paragraph in the directive as a [lazy continuation line] ([example 24](#example-24)).

## Regressions

The following examples guard against regressions.

An info string that contains colons ([#967](https://github.com/kivikakk/comrak/issues/967)):

```````````````````````````````` example -e block-directive
:::foo Day 1: arrival at 10:30
Paragraph
:::
.
<div class="foo Day 1: arrival at 10:30">
<p>Paragraph</p>
</div>
````````````````````````````````

Directive fences without info strings, which used to open block directives ([#967](https://github.com/kivikakk/comrak/issues/967)):

```````````````````````````````` example -e block-directive
::::outer
:::
Paragraph
::::
:::
.
<div class="outer">
<p>:::
Paragraph</p>
</div>
<p>:::</p>
````````````````````````````````

A closing fence that closes a list whose item contains a fenced code block or a link reference definition:

```````````````````````````````` example -e block-directive
:::d
- ```rust
  code
:::

:::d
- [a]: /u
:::

[a]
.
<div class="d">
<ul>
<li>
<pre class="syntax-highlighting"><code class="language-rust"><span class="source rust">code
</span></code></pre>
</li>
</ul>
</div>
<div class="d">
<ul>
<li></li>
</ul>
</div>
<p><a href="/u">a</a></p>
````````````````````````````````

The source position of an unclosed, empty block directive in a list item:

```````````````````````````````` example -e block-directive --sourcepos
* :::d

z
.
<ul data-sourcepos="1:1-1:6">
<li data-sourcepos="1:1-1:6">
<div class="d" data-sourcepos="1:3-1:6">
</div>
</li>
</ul>
<p data-sourcepos="3:1-3:1">z</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[code info string]: https://spec.commonmark.org/0.31.2/#info-string
[container block]: https://spec.commonmark.org/0.31.2/#container-blocks
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[fenced code block]: https://spec.commonmark.org/0.31.2/#fenced-code-blocks
[HTML block]: https://spec.commonmark.org/0.31.2/#html-blocks
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[lazy continuation line]: https://spec.commonmark.org/0.31.2/#lazy-continuation-line
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraphs
