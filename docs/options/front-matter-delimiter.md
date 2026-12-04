---
title: Front matter
---

`--front-matter-delimiter` (`extension.front_matter_delimiter`) recognises [front matter](@) at the start of a document: metadata between two lines of a given delimiter, such as YAML read by static site generators.  Comrak doesn't interpret the front matter, and doesn't render it as Markdown.

By default, front matter is interpreted as Markdown like the rest of the document.  Here, the first `---` is a thematic break, and the second underlines a setext heading:

```````````````````````````````` example
---
layout: post
title: Formatting Markdown with Comrak
---

# Shorter Title

etc.
.
<hr />
<h2>layout: post
title: Formatting Markdown with Comrak</h2>
<h1>Shorter Title</h1>
<p>etc.</p>
````````````````````````````````

With `--front-matter-delimiter ---`, the lines up to and including the second `---` are front matter:

```````````````````````````````` example --front-matter-delimiter ---
---
layout: post
title: Formatting Markdown with Comrak
---

# Shorter Title

etc.
.
<h1>Shorter Title</h1>
<p>etc.</p>
````````````````````````````````

Comrak added `--front-matter-delimiter` in 0.9.1 ([#170](https://github.com/kivikakk/comrak/pull/170)).

## Delimiter lines

A [delimiter line](@) is a line that consists of the delimiter, optionally followed by spaces or tabs.  Front matter starts with a delimiter line on the first line of the document, and ends with the next delimiter line.  Both delimiter lines are part of the front matter.

The delimiter can be any string, like the `+++` often used for TOML front matter:

```````````````````````````````` example --front-matter-delimiter +++
+++
title = "Formatting Markdown with Comrak"
+++

# Shorter Title
.
<h1>Shorter Title</h1>
````````````````````````````````

A delimiter line may end in spaces or tabs.  Here, the opening delimiter line ends in a space, and the closing one in a tab:

```````````````````````````````` example --front-matter-delimiter ---
--- 
layout: post
---→
Text
.
<p>Text</p>
````````````````````````````````

It may not start with them:

```````````````````````````````` example --front-matter-delimiter ---
 ---
layout: post
---
Text
.
<hr />
<h2>layout: post</h2>
<p>Text</p>
````````````````````````````````

A line with anything else after the delimiter isn't a delimiter line:

```````````````````````````````` example --front-matter-delimiter ---
----
layout: post
----
Text
.
<hr />
<h2>layout: post</h2>
<p>Text</p>
````````````````````````````````

The delimiter is compared exactly, so a delimiter of `abc` doesn't match a line of `ABC`.  An empty delimiter doesn't match any line.

Front matter needs both delimiter lines.  Without a closing delimiter line, the document doesn't have front matter, and Markdown is processed as usual:

```````````````````````````````` example --front-matter-delimiter ---
---
layout: post
Text
.
<hr />
<p>layout: post
Text</p>
````````````````````````````````

## Start of the document

Front matter must start on the first line of the document.  If a blank line comes first, the document doesn't have front matter:

```````````````````````````````` example --front-matter-delimiter ---

---
layout: post
---
Text
.
<hr />
<h2>layout: post</h2>
<p>Text</p>
````````````````````````````````

A byte order mark at the start of the document doesn't count as part of the first line, and front matter may follow it.

## Contents

Comrak doesn't parse the lines between the delimiter lines as Markdown.  A link reference definition in front matter doesn't define a link:

```````````````````````````````` example --front-matter-delimiter ---
---
[a]: /url
---
[a]
.
<p>[a]</p>
````````````````````````````````

The front matter ends at the first delimiter line after the opening one, whatever comes before it.  Here, the front matter contains a fence, and the fence after it opens a code block:

```````````````````````````````` example --front-matter-delimiter ---
---
```
---
```
Text
```
.
<pre class="syntax-highlighting"><code><span class="text plain">Text
</span></code></pre>
````````````````````````````````

Front matter may be empty:

```````````````````````````````` example --front-matter-delimiter ---
---
---
Text
.
<p>Text</p>
````````````````````````````````

It may contain blank lines:

```````````````````````````````` example --front-matter-delimiter ---
---

layout: post

---
Text
.
<p>Text</p>
````````````````````````````````

Each line of the front matter, delimiter lines included, may end in LF, CRLF or CR, in any mix.  The closing delimiter line may also end the document, without a line ending.

## After the front matter

Markdown starts on the line after the closing delimiter line.  A delimiter line there is Markdown like any other line, and `---` is a thematic break:

```````````````````````````````` example --front-matter-delimiter ---
---
layout: post
---
---
Text
.
<hr />
<p>Text</p>
````````````````````````````````

It can underline a setext heading, too:

```````````````````````````````` example --front-matter-delimiter ---
---
layout: post
---
Text
---
.
<h2>Text</h2>
````````````````````````````````

## Output

HTML output does not include front matter.

CommonMark output writes the front matter as it appears in the input, with LF line endings.  It isn't wrapped by [`--width`](width.html).  Comrak writes the front matter only if it would be read back as the same front matter with the options used for writing.  Otherwise, like when the AST was built in code or the options have a different delimiter, it's left out.

When a document without front matter would start with a delimiter line in CommonMark output, Comrak writes a blank line first, so that the output doesn't gain front matter when it's read back:

```````````````````````````````` example --front-matter-delimiter %%%

%%%
Completed 100%
%%%
.
<p>%%%
Completed 100%
%%%</p>
````````````````````````````````

XML output writes a `frontmatter` element containing the front matter.

In the AST, front matter is a [`NodeValue::FrontMatter`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.FrontMatter), the document's first child.  It holds the text of the front matter, delimiter lines and line endings included.  If the line after the closing delimiter line is empty (a line ending alone), it holds that line too.

## Interactions

With [`--sourcepos`](sourcepos.html), line numbers count the lines of the front matter:

```````````````````````````````` example --front-matter-delimiter --- --sourcepos
---
layout: post
---

# Shorter Title
.
<h1 data-sourcepos="5:1-5:15">Shorter Title</h1>
````````````````````````````````

In XML output, the `frontmatter` element's [source position](sourcepos.html#source-position) runs from the start of the document to the end of the closing delimiter line, including any spaces or tabs that end it.

## Differences from Jekyll

[Jekyll](https://jekyllrb.com/docs/front-matter/) reads YAML front matter between `---` lines.  With `---` as the delimiter, Comrak recognises the same front matter as Jekyll, except in these cases:

* Jekyll's front matter can also end with a line of three full stops (`...`), which marks the end of a document in YAML.  In Comrak, only a delimiter line ends front matter.
* Jekyll lets a delimiter line end in any whitespace, including form feeds and vertical tabs, not only spaces and tabs.
* Jekyll doesn't treat a lone CR as a line ending.
