---
title: OFM block IDs
---

An OFM block ID identifies a paragraph, a list item or another block as a link target.  The ID remains valid when the text of the block changes.

Block IDs originate in [Obsidian Flavored Markdown](https://obsidian.md/help/links#Link+to+a+block+in+a+note).  This document describes Comrak's OFM block IDs.

To enable block IDs, pass `-e ofm-block-ids` on the command line, or set `extension.ofm_block_ids` in the options struct.

```````````````````````````````` example -e ofm-block-ids
See [the meeting place](#^gate-2).

Meet at the north gate. ^gate-2
.
<p>See <a href="#%5Egate-2">the meeting place</a>.</p>
<p id="^gate-2">Meet at the north gate. </p>
````````````````````````````````

For a link within the same document, the destination consists of `#` followed by the block ID, as in `#^gate-2`.  The HTML `id` includes the caret.  Comrak encodes the caret as `%5E` in the link's `href`.

## Syntax

A [block ID](@) consists of a caret (`^`) followed by a non-empty name.  Each character of the name must be an ASCII letter, an ASCII digit or a hyphen (`-`).  Comrak preserves the case of the letters.

```````````````````````````````` example -e ofm-block-ids
One ^37066d

Two ^Gate-2

Three ^-east
.
<p id="^37066d">One </p>
<p id="^Gate-2">Two </p>
<p id="^-east">Three </p>
````````````````````````````````

The following sequences remain literal text because the name is empty or contains a character outside this set.

```````````````````````````````` example -e ofm-block-ids
One ^

Two ^gate_2

Three ^café

Four ^gate.
.
<p>One ^</p>
<p>Two ^gate_2</p>
<p>Three ^café</p>
<p>Four ^gate.</p>
````````````````````````````````

### Position and whitespace

A [block ID] must occur at the end of the last line of a block's inline content.  Comrak recognises at most one ID per [paragraph].  Earlier occurrences on the same line or on preceding lines remain literal text.

```````````````````````````````` example -e ofm-block-ids
One ^first
two ^second

Three ^old ^new
.
<p id="^second">One ^first
two </p>
<p id="^new">Three ^old </p>
````````````````````````````````

The caret must immediately follow a Unicode whitespace character or U+FEFF on the same line.  The preceding character remains part of the text.  The examples use `→` to represent a tab.

```````````````````````````````` example -e ofm-block-ids
One^tight

Two→^tab

Three   ^spaced
.
<p>One^tight</p>
<p id="^tab">Two→</p>
<p id="^spaced">Three   </p>
````````````````````````````````

A line ending does not satisfy the whitespace requirement.  A separate paragraph containing only `^name` does not label the preceding block.

```````````````````````````````` example -e ofm-block-ids
One
^first

Two

^second
.
<p>One
^first</p>
<p>Two</p>
<p>^second</p>
````````````````````````````````

A trailing space or tab after the name in a paragraph prevents recognition.  The first paragraph in the following example ends with a tab.

```````````````````````````````` example -e ofm-block-ids
One ^first→

Two ^second
.
<p>One ^first</p>
<p id="^second">Two </p>
````````````````````````````````

### Headings

In an [ATX heading], the closing sequence of `#` characters and the spaces preceding it are outside the heading's content.  In a [setext heading], the content ends before the underline.

```````````````````````````````` example -e ofm-block-ids
# Arrivals ^in ###

Departures ^out
----------
.
<h1 id="^in">Arrivals </h1>
<h2 id="^out">Departures </h2>
````````````````````````````````

The space after the opening sequence of `#` characters is part of the heading syntax.  It cannot serve as the whitespace preceding a block ID.

```````````````````````````````` example -e ofm-block-ids
# ^title
.
<h1>^title</h1>
````````````````````````````````

### Precedence and escaping

Comrak recognises block IDs after determining the [block structure] and before parsing inlines.  The separating whitespace, caret and name must all occur literally in the source.  A [backslash escape] or an [entity reference] cannot supply any part of the sequence.

```````````````````````````````` example -e ofm-block-ids
One \^escaped

Two &#94;caret

Three&#32;^space

Four ^gate&#50;
.
<p>One ^escaped</p>
<p>Two ^caret</p>
<p>Three ^space</p>
<p>Four ^gate2</p>
````````````````````````````````

A closing emphasis delimiter, bracket or backtick after the name prevents the sequence from ending the block.  A block ID may follow the closing delimiter.

```````````````````````````````` example -e ofm-block-ids
*North ^north*

[South ^south](/map)

`East ^east`

**West** ^west
.
<p><em>North ^north</em></p>
<p><a href="/map">South ^south</a></p>
<p><code>East ^east</code></p>
<p id="^west"><strong>West</strong> </p>
````````````````````````````````

Comrak treats the contents of [fenced code blocks] and [indented code blocks] as literal text.

```````````````````````````````` example -e ofm-block-ids
```
North ^north
```

    South ^south
.
<pre class="syntax-highlighting"><code><span class="text plain">North ^north
</span></code></pre>
<pre class="syntax-highlighting"><code><span class="text plain">South ^south
</span></code></pre>
````````````````````````````````

## Block ID assignment

A block ID on a paragraph or heading normally labels that paragraph or heading.  If the ID also ends a [block quote], it labels the quote.  In the following example, `^first` labels the first paragraph and `^quote` labels the enclosing block quote.

```````````````````````````````` example -e ofm-block-ids
> First paragraph. ^first
>
> Last paragraph. ^quote
.
<blockquote id="^quote">
<p id="^first">First paragraph. </p>
<p>Last paragraph. </p>
</blockquote>
````````````````````````````````

If a block ID ends several nested containers, it labels the outermost such container, subject to the [list item rule](#list-items).  In this example, `^both` labels the outer block quote.

```````````````````````````````` example -e ofm-block-ids
> Outer quote.
>
> > Inner quote. ^both
.
<blockquote id="^both">
<p>Outer quote.</p>
<blockquote>
<p>Inner quote. </p>
</blockquote>
</blockquote>
````````````````````````````````

### List items

A block ID at the end of a [list item] labels the item's `<li>` element.  The ID cannot extend beyond the item to the list or an enclosing container.  A separate `^name` after the list remains literal text.

```````````````````````````````` example -e ofm-block-ids
- Apples ^apples
- Pears ^pears

^fruit
.
<ul>
<li id="^apples">Apples </li>
<li id="^pears">Pears </li>
</ul>
<p>^fruit</p>
````````````````````````````````

In a [loose list], the first paragraph in this example has its own ID, `^wash`.  The second paragraph ends the item, so `^prepare` labels the item.

```````````````````````````````` example -e ofm-block-ids
- Wash the fruit. ^wash

  Peel it. ^prepare
.
<ul>
<li id="^prepare">
<p id="^wash">Wash the fruit. </p>
<p>Peel it. </p>
</li>
</ul>
````````````````````````````````

An ID at the end of a nested list item labels the inner item, even when the nested list ends both the outer item and a block quote.

```````````````````````````````` example -e ofm-block-ids
> - Fruit
>   - Pears ^pears
.
<blockquote>
<ul>
<li>Fruit
<ul>
<li id="^pears">Pears </li>
</ul>
</li>
</ul>
</blockquote>
````````````````````````````````

If a block quote is the last block in a list item, an ID at the end of the quote labels the item.

```````````````````````````````` example -e ofm-block-ids
- > Pears ^pears
.
<ul>
<li id="^pears">
<blockquote>
<p>Pears </p>
</blockquote>
</li>
</ul>
````````````````````````````````

In a [tight list], a paragraph has no `<p>` element.  If another block follows the paragraph in the same item, Comrak omits the marker from the text and emits no corresponding `id` attribute.

```````````````````````````````` example -e ofm-block-ids
- Fruit→^fruit
  - Pears ^pears
.
<ul>
<li>Fruit→
<ul>
<li id="^pears">Pears </li>
</ul>
</li>
</ul>
````````````````````````````````

## Output

HTML output omits the [block ID] from the text and includes the caret and name in the labelled element's `id` attribute.  Comrak preserves duplicate IDs on separate paragraphs without adding a suffix.

```````````````````````````````` example -e ofm-block-ids
North ^gate

South ^gate
.
<p id="^gate">North </p>
<p id="^gate">South </p>
````````````````````````````````

If a container and one of its descendants have the same ID, Comrak writes the ID only on the container.

```````````````````````````````` example -e ofm-block-ids
> North ^gate
>
> South ^gate
.
<blockquote id="^gate">
<p>North </p>
<p>South </p>
</blockquote>
````````````````````````````````

CommonMark output preserves the caret and name.  Comrak may escape a literal caret to prevent its interpretation as a block ID when the output is parsed again.

In XML output, `^gate` becomes `<block_id name="gate" />`.  The element remains a child of the paragraph in which the marker occurs, even when the HTML `id` labels an enclosing block quote.

In the AST, the marker is a [`NodeValue::BlockId`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.BlockId) with no children.  Its [`NodeBlockId`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeBlockId.html) holds the name without the caret.

The marker's [source position](../options/sourcepos.html#source-position) covers the caret and name.  In the XML view of this example, the `block_id` spans columns 8 through 12.  The HTML view shows the positions of the quote and paragraph.

```````````````````````````````` example -e ofm-block-ids --sourcepos
> Meet ^gate
.
<blockquote id="^gate" data-sourcepos="1:1-1:12">
<p data-sourcepos="1:3-1:12">Meet </p>
</blockquote>
````````````````````````````````

## Interactions

### Links

Block IDs and [wikilinks](wikilinks.html) are independent extensions.  With both enabled, `[[#^gate]]` links to the block labelled `^gate`.  Comrak writes the destination to `href` without verifying that the target exists.

```````````````````````````````` example -e ofm-block-ids -e wikilinks-title-after-pipe
[[#^gate|Meeting place]] and [[Trip#^map]]

Meet at the north gate. ^gate
.
<p><a href="#%5Egate" data-wikilink="true">Meeting place</a> and <a href="Trip#%5Emap" data-wikilink="true">Trip#^map</a></p>
<p id="^gate">Meet at the north gate. </p>
````````````````````````````````

### Heading IDs and attributes

When [header IDs](../options/header-id-prefix.html) are enabled, the generated ID takes precedence over the block ID.  Comrak omits the marker from the heading text but retains the preceding space, which accounts for the final hyphen in `h-arrivals-`.

```````````````````````````````` example -e ofm-block-ids --header-id-prefix h- --header-id-prefix-in-href
# Arrivals ^in
.
<h1 id="h-arrivals-">Arrivals <a href="#h-arrivals-" aria-label="Link to heading 'Arrivals '" data-heading-content="Arrivals " class="anchor"></a></h1>
````````````````````````````````

With [heading attributes](attributes.html), the block ID precedes the attribute list.  If both specify an `id`, the block ID takes precedence.  Other attributes are unaffected.

```````````````````````````````` example -e ofm-block-ids -e header-attributes --attributes --unsafe
# Arrivals ^in {#arrivals .early}
.
<h1 id="^in" class="early">Arrivals </h1>
````````````````````````````````

### Superscript and comments

With [superscript](superscript-subscript.html) enabled, the closing caret in `^two^` completes a superscript span.  A trailing `^four` without a closing caret can form a block ID.

```````````````````````````````` example -e ofm-block-ids -e superscript
One ^two^

One ^two^ three ^four
.
<p>One <sup>two</sup></p>
<p id="^four">One <sup>two</sup> three </p>
````````````````````````````````

An [OFM comment](ofm-comments.html) following the name prevents recognition of a block ID, even though HTML output omits the comment.

```````````````````````````````` example -e ofm-block-ids -e ofm-comments
North ^north %%check%%

South %%check%% ^south
.
<p>North ^north </p>
<p id="^south">South  </p>
````````````````````````````````

### Task lists and description lists

The [list item rule](#list-items) also applies to [task list items](tasklist.html).

```````````````````````````````` example -e ofm-block-ids -e tasklist
- [x] Pack ^pack
- [ ] Leave ^leave
.
<ul>
<li id="^pack"><input type="checkbox" checked="" disabled="" /> Pack </li>
<li id="^leave"><input type="checkbox" disabled="" /> Leave </li>
</ul>
````````````````````````````````

In a [description list](description-lists.html), a term and each of its descriptions may have separate IDs.  Each ID labels the corresponding `<dt>` or `<dd>` element, even inside a block quote.

```````````````````````````````` example -e ofm-block-ids -e description-lists
> Gate ^term
> : North entrance ^north
> : South entrance ^south
.
<blockquote>
<dl>
<dt id="^term">Gate </dt>
<dd id="^north">North entrance </dd>
<dd id="^south">South entrance </dd>
</dl>
</blockquote>
````````````````````````````````

### Tables

Comrak parses the inline content of each [table](table.html) cell separately.  Trailing padding and the closing pipe are outside the cell's content.  A block ID in the last cell of the last row labels the table.  Comrak omits IDs in other cells from the text without assigning an `id` to those cells.

```````````````````````````````` example -e ofm-block-ids -e table
| Gate ^head | Time        |
| ---------- | ----------- |
| North ^n   | 9 am ^times |
.
<table id="^times">
<thead>
<tr>
<th>Gate </th>
<th>Time</th>
</tr>
</thead>
<tbody>
<tr>
<td>North </td>
<td>9 am </td>
</tr>
</tbody>
</table>
````````````````````````````````

A block ID at the end of the last cell of a [grid table](grid-table.html) can likewise label the table.

```````````````````````````````` example -e ofm-block-ids -e grid-table
+-------+-------------+
| North | 9 am ^times |
+-------+-------------+
.
<table id="^times">
<tbody>
<tr>
<td>North</td>
<td>9 am </td>
</tr>
</tbody>
</table>
````````````````````````````````

### Callouts and other containers

A block ID at the end of an [OFM callout](ofm-callouts.html) body labels the callout.  If the title also ends with a block ID, Comrak omits that marker without assigning an `id` to the title.

```````````````````````````````` example -e ofm-block-ids -e ofm-callouts
> [!note] Meeting place→^title
> Meet at the north gate. ^gate
.
<div class="callout" data-callout="note" data-callout-fold="none" id="^gate">
<div class="callout-title">
Meeting place→
</div>
<div class="callout-content">
<p>Meet at the north gate. </p>
</div>
</div>
````````````````````````````````

If the callout consists solely of a title, the title's ID labels the callout.

```````````````````````````````` example -e ofm-block-ids -e ofm-callouts
> [!note] Meeting place→^gate
.
<div class="callout" data-callout="note" data-callout-fold="none" id="^gate">
<div class="callout-title">
Meeting place→
</div>
<div class="callout-content">
</div>
</div>
````````````````````````````````

A block ID at the end of an [alert](alerts.html) labels the alert.

```````````````````````````````` example -e ofm-block-ids -e alerts
> [!note]
> Meet at the north gate. ^gate
.
<div class="markdown-alert markdown-alert-note" id="^gate">
<p class="markdown-alert-title">Note</p>
<p>Meet at the north gate. </p>
</div>
````````````````````````````````

In [multi-line block quotes](multiline-block-quotes.html) and [block directives](block-directive.html), the block ID occurs at the end of the content, before the closing fence.

```````````````````````````````` example -e ofm-block-ids -e multiline-block-quotes -e block-directive
>>>
North ^north
>>>

:::note
South ^south
:::
.
<blockquote id="^north">
<p>North </p>
</blockquote>
<div class="note" id="^south">
<p>South </p>
</div>
````````````````````````````````

In [subtext](subtext.html), the block ID labels the `<sub>` element.

```````````````````````````````` example -e ofm-block-ids -e subtext
-# Times are local. ^times
.
<p><sub id="^times">Times are local. </sub></p>
````````````````````````````````

[ATX heading]: https://spec.commonmark.org/0.31.2/#atx-headings
[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[block structure]: https://spec.commonmark.org/0.31.2/#blocks-and-inlines
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[fenced code blocks]: https://spec.commonmark.org/0.31.2/#fenced-code-blocks
[indented code blocks]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[loose list]: https://spec.commonmark.org/0.31.2/#loose
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[setext heading]: https://spec.commonmark.org/0.31.2/#setext-headings
[tight list]: https://spec.commonmark.org/0.31.2/#tight
