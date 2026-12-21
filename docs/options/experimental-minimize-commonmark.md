---
title: Minimise CommonMark escapes
---

`--experimental-minimize-commonmark` (`render.experimental_minimize_commonmark`) removes the backslashes from CommonMark output that aren't needed for the output to be read back as the same document.  It applies to CommonMark output only (`-t commonmark`).

By default, CommonMark output writes a [backslash escape] before many characters that could have a special meaning, including ones that don't have that meaning where they appear:

```````````````````````````````` example -t commonmark
It contains [brackets] and #hashes#,
lone asterisks * and underscores _,
and some *important\* _ones\_ too.
.
It contains \[brackets\] and \#hashes\#,
lone asterisks \* and underscores \_,
and some \*important\* \_ones\_ too.
````````````````````````````````

With the option, only the backslashes that are needed remain:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
It contains [brackets] and #hashes#,
lone asterisks * and underscores _,
and some *important\* _ones\_ too.
.
It contains [brackets] and #hashes#,
lone asterisks * and underscores _,
and some *important\* _ones\_ too.
````````````````````````````````

HTML and XML output don't change.  [cmark-gfm](https://github.com/github/cmark-gfm) doesn't have an equivalent option.  Comrak added `--experimental-minimize-commonmark` in 0.36.0 ([#523](https://github.com/kivikakk/comrak/pull/523)).

## Minimisation

The [unminimised output](@) is the CommonMark output Comrak writes without the option.  With the option, Comrak writes its CommonMark output as follows:

1. Comrak writes the unminimised output.
2. Comrak removes the first backslash, and reads the result back with the same options.
3. If the result is the same document as the unminimised output read back, the backslash remains removed.  Otherwise, Comrak puts it back.
4. Comrak repeats steps 2 and 3 for each following backslash, in order.

Two documents are the same if their nodes, the nodes' structure and the nodes' content are the same.  Source positions aren't compared.

A backslash is needed if the output means something different without it.  The following backslashes are needed, since without them the paragraphs would be read back as a list, a heading and emphasis:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
1\. not a list

\# not a heading

\*not emphasis\*
.
1\. not a list

\# not a heading

*not emphasis\*
````````````````````````````````

In the last paragraph, only one of the two backslashes is needed.  Comrak removes the first one, since it tries the backslashes in order.

A backslash written for a literal backslash is tried too.  A literal backslash before a character that isn't [ASCII punctuation][backslash escape] doesn't need one:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
C:\Users and C:\\
.
C:\Users and C:\
````````````````````````````````

A backslash in a [code span] is part of its content, and a backslash at the end of a line is a [hard line break].  Comrak doesn't remove either, since the output would then be read back with different content:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
A `\*` in code,\
and a hard line break.
.
A `\*` in code,\
and a hard line break.
````````````````````````````````

Comrak only removes backslashes.  [Entity references][entity reference] in the unminimised output, like the one CommonMark output writes for a paragraph's leading space, are left as-is:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
&#32; a
.
&#32; a
````````````````````````````````

## Limitations

The minimised output isn't always as short as possible.  Comrak removes one backslash at a time, so backslashes that can only be removed together remain.  In this [link destination], removing either backslash unbalances the parentheses, but removing both doesn't change the link:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
[a](b(c))
.
[a](b\(c\))
````````````````````````````````

For each backslash it tries, Comrak reads the whole output back.  The time minimisation takes therefore grows with the number of backslashes multiplied by the length of the output, in bytes.  When that product is more than 2<sup>22</sup> (4,194,304), Comrak doesn't minimise the output, and writes the unminimised output instead.  For this reason, this option is marked experimental.

## Interactions

Comrak reads the output back with the same options it was written with, so which backslashes are needed depends on the extensions enabled.  Without [strikethrough](../extensions/strikethrough.html), the `~` characters in this paragraph don't need backslashes:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark
Not \~struck\~.
.
Not ~struck~.
````````````````````````````````

With strikethrough, one of the two backslashes is needed:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark -e strikethrough
Not \~struck\~.
.
Not ~struck\~.
````````````````````````````````

With [autolinks](../extensions/autolink.html), the backslash before `@` stops an email address being recognised:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark -e autolink
a\_b\@c.d\_
.
a_b\@c.d_
````````````````````````````````

With [`--escaped-char-spans`](escaped-char-spans.html), or the API-only `parse.escaped_char_spans`, each [escaped character](escaped-char-spans.html#escaped-character) in the input is a node of its own in the AST.  Without its backslash, the character would be read back as plain text, so every one of those backslashes remains:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark --escaped-char-spans
\*not emphasis\*
.
\*not emphasis\*
````````````````````````````````

With [`--hardbreaks`](hardbreaks.html), CommonMark output writes every line break as a backslash followed by a line ending.  Those backslashes remain:

```````````````````````````````` example -t commonmark --experimental-minimize-commonmark --hardbreaks
a
b [c]
.
a\
b [c]
````````````````````````````````

With [`--width`](width.html), Comrak wraps the unminimised output before removing any backslashes.

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[code span]: https://spec.commonmark.org/0.31.2/#code-spans
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[hard line break]: https://spec.commonmark.org/0.31.2/#hard-line-breaks
[link destination]: https://spec.commonmark.org/0.31.2/#link-destination
