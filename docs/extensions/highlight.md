---
title: Highlight
---

Highlight marks text as important, like a highlighter pen on paper.  To highlight text, wrap it in two equals signs (`==`).

The syntax comes from note-taking apps like [Obsidian](https://obsidian.md/) and [Bear](https://bear.app/).  This document describes Comrak's highlight, and [Differences from markdown-it-mark](#differences-from-markdown-it-mark) lists where it differs from markdown-it's highlight plugin.

To enable highlight, pass `-e highlight` on the command line, or set `extension.highlight` in the options struct.

Here's a typical highlight:

```````````````````````````````` example -e highlight
Doors open at ==7 pm sharp==.
.
<p>Doors open at <mark>7 pm sharp</mark>.</p>
````````````````````````````````

## Syntax

Highlight works like CommonMark's [emphasis], with equals signs in place of asterisks.

An [equals run](@) is a sequence of exactly two equals signs that isn't preceded or followed by another equals sign.  An equals run [can open](@) highlight if it's a [left-flanking delimiter run], and [can close](@) highlight if it's a [right-flanking delimiter run].

Highlight begins with an [equals run] that [can open] it, and ends with a later equals run that [can close] it.  Comrak pairs equals runs with CommonMark's [process emphasis] procedure, the same procedure that pairs emphasis delimiters.

### Equals runs

One equals sign, or three or more, are literal text:

```````````````````````````````` example -e highlight
=a= and ===b=== and ====c====
.
<p>=a= and ===b=== and ====c====</p>
````````````````````````````````

An equals run doesn't form a pair with a longer sequence of equals signs, since that sequence isn't an equals run:

```````````````````````````````` example -e highlight
==a===

===b==
.
<p>==a===</p>
<p>===b==</p>
````````````````````````````````

Highlight may contain equals signs that don't form an equals run:

```````````````````````````````` example -e highlight
==a = b === c==
.
<p><mark>a = b === c</mark></p>
````````````````````````````````

### Flanking

An equals run followed by whitespace can't open highlight, and one preceded by whitespace can't close it:

```````````````````````````````` example -e highlight
== a==

==a ==
.
<p>== a==</p>
<p>==a ==</p>
````````````````````````````````

An equals run with whitespace on both sides can do neither, so equations are literal text:

```````````````````````````````` example -e highlight
a == b and b == c
.
<p>a == b and b == c</p>
````````````````````````````````

Unlike `_` emphasis, highlight may begin and end inside a word:

```````````````````````````````` example -e highlight
a==b==c
.
<p>a<mark>b</mark>c</p>
````````````````````````````````

Punctuation affects flanking as it does for emphasis.  Highlight may have punctuation just inside its equals runs.  But an equals run after a letter and before punctuation can't open highlight, and one after punctuation and before a letter can't close it:

```````````````````````````````` example -e highlight
==(a)==

a==(b)==c
.
<p><mark>(a)</mark></p>
<p>a==(b)==c</p>
````````````````````````````````

### Nesting

Highlight may contain highlight:

```````````````````````````````` example -e highlight
==a ==b== c==
.
<p><mark>a <mark>b</mark> c</mark></p>
````````````````````````````````

Highlight and emphasis may contain each other:

```````````````````````````````` example -e highlight
==*a*== and *==b==*
.
<p><mark><em>a</em></mark> and <em><mark>b</mark></em></p>
````````````````````````````````

When highlight and emphasis overlap, the first to close wins, and the other's delimiters are literal:

```````````````````````````````` example -e highlight
==a *b== c*

*a ==b* c==
.
<p><mark>a *b</mark> c*</p>
<p><em>a ==b</em> c==</p>
````````````````````````````````

### Other delimiter runs

With highlight enabled, Comrak skips over equals signs next to a delimiter run when it checks the run's flanking.  It checks the characters past the equals signs instead.  This lets asterisks open and close emphasis around highlight inside a word, where they would otherwise be next to punctuation:

```````````````````````````````` example -e highlight
a*==b==*c
.
<p>a<em><mark>b</mark></em>c</p>
````````````````````````````````

Skipping equals signs also changes emphasis next to equals signs that aren't highlight.  Without highlight, these are emphasis:

```````````````````````````````` example
*= a*

*a =* b
.
<p><em>= a</em></p>
<p><em>a =</em> b</p>
````````````````````````````````

With highlight, they're literal text.  Past the equals sign, the first asterisk is followed by whitespace, so it can't open emphasis, and the last asterisk is preceded by whitespace, so it can't close emphasis:

```````````````````````````````` example -e highlight
*= a*

*a =* b
.
<p>*= a*</p>
<p>*a =* b</p>
````````````````````````````````

Comrak skips tildes in the same way with [strikethrough](strikethrough.html) or [subscript](superscript-subscript.html), and plus signs with [insert](insert.html).

### Precedence

Block structure comes first.  A line of equals signs after a paragraph is a [setext heading underline], even if it's only two equals signs:

```````````````````````````````` example -e highlight
a
==

b
==c==
.
<h1>a</h1>
<p>b
<mark>c</mark></p>
````````````````````````````````

[Code spans][code span] and [links] take precedence over highlight, so equals runs form pairs only within or around them:

```````````````````````````````` example -e highlight
==a `b==` c==
.
<p><mark>a <code>b==</code> c</mark></p>
````````````````````````````````

```````````````````````````````` example -e highlight
==[a==](/u)

[==a==](/u)
.
<p>==<a href="/u">a==</a></p>
<p><a href="/u"><mark>a</mark></a></p>
````````````````````````````````

Highlight may span lines, but not [paragraphs][paragraph]:

```````````````````````````````` example -e highlight
==a
b==
.
<p><mark>a
b</mark></p>
````````````````````````````````

```````````````````````````````` example -e highlight
This ==has a

new paragraph==.
.
<p>This ==has a</p>
<p>new paragraph==.</p>
````````````````````````````````

A [backslash escape] or an [entity reference] is literal text, not part of an equals run:

```````````````````````````````` example -e highlight
\==a==

&#61;&#61;a&#61;&#61;
.
<p>==a==</p>
<p>==a==</p>
````````````````````````````````

## Output

HTML output renders highlight as a `<mark>` element.

CommonMark output writes highlight with two equals signs on each side.  It escapes other equals signs (`\=`), to prevent reading them back as equals runs:

```````````````````````````````` example -e highlight
==a== and x == y
.
<p><mark>a</mark> and x == y</p>
````````````````````````````````

In XML output, highlight is a `highlight` element.

In the AST, highlight is a [`NodeValue::Highlight`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.Highlight), with its content as children.

Highlight's [source position](../options/sourcepos.html#source-position) covers its equals runs:

```````````````````````````````` example -e highlight --sourcepos
x ==a== y
.
<p data-sourcepos="1:1-1:9">x <mark data-sourcepos="1:3-1:7">a</mark> y</p>
````````````````````````````````

## Interactions

Highlight, [strikethrough](strikethrough.html) and [insert](insert.html) may contain each other:

```````````````````````````````` example -e highlight -e strikethrough -e insert
==~~a~~== and ~~==b==~~ and ==++c++== and ++==d==++
.
<p><mark><del>a</del></mark> and <del><mark>b</mark></del> and <mark><ins>c</ins></mark> and <ins><mark>d</mark></ins></p>
````````````````````````````````

With [CJK-friendly emphasis](cjk-friendly-emphasis.html), the flanking rules change for equals runs next to CJK characters, as they do for emphasis.  Without it, these aren't highlight:

```````````````````````````````` example -e highlight
a==a()==あ

「==a」==a
.
<p>a==a()==あ</p>
<p>「==a」==a</p>
````````````````````````````````

With it, they are:

```````````````````````````````` example -e highlight -e cjk-friendly-emphasis
a==a()==あ

「==a」==a
.
<p>a<mark>a()</mark>あ</p>
<p>「<mark>a」</mark>a</p>
````````````````````````````````

With [autolinks](autolink.html), a [www autolink](autolink.html#www-autolink) doesn't form straight after an equals sign.  A [URL autolink](autolink.html#url-autolink) may end in equals signs: a closing equals run straight after a URL belongs to the URL.  To highlight a URL, write it as a [CommonMark autolink] instead:

```````````````````````````````` example -e highlight -e autolink
==www.example.com==

==https://example.com==

==<https://example.com>==
.
<p><mark>www.example.com</mark></p>
<p>==<a href="https://example.com==">https://example.com==</a></p>
<p><mark><a href="https://example.com">https://example.com</a></mark></p>
````````````````````````````````

## Differences from markdown-it-mark

[markdown-it-mark](https://github.com/markdown-it/markdown-it-mark) is a highlight plugin for [markdown-it](https://github.com/markdown-it/markdown-it), a CommonMark implementation in JavaScript.  This section compares Comrak with markdown-it 14.1.0 and markdown-it-mark 4.0.0, using markdown-it's `commonmark` preset.  Since markdown-it's other extensions differ from Comrak's, the examples under [Interactions](#interactions) aren't comparable, and nor is [example 22](#example-22), which shows source positions.  On every other example above, the two implementations have the same HTML output, except in the following cases:

* markdown-it-mark splits a sequence of three or more equals signs into pairs of equals signs, with any equals sign left over as literal text.  So `===b===` is highlight with an equals sign on each side, `====c====` is highlight inside highlight, `==a===` is highlight followed by an equals sign, and `===b==` is an equals sign followed by highlight ([example 2](#example-2) and [example 3](#example-3)).
* markdown-it-mark doesn't skip equals signs when it checks the flanking of other delimiter runs.  `a*==b==*c` isn't emphasis, and `*= a*` and `*a =* b` are emphasis ([example 12](#example-12) and [example 14](#example-14)).

## Regressions

The following examples guard against regressions.

From the pull request that added highlight ([#672](https://github.com/kivikakk/comrak/pull/672)):

```````````````````````````````` example -e highlight
This is ==important!==.

This is ==very important== OK?

==It is a 
 shrubbery==

Vendo ==Opel Corsa **em bom estado**==

Ceci n'est pas =important=
.
<p>This is <mark>important!</mark>.</p>
<p>This is <mark>very important</mark> OK?</p>
<p><mark>It is a
shrubbery</mark></p>
<p>Vendo <mark>Opel Corsa <strong>em bom estado</strong></mark></p>
<p>Ceci n'est pas =important=</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[CommonMark autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[emphasis]: https://spec.commonmark.org/0.31.2/#emphasis-and-strong-emphasis
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[left-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#left-flanking-delimiter-run
[links]: https://spec.commonmark.org/0.31.2/#links
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[process emphasis]: https://spec.commonmark.org/0.31.2/#process-emphasis
[right-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#right-flanking-delimiter-run
[setext heading underline]: https://spec.commonmark.org/0.31.2/#setext-heading-underline
