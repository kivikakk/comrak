---
title: Insert
---

Insert marks text as added to a document, like HTML's `<ins>` element.  To mark text as inserted, wrap it in two plus signs (`++`).

[markdown-it](https://github.com/markdown-it/markdown-it) provides the same syntax through a plugin.  This document describes Comrak's insert, and [Differences from markdown-it-ins](#differences-from-markdown-it-ins) lists where it differs from markdown-it's insert plugin.

To enable insert, pass `-e insert` on the command line, or set `extension.insert` in the options struct.

Here's a typical insert:

```````````````````````````````` example -e insert
The meeting starts at 10 am ++in room 4++.
.
<p>The meeting starts at 10 am <ins>in room 4</ins>.</p>
````````````````````````````````

## Syntax

Insert works like CommonMark's [emphasis], with plus signs in place of asterisks.

A [plus run](@) is a sequence of exactly two plus signs that isn't preceded or followed by another plus sign.  A plus run [can open](@) insert if it's a [left-flanking delimiter run], and [can close](@) insert if it's a [right-flanking delimiter run].

Insert begins with a [plus run] that [can open] it, and ends with a later plus run that [can close] it.  Comrak pairs plus runs with CommonMark's [process emphasis] procedure, the same procedure that pairs emphasis delimiters.

### Plus runs

One plus sign, or three or more, are literal text:

```````````````````````````````` example -e insert
+a+ and +++b+++ and ++++c++++
.
<p>+a+ and +++b+++ and ++++c++++</p>
````````````````````````````````

A plus run doesn't form a pair with a longer sequence of plus signs, since that sequence isn't a plus run:

```````````````````````````````` example -e insert
++a+++

+++b++
.
<p>++a+++</p>
<p>+++b++</p>
````````````````````````````````

Insert may contain plus signs that don't form a plus run:

```````````````````````````````` example -e insert
++a + b +++ c++
.
<p><ins>a + b +++ c</ins></p>
````````````````````````````````

### Flanking

A plus run followed by whitespace can't open insert, and one preceded by whitespace can't close it:

```````````````````````````````` example -e insert
++ a++

++a ++
.
<p>++ a++</p>
<p>++a ++</p>
````````````````````````````````

A plus run with whitespace on both sides can do neither:

```````````````````````````````` example -e insert
x ++ y and y ++ z
.
<p>x ++ y and y ++ z</p>
````````````````````````````````

Unlike `_` emphasis, insert may begin and end inside a word:

```````````````````````````````` example -e insert
a++b++c
.
<p>a<ins>b</ins>c</p>
````````````````````````````````

Punctuation affects flanking as it does for emphasis.  Insert may have punctuation just inside its plus runs.  But a plus run after a letter and before punctuation can't open insert, and one after punctuation and before a letter can't close it:

```````````````````````````````` example -e insert
++(a)++

a++(b)++c
.
<p><ins>(a)</ins></p>
<p>a++(b)++c</p>
````````````````````````````````

A word that ends in two plus signs, like `C++`, can close insert, since its plus run is right-flanking.  Inside insert, use [backslash escapes][backslash escape] to keep the plus signs literal:

```````````````````````````````` example -e insert
++C++ is good++

++C\+\+ is good++
.
<p><ins>C</ins> is good++</p>
<p><ins>C++ is good</ins></p>
````````````````````````````````

### Nesting

Insert may contain insert:

```````````````````````````````` example -e insert
++a ++b++ c++
.
<p><ins>a <ins>b</ins> c</ins></p>
````````````````````````````````

Insert and emphasis may contain each other:

```````````````````````````````` example -e insert
++*a*++ and *++b++*
.
<p><ins><em>a</em></ins> and <em><ins>b</ins></em></p>
````````````````````````````````

When insert and emphasis overlap, the first to close wins, and the other's delimiters are literal:

```````````````````````````````` example -e insert
++a *b++ c*

*a ++b* c++
.
<p><ins>a *b</ins> c*</p>
<p><em>a ++b</em> c++</p>
````````````````````````````````

### Other delimiter runs

With insert enabled, Comrak skips over plus signs next to a delimiter run when it checks the run's flanking.  It checks the characters past the plus signs instead.  This lets asterisks open and close emphasis around insert inside a word, where they would otherwise be next to punctuation:

```````````````````````````````` example -e insert
a*++b++*c
.
<p>a<em><ins>b</ins></em>c</p>
````````````````````````````````

Skipping plus signs also changes emphasis next to plus signs that aren't insert.  Without insert, these are emphasis:

```````````````````````````````` example
*+ a*

*a +* b
.
<p><em>+ a</em></p>
<p><em>a +</em> b</p>
````````````````````````````````

With insert, they're literal text.  Past the plus sign, the first asterisk is followed by whitespace, so it can't open emphasis, and the last asterisk is preceded by whitespace, so it can't close emphasis:

```````````````````````````````` example -e insert
*+ a*

*a +* b
.
<p>*+ a*</p>
<p>*a +* b</p>
````````````````````````````````

Comrak skips tildes in the same way with [strikethrough](strikethrough.html) or [subscript](superscript-subscript.html), and equals signs with [highlight](highlight.html#other-delimiter-runs).

### Precedence

Block structure comes first.  A plus sign followed by a space at the start of a line begins a [list item], which interrupts a paragraph:

```````````````````````````````` example -e insert
++a
+ b++
.
<p>++a</p>
<ul>
<li>b++</li>
</ul>
````````````````````````````````

[Code spans][code span] and [links] take precedence over insert, so plus runs form pairs only within or around them:

```````````````````````````````` example -e insert
++a `b++` c++
.
<p><ins>a <code>b++</code> c</ins></p>
````````````````````````````````

```````````````````````````````` example -e insert
++[a++](/u)

[++a++](/u)
.
<p>++<a href="/u">a++</a></p>
<p><a href="/u"><ins>a</ins></a></p>
````````````````````````````````

Insert may span lines, but not [paragraphs][paragraph]:

```````````````````````````````` example -e insert
++a
b++
.
<p><ins>a
b</ins></p>
````````````````````````````````

```````````````````````````````` example -e insert
This ++has a

new paragraph++.
.
<p>This ++has a</p>
<p>new paragraph++.</p>
````````````````````````````````

A [backslash escape] or an [entity reference] is literal text, not part of a plus run:

```````````````````````````````` example -e insert
\++a++

&#43;&#43;a&#43;&#43;
.
<p>++a++</p>
<p>++a++</p>
````````````````````````````````

## Output

HTML output renders insert as an `<ins>` element.

CommonMark output writes insert with two plus signs on each side.  It escapes other plus signs (`\+`), to prevent reading them back as plus runs:

```````````````````````````````` example -e insert
++a++ and C++ and 1+1
.
<p><ins>a</ins> and C++ and 1+1</p>
````````````````````````````````

In XML output, insert is an `insert` element.

In the AST, insert is a [`NodeValue::Insert`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.Insert), with its content as children.

Insert's [source position](../options/sourcepos.html#source-position) covers its plus runs:

```````````````````````````````` example -e insert --sourcepos
x ++a++ y
.
<p data-sourcepos="1:1-1:9">x <ins data-sourcepos="1:3-1:7">a</ins> y</p>
````````````````````````````````

## Interactions

Insert, [strikethrough](strikethrough.html) and [highlight](highlight.html) may contain each other:

```````````````````````````````` example -e insert -e strikethrough -e highlight
++~~a~~++ and ~~++b++~~ and ++==c==++ and ==++d++==
.
<p><ins><del>a</del></ins> and <del><ins>b</ins></del> and <ins><mark>c</mark></ins> and <mark><ins>d</ins></mark></p>
````````````````````````````````

With [CJK-friendly emphasis](cjk-friendly-emphasis.html), the flanking rules change for plus runs next to CJK characters, as they do for emphasis.  Without it, these aren't insert:

```````````````````````````````` example -e insert
a++a()++あ

「++a」++a
.
<p>a++a()++あ</p>
<p>「++a」++a</p>
````````````````````````````````

With it, they are:

```````````````````````````````` example -e insert -e cjk-friendly-emphasis
a++a()++あ

「++a」++a
.
<p>a<ins>a()</ins>あ</p>
<p>「<ins>a」</ins>a</p>
````````````````````````````````

With [autolinks](autolink.html), a [www autolink](autolink.html#www-autolink) doesn't form straight after a plus sign.  A [URL autolink](autolink.html#url-autolink) may end in plus signs: a closing plus run straight after a URL belongs to the URL.  To mark a URL as inserted, write it as a [CommonMark autolink] instead.  An [email autolink](autolink.html#email-autolink) may be inserted, even with a plus sign in its username:

```````````````````````````````` example -e insert -e autolink
++www.example.com++

++https://example.com++

++<https://example.com>++

++user+tag@example.com++
.
<p><ins>www.example.com</ins></p>
<p>++<a href="https://example.com++">https://example.com++</a></p>
<p><ins><a href="https://example.com">https://example.com</a></ins></p>
<p><ins><a href="mailto:user+tag@example.com">user+tag@example.com</a></ins></p>
````````````````````````````````

## Differences from markdown-it-ins

[markdown-it-ins](https://github.com/markdown-it/markdown-it-ins) is an insert plugin for [markdown-it](https://github.com/markdown-it/markdown-it), a CommonMark implementation in JavaScript.  This section compares Comrak with markdown-it 14.1.0 and markdown-it-ins 4.0.0, using markdown-it's `commonmark` preset.  Since markdown-it's other extensions differ from Comrak's, the examples under [Interactions](#interactions) aren't comparable, and nor is [example 23](#example-23), which shows source positions.  On every other example above, the two implementations have the same HTML output, except in the following cases:

* markdown-it-ins splits a sequence of three or more plus signs into pairs of plus signs, with any plus sign left over as literal text.  So `+++b+++` is insert with a plus sign on each side, `++++c++++` is insert inside insert, `++a+++` is insert followed by a plus sign, and `+++b++` is a plus sign followed by insert ([example 2](#example-2) and [example 3](#example-3)).
* markdown-it-ins doesn't skip plus signs when it checks the flanking of other delimiter runs.  `a*++b++*c` isn't emphasis, and `*+ a*` and `*a +* b` are emphasis ([example 13](#example-13) and [example 15](#example-15)).

## Regressions

The following examples guard against regressions.

From the pull request that added insert ([#754](https://github.com/kivikakk/comrak/pull/754)):

```````````````````````````````` example -e insert
This is ++important!++.

This is ++very important++ OK?

++It is a 
 shrubbery++

Vendo ++Opel Corsa **em bom estado**++

Ceci n'est pas +important+
.
<p>This is <ins>important!</ins>.</p>
<p>This is <ins>very important</ins> OK?</p>
<p><ins>It is a
shrubbery</ins></p>
<p>Vendo <ins>Opel Corsa <strong>em bom estado</strong></ins></p>
<p>Ceci n'est pas +important+</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[CommonMark autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[emphasis]: https://spec.commonmark.org/0.31.2/#emphasis-and-strong-emphasis
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[left-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#left-flanking-delimiter-run
[links]: https://spec.commonmark.org/0.31.2/#links
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[process emphasis]: https://spec.commonmark.org/0.31.2/#process-emphasis
[right-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#right-flanking-delimiter-run
