---
title: Phoenix HEEx
---

[HEEx](https://hexdocs.pm/phoenix_live_view/Phoenix.Component.html) is the template language of the [Phoenix](https://www.phoenixframework.org/) web framework.  The Phoenix HEEx extension recognises HEEx components, expressions, directives and comments in Markdown, and writes them to the output as-is, instead of interpreting them as Markdown.  The HTML output can then be compiled as a HEEx template, so a Markdown document can use Phoenix components and assigns.  [MDEx](https://github.com/leandrocp/mdex), an Elixir library built on Comrak, uses the extension for this.

To enable Phoenix HEEx, pass `-e phoenix-heex` on the command line, or set `extension.phoenix_heex` in the options struct.  In the library, the options field and the AST nodes need the `phoenix_heex` Cargo feature, which the default features include.  HTML output treats HEEx like [raw HTML]: it's omitted unless [`--unsafe`](../options/unsafe.html) is given, as described under [Output](#output).

Here's some typical Markdown with HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
Welcome back, {@user.name}.

<.card title="Recent orders">
  <.order :for={order <- @orders} order={order} />
</.card>

Questions?  <.link navigate={~p"/help"}>Ask us</.link>.
.
<p>Welcome back, {@user.name}.</p>
<.card title="Recent orders">
  <.order :for={order <- @orders} order={order} />
</.card>
<p>Questions?  <.link navigate={~p"/help"}>Ask us</.link>.</p>
````````````````````````````````

## Syntax

Comrak recognises HEEx directives, comments, expressions and elements.

A [directive](@) begins with `<%` and ends with the first `%>` after it.  Directives contain Elixir code, like `<%= @count %>` or `<% end %>`.

A [comment](@) begins with `<%#` and ends with the first `%>` after it.  A [multi-line comment](@) begins with `<%!--` and ends with the first `--%>` after it.

An [expression](@) begins with `{` and ends with the `}` that balances it.  A brace preceded by a backslash doesn't count towards the balance.  Quotes don't affect the balance either, so a brace inside an Elixir string counts.

A [name character](@) is any character other than whitespace, `.`, `-`, `<`, `>`, `{`, `}`, `!`, `"`, `'`, `/`, `=` or `\`.  Component names follow the [tree-sitter HEEx grammar](https://github.com/phoenixframework/tree-sitter-heex):

* a [function component name](@) is a `.` followed by a lowercase ASCII letter, then any number of [name characters][name character];
* a [module name](@) is an uppercase ASCII letter followed by any number of [name characters][name character];
* a [module component name](@) is one or more [module names][module name] separated by `.`, optionally followed by a [function component name]; and,
* a [component name](@) is either a [function component name] or a [module component name].

An [opening tag](@) is a `<` followed by a [component name], any attributes, and a `>` or `/>`.  The component name must be followed by whitespace, `/` or `>`.  A `>` or `/>` inside a quoted attribute value (`"…"` or `'…'`) or an [expression] doesn't end the tag.  An opening tag that ends with `/>` is [self-closing](@).

A [closing tag](@) is `</`, followed by a [component name] and `>`, with nothing between them.

An [element](@) begins with an [opening tag].  If the tag is [self-closing], the element ends with it.  Otherwise, the element ends with the [closing tag] with the same [component name] that balances it.

A HEEx construct that begins a line can begin a [HEEx block].  Elsewhere, it's [inline HEEx].

Comrak doesn't recognise HTML elements or slots, like `<:header>`, as HEEx.  An HTML element is CommonMark [raw HTML] or an [HTML block], and a slot can appear inside a HEEx block.

## HEEx blocks

A [HEEx block](@) begins with a line whose first character after up to three spaces of indentation begins a [directive], [comment], [multi-line comment], [expression] or [element].  The block continues to the line on which that construct ends, and includes the whole of that line.  Comrak doesn't interpret the block's lines as Markdown.

Whether the line begins a HEEx block depends on the construct:

* a line beginning with a [directive], [comment] or [multi-line comment] always begins a HEEx block;
* a line beginning with an [element] begins a HEEx block if the element doesn't end on that line, or if only spaces or tabs follow it; and,
* a line beginning with an [expression] begins a HEEx block on the same conditions as an element, except that an expression that ends on the line can't interrupt a [paragraph].

Otherwise, the line is paragraph text, and the construct is [inline HEEx].

### Directives and comments

A directive may wrap Markdown content.  Each directive is a HEEx block of its own, and the lines between them are processed as usual:

```````````````````````````````` example -e phoenix-heex --unsafe
<%= if @admin do %>
**Admin tools**
<% end %>
.
<%= if @admin do %>
<p><strong>Admin tools</strong></p>
<% end %>
````````````````````````````````

A line beginning with a directive is a HEEx block, even if text follows the directive on the same line:

```````````````````````````````` example -e phoenix-heex --unsafe
<%= @count %> items in *your* cart
Thanks!
.
<%= @count %> items in *your* cart
<p>Thanks!</p>
````````````````````````````````

Such a line can interrupt a [paragraph]:

```````````````````````````````` example -e phoenix-heex --unsafe
Your total:
<%= @total %> including tax
.
<p>Your total:</p>
<%= @total %> including tax
````````````````````````````````

A directive may span lines.  The block ends with the line containing its `%>`:

```````````````````````````````` example -e phoenix-heex --unsafe
<%= live_render(@socket, MyApp.Clock,
  id: "clock") %> now
Next
.
<%= live_render(@socket, MyApp.Clock,
  id: "clock") %> now
<p>Next</p>
````````````````````````````````

Comments work the same way.  A multi-line comment ends only at `--%>`, so it may contain `%>` and blank lines:

```````````````````````````````` example -e phoenix-heex --unsafe
<%# A comment %>
<%!-- A multi-line comment,

which mentions %> --%>
After
.
<%# A comment %>
<%!-- A multi-line comment,

which mentions %> --%>
<p>After</p>
````````````````````````````````

### Expressions

An expression on a line of its own is a HEEx block:

```````````````````````````````` example -e phoenix-heex --unsafe
{@greeting}
Hello
.
{@greeting}
<p>Hello</p>
````````````````````````````````

An expression may span lines, and may contain balanced braces:

```````````````````````````````` example -e phoenix-heex --unsafe
{Enum.map(@items, fn item ->
  %{id: item.id}
end)}
After
.
{Enum.map(@items, fn item ->
  %{id: item.id}
end)}
<p>After</p>
````````````````````````````````

A brace preceded by a backslash doesn't count:

```````````````````````````````` example -e phoenix-heex --unsafe
{"\}"}
After
.
{"\}"}
<p>After</p>
````````````````````````````````

If other text follows the expression's end on the same line, the line is paragraph text:

```````````````````````````````` example -e phoenix-heex --unsafe
{@count} *items*
.
<p>{@count} <em>items</em></p>
````````````````````````````````

An expression that ends on its line doesn't interrupt a paragraph:

```````````````````````````````` example -e phoenix-heex --unsafe
Hello,
{@name}
.
<p>Hello,
{@name}</p>
````````````````````````````````

One that continues past its line does:

```````````````````````````````` example -e phoenix-heex --unsafe
Hello,
{if @name,
  do: @name}
After
.
<p>Hello,</p>
{if @name,
  do: @name}
<p>After</p>
````````````````````````````````

### Elements

An element that spans lines is a HEEx block:

```````````````````````````````` example -e phoenix-heex --unsafe
<.card>
  Some *content*
</.card>
After
.
<.card>
  Some *content*
</.card>
<p>After</p>
````````````````````````````````

If only spaces or tabs follow the element's end, the line is a HEEx block:

```````````````````````````````` example -e phoenix-heex --unsafe
<.outer><.inner>text</.inner></.outer>
.
<.outer><.inner>text</.inner></.outer>
````````````````````````````````

If other text follows it, the line is paragraph text:

```````````````````````````````` example -e phoenix-heex --unsafe
<.badge>New</.badge> arrivals
.
<p><.badge>New</.badge> arrivals</p>
````````````````````````````````

An element can interrupt a [paragraph], whether or not it ends on its line:

```````````````````````````````` example -e phoenix-heex --unsafe
Your order:
<.order_summary order={@order} />
.
<p>Your order:</p>
<.order_summary order={@order} />
````````````````````````````````

Comrak counts the opening and closing tags with the element's [component name] to find its end, wherever they appear on a line.  Tags with other names don't count:

```````````````````````````````` example -e phoenix-heex --unsafe
<.list>
  <.list><.item>a</.item></.list>
  <.item>b
</.list>
After
.
<.list>
  <.list><.item>a</.item></.list>
  <.item>b
</.list>
<p>After</p>
````````````````````````````````

A [self-closing] element may span lines:

```````````````````````````````` example -e phoenix-heex --unsafe
<.input
  field={@form[:email]}
  type="email"
/>
After
.
<.input
  field={@form[:email]}
  type="email"
/>
<p>After</p>
````````````````````````````````

A `>` inside a quoted attribute value or an [expression] doesn't end an [opening tag]:

```````````````````````````````` example -e phoenix-heex --unsafe
<.alert title="a > b" show={@count > 1}>
  Careful
</.alert>
After
.
<.alert title="a > b" show={@count > 1}>
  Careful
</.alert>
<p>After</p>
````````````````````````````````

Function component names begin with a lowercase letter, and module component names with an uppercase letter.  Neither of these is an [element]:

```````````````````````````````` example -e phoenix-heex --unsafe
<.Card>a</.Card>

<card.item>b</card.item>
.
<p>&lt;.Card&gt;a&lt;/.Card&gt;</p>
<p>&lt;card.item&gt;b&lt;/card.item&gt;</p>
````````````````````````````````

A component name must be followed by whitespace, `/` or `>`, so neither of these is an [element] either:

```````````````````````````````` example -e phoenix-heex --unsafe
<.card-item>a</.card-item>

<.card.item>b</.card.item>
.
<p>&lt;.card-item&gt;a&lt;/.card-item&gt;</p>
<p>&lt;.card.item&gt;b&lt;/.card.item&gt;</p>
````````````````````````````````

Module component names may have several parts, and may end with a [function component name]:

```````````````````````````````` example -e phoenix-heex --unsafe
<MyApp.Components.card>
  a
</MyApp.Components.card>
.
<MyApp.Components.card>
  a
</MyApp.Components.card>
````````````````````````````````

### Block content

Comrak doesn't interpret the lines of a HEEx block as Markdown:

```````````````````````````````` example -e phoenix-heex --unsafe
<.card>
*not emphasis*

- not a list
</.card>
.
<.card>
*not emphasis*

- not a list
</.card>
````````````````````````````````

Blank lines don't end a HEEx block, and the line on which the construct ends belongs to the block even if more text follows:

```````````````````````````````` example -e phoenix-heex --unsafe
<.card>

text

</.card> trailing
After
.
<.card>

text

</.card> trailing
<p>After</p>
````````````````````````````````

A HEEx block may be indented by up to three spaces.  With four, it's an [indented code block]:

```````````````````````````````` example -e phoenix-heex --unsafe
   <.card>
   </.card>

    <.card>
    </.card>
.
   <.card>
   </.card>
<pre class="syntax-highlighting"><code><span class="text plain">&lt;.card&gt;
&lt;/.card&gt;
</span></code></pre>
````````````````````````````````

HEEx blocks may appear in any container, like a [block quote] or a [list item]:

```````````````````````````````` example -e phoenix-heex --unsafe
> <.card>
> </.card>

- {@first}
- <%= @second %>
.
<blockquote>
<.card>
</.card>
</blockquote>
<ul>
<li>
{@first}
</li>
<li>
<%= @second %>
</li>
</ul>
````````````````````````````````

If its construct doesn't end, a HEEx block continues to the end of the container that holds it, or to the end of the document:

```````````````````````````````` example -e phoenix-heex --unsafe
> <.card>
> a

b
.
<blockquote>
<.card>
a
</blockquote>
<p>b</p>
````````````````````````````````

[Lazy continuation lines][lazy continuation line] don't apply to HEEx blocks.  A line without the container's markers ends the container, and with it the HEEx block:

```````````````````````````````` example -e phoenix-heex --unsafe
> <.card>
a
</.card>
.
<blockquote>
<.card>
</blockquote>
<p>a
</.card></p>
````````````````````````````````

## HEEx in inline content

[Inline HEEx](@) is a [directive], [comment], [multi-line comment], [expression], [opening tag] or [closing tag] that appears in inline content, like a paragraph, and that ends within the same block.  Comrak writes it as-is:

```````````````````````````````` example -e phoenix-heex --unsafe
Hello, {@name}!  You have <%= @count %> messages.<%# unread? %>
.
<p>Hello, {@name}!  You have <%= @count %> messages.<%# unread? %></p>
````````````````````````````````

An element's opening and closing tags are separate pieces of inline HEEx, and the content between them is processed as usual:

```````````````````````````````` example -e phoenix-heex --unsafe
Click <.link navigate={~p"/"}>*here*</.link> or <.icon name="home" />.
.
<p>Click <.link navigate={~p"/"}><em>here</em></.link> or <.icon name="home" />.</p>
````````````````````````````````

Inline HEEx may span lines:

```````````````````````````````` example -e phoenix-heex --unsafe
Click <.link
navigate={~p"/"}>here</.link>.
.
<p>Click <.link
navigate={~p"/"}>here</.link>.</p>
````````````````````````````````

A construct that doesn't end within the block is text:

```````````````````````````````` example -e phoenix-heex --unsafe
Unclosed {braces and <.tags
.
<p>Unclosed {braces and &lt;.tags</p>
````````````````````````````````

A [closing tag] without an opening tag is still inline HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
Text</.card>
.
<p>Text</.card></p>
````````````````````````````````

A directive ends at the first `%>` and an expression at the balancing `}`, even inside an Elixir string:

```````````````````````````````` example -e phoenix-heex --unsafe
a <%= "%>" %> b {"}"} c
.
<p>a <%= "%>&quot; %&gt; b {"}&quot;} c</p>
````````````````````````````````

Any balanced pair of braces in text forms an expression.  A [backslash escape] makes a brace or `<` literal:

```````````````````````````````` example -e phoenix-heex --unsafe
Use {braces} or \{braces}.  Use \<.card>.
.
<p>Use {braces} or {braces}.  Use &lt;.card&gt;.</p>
````````````````````````````````

[Code spans][code span] and link destinations take precedence over inline HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
`{@x}` and [a](</.card>)
.
<p><code>{@x}</code> and <a href="/.card">a</a></p>
````````````````````````````````

Link text may contain inline HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
[Hello, {@name}](/profile)
.
<p><a href="/profile">Hello, {@name}</a></p>
````````````````````````````````

Slots aren't inline HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
Title: <:title>Hello</:title>
.
<p>Title: &lt;:title&gt;Hello&lt;/:title&gt;</p>
````````````````````````````````

## Output

HTML output writes HEEx as-is, as it would [raw HTML], if [`--unsafe`](../options/unsafe.html) is given.  Without `--unsafe`, it replaces each HEEx block and each piece of inline HEEx with an HTML comment:

```````````````````````````````` example -e phoenix-heex
Hello, {@name}!

<.card>
</.card>
.
<p>Hello, <!-- raw HTML omitted -->!</p>
<!-- raw HTML omitted -->
````````````````````````````````

With [`--escape`](../options/escape.html), HTML output writes HEEx as text, with its special characters escaped:

```````````````````````````````` example -e phoenix-heex --escape
Hello, <.b>{@name}</.b>!
.
<p>Hello, &lt;.b&gt;{@name}&lt;/.b&gt;!</p>
````````````````````````````````

HEEx expressions are Elixir code, which Phoenix runs when it renders the template.  Input with the extension enabled must be trusted.

HTML output doesn't include [source positions](../options/sourcepos.html#source-position) for HEEx, as it doesn't for raw HTML:

```````````````````````````````` example -e phoenix-heex --unsafe --sourcepos
Hello, {@name}!

<.card />
.
<p data-sourcepos="1:1-1:15">Hello, {@name}!</p>
<.card />
````````````````````````````````

An image's alt text doesn't include HEEx, and nor does a heading's ID:

```````````````````````````````` example -e phoenix-heex --unsafe --header-id-prefix ''
![Photo of {@name}](/photo.jpg)

# Hello, {@name}
.
<p><img src="/photo.jpg" alt="Photo of " /></p>
<h1 id="hello-">Hello, {@name}<a href="#hello-" aria-label="Link to heading 'Hello, '" data-heading-content="Hello, " class="anchor"></a></h1>
````````````````````````````````

CommonMark output writes HEEx back as-is.  It escapes `{` and `<` in text where Comrak would otherwise read them back as HEEx:

```````````````````````````````` example -e phoenix-heex --unsafe
a \{b} \<.c />
.
<p>a {b} &lt;.c /&gt;</p>
````````````````````````````````

In XML output, a HEEx block is a `heex_block` element, and inline HEEx is a `heex_inline` element.  Neither records the kind of HEEx construct.

In the AST, a HEEx block is a [`NodeValue::HeexBlock`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.HeexBlock).  Its [`NodeHeexBlock`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeHeexBlock.html) holds the block's literal text and a [`HeexNode`](https://docs.rs/comrak/latest/comrak/nodes/enum.HeexNode.html), the kind of construct that begins it.  Inline HEEx is a [`NodeValue::HeexInline`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.HeexInline), which holds its literal text.

## Interactions

With [tables](table.html), a `|` in an expression ends the cell, as it would anywhere else in a row.  Escape it as `\|`:

```````````````````````````````` example -e phoenix-heex --unsafe -e table
| Name | Total |
|------|-------|
| {@name} | {@total |> format()} |
| {@name} | {@total \|> format()} |
.
<table>
<thead>
<tr>
<th>Name</th>
<th>Total</th>
</tr>
</thead>
<tbody>
<tr>
<td>{@name}</td>
<td>{@total</td>
</tr>
<tr>
<td>{@name}</td>
<td>{@total |> format()}</td>
</tr>
</tbody>
</table>
````````````````````````````````

A HEEx block inside a [block directive](block-directive.html) ends with the directive:

```````````````````````````````` example -e phoenix-heex --unsafe -e block-directive
::: note
<.card>
:::

After
.
<div class="note">
<.card>
</div>
<p>After</p>
````````````````````````````````

With [maths](math.html), the braces inside maths aren't an expression:

```````````````````````````````` example -e phoenix-heex --unsafe -e math-dollars
$x^{2}$ and {@y}
.
<p><span data-math-style="inline">x^{2}</span> and {@y}</p>
````````````````````````````````

Comrak recognises inline HEEx before [autolinks][autolink].  It reads an email address or URI that begins with an uppercase letter as an [opening tag] of a module component:

```````````````````````````````` example -e phoenix-heex --unsafe
Write to <Alice@example.com>, or see <Https://example.com> or <https://example.com>.
.
<p>Write to <Alice@example.com>, or see <Https://example.com> or <a href="https://example.com">https://example.com</a>.</p>
````````````````````````````````

A lowercase HTML tag isn't HEEx, but CommonMark accepts an expression as an unquoted attribute value, so such a tag is still [raw HTML].  An expression containing spaces isn't a valid unquoted value, so the tag is text:

```````````````````````````````` example -e phoenix-heex --unsafe
<span class={@class}>a</span> <span class={@a <> "b"}>b</span>
.
<p><span class={@class}>a</span> &lt;span class={@a <> "b"}&gt;b</span></p>
````````````````````````````````

HEEx in an [HTML block] is part of the HTML block:

```````````````````````````````` example -e phoenix-heex --unsafe
<div>
<.icon name="x" />
</div>
.
<div>
<.icon name="x" />
</div>
````````````````````````````````

With [`--compact`](../options/compact.html), the newline between a HEEx block and tight paragraph text next to it remains, as it does for an HTML block ([example 10 on that page](../options/compact.html#example-10)).

## Differences from Phoenix

Comrak finds where each HEEx construct begins and ends.  It doesn't check that the HEEx is valid, and Phoenix's own parser can reject what Comrak accepts.

Phoenix recognises HTML elements and slots anywhere in a template.  Comrak recognises them only inside a [HEEx block], or as CommonMark [raw HTML].

## Regressions

The following examples guard against regressions.

A self-closing element on its own line ends its HEEx block ([#702](https://github.com/kivikakk/comrak/pull/702)):

```````````````````````````````` example -e phoenix-heex --unsafe
<.btn />

After
.
<.btn />
<p>After</p>
````````````````````````````````

Markdown after an element on the same line is processed as usual ([#719](https://github.com/kivikakk/comrak/pull/719)):

```````````````````````````````` example -e phoenix-heex --unsafe
<.outer><.inner>text</.inner></.outer> **after**
.
<p><.outer><.inner>text</.inner></.outer> <strong>after</strong></p>
````````````````````````````````

Comrak balances nested elements with the same [component name] ([#749](https://github.com/kivikakk/comrak/pull/749)):

```````````````````````````````` example -e phoenix-heex --unsafe
<MyApp.List.list>
  <MyApp.List.item>
    <MyApp.List.list>
      <MyApp.List.item>nested</MyApp.List.item>
    </MyApp.List.list>
  </MyApp.List.item>
</MyApp.List.list>
After
.
<MyApp.List.list>
  <MyApp.List.item>
    <MyApp.List.list>
      <MyApp.List.item>nested</MyApp.List.item>
    </MyApp.List.list>
  </MyApp.List.item>
</MyApp.List.list>
<p>After</p>
````````````````````````````````

[backslash escape]: https://spec.commonmark.org/0.31.2/#backslash-escapes
[autolink]: https://spec.commonmark.org/0.31.2/#autolinks
[block quote]: https://spec.commonmark.org/0.31.2/#block-quotes
[code span]: https://spec.commonmark.org/0.31.2/#code-span
[HTML block]: https://spec.commonmark.org/0.31.2/#html-block
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-block
[lazy continuation line]: https://spec.commonmark.org/0.31.2/#lazy-continuation-line
[list item]: https://spec.commonmark.org/0.31.2/#list-items
[paragraph]: https://spec.commonmark.org/0.31.2/#paragraph
[raw HTML]: https://spec.commonmark.org/0.31.2/#raw-html
