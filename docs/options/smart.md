---
title: Smart punctuation
---

`--smart` (`parse.smart`) converts straight quotation marks, runs of hyphens and full stops, and doubled angle brackets into typographic punctuation: curly quotation marks, en and em dashes, ellipses and guillemets.

By default, punctuation is written as it appears in the input:

```````````````````````````````` example
"Hello," she said -- 'it's 1999... or so.'
.
<p>&quot;Hello,&quot; she said -- 'it's 1999... or so.'</p>
````````````````````````````````

With the option, it's converted:

```````````````````````````````` example --smart
"Hello," she said -- 'it's 1999... or so.'
.
<p>“Hello,” she said – ‘it’s 1999… or so.’</p>
````````````````````````````````

[cmark-gfm](https://github.com/github/cmark-gfm) has the same option, without guillemets.  Comrak added `--smart` in 0.2.9 ([#57](https://github.com/kivikakk/comrak/pull/57)), and guillemets in 0.51.0 ([#754](https://github.com/kivikakk/comrak/pull/754)).

## Quotation marks

Comrak decides whether a straight quotation mark (`"` or `'`) opens or closes a quotation by the characters around it, as it does for an [emphasis delimiter run][delimiter run].  A quotation mark can open a quotation if it's [left-flanking], and either isn't [right-flanking] or comes directly after `(` or `[`.  It can't open one directly after `)` or `]`.  It can close a quotation if it's right-flanking.

Comrak then pairs each quotation mark that can close with the nearest unpaired one of the same kind before it that can open.  A pair of `"` is written as `“` and `”`, and a pair of `'` as `‘` and `’`.  Quotations of the two kinds can nest:

```````````````````````````````` example --smart
"She said 'hi' to me."
.
<p>“She said ‘hi’ to me.”</p>
````````````````````````````````

A quotation mark that isn't paired is converted too.  An unpaired `'` is written as `’`, which is also the apostrophe:

```````````````````````````````` example --smart
It's the dogs' bowl, from the '90s.
.
<p>It’s the dogs’ bowl, from the ’90s.</p>
````````````````````````````````

An unpaired `"` is written as `”` if it can close a quotation, and as `“` otherwise:

```````````````````````````````` example --smart
5'10" tall, "unfinished
.
<p>5’10” tall, “unfinished</p>
````````````````````````````````

Quotation marks are paired within a paragraph, and across emphasis and links:

```````````````````````````````` example --smart
"*a*" *"b"* "[c](/u)"
.
<p>“<em>a</em>” <em>“b”</em> “<a href="/u">c</a>”</p>
````````````````````````````````

Quotation marks inside link text are paired within it, like emphasis:

```````````````````````````````` example --smart
["a](/u)"
.
<p><a href="/u">“a</a>”</p>
````````````````````````````````

A quotation doesn't continue into the next paragraph:

```````````````````````````````` example --smart
"a

b"
.
<p>“a</p>
<p>b”</p>
````````````````````````````````

## Dashes

A run of two or more hyphens is written as en dashes (`–`) and em dashes (`—`).  Two hyphens are an en dash, and three are an em dash.  A longer run is split into as few dashes as possible, all of one kind where the run's length allows:

* if the number of hyphens is a multiple of three, the run is written as em dashes;
* otherwise, if it's a multiple of two, the run is written as en dashes; and,
* otherwise, the run is written as em dashes followed by one or two en dashes.

```````````````````````````````` example --smart
a-b a--b a---b a----b a-----b a------b a-------b
.
<p>a-b a–b a—b a––b a—–b a——b a—––b</p>
````````````````````````````````

A single hyphen isn't converted.

## Ellipses

Three full stops are written as an ellipsis (`…`).  A longer run of full stops is converted three at a time, from the left, and any remaining full stops are left as-is:

```````````````````````````````` example --smart
a. a.. a... a.... a..... a......
.
<p>a. a.. a… a…. a….. a……</p>
````````````````````````````````

## Guillemets

`<<` is written as `«`, and `>>` as `»`.  Unlike quotation marks, they aren't paired:

```````````````````````````````` example --smart
<<Bonjour>>, << a >> b>> <<<
.
<p>«Bonjour», « a » b» «&lt;</p>
````````````````````````````````

Comrak recognises `<<` before an [autolink] or [raw HTML].  `<<` at the start of either is converted, and the autolink or HTML isn't recognised:

```````````````````````````````` example --smart --unsafe
<<https://example.com>> <<b>x</b>>
.
<p>«https://example.com» «b&gt;x</b>&gt;</p>
````````````````````````````````

Escaping the first `<` with a backslash lets the autolink or HTML be recognised, as in the next section.

## Literal punctuation

The option only converts punctuation in text.  A character written with a [backslash escape] or an [entity reference] is literal, and isn't converted:

```````````````````````````````` example --smart
\"a\" &#39;b&#39; a\-\-b a&#46;.. \<<https://example.com>
.
<p>&quot;a&quot; 'b' a--b a... &lt;<a href="https://example.com">https://example.com</a></p>
````````````````````````````````

Punctuation isn't converted in [code spans][code span], [code blocks][indented code block], [autolinks][autolink], [raw HTML], or [link destinations][link destination] and [link titles][link title]:

```````````````````````````````` example --smart --unsafe
`"a" -- b...` <https://example.com/--a...> <span title="a -- b">c</span> [d](/--e "f -- g")

    "a" -- b...
.
<p><code>&quot;a&quot; -- b...</code> <a href="https://example.com/--a...">https://example.com/--a...</a> <span title="a -- b">c</span> <a href="/--e" title="f -- g">d</a></p>
<pre class="syntax-highlighting"><code><span class="text plain">&quot;a&quot; -- b...
</span></code></pre>
````````````````````````````````

An [image description] is converted, and written in the `alt` attribute:

```````````````````````````````` example --smart
!["a" -- b](/u)
.
<p><img src="/u" alt="“a” – b" /></p>
````````````````````````````````

## Output

HTML, CommonMark and XML output all write the converted characters.  In the AST, they're part of `NodeValue::Text` nodes.

CommonMark output escapes the straight quotation marks, hyphens and full stops that weren't converted, so the output means the same when it's read with the option:

```````````````````````````````` example --smart -t commonmark
"a" \"b\" c\-\-d e\.\.\.
.
“a” \"b\" c\-\-d e\.\.\.
````````````````````````````````

The straight punctuation in the input can't be recovered from CommonMark output.

## Interactions

With [`--header-id-prefix`](header-id-prefix.html), Comrak makes a heading's slug from its converted text ([example 19 on that page](header-id-prefix.html#example-19)).

With [`--escaped-char-spans`](escaped-char-spans.html), an escaped quotation mark, hyphen or full stop isn't converted, and is wrapped in a `<span>` ([example 14 on that page](escaped-char-spans.html#example-14)).

With [CJK-friendly emphasis](../extensions/cjk-friendly-emphasis.html), Comrak uses the amended flanking rules for quotation marks too ([examples 15 and 16 on that page](../extensions/cjk-friendly-emphasis.html#example-15)).

With [task lists](../extensions/tasklist.html), a converted character isn't literal, and can't be a [task list item symbol](../extensions/tasklist.html#task-list-item-symbol) ([example 51 on that page](../extensions/tasklist.html#example-51)).

With [maths](../extensions/math.html), punctuation in maths isn't converted ([example 69 on that page](../extensions/math.html#example-69)).

With [autolinks](../extensions/autolink.html), a URL isn't converted.  Comrak converts hyphens and full stops before it recognises an email address, though.  A run of them can end the address's local part early:

```````````````````````````````` example --smart -e autolink
https://example.com/a--b...c a--b@example.com a...b@example.com
.
<p><a href="https://example.com/a--b...c">https://example.com/a--b...c</a> a–<a href="mailto:b@example.com">b@example.com</a> a…<a href="mailto:b@example.com">b@example.com</a></p>
````````````````````````````````

## Differences from cmark-gfm

[cmark-gfm](https://github.com/github/cmark-gfm), the reference implementation of GitHub Flavored Markdown, has the same option.  On every example above, the two implementations have the same HTML output, except for the guillemets ([examples 11](#example-11) and [12](#example-12)).  cmark-gfm doesn't convert `<<` or `>>`, so `<<Bonjour>>` is `&lt;`, followed by the raw HTML tag `<Bonjour>` and `&gt;`.

cmark-gfm's CommonMark output doesn't escape straight punctuation that wasn't converted ([example 16](#example-16)).  Read with the option, the output's straight punctuation is converted.

[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-spans
[delimiter run]: https://spec.commonmark.org/0.31.2/#delimiter-run
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[image description]: https://spec.commonmark.org/0.31.2/#image-description
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[left-flanking]: https://spec.commonmark.org/0.31.2/#left-flanking-delimiter-run
[link destination]: https://spec.commonmark.org/0.31.2/#link-destination
[link title]: https://spec.commonmark.org/0.31.2/#link-title
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
[right-flanking]: https://spec.commonmark.org/0.31.2/#right-flanking-delimiter-run
