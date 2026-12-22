---
title: Ignore empty links
---

`--ignore-empty-links` (`render.ignore_empty_links`) stops Comrak from recognising a link with blank link text.  Readers can't see or click links like that, but search engines and other software reading the HTML still see them.

By default, a link with no text is written as an empty `<a>` element:

```````````````````````````````` example
[](https://example.com/evil-link-for-seo-spam)
.
<p><a href="https://example.com/evil-link-for-seo-spam"></a></p>
````````````````````````````````

With the option, it's left as text:

```````````````````````````````` example --ignore-empty-links
[](https://example.com/evil-link-for-seo-spam)
.
<p>[](https://example.com/evil-link-for-seo-spam)</p>
````````````````````````````````

Comrak added `--ignore-empty-links` in 0.25.0 ([#421](https://github.com/kivikakk/comrak/pull/421)).

## Empty links

[Link text] is [blank link text](@) if it's empty, or if it consists only of spaces, tabs and line breaks.  With the option, Comrak doesn't recognise a link whose link text is blank.  That covers both [soft line breaks][soft line break] and [hard line breaks][hard line break]:

```````````````````````````````` example --ignore-empty-links
[    ](/a)

[
](/b)

[\
](/c)
.
<p>[    ](/a)</p>
<p>[
](/b)</p>
<p>[<br />
](/c)</p>
````````````````````````````````

Comrak decodes [entity references][entity reference] first.  A space written as `&#32;` is a space, and the link text is blank:

```````````````````````````````` example --ignore-empty-links
[&#32;](/a)
.
<p>[ ](/a)</p>
````````````````````````````````

Any other character means the link text isn't blank, including a non-breaking space:

```````````````````````````````` example --ignore-empty-links
[&nbsp;](/a) [a
](/b)
.
<p><a href="/a"> </a> <a href="/b">a
</a></p>
````````````````````````````````

As does any inline other than text and line breaks, like a [code span], [raw HTML] or an image, even when empty:

```````````````````````````````` example --ignore-empty-links
[` `](/a) [<!-- -->](/b) [![](/c.png)](/d)
.
<p><a href="/a"><code> </code></a> <a href="/b"><!-- raw HTML omitted --></a> <a href="/d"><img src="/c.png" alt="" /></a></p>
````````````````````````````````

The option applies to [inline links][inline link] and [full reference links][full reference link].  [Collapsed][collapsed reference link] and [shortcut reference links][shortcut reference link] can't have blank link text, since their link text is a [link label], which must contain a character other than a space, tab or line ending.

When Comrak doesn't recognise a link, its brackets are text, and parsing continues after the opening bracket as usual.  The link's destination is then text too.  In a full reference link, the [link label] after the blank link text can still form a shortcut reference link:

```````````````````````````````` example --ignore-empty-links
[ ][a]

[a]: /u
.
<p>[ ]<a href="/u">a</a></p>
````````````````````````````````

A link can't contain another link.  Without the option, the empty link inside these brackets is recognised, so the outer brackets aren't a link:

```````````````````````````````` example
[a []() b](/u)
.
<p>[a <a href=""></a> b](/u)</p>
````````````````````````````````

With the option, the inner brackets aren't a link, and the outer ones are:

```````````````````````````````` example --ignore-empty-links
[a []() b](/u)
.
<p><a href="/u">a []() b</a></p>
````````````````````````````````

The option doesn't change images.  An image with a blank [image description] is still an image:

```````````````````````````````` example --ignore-empty-links
![   ](/a.png)
.
<p><img src="/a.png" alt="   " /></p>
````````````````````````````````

## Output

An ignored link isn't in the AST.  HTML and XML output write its brackets and destination as text, and CommonMark output escapes the brackets:

```````````````````````````````` example --ignore-empty-links -t commonmark
[ ](/u)
.
\[ \](/u)
````````````````````````````````

The option is in `Render`, but it takes effect when Comrak parses the input.  CommonMark output uses it as well.  Given an AST that contains a link with blank link text, CommonMark output writes the link's text without the link, since the link wouldn't be recognised when the output is read with the option.

## Interactions

With [autolinks](../extensions/autolink.html), the destination of an ignored link is text, so a URL in it can be recognised as an autolink:

```````````````````````````````` example --ignore-empty-links -e autolink
[ ](https://example.com)
.
<p>[ ](<a href="https://example.com">https://example.com</a>)</p>
````````````````````````````````

With [wikilinks](../extensions/wikilinks.html), the option doesn't apply.  A wikilink with a blank title is still a link:

```````````````````````````````` example --ignore-empty-links -e wikilinks-title-after-pipe
[[/u| ]]
.
<p><a href="/u" data-wikilink="true"></a></p>
````````````````````````````````

[code span]: https://spec.commonmark.org/0.31.2/#code-spans
[collapsed reference link]: https://spec.commonmark.org/0.31.2/#collapsed-reference-link
[entity reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[full reference link]: https://spec.commonmark.org/0.31.2/#full-reference-link
[hard line break]: https://spec.commonmark.org/0.31.2/#hard-line-breaks
[image description]: https://spec.commonmark.org/0.31.2/#image-description
[inline link]: https://spec.commonmark.org/0.31.2/#inline-link
[link label]: https://spec.commonmark.org/0.31.2/#link-label
[link text]: https://spec.commonmark.org/0.31.2/#link-text
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
[shortcut reference link]: https://spec.commonmark.org/0.31.2/#shortcut-reference-link
[soft line break]: https://spec.commonmark.org/0.31.2/#soft-line-breaks
