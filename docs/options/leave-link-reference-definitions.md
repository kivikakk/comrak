---
title: Leave link reference definitions
---

`--leave-link-reference-definitions` (`parse.leave_link_reference_definitions`) keeps [link reference definitions][link reference definition] in the document tree.  By default, Comrak records each definition, and then removes it from the tree, so that only the links that use it remain.  With the option, each definition is also a node, where it appears in the document and with its own [source position](sourcepos.html#source-position).

HTML output doesn't change, since it doesn't write anything for a definition.  The option changes CommonMark and XML output, and the AST.

By default, CommonMark output doesn't include definitions.  It writes each link with its destination and title:

```````````````````````````````` example -t commonmark
[comrak]: https://comrak.ee "Comrak"

See [comrak].
.
See [comrak](https://comrak.ee "Comrak").
````````````````````````````````

With the option, CommonMark output writes each definition where it appears:

```````````````````````````````` example --leave-link-reference-definitions -t commonmark
[comrak]: https://comrak.ee "Comrak"

See [comrak].
.
[comrak]: https://comrak.ee "Comrak"

See [comrak](https://comrak.ee "Comrak").
````````````````````````````````

Comrak added `--leave-link-reference-definitions` in 1.4.0 ([#976](https://github.com/kivikakk/comrak/pull/976)), in answer to [#973](https://github.com/kivikakk/comrak/issues/973).

## Definitions

Every definition that Comrak recognises becomes a node.  That includes a definition that no link uses, and a definition whose label matches an earlier definition's.  Links use the first definition of a label:

```````````````````````````````` example --leave-link-reference-definitions -t commonmark
[a]: /one
[A]: /two
[unused]: /three

[a]
.
[a]: /one

[A]: /two

[unused]: /three

[a](/one)
````````````````````````````````

A definition node is a block.  Definitions at the start of a paragraph become nodes before the paragraph, and the paragraph keeps the rest of its lines:

```````````````````````````````` example --leave-link-reference-definitions -t xml
[a]: /a
Text with [a].
.
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE document SYSTEM "CommonMark.dtd">
<document xmlns="http://commonmark.org/xml/1.0">
  <link_reference_definition label="a" destination="/a" title="" />
  <paragraph>
    <text xml:space="preserve">Text with </text>
    <link destination="/a" title="">
      <text xml:space="preserve">a</text>
    </link>
    <text xml:space="preserve">.</text>
  </paragraph>
</document>
````````````````````````````````

Comrak inserts definition nodes after it has parsed the document's block structure, so they don't change it.  A blank line after a definition in a list item doesn't make the list loose, as it would after a paragraph:

```````````````````````````````` example --leave-link-reference-definitions
- [a]: /a

  b
- c
.
<ul>
<li>b</li>
<li>c</li>
</ul>
````````````````````````````````

CommonMark output writes such a definition without a blank line after it, to keep the list tight.  If the definition doesn't have a title, and the next line begins with `"`, `'` or `(`, CommonMark output escapes that character, so that the line isn't read as the definition's title:

```````````````````````````````` example --leave-link-reference-definitions -t commonmark
- [a]: /a

  "b"
- c
.
- [a]: /a
  \"b"
- c
````````````````````````````````

## Output

HTML output doesn't write definitions, with or without [`--sourcepos`](sourcepos.html):

```````````````````````````````` example --leave-link-reference-definitions --sourcepos
- [a]: /a
- b [a]
.
<ul data-sourcepos="1:1-2:7">
<li data-sourcepos="1:1-1:9"></li>
<li data-sourcepos="2:1-2:7">b <a data-sourcepos="2:5-2:7" href="/a">a</a></li>
</ul>
````````````````````````````````

CommonMark output writes each definition with its label, destination and title.  It writes the label with whitespace collapsed and with its case kept, and the title in double quotes:

```````````````````````````````` example --leave-link-reference-definitions -t commonmark
[Foo   Bar]:
  /url
  'title'

[foo bar]
.
[Foo Bar]: /url "title"

[foo bar](/url "title")
````````````````````````````````

CommonMark output still writes each link with its destination and title, not as a reference to the definition.

In XML output, a definition is a `link_reference_definition` element.  Its `label`, `destination` and `title` attributes hold the label, as CommonMark output writes it, and the destination and title.  With `--sourcepos`, it has a `sourcepos` attribute like any other element.  A definition's source position runs from its `[` to the end of its last line, and a container that ends with a definition covers it:

```````````````````````````````` example --leave-link-reference-definitions --sourcepos -t xml
> Quoted.
>
> [a]:
> /url "title"
.
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE document SYSTEM "CommonMark.dtd">
<document sourcepos="1:1-4:14" xmlns="http://commonmark.org/xml/1.0">
  <block_quote sourcepos="1:1-4:14">
    <paragraph sourcepos="1:3-1:9">
      <text sourcepos="1:3-1:9" xml:space="preserve">Quoted.</text>
    </paragraph>
    <link_reference_definition sourcepos="3:3-4:14" label="a" destination="/url" title="title" />
  </block_quote>
</document>
````````````````````````````````

In the AST, a definition is a [`NodeValue::LinkReferenceDefinition`](https://docs.rs/comrak/latest/comrak/nodes/enum.NodeValue.html#variant.LinkReferenceDefinition), without children.  Its [`NodeLinkReferenceDefinition`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeLinkReferenceDefinition.html) holds:

* `label`: the label, with whitespace collapsed and its case kept;
* `normalized_label`: the label with whitespace collapsed and case folded, which Comrak matches links against;
* `url`: the destination; and,
* `title`: the title.

A link or image that uses a definition records that definition's `normalized_label` in [`NodeLink`](https://docs.rs/comrak/latest/comrak/nodes/struct.NodeLink.html)'s `reference`, with or without the option.  A link resolved by a [`broken_link_callback`](https://docs.rs/comrak/latest/comrak/options/struct.Parse.html#structfield.broken_link_callback) records its normalised label in `reference` too, though it doesn't have a definition node.

## Interactions

With [footnotes](../extensions/footnotes.html), Comrak moves a footnote definition to the end of the document, and a link reference definition in it moves with it.  The `parse.leave_footnote_definitions` option, which doesn't have a command-line flag, keeps footnote definitions where they appear instead:

```````````````````````````````` example --leave-link-reference-definitions -e footnotes -t commonmark
x[^1]

[^1]: [a]: /b
    [a]

after
.
x[^1]

after

[^1]:
    [a]: /b
    
    [a](/b)
````````````````````````````````

With [description lists](../extensions/description-lists.html), a definition between two description items is a child of the description list:

```````````````````````````````` example --leave-link-reference-definitions -e description-lists -t xml
Term
: Details

[a]: /a

Term 2
: Details 2
.
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE document SYSTEM "CommonMark.dtd">
<document xmlns="http://commonmark.org/xml/1.0">
  <description_list>
    <description_item tight="true">
      <description_term>
        <paragraph>
          <text xml:space="preserve">Term</text>
        </paragraph>
      </description_term>
      <description_details>
        <paragraph>
          <text xml:space="preserve">Details</text>
        </paragraph>
      </description_details>
    </description_item>
    <link_reference_definition label="a" destination="/a" title="" />
    <description_item tight="true">
      <description_term>
        <paragraph>
          <text xml:space="preserve">Term 2</text>
        </paragraph>
      </description_term>
      <description_details>
        <paragraph>
          <text xml:space="preserve">Details 2</text>
        </paragraph>
      </description_details>
    </description_item>
  </description_list>
</document>
````````````````````````````````

[link reference definition]: https://spec.commonmark.org/0.31.2/#link-reference-definitions
