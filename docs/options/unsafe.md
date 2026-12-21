---
title: Unsafe HTML
---

`--unsafe` (`render.r#unsafe`) writes [raw HTML] and [dangerous URLs][dangerous URL] as-is, instead of omitting them.  Use it only when you trust the authors of the input (e.g. it's entirely system-generated, with no user input contributing), or when you thoroughly sanitise the HTML output afterwards.

By default, raw HTML is replaced with an HTML comment, and dangerous URLs are omitted:

```````````````````````````````` example
<script>
alert('xyz');
</script>

Possibly <marquee>annoying</marquee>.

[Dangerous](javascript:alert(document.cookie)).

[Safe](https://commonmark.org).
.
<!-- raw HTML omitted -->
<p>Possibly <!-- raw HTML omitted -->annoying<!-- raw HTML omitted -->.</p>
<p><a href="">Dangerous</a>.</p>
<p><a href="https://commonmark.org">Safe</a>.</p>
````````````````````````````````

With the option, both are written as they appear in the input:

```````````````````````````````` example --unsafe
<script>
alert('xyz');
</script>

Possibly <marquee>annoying</marquee>.

[Dangerous](javascript:alert(document.cookie)).

[Safe](https://commonmark.org).
.
<script>
alert('xyz');
</script>
<p>Possibly <marquee>annoying</marquee>.</p>
<p><a href="javascript:alert(document.cookie)">Dangerous</a>.</p>
<p><a href="https://commonmark.org">Safe</a>.</p>
````````````````````````````````

Comrak added a `safe` option in 0.2.12 ([#67](https://github.com/kivikakk/comrak/pull/67)).  In 0.4.0 ([#89](https://github.com/kivikakk/comrak/pull/89)), it was replaced by `unsafe_`, so that raw HTML and dangerous URLs are omitted by default, as they had been in cmark-gfm since 0.28.3.gfm.18.  The field was renamed `r#unsafe` in 0.45.0 ([#640](https://github.com/kivikakk/comrak/pull/640)).

## Raw HTML

The option applies to [HTML blocks][HTML block] and inline [raw HTML], which this page calls raw HTML together.  It doesn't change parsing: raw HTML is recognised by the same rules, and only the way Comrak writes it differs.

By default, each HTML block is replaced with one comment.  The Markdown in it isn't processed, since it's part of the HTML block:

```````````````````````````````` example
<div>
*a*
</div>
.
<!-- raw HTML omitted -->
````````````````````````````````

Inline raw HTML is replaced piece by piece, so an open tag and its closing tag are each replaced with a comment.  Inline content between them is processed as usual:

```````````````````````````````` example
<b>*a*</b>
.
<p><!-- raw HTML omitted --><em>a</em><!-- raw HTML omitted --></p>
````````````````````````````````

With the option, the HTML is written as-is:

```````````````````````````````` example --unsafe
<b>*a*</b>
.
<p><b><em>a</em></b></p>
````````````````````````````````

[`--escape`](escape.html) writes raw HTML as escaped text instead.  It takes precedence over `--unsafe`.

## Dangerous URLs

A [dangerous URL](@) is a URL that begins with `javascript:`, `vbscript:`, `file:` or `data:`, ignoring case, with specific exceptions for `data:` URLs; URLs that begin with `data:image/png`, `data:image/gif`, `data:image/jpeg` or `data:image/webp` aren't dangerous.

By default, a link or image with a dangerous URL is written with an empty `href` or `src`.  Its text, `alt` and title are written as usual:

```````````````````````````````` example
[a](JavaScript:alert(1) "b") ![c](file:///etc/passwd "d")
.
<p><a href="" title="b">a</a> <img src="" alt="c" title="d" /></p>
````````````````````````````````

```````````````````````````````` example --unsafe
[a](JavaScript:alert(1) "b") ![c](file:///etc/passwd "d")
.
<p><a href="JavaScript:alert(1)" title="b">a</a> <img src="file:///etc/passwd" alt="c" title="d" /></p>
````````````````````````````````

The four image types are allowed, but other `data:` URLs aren't, including SVG images:

```````````````````````````````` example
![png](data:image/png;base64,AAAA) ![svg](data:image/svg+xml;base64,AAAA) ![html](data:text/html;base64,AAAA)
.
<p><img src="data:image/png;base64,AAAA" alt="png" /> <img src="" alt="svg" /> <img src="" alt="html" /></p>
````````````````````````````````

```````````````````````````````` example --unsafe
![png](data:image/png;base64,AAAA) ![svg](data:image/svg+xml;base64,AAAA) ![html](data:text/html;base64,AAAA)
.
<p><img src="data:image/png;base64,AAAA" alt="png" /> <img src="data:image/svg+xml;base64,AAAA" alt="svg" /> <img src="data:text/html;base64,AAAA" alt="html" /></p>
````````````````````````````````

Every kind of link and image is checked, including [autolinks][autolink] and links whose URL comes from a [link reference definition]:

```````````````````````````````` example
<javascript:alert(1)> and [a][b]

[b]: vbscript:msgbox(1)
.
<p><a href="">javascript:alert(1)</a> and <a href="">a</a></p>
````````````````````````````````

Comrak checks the URL after [entity and numeric character references][character reference] and backslash escapes are processed, so a reference can't hide the scheme:

```````````````````````````````` example
[a](javascript&#58;alert(1)) [b](&#106;avascript:alert(1))
.
<p><a href="">a</a> <a href="">b</a></p>
````````````````````````````````

A URL is only dangerous if the scheme comes first.  Comrak percent-encodes spaces and control characters in every URL it writes, so a browser doesn't skip them to find a scheme after them.  A percent-encoded colon doesn't end a scheme, for Comrak or for a browser:

```````````````````````````````` example
[a](&#32;javascript:alert(1)) [b](&#9;javascript:alert(1)) [c](javascript%3Aalert(1))
.
<p><a href="%20javascript:alert(1)">a</a> <a href="%09javascript:alert(1)">b</a> <a href="javascript%3Aalert(1)">c</a></p>
````````````````````````````````

## Output

The option only changes how Comrak writes HTML.  CommonMark and XML output don't change, and include raw HTML and dangerous URLs either way.  The AST doesn't change either: raw HTML is still a `NodeValue::HtmlBlock` or `NodeValue::HtmlInline`, and a link's URL is kept.

A `NodeValue::Raw` node is written as-is, with or without the option.

The `extension.link_url_rewriter` and `extension.image_url_rewriter` URL rewriters are only called for URLs that are written.  Without the option, they're not called for a dangerous URL.  With it, they're called for every URL.  Comrak doesn't check the URL a rewriter returns.

## Interactions

With [`--escape`](escape.html), raw HTML is escaped whether or not `--unsafe` is given, but dangerous URLs are still written only with `--unsafe` ([examples 10 and 11 on that page](escape.html#example-10)).

[`--attributes`](attributes.html) writes parsed [attributes](../extensions/attributes.html) only when `--unsafe` is given too, since any attribute can be turned against the page it's on:

```````````````````````````````` example -e link-attributes --attributes
[a](/url){onclick="alert(1)"}
.
<p><a href="/url">a</a></p>
````````````````````````````````

```````````````````````````````` example -e link-attributes --attributes --unsafe
[a](/url){onclick="alert(1)"}
.
<p><a href="/url" onclick="alert(1)">a</a></p>
````````````````````````````````

With [wikilinks](../extensions/wikilinks.html), a wikilink's URL is checked like any other link's:

```````````````````````````````` example -e wikilinks-title-after-pipe
[[javascript:alert(1)|a]]
.
<p><a href="" data-wikilink="true">a</a></p>
````````````````````````````````

With [Phoenix HEEx](../extensions/phoenix-heex.html), HEEx blocks and inline HEEx are treated like raw HTML.  Without the option, each is replaced with an HTML comment:

```````````````````````````````` example -e phoenix-heex
<.card>
<script>alert(1)</script>
</.card>

a <b>b</b> <.icon name="x" />
.
<!-- raw HTML omitted -->
<p>a <!-- raw HTML omitted -->b<!-- raw HTML omitted --> <!-- raw HTML omitted --></p>
````````````````````````````````

With the option, both are written as-is, including any HTML inside a HEEx block:

```````````````````````````````` example -e phoenix-heex --unsafe
<.card>
<script>alert(1)</script>
</.card>

a <b>b</b> <.icon name="x" />
.
<.card>
<script>alert(1)</script>
</.card>
<p>a <b>b</b> <.icon name="x" /></p>
````````````````````````````````

HEEx expressions are Elixir code, which Phoenix runs when it renders the template.  Input with the extension enabled must be trusted.

## Differences from cmark-gfm

[cmark-gfm](https://github.com/github/cmark-gfm), the reference implementation of GitHub Flavored Markdown, has the same option and the same rules for dangerous URLs.  It doesn't support attributes, wikilinks or HEEx, so those examples aren't comparable.  On every other example above, the two implementations have the same HTML output.

cmark-gfm also provides the [disallowed raw HTML](https://github.github.com/gfm/#disallowed-raw-html-extension-) extension, which escapes a fixed list of tags and leaves all other raw HTML alone when used with `--unsafe`.  Comrak removed it in 0.56.0 ([#845](https://github.com/kivikakk/comrak/pull/845)).  [`--gfm`](gfm.html) doesn't enable `--unsafe`.

[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[character reference]: https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references
[HTML block]: https://spec.commonmark.org/0.31.2/#html-block
[link reference definition]: https://spec.commonmark.org/0.31.2/#link-reference-definition
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
