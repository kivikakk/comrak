---
title: Escape raw HTML
---

`--escape` (`render.escape`) writes [raw HTML] as text, with its special characters escaped, instead of omitting it.  A browser then displays the HTML an author wrote, rather than interpreting it.

By default, raw HTML is replaced with an HTML comment:

```````````````````````````````` example
Some <i>italic</i> text.
.
<p>Some <!-- raw HTML omitted -->italic<!-- raw HTML omitted --> text.</p>
````````````````````````````````

With the option, it's written as text:

```````````````````````````````` example --escape
Some <i>italic</i> text.
.
<p>Some &lt;i&gt;italic&lt;/i&gt; text.</p>
````````````````````````````````

The option takes precedence over [`--unsafe`](unsafe.html), which otherwise writes raw HTML as-is.  [cmark-gfm](https://github.com/github/cmark-gfm) doesn't have an equivalent option.  Comrak added `--escape` in 0.8.1 ([#150](https://github.com/kivikakk/comrak/pull/150)), in answer to [#149](https://github.com/kivikakk/comrak/issues/149).

## Output

The option applies to [HTML blocks][HTML block] and inline [raw HTML], which this page calls raw HTML together.  It doesn't change parsing: raw HTML is recognised by the same rules, and only the way Comrak writes it differs.

Comrak escapes `&`, `<`, `>` and `"` as `&amp;`, `&lt;`, `&gt;` and `&quot;`.  Entity references in raw HTML aren't decoded, so they're displayed as written:

```````````````````````````````` example --escape
<a title="Q&amp;A">questions</a>
.
<p>&lt;a title=&quot;Q&amp;amp;A&quot;&gt;questions&lt;/a&gt;</p>
````````````````````````````````

Every kind of inline raw HTML is escaped: open tags, closing tags, comments, processing instructions, declarations and CDATA sections.

```````````````````````````````` example --escape
a </b> c <!-- d --> e <?f g?> h <!I j> k <![CDATA[l]]>
.
<p>a &lt;/b&gt; c &lt;!-- d --&gt; e &lt;?f g?&gt; h &lt;!I j&gt; k &lt;![CDATA[l]]&gt;</p>
````````````````````````````````

Inline content between tags is processed as usual:

```````````````````````````````` example --escape
<b>*a*</b>
.
<p>&lt;b&gt;<em>a</em>&lt;/b&gt;</p>
````````````````````````````````

An HTML block is written as escaped text, line endings included.  It isn't wrapped in a paragraph.  The Markdown in it isn't processed, since it's part of the HTML block:

```````````````````````````````` example --escape
<div>
*a*
</div>
.
&lt;div&gt;
*a*
&lt;/div&gt;
````````````````````````````````

A browser displays each line ending in the escaped text as a space, as it does in any text.

An HTML block that starts with a `<div>` tag ends at the next blank line.  Markdown after the blank line is processed as usual, while the tags around it are escaped:

```````````````````````````````` example --escape
<div>

*a*

</div>
.
&lt;div&gt;
<p><em>a</em></p>
&lt;/div&gt;
````````````````````````````````

Text that isn't raw HTML is escaped with or without the option.  That includes a `<` that doesn't begin a tag, an [autolink], and a [code span]:

```````````````````````````````` example --escape
a < b, <https://example.com> and `<i>`
.
<p>a &lt; b, <a href="https://example.com">https://example.com</a> and <code>&lt;i&gt;</code></p>
````````````````````````````````

An [image description] is written as plain text in the `alt` attribute, and raw HTML in one is escaped there with or without the option:

```````````````````````````````` example --escape
![a <b>c</b>](/url)
.
<p><img src="/url" alt="a &lt;b&gt;c&lt;/b&gt;" /></p>
````````````````````````````````

CommonMark and XML output don't change.  The AST doesn't change either: raw HTML is still a `NodeValue::HtmlBlock` or `NodeValue::HtmlInline`.  A `NodeValue::Raw` node is written as-is, with or without the option.

## Interactions

With [`--unsafe`](unsafe.html) as well, raw HTML is still escaped.  `--unsafe`'s other effects remain.  Without `--unsafe`, a link or image with a dangerous URL, like a `javascript:` URL, is written with an empty `href` or `src`:

```````````````````````````````` example --escape
<b>a</b> [b](javascript:alert(1))
.
<p>&lt;b&gt;a&lt;/b&gt; <a href="">b</a></p>
````````````````````````````````

With `--unsafe`, the URL is written:

```````````````````````````````` example --escape --unsafe
<b>a</b> [b](javascript:alert(1))
.
<p>&lt;b&gt;a&lt;/b&gt; <a href="javascript:alert(1)">b</a></p>
````````````````````````````````

Likewise, [`--attributes`](attributes.html) writes parsed attributes when `--unsafe` is given, whether or not `--escape` is.

With [`--compact`](compact.html), the newline between an HTML block and a paragraph next to it in a tight list item remains, so their text doesn't run together ([example 12 on that page](compact.html#example-12)).

With [Phoenix HEEx](../extensions/phoenix-heex.html), HEEx blocks and inline HEEx aren't raw HTML, and are written as-is with or without the option.  Raw HTML next to them is escaped:

```````````````````````````````` example -e phoenix-heex --escape
<.button>Save</.button>

a <.icon name="x" /> <b>b</b>
.
<.button>Save</.button>
<p>a <.icon name="x" /> &lt;b&gt;b&lt;/b&gt;</p>
````````````````````````````````

An HTML block is escaped as a whole, including any HEEx in it:

```````````````````````````````` example -e phoenix-heex --escape
<div>
<.icon name="x" />
</div>
.
&lt;div&gt;
&lt;.icon name=&quot;x&quot; /&gt;
&lt;/div&gt;
````````````````````````````````

[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[HTML block]: https://spec.commonmark.org/0.31.2/#html-block
[image description]: https://spec.commonmark.org/0.31.2/#image-description
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
