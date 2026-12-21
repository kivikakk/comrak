---
title: Underline
---

Underline draws a line under text.  To underline text, wrap it in two underscores (`__`).

The syntax comes from Discord's Markdown dialect, which reads `__text__` as underline instead of strong emphasis.  Comrak added the extension in 0.25.0 ([#421](https://github.com/kivikakk/comrak/pull/421)), one of several ported from Philomena's fork of Comrak ([#420](https://github.com/kivikakk/comrak/issues/420)).

To enable underline, pass `-e underline` on the command line, or set `extension.underline` in the options struct.

Here's a typical underline:

```````````````````````````````` example -e underline
Please read the __terms and conditions__ before signing.
.
<p>Please read the <u>terms and conditions</u> before signing.</p>
````````````````````````````````

## Syntax

Underline is CommonMark's [strong emphasis], written with underscores.  The extension doesn't change how Comrak parses underscores: a [delimiter run] of underscores opens and closes emphasis by CommonMark's rules, and Comrak pairs delimiter runs with CommonMark's [process emphasis] procedure.  Where that procedure makes strong emphasis from two underscores at each end, Comrak makes underline instead.

Asterisks aren't affected, so strong emphasis is still written with two asterisks, and emphasis with one asterisk or one underscore:

```````````````````````````````` example -e underline
_emphasis_, **strong emphasis** and __underline__
.
<p><em>emphasis</em>, <strong>strong emphasis</strong> and <u>underline</u></p>
````````````````````````````````

### Delimiter runs

Three underscores at each end make emphasis around underline, and four make underline inside underline:

```````````````````````````````` example -e underline
___three___ and ____four____
.
<p><em><u>three</u></em> and <u><u>four</u></u></p>
````````````````````````````````

Where the delimiter runs at each end differ in length, the extra underscores are literal text:

```````````````````````````````` example -e underline
___a__

__b___
.
<p>_<u>a</u></p>
<p><u>b</u>_</p>
````````````````````````````````

### Flanking

A delimiter run followed by whitespace can't open underline, and one preceded by whitespace can't close it:

```````````````````````````````` example -e underline
__ a__ and __a __
.
<p>__ a__ and __a __</p>
````````````````````````````````

Unlike strong emphasis with asterisks, underline can't begin or end inside a word, since `_` can't open or close emphasis there:

```````````````````````````````` example -e underline
foo__bar__baz and foo**bar**baz
.
<p>foo__bar__baz and foo<strong>bar</strong>baz</p>
````````````````````````````````

Punctuation affects flanking as it does for emphasis.  Underline may have punctuation just inside its underscores.  But a delimiter run after a letter and before punctuation can't open underline, and one after punctuation and before a letter can't close it:

```````````````````````````````` example -e underline
__(a)__ and a__(b)__c
.
<p><u>(a)</u> and a__(b)__c</p>
````````````````````````````````

### Nesting

Underline and emphasis may contain each other:

```````````````````````````````` example -e underline
__a _b_ c__ and _d __e__ f_
.
<p><u>a <em>b</em> c</u> and <em>d <u>e</u> f</em></p>
````````````````````````````````

Underline and strong emphasis may contain each other too:

```````````````````````````````` example -e underline
__a **b** c__ and **d __e__ f**
.
<p><u>a <strong>b</strong> c</u> and <strong>d <u>e</u> f</strong></p>
````````````````````````````````

Underline may contain underline:

```````````````````````````````` example -e underline
__a __b__ c__
.
<p><u>a <u>b</u> c</u></p>
````````````````````````````````

When underline and emphasis overlap, the first to close wins, and the other's delimiters are literal:

```````````````````````````````` example -e underline
__a *b__ c*
.
<p><u>a *b</u> c*</p>
````````````````````````````````

### Precedence

Block structure comes first.  A line of three or more underscores is a [thematic break]:

```````````````````````````````` example -e underline
___
.
<hr />
````````````````````````````````

[Code spans][code span] and [links] take precedence over underline, so delimiter runs form pairs only within or around them:

```````````````````````````````` example -e underline
__a `b__` c__
.
<p><u>a <code>b__</code> c</u></p>
````````````````````````````````

```````````````````````````````` example -e underline
__[a__](/u)__
.
<p><u><a href="/u">a__</a></u></p>
````````````````````````````````

Underline may span lines, but not [paragraphs][paragraph]:

```````````````````````````````` example -e underline
__a
b__
.
<p><u>a
b</u></p>
````````````````````````````````

```````````````````````````````` example -e underline
__a

b__
.
<p>__a</p>
<p>b__</p>
````````````````````````````````

A [backslash escape] or an [entity reference] is literal text, not part of a delimiter run.  Here, the underscores left over form emphasis:

```````````````````````````````` example -e underline
\__a__ and &#95;_b__
.
<p>_<em>a</em>_ and _<em>b</em>_</p>
````````````````````````````````

## Output

HTML output renders underline as a `<u>` element.

CommonMark output writes underline with two underscores on each side.  It writes strong emphasis with two asterisks, since two underscores would be read back as underline.  Where emphasis comes straight before strong emphasis, CommonMark output writes the emphasis with underscores, so that its asterisks don't merge with the strong emphasis's:

```````````````````````````````` example -e underline
__a__ and **b**, *c***d**
.
<p><u>a</u> and <strong>b</strong>, <em>c</em><strong>d</strong></p>
````````````````````````````````

In XML output, underline is an `underline` element.

In the AST, underline is a [`NodeValue::Underline`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.Underline), with its content as children.

Underline's [source position](../options/sourcepos.html#source-position) covers its underscores.  Here, the emphasis covers the outer underscore at each end, and the underline covers the inner two:

```````````````````````````````` example -e underline --sourcepos
a ___b___ c
.
<p data-sourcepos="1:1-1:11">a <em data-sourcepos="1:3-1:9"><u data-sourcepos="1:4-1:8">b</u></em> c</p>
````````````````````````````````

## Interactions

Underline and the other inline extensions may contain each other.  Here, with [strikethrough](strikethrough.html), [highlight](highlight.html) and [insert](insert.html):

```````````````````````````````` example -e underline -e strikethrough -e highlight -e insert
~~__a__~~, ==__b__== and __++c++__
.
<p><del><u>a</u></del>, <mark><u>b</u></mark> and <u><ins>c</ins></u></p>
````````````````````````````````

With [CJK-friendly emphasis](cjk-friendly-emphasis.html), the flanking rules change for delimiter runs next to CJK characters, but `_` still can't open or close emphasis inside a word.  Between two CJK characters, underscores are inside a word, so they don't form underline:

```````````````````````````````` example -e underline -e cjk-friendly-emphasis
日本__語__です
.
<p>日本__語__です</p>
````````````````````````````````

Next to CJK punctuation, underscores form underline, as they do without the extension:

```````````````````````````````` example -e underline -e cjk-friendly-emphasis
日本、__語__、です
.
<p>日本、<u>語</u>、です</p>
````````````````````````````````

With [autolinks](autolink.html), the underscores around an autolink aren't part of it:

```````````````````````````````` example -e underline -e autolink
__www.example.com__ and __https://example.com__
.
<p><u><a href="http://www.example.com">www.example.com</a></u> and <u><a href="https://example.com">https://example.com</a></u></p>
````````````````````````````````

## Regressions

The following examples guard against regressions.

From the pull request that added underline ([#421](https://github.com/kivikakk/comrak/pull/421)):

```````````````````````````````` example -e underline
__underlined text__
.
<p><u>underlined text</u></p>
````````````````````````````````

```````````````````````````````` example -e underline
___this___
.
<p><em><u>this</u></em></p>
````````````````````````````````

CommonMark output of emphasis next to underline reads back the same ([#977](https://github.com/kivikakk/comrak/pull/977)):

```````````````````````````````` example -e underline
*a*__b__

__a__*b*

*__a__ b*

_O_**@***
.
<p><em>a</em><u>b</u></p>
<p><u>a</u><em>b</em></p>
<p><em><u>a</u> b</em></p>
<p><em>O</em><strong>@</strong>*</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[delimiter run]: https://spec.commonmark.org/0.31.2/#delimiter-run
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[links]: https://spec.commonmark.org/0.31.2/#links
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[process emphasis]: https://spec.commonmark.org/0.31.2/#process-emphasis
[strong emphasis]: https://spec.commonmark.org/0.31.2/#emphasis-and-strong-emphasis
[thematic break]: https://spec.commonmark.org/0.31.2/#thematic-breaks
