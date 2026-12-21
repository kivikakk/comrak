---
title: Spoilers
---

A spoiler is text that's hidden until the reader chooses to reveal it, like a punchline or the answer to a puzzle.  To mark text as a spoiler, wrap it in two pipes (`||`).

The syntax comes from [Discord](https://discord.com/)'s Markdown.  Comrak only marks spoilers up in its output: it's up to the stylesheet or script of the page that shows the output to actually hide it and make it revealable.

To enable spoilers, pass `-e spoiler` on the command line, or set `extension.spoiler` in the options struct.

Here's a typical spoiler:

```````````````````````````````` example -e spoiler
Necesito ||que juegues ANIMAL WELL un poco hoy||, gracias xx
.
<p>Necesito <span class="spoiler">que juegues ANIMAL WELL un poco hoy</span>, gracias xx</p>
````````````````````````````````


## Syntax

Spoilers work like CommonMark's [emphasis], with pipes in place of asterisks, except that whitespace and punctuation don't affect them.

A [pipe run](@) is a sequence of two or more pipes that isn't preceded or followed by another pipe.  Every pipe run can both open and close a spoiler.

A spoiler begins with a [pipe run] and ends with a later pipe run.  Comrak pairs pipe runs with CommonMark's [process emphasis] procedure, the same procedure that pairs emphasis delimiters.  Each spoiler uses two pipes from the pipe run at each end.

### Pipe runs

A single pipe is literal text, and doesn't affect emphasis around it:

```````````````````````````````` example -e spoiler
|a| and b|c *d|e f*
.
<p>|a| and b|c <em>d|e f</em></p>
````````````````````````````````


A pipe run with more than two pipes may have pipes left over after it forms a pair.  Comrak uses the pipes nearest the spoiler's content, so a pipe left over is outside the spoiler:

```````````````````````````````` example -e spoiler
|||a||| ||b||| |||c||
.
<p>|<span class="spoiler">a</span>| <span class="spoiler">b</span>| |<span class="spoiler">c</span></p>
````````````````````````````````


Leftover pipes can form a pair of their own, so four or more pipes at each end are a spoiler inside a spoiler:

```````````````````````````````` example -e spoiler
||||a||||
.
<p><span class="spoiler"><span class="spoiler">a</span></span></p>
````````````````````````````````


A pipe run without a pair is literal text:

```````````````````````````````` example -e spoiler
a || b
.
<p>a || b</p>
````````````````````````````````


### Flanking

Unlike emphasis, a pipe run can open or close a spoiler whatever is next to it.  A spoiler may have whitespace just inside its pipe runs, and may begin or end inside a word or next to punctuation:

```````````````````````````````` example -e spoiler
|| a || (||b||) c||d||e
.
<p><span class="spoiler"> a </span> (<span class="spoiler">b</span>) c<span class="spoiler">d</span>e</p>
````````````````````````````````


Since flanking doesn't matter, Comrak pairs each pipe run with the next.  Two `||` in a paragraph make a spoiler; this can produce surprising results:

```````````````````````````````` example -e spoiler
if a || b then c || d
.
<p>if a <span class="spoiler"> b then c </span> d</p>
````````````````````````````````


To write two pipes as literal text, escape one of them:

```````````````````````````````` example -e spoiler
if a \|| b then c \|| d
.
<p>if a || b then c || d</p>
````````````````````````````````


### Nesting

Because each pipe run forms a pair with the next, a pipe run inside a spoiler closes it.  Here, the second pipe run closes the first spoiler, and the third opens another:

```````````````````````````````` example -e spoiler
||a ||b|| c||
.
<p><span class="spoiler">a </span>b<span class="spoiler"> c</span></p>
````````````````````````````````


To put a spoiler inside a spoiler, use four or more pipes at each end, as in [example 4](#example-4).

Spoilers and emphasis may contain each other:

```````````````````````````````` example -e spoiler
||*a*|| *||b||*
.
<p><span class="spoiler"><em>a</em></span> <em><span class="spoiler">b</span></em></p>
````````````````````````````````


When a spoiler and emphasis overlap, the first to close wins, and the other's delimiters are literal:

```````````````````````````````` example -e spoiler
||a *b|| c*

*a ||b* c||
.
<p><span class="spoiler">a *b</span> c*</p>
<p><em>a ||b</em> c||</p>
````````````````````````````````


Pipes are punctuation, so emphasis delimiters next to a spoiler follow the usual flanking rules for punctuation.  Inside a word, asterisks just outside a spoiler can't open or close emphasis:

```````````````````````````````` example -e spoiler
a*||b||*c
.
<p>a*<span class="spoiler">b</span>*c</p>
````````````````````````````````


Comrak skips tildes with [strikethrough](strikethrough.html), equals signs with [highlight](highlight.html#other-delimiter-runs) and plus signs with [insert](insert.html) when it checks a delimiter run's flanking, but it doesn't skip pipes.

### Precedence

[Code spans][code span] and [links] take precedence over spoilers, so pipe runs form pairs only within or around them:

```````````````````````````````` example -e spoiler
`||a||` and ||`b`|| and ||c `d|| e`
.
<p><code>||a||</code> and <span class="spoiler"><code>b</code></span> and ||c <code>d|| e</code></p>
````````````````````````````````

```````````````````````````````` example -e spoiler
[||a||](/u) and ||[b](/u)|| and ||c [d|| e](/u)
.
<p><a href="/u"><span class="spoiler">a</span></a> and <span class="spoiler"><a href="/u">b</a></span> and ||c <a href="/u">d|| e</a></p>
````````````````````````````````


A spoiler may span lines, but not [paragraphs][paragraph]:

```````````````````````````````` example -e spoiler
||a
b||
.
<p><span class="spoiler">a
b</span></p>
````````````````````````````````

```````````````````````````````` example -e spoiler
||a

b||
.
<p>||a</p>
<p>b||</p>
````````````````````````````````


A [backslash escape] or an [entity reference] is literal text, not part of a pipe run:

```````````````````````````````` example -e spoiler
\||a|| &#124;&#124;b&#124;&#124;
.
<p>||a|| ||b||</p>
````````````````````````````````


## Output

HTML output renders a spoiler as a `<span>` element with `class="spoiler"`.

CommonMark output writes a spoiler with two pipes on each side.  It escapes other pipes (`\|`), to prevent reading them back as pipe runs:

```````````````````````````````` example -e spoiler -t commonmark
||a|| and b | c
.
||a|| and b \| c
````````````````````````````````


In XML output, a spoiler is a `spoiler` element.

In the AST, a spoiler is a [`NodeValue::SpoileredText`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.SpoileredText), with its content as children.

A spoiler's [source position](../options/sourcepos.html#source-position) covers the two pipes at each end:

```````````````````````````````` example -e spoiler --sourcepos
|||a|||
.
<p data-sourcepos="1:1-1:7">|<span data-sourcepos="1:2-1:6" class="spoiler">a</span>|</p>
````````````````````````````````


## Interactions

### Tables

With [tables](table.html), two pipes in a row don't separate cells, so a cell may contain a spoiler:

```````````````````````````````` example -e spoiler -e table
| a | b |
| - | - |
| ||c|| | d |
.
<table>
<thead>
<tr>
<th>a</th>
<th>b</th>
</tr>
</thead>
<tbody>
<tr>
<td><span class="spoiler">c</span></td>
<td>d</td>
</tr>
</tbody>
</table>
````````````````````````````````


A single pipe still separates cells, even inside a spoiler:

```````````````````````````````` example -e spoiler -e table
| a | b |
| - | - |
| ||c | d|| |
.
<table>
<thead>
<tr>
<th>a</th>
<th>b</th>
</tr>
</thead>
<tbody>
<tr>
<td>||c</td>
<td>d||</td>
</tr>
</tbody>
</table>
````````````````````````````````


This also means an empty cell can't be written as `||`.  Put a space between the pipes (`| |`) instead:

```````````````````````````````` example -e spoiler -e table
| a | b | c |
| - | - | - |
| d || e |
| f | | g |
.
<table>
<thead>
<tr>
<th>a</th>
<th>b</th>
<th>c</th>
</tr>
</thead>
<tbody>
<tr>
<td>d || e</td>
<td></td>
<td></td>
</tr>
<tr>
<td>f</td>
<td></td>
<td>g</td>
</tr>
</tbody>
</table>
````````````````````````````````


At the start of a row, `||` begins the first cell's content, and `|||` is a leading pipe followed by `||`:

```````````````````````````````` example -e spoiler -e table
||a|| | b
--- | ---
|||c|| | d |
.
<table>
<thead>
<tr>
<th><span class="spoiler">a</span></th>
<th>b</th>
</tr>
</thead>
<tbody>
<tr>
<td><span class="spoiler">c</span></td>
<td>d</td>
</tr>
</tbody>
</table>
````````````````````````````````


In a cell, a backslash before a pipe makes the pipe part of the cell's content, where it can still be part of a pipe run.  To write literal pipes in a cell, use entity references (`&#124;`) instead:

```````````````````````````````` example -e spoiler -e table
| a | b |
| - | - |
| \|\|c\|\| | &#124;&#124;d&#124;&#124; |
.
<table>
<thead>
<tr>
<th>a</th>
<th>b</th>
</tr>
</thead>
<tbody>
<tr>
<td><span class="spoiler">c</span></td>
<td>||d||</td>
</tr>
</tbody>
</table>
````````````````````````````````


### Other inline extensions

Spoilers, [strikethrough](strikethrough.html), [highlight](highlight.html) and [insert](insert.html) may contain each other:

```````````````````````````````` example -e spoiler -e strikethrough -e highlight -e insert
||~~a~~ ==b== ++c++|| ~~||d||~~
.
<p><span class="spoiler"><del>a</del> <mark>b</mark> <ins>c</ins></span> <del><span class="spoiler">d</span></del></p>
````````````````````````````````


[CJK-friendly emphasis](cjk-friendly-emphasis.html) doesn't change spoilers, since flanking doesn't affect them.

### Autolinks

With [autolinks](autolink.html), a [www autolink](autolink.html#www-autolink) doesn't form straight after a pipe.  A [URL autolink](autolink.html#url-autolink) may end in pipes: a closing pipe run straight after a URL belongs to the URL.  The spoiler then closes at a later pipe run, if there is one:

```````````````````````````````` example -e spoiler -e autolink
||www.example.com|| and ||https://example.com|| and ||c||
.
<p><span class="spoiler">www.example.com</span> and <span class="spoiler"><a href="https://example.com%7C%7C">https://example.com||</a> and </span>c||</p>
````````````````````````````````


To put a link in a spoiler, write it as a [CommonMark autolink] instead:

```````````````````````````````` example -e spoiler -e autolink
||<https://example.com>||
.
<p><span class="spoiler"><a href="https://example.com">https://example.com</a></span></p>
````````````````````````````````


## Regressions

The following examples guard against regressions.

From the pull request that added spoilers ([#421](https://github.com/kivikakk/comrak/pull/421)):

```````````````````````````````` example -e spoiler
The ||dog dies at the end of Marley and Me||.
.
<p>The <span class="spoiler">dog dies at the end of Marley and Me</span>.</p>
````````````````````````````````

```````````````````````````````` example -e spoiler
|should not be spoiler|
||should be spoiler||
|||should be spoiler surrounded by pipes|||
.
<p>|should not be spoiler|
<span class="spoiler">should be spoiler</span>
|<span class="spoiler">should be spoiler surrounded by pipes</span>|</p>
````````````````````````````````

```````````````````````````````` example -e spoiler
|||this is a spoiler with pipe in front||
||this is a spoiler with pipe after|
||this is not a spoiler|||
.
<p>|<span class="spoiler">this is a spoiler with pipe in front</span>
<span class="spoiler">this is a spoiler with pipe after|
</span>this is not a spoiler|||</p>
````````````````````````````````

```````````````````````````````` example -e spoiler -e table
Text | Result
--- | ---
`||some clever text||` | ||some clever text||
.
<table>
<thead>
<tr>
<th>Text</th>
<th>Result</th>
</tr>
</thead>
<tbody>
<tr>
<td><code>||some clever text||</code></td>
<td><span class="spoiler">some clever text</span></td>
</tr>
</tbody>
</table>
````````````````````````````````


From the pull requests that stopped flanking from affecting spoilers ([#962](https://github.com/kivikakk/comrak/pull/962) and [#964](https://github.com/kivikakk/comrak/pull/964)):

```````````````````````````````` example -e spoiler
|| test ||

|| test ||.

|| test ||, test

(|| test ||)

|| test ||test

||a||||
.
<p><span class="spoiler"> test </span></p>
<p><span class="spoiler"> test </span>.</p>
<p><span class="spoiler"> test </span>, test</p>
<p>(<span class="spoiler"> test </span>)</p>
<p><span class="spoiler"> test </span>test</p>
<p><span class="spoiler">a</span>||</p>
````````````````````````````````


[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[CommonMark autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[emphasis]: https://spec.commonmark.org/0.31.2/#emphasis-and-strong-emphasis
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[links]: https://spec.commonmark.org/0.31.2/#links
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[process emphasis]: https://spec.commonmark.org/0.31.2/#process-emphasis
