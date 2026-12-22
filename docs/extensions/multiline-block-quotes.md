---
title: Multi-line block quotes
with_thanks_to:
  - https://docs.gitlab.com/user/markdown/#multiline-blockquote
---

A multi-line block quote is a block quote written between two fences of `>` characters, instead of with a `>` at the start of each line.  It's convenient for quoting text or Markdown pasted from elsewhere, which may span many lines and paragraphs.

Multi-line block quotes originate in [GitLab Flavored Markdown](https://docs.gitlab.com/user/markdown/#multiline-blockquote).  GitLab uses Comrak's multi-line block quotes, so this document is also their canonical spec.

To enable multi-line block quotes, pass `-e multiline-block-quotes` on the command line, or set `extension.multiline_block_quotes` in the options struct.

Here's a typical multi-line block quote:

```````````````````````````````` example -e multiline-block-quotes
>>>
If you paste a message from somewhere else

that spans multiple lines,

you can quote that without having to manually prepend `>` to every line!
>>>
.
<blockquote>
<p>If you paste a message from somewhere else</p>
<p>that spans multiple lines,</p>
<p>you can quote that without having to manually prepend <code>&gt;</code> to every line!</p>
</blockquote>
````````````````````````````````

## Syntax

A [quote fence](@) is a sequence of three or more `>` characters, indented by up to three spaces, and followed by nothing but spaces or tabs.

A multi-line block quote begins with an [opening fence](@), which is a [quote fence].  It ends with a [closing fence](@): a [quote fence] at least as long as the opening fence.  The lines between the two fences are the multi-line block quote's [content](@), which Comrak parses as blocks.

### Opening fences

A sequence of fewer than three `>` characters isn't a [quote fence].  Two `>` characters are two [block quote] markers:

```````````````````````````````` example -e multiline-block-quotes
>>
foo
>>
.
<blockquote>
<blockquote>
</blockquote>
</blockquote>
<p>foo</p>
<blockquote>
<blockquote>
</blockquote>
</blockquote>
````````````````````````````````

If anything but spaces or tabs follows the `>` characters, the line isn't a quote fence.  Each `>` is a block quote marker instead:

```````````````````````````````` example -e multiline-block-quotes
>>> foo
bar
.
<blockquote>
<blockquote>
<blockquote>
<p>foo
bar</p>
</blockquote>
</blockquote>
</blockquote>
````````````````````````````````

Spaces or tabs may follow the fence:

```````````````````````````````` example -e multiline-block-quotes
>>>  
foo
>>>→
.
<blockquote>
<p>foo</p>
</blockquote>
````````````````````````````````

An [opening fence] may be indented by up to three spaces.  With four spaces, it's an [indented code block]:

```````````````````````````````` example -e multiline-block-quotes
   >>>
   foo
   >>>
.
<blockquote>
<p>foo</p>
</blockquote>
````````````````````````````````

```````````````````````````````` example -e multiline-block-quotes
    >>>
    foo
    >>>
.
<pre class="syntax-highlighting"><code><span class="text plain">&gt;&gt;&gt;
foo
&gt;&gt;&gt;
</span></code></pre>
````````````````````````````````

An opening fence can interrupt a [paragraph], and a paragraph can follow a [closing fence] directly.  Neither fence needs a blank line next to it:

```````````````````````````````` example -e multiline-block-quotes
Some text
>>>
A quote
>>>
Some other text
.
<p>Some text</p>
<blockquote>
<p>A quote</p>
</blockquote>
<p>Some other text</p>
````````````````````````````````

A [backslash escape] stops a line from being a quote fence:

```````````````````````````````` example -e multiline-block-quotes
\>>>
foo
.
<p>&gt;&gt;&gt;
foo</p>
````````````````````````````````

### Quote content

The [content] may consist of any blocks, including blank lines:

```````````````````````````````` example -e multiline-block-quotes
>>>
### Heading

* * *

- a list

A paragraph.
>>>
.
<blockquote>
<h3>Heading</h3>
<hr />
<ul>
<li>a list</li>
</ul>
<p>A paragraph.</p>
</blockquote>
````````````````````````````````

The content may be empty:

```````````````````````````````` example -e multiline-block-quotes
>>>
>>>
.
<blockquote>
</blockquote>
````````````````````````````````

Comrak removes as many spaces from the start of each content line as the [opening fence] is indented by, if they're present.  This works like the indentation of a [fenced code block]'s content:

```````````````````````````````` example -e multiline-block-quotes
  >>>
foo
 bar
  baz
  >>>
.
<blockquote>
<p>foo
bar
baz</p>
</blockquote>
````````````````````````````````

Content indented by four or more spaces past that point is an [indented code block]:

```````````````````````````````` example -e multiline-block-quotes
  >>>
      code block
  >>>
.
<blockquote>
<pre class="syntax-highlighting"><code><span class="text plain">code block
</span></code></pre>
</blockquote>
````````````````````````````````

If no [closing fence] follows, the multi-line block quote continues to the end of the document, or to the end of the [container block] that contains it:

```````````````````````````````` example -e multiline-block-quotes
>>>
foo
.
<blockquote>
<p>foo</p>
</blockquote>
````````````````````````````````

```````````````````````````````` example -e multiline-block-quotes
> >>>
> foo

bar
.
<blockquote>
<blockquote>
<p>foo</p>
</blockquote>
</blockquote>
<p>bar</p>
````````````````````````````````

### Closing fences

A [closing fence] may be longer than the [opening fence]:

```````````````````````````````` example -e multiline-block-quotes
>>>>>>
hello world
>>>>>>>>>>>
normal
.
<blockquote>
<p>hello world</p>
</blockquote>
<p>normal</p>
````````````````````````````````

A [quote fence] shorter than the opening fence doesn't close the multi-line block quote.  It opens another multi-line block quote, inside the first.  See [Nesting](#nesting).

A closing fence can't have anything but spaces or tabs after it.  A line like that is a paragraph in three [block quotes][block quote]:

```````````````````````````````` example -e multiline-block-quotes
>>>
foo
>>> arg=123
.
<blockquote>
<p>foo</p>
<blockquote>
<blockquote>
<blockquote>
<p>arg=123</p>
</blockquote>
</blockquote>
</blockquote>
</blockquote>
````````````````````````````````

A closing fence may be indented by up to three spaces, whatever the indentation of the [opening fence].  With four spaces, it's part of the [content]:

```````````````````````````````` example -e multiline-block-quotes
>>>
foo
   >>>
bar
.
<blockquote>
<p>foo</p>
</blockquote>
<p>bar</p>
````````````````````````````````

```````````````````````````````` example -e multiline-block-quotes
>>>
foo
    >>>
bar
.
<blockquote>
<p>foo
&gt;&gt;&gt;
bar</p>
</blockquote>
````````````````````````````````

A closing fence closes every block that's open in the multi-line block quote, including a list or a [block quote]:

```````````````````````````````` example -e multiline-block-quotes
>>>
- a

  b
> quote
>>>
after
.
<blockquote>
<ul>
<li>
<p>a</p>
<p>b</p>
</li>
</ul>
<blockquote>
<p>quote</p>
</blockquote>
</blockquote>
<p>after</p>
````````````````````````````````

The same goes for a [fenced code block] or an [HTML block].  A line that would be a closing fence ends both the block and the multi-line block quote:

```````````````````````````````` example -e multiline-block-quotes
>>>
```
code
>>>
after
.
<blockquote>
<pre class="syntax-highlighting"><code><span class="text plain">code
</span></code></pre>
</blockquote>
<p>after</p>
````````````````````````````````

To include such a line in a code block, make the opening fence longer than it:

```````````````````````````````` example -e multiline-block-quotes
>>>>
```
>>>
```
>>>>
.
<blockquote>
<pre class="syntax-highlighting"><code><span class="text plain">&gt;&gt;&gt;
</span></code></pre>
</blockquote>
````````````````````````````````

A closing fence must be in the same [container blocks][container block] as its opening fence.  Here, the third line doesn't continue the list item, so it isn't a closing fence for the multi-line block quote in the item.  It's an opening fence instead:

```````````````````````````````` example -e multiline-block-quotes
- >>>
  foo
>>>
bar
.
<ul>
<li>
<blockquote>
<p>foo</p>
</blockquote>
</li>
</ul>
<blockquote>
<p>bar</p>
</blockquote>
````````````````````````````````

## Nesting

A multi-line block quote may contain other multi-line block quotes.  Make the opening fence of the outer one longer than the fences of those inside it:

```````````````````````````````` example -e multiline-block-quotes
>>>>
>>>
foo
>>>
>>>>
.
<blockquote>
<blockquote>
<p>foo</p>
</blockquote>
</blockquote>
````````````````````````````````

A [closing fence] closes the outermost open multi-line block quote that it's long enough to close, along with every multi-line block quote inside that one.  If the outer and inner fences are the same length, the inner opening fence closes the outer multi-line block quote instead of opening a new one:

```````````````````````````````` example -e multiline-block-quotes
>>>
>>>
foo
>>>
>>>
.
<blockquote>
</blockquote>
<p>foo</p>
<blockquote>
</blockquote>
````````````````````````````````

A closing fence longer than the inner opening fence closes both:

```````````````````````````````` example -e multiline-block-quotes
>>>>
>>>
foo
>>>>
bar
.
<blockquote>
<blockquote>
<p>foo</p>
</blockquote>
</blockquote>
<p>bar</p>
````````````````````````````````

The inner fences may be indented differently from the outer ones:

```````````````````````````````` example -e multiline-block-quotes
   >>>>
   first-level blockquote
    >>>
    second-level blockquote
    >>>
   >>>>
   regular paragraph
.
<blockquote>
<p>first-level blockquote</p>
<blockquote>
<p>second-level blockquote</p>
</blockquote>
</blockquote>
<p>regular paragraph</p>
````````````````````````````````

A multi-line block quote may appear in a [block quote].  On each line, the block quote's marker comes first, so the fences follow it.  A [lazy continuation line] can continue a paragraph in the multi-line block quote:

```````````````````````````````` example -e multiline-block-quotes
> >>>
> foo
bar
> >>>
.
<blockquote>
<blockquote>
<p>foo
bar</p>
</blockquote>
</blockquote>
````````````````````````````````

On a line that continues a block quote, the first `>` is the block quote's marker, and only the rest of the line can be a quote fence.  Here, the `>>>` line holds the block quote's marker and two more block quote markers:

```````````````````````````````` example -e multiline-block-quotes
> foo
>>>
bar
.
<blockquote>
<p>foo</p>
<blockquote>
<blockquote>
</blockquote>
</blockquote>
</blockquote>
<p>bar</p>
````````````````````````````````

A multi-line block quote may appear in a [list item], with its fences and content indented to continue the item:

```````````````````````````````` example -e multiline-block-quotes
 -  >>>
    - foo
    >>>
 -  >>>
    foo
    bar
    >>>
.
<ul>
<li>
<blockquote>
<ul>
<li>foo</li>
</ul>
</blockquote>
</li>
<li>
<blockquote>
<p>foo
bar</p>
</blockquote>
</li>
</ul>
````````````````````````````````

## Output

HTML output renders a multi-line block quote as a `<blockquote>` element, like a [block quote].

CommonMark output writes a multi-line block quote as a block quote, with a `>` at the start of each line:

```````````````````````````````` example -e multiline-block-quotes -t commonmark
>>>
foo

bar
>>>
.
> foo
> 
> bar
````````````````````````````````

In XML output, a multi-line block quote is a `multiline_block_quote` element.

In the AST, a multi-line block quote is a [`NodeValue::MultilineBlockQuote`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.MultilineBlockQuote), with its content as children.  Its [`NodeMultilineBlockQuote`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeMultilineBlockQuote.html) records the number of `>` characters in the opening fence in `fence_length`, and the fence's indentation in `fence_offset`.

A multi-line block quote's [source position](../options/sourcepos.html#source-position) runs from the start of its opening fence to the end of its closing fence:

```````````````````````````````` example -e multiline-block-quotes --sourcepos
  >>>
  foo
  >>>
.
<blockquote data-sourcepos="1:3-3:5">
<p data-sourcepos="2:3-2:5">foo</p>
</blockquote>
````````````````````````````````

Without a closing fence, it ends with its content:

```````````````````````````````` example -e multiline-block-quotes --sourcepos
>>>
foo

bar
.
<blockquote data-sourcepos="1:1-4:3">
<p data-sourcepos="2:1-2:3">foo</p>
<p data-sourcepos="4:1-4:3">bar</p>
</blockquote>
````````````````````````````````

## Interactions

With [alerts](alerts.html), a line of three or more `>` characters followed by an alert marker begins a [multi-line alert](alerts.html#multi-line-alerts).

[OFM callouts](ofm-callouts.html) don't have a multi-line form.  Three or more `>` characters followed by a callout header aren't a [quote fence], so each `>` is a block quote marker, and the last block quote begins a callout:

```````````````````````````````` example -e multiline-block-quotes -e ofm-callouts
>>> [!note] Title
Body
>>>
.
<blockquote>
<blockquote>
<div class="callout" data-callout="note" data-callout-fold="none">
<div class="callout-title">
Title
</div>
<div class="callout-content">
<p>Body</p>
</div>
</div>
</blockquote>
</blockquote>
````````````````````````````````

With [block directives](block-directive.html), a directive's closing fence ends a multi-line block quote that's open in the directive.  See [Interactions](block-directive.html#interactions) on that page.

With [greentext](greentext.html), quote fences don't change.  See [Multi-line block quotes](greentext.html#multi-line-block-quotes) on that page.

With [OFM block IDs](ofm-block-ids.html), a block ID at the end of a multi-line block quote's content labels the multi-line block quote.  See [Callouts and other containers](ofm-block-ids.html#callouts-and-other-containers).

## Regressions

The following examples guard against regressions.

An [HTML block] in a block quote in a multi-line block quote ([#713](https://github.com/kivikakk/comrak/pull/713)):

```````````````````````````````` example -e multiline-block-quotes --unsafe
>>>
> <div>test</div>
>>>
.
<blockquote>
<blockquote>
<div>test</div>
</blockquote>
</blockquote>
````````````````````````````````

The source positions of a block quote and a list in a multi-line block quote ([#653](https://github.com/kivikakk/comrak/pull/653)):

```````````````````````````````` example -e multiline-block-quotes --sourcepos
>>>
> a

* b
>>>
.
<blockquote data-sourcepos="1:1-5:3">
<blockquote data-sourcepos="2:1-2:3">
<p data-sourcepos="2:3-2:3">a</p>
</blockquote>
<ul data-sourcepos="4:1-4:3">
<li data-sourcepos="4:1-4:3">b</li>
</ul>
</blockquote>
````````````````````````````````

The source positions of a multi-line block quote at the end of a list item, closed and unclosed ([#901](https://github.com/kivikakk/comrak/pull/901)):

```````````````````````````````` example -e multiline-block-quotes --sourcepos
- >>>
  a
  >>>
b
.
<ul data-sourcepos="1:1-3:5">
<li data-sourcepos="1:1-3:5">
<blockquote data-sourcepos="1:3-3:5">
<p data-sourcepos="2:3-2:3">a</p>
</blockquote>
</li>
</ul>
<p data-sourcepos="4:1-4:1">b</p>
````````````````````````````````

```````````````````````````````` example -e multiline-block-quotes --sourcepos
- >>>
  a

b
.
<ul data-sourcepos="1:1-2:3">
<li data-sourcepos="1:1-2:3">
<blockquote data-sourcepos="1:3-2:3">
<p data-sourcepos="2:3-2:3">a</p>
</blockquote>
</li>
</ul>
<p data-sourcepos="4:1-4:1">b</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[container block]: https://spec.commonmark.org/0.31.2/#container-blocks
[fenced code block]: https://spec.commonmark.org/0.31.2/#fenced-code-blocks
[HTML block]: https://spec.commonmark.org/0.31.2/#html-blocks
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[lazy continuation line]: https://spec.commonmark.org/0.31.2/#lazy-continuation-line
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraphs
