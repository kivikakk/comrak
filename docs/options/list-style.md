---
title: CommonMark list style
---

`--list-style` (`render.list_style`) sets the [bullet list marker] that CommonMark output writes for every item in a [bullet list]: `dash` for `-`, the default, `plus` for `+`, or `star` for `*`.  In the API, the values are `ListStyleType::Dash`, `ListStyleType::Plus` and `ListStyleType::Star`.  The option applies to CommonMark output only (`-t commonmark`).

By default, CommonMark output writes `-`, whichever marker the input uses:

```````````````````````````````` example -t commonmark
* one
* two
.
- one
- two
````````````````````````````````

With `--list-style plus`, it writes `+`:

```````````````````````````````` example -t commonmark --list-style plus
* one
* two
.
+ one
+ two
````````````````````````````````

HTML and XML output don't change.  The AST doesn't change either: `NodeList::bullet_char` is the marker in the input.  [cmark-gfm](https://github.com/github/cmark-gfm) doesn't have an equivalent option, and its CommonMark output always writes `-`.  Comrak added `--list-style` in 0.14.0 ([#229](https://github.com/kivikakk/comrak/pull/229)).

## Bullets

CommonMark output writes the same marker for bullet lists at every level of nesting.  [Ordered lists][ordered list] keep their delimiter, `.` or `)`:

```````````````````````````````` example -t commonmark --list-style star
- one
  + two
    1) three
.
* one
  * two
    1) three
````````````````````````````````

In the input, changing the bullet list marker starts a new list.  CommonMark output writes every list with the same marker, and writes an HTML comment between two adjacent lists to keep them apart:

```````````````````````````````` example -t commonmark --list-style plus
* a
+ b
- c
.
+ a

<!-- end list -->

+ b

<!-- end list -->

+ c
````````````````````````````````

## Thematic breaks

Comrak writes a different marker if the chosen one would make an item's first line a [thematic break].  That can happen when an item starts with an [indented code block] whose first line consists of the marker's character and spaces.  CommonMark output usually writes a code block like that as a [fenced code block], which can't form a thematic break:

```````````````````````````````` example -t commonmark --list-style star
-     * *
.
* ```
  * *
  ```
````````````````````````````````

With [`--default-info-string`](default-info-string.html), CommonMark output writes the code block indented, so that it doesn't get the default info string when the output is read.  Since `*     * *` would be a thematic break, Comrak writes `-` instead of `*`:

```````````````````````````````` example -t commonmark --list-style star --default-info-string rust
-     * *
.
-     * *
````````````````````````````````

With `--list-style dash`, Comrak likewise writes `*` instead of `-`.  A `+` can't form a thematic break, so Comrak always writes `+` with `--list-style plus`.

## Interactions

With [task lists](../extensions/tasklist.html), a [task list item](../extensions/tasklist.html#task-list-item) is written with the chosen marker, followed by its [task list item marker](../extensions/tasklist.html#task-list-item-marker):

```````````````````````````````` example -t commonmark --list-style plus -e tasklist
- [ ] a
- [x] b
.
+ [ ] a
+ [x] b
````````````````````````````````

With [OFM callouts](../extensions/ofm-callouts.html), a callout's title can start with several bullet list markers, each opening an empty list nested in the last.  Comrak writes the chosen marker and another one in turn, so that the title doesn't become a thematic break when it's read back:

```````````````````````````````` example -t commonmark --list-style star -e ofm-callouts
> [!note] - + -
.
> [!note] * - * 
````````````````````````````````

The other marker is `-`, or `*` when the chosen one is `-`.

[bullet list]: https://spec.commonmark.org/0.31.2/#bullet-list
[bullet list marker]: https://spec.commonmark.org/0.31.2/#bullet-list-marker
[fenced code block]: https://spec.commonmark.org/0.31.2/#fenced-code-blocks
[indented code block]: https://spec.commonmark.org/0.31.2/#indented-code-blocks
[ordered list]: https://spec.commonmark.org/0.31.2/#ordered-list
[thematic break]: https://spec.commonmark.org/0.31.2/#thematic-breaks
