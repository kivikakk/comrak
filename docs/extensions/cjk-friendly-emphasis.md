---
title: CJK-friendly emphasis
with_thanks_to:
  - https://github.com/tats-u/markdown-cjk-friendly
---

CJK-friendly emphasis recognises emphasis in Chinese, Japanese and Korean (CJK) text that CommonMark's rules leave as literal text.  CommonMark decides whether a run of `*` or `_` can open or close emphasis by looking at the characters on either side of it.  CJK text doesn't put spaces between words, and often has punctuation just inside the emphasis, like the `。` here.  As a result, CommonMark doesn't recognise the closing `**`:

```````````````````````````````` example
**この文は重要です。**但这句话并不重要。
.
<p>**この文は重要です。**但这句话并不重要。</p>
````````````````````````````````

With the extension, the closing `**` is recognised:

```````````````````````````````` example -e cjk-friendly-emphasis
**この文は重要です。**但这句话并不重要。
.
<p><strong>この文は重要です。</strong>但这句话并不重要。</p>
````````````````````````````````

The extension implements the [CommonMark CJK-friendly amendments][specification], a proposed revision of CommonMark ([commonmark-spec#650](https://github.com/commonmark/commonmark-spec/issues/650)).  The amendments only change how delimiter runs next to CJK characters are parsed; text in other languages is parsed as in CommonMark.  This page summarises the amendments and describes how they work with the rest of Comrak; the [specification] has the exact rules, and its [ranges.md](https://github.com/tats-u/markdown-cjk-friendly/blob/main/ranges.md) lists the characters in each class it defines.

To enable CJK-friendly emphasis, pass `-e cjk-friendly-emphasis` on the command line, or set `extension.cjk_friendly_emphasis` in the options struct.  Comrak added the extension in 0.41.0 ([#582](https://github.com/kivikakk/comrak/pull/582)).

## Syntax

The amendments change CommonMark's definitions of a [left-flanking delimiter run] and a [right-flanking delimiter run], and its rules for when `_` can open emphasis.  In summary:

* punctuation that is also a [CJK character], like `。` and `「`, no longer stops a delimiter run from opening or closing emphasis;
* other punctuation next to a delimiter run doesn't stop it either, when a CJK character is on the run's other side; and,
* a variation selector after a CJK character or a punctuation mark is treated as part of that character.

### CJK punctuation

A delimiter run may close emphasis right after CJK punctuation, whatever follows it:

```````````````````````````````` example -e cjk-friendly-emphasis
これは**私のやりたかったこと。**だからするの。
.
<p>これは<strong>私のやりたかったこと。</strong>だからするの。</p>
````````````````````````````````

Likewise, it may open emphasis right before CJK punctuation, whatever precedes it:

```````````````````````````````` example -e cjk-friendly-emphasis
太郎は**「こんにちわ」**といった
.
<p>太郎は<strong>「こんにちわ」</strong>といった</p>
````````````````````````````````

### Other punctuation

Next to other punctuation, a delimiter run may still open or close emphasis when a CJK character is on its other side.  Here, `)` is inside the emphasis, and Hangul is outside it:

```````````````````````````````` example -e cjk-friendly-emphasis
**스크립트(script)**라고
.
<p><strong>스크립트(script)</strong>라고</p>
````````````````````````````````

Here, `¥` is inside the emphasis, and a kanji is outside it:

```````````````````````````````` example -e cjk-friendly-emphasis
税込**¥10,000**で入手できます。
.
<p>税込<strong>¥10,000</strong>で入手できます。</p>
````````````````````````````````

The same applies next to a link or a code span, since their brackets and backticks are punctuation:

```````````````````````````````` example -e cjk-friendly-emphasis
**[製品ほげ](./product-foo)**と**[製品ふが](./product-bar)**をお試しください

先頭の**`コード`も注意。**
.
<p><strong><a href="./product-foo">製品ほげ</a></strong>と<strong><a href="./product-bar">製品ふが</a></strong>をお試しください</p>
<p>先頭の<strong><code>コード</code>も注意。</strong></p>
````````````````````````````````

### Symbols and emoji

Symbols from CJK blocks, like `㊗`, are CJK characters, but characters shown as emoji by default, like `😀`, aren't:

```````````````````````````````` example -e cjk-friendly-emphasis
a**㊗**a

a**😀**a
.
<p>a<strong>㊗</strong>a</p>
<p>a**😀**a</p>
````````````````````````````````

### Variation selectors

A variation selector picks a variant form of the character before it, and isn't visible itself.  The amendments treat a CJK character followed by a variation selector as the CJK character alone.  In this example, `羽` is followed by U+FE00, and `葛` by U+E0100:

```````````````````````````````` example -e cjk-friendly-emphasis
羽︀**()a**a

葛󠄀**()a**a
.
<p>羽︀<strong>()a</strong>a</p>
<p>葛󠄀<strong>()a</strong>a</p>
````````````````````````````````

### Underscores

The amendments don't change CommonMark's rule that `_` can't close emphasis inside a word.  Between two CJK characters, `_` is inside a word, so use `*` there instead:

```````````````````````````````` example -e cjk-friendly-emphasis
_あ。_あ

*あ。*あ
.
<p>_あ。_あ</p>
<p><em>あ。</em>あ</p>
````````````````````````````````

The one change to `_` is that it may open emphasis after a punctuation mark followed by a variation selector, as it may after the punctuation mark alone.  In this example, `。` is followed by U+FE01:

```````````````````````````````` example -e cjk-friendly-emphasis
正體字。︁_Traditional._
.
<p>正體字。︁<em>Traditional.</em></p>
````````````````````````````````

### Other text

Text without CJK characters is parsed as in CommonMark:

```````````````````````````````` example -e cjk-friendly-emphasis
**foo.**bar
.
<p>**foo.**bar</p>
````````````````````````````````

## Output

The extension only changes which delimiter runs open and close emphasis.  HTML output, XML output and the AST are the same as for any other emphasis.

CommonMark output doesn't depend on the extension.  Where CommonMark alone wouldn't recognise the emphasis, Comrak writes the character next to the delimiter run as a numeric character reference: the CommonMark view of [example 2](#example-2) has `&#20294;` for `但`.  Output written this way is parsed the same with or without the extension.

## Interactions

Comrak applies the amended rules to every delimiter run that uses flanking, not only to emphasis.  The extension changes [strikethrough](strikethrough.html) the same way:

```````````````````````````````` example -e cjk-friendly-emphasis -e strikethrough
a~~a()~~あ
.
<p>a<del>a()</del>あ</p>
````````````````````````````````

It changes [highlight](highlight.html) and [insert](insert.html) too:

```````````````````````````````` example -e cjk-friendly-emphasis -e highlight -e insert
a==a()==あ

a++a()++あ
.
<p>a<mark>a()</mark>あ</p>
<p>a<ins>a()</ins>あ</p>
````````````````````````````````

The extension doesn't change [superscript, subscript](superscript-subscript.html) or [spoilers](spoiler.html), since punctuation doesn't affect their flanking.

With [`--smart`](../options/smart.html), Comrak decides whether a quotation mark opens or closes a quotation by its flanking.  The amended rules apply to quotation marks too.  Without the extension, the second quotation mark here is written as an opening one:

```````````````````````````````` example --smart
이것은 "테스트(test)"입니다
.
<p>이것은 “테스트(test)“입니다</p>
````````````````````````````````

With the extension, it's written as a closing one:

```````````````````````````````` example -e cjk-friendly-emphasis --smart
이것은 "테스트(test)"입니다
.
<p>이것은 “테스트(test)”입니다</p>
````````````````````````````````

A quotation mark directly after a CJK character is still written as a closing one, as it is directly after a Latin letter:

```````````````````````````````` example -e cjk-friendly-emphasis --smart
これは"テスト。"です
.
<p>これは”テスト。”です</p>
````````````````````````````````

## Differences from the specification

The [specification]'s repository includes test cases, with the expected output of its own implementations for markdown-it, micromark and marked.  Comrak's HTML output is the same on all of them.  The extension also doesn't change Comrak's output for any example in the CommonMark spec, as the specification requires.  Comrak's ranges of CJK characters follow the specification's Unicode 18 revision.

The [interactions](#interactions) with highlight, insert and smart punctuation are Comrak's own: the specification only covers emphasis and strikethrough.

## Regressions

The following examples guard against regressions.

Emphasis closed by a delimiter run after a variation selector is written to CommonMark so that it's parsed back the same ([#977](https://github.com/kivikakk/comrak/pull/977)):

```````````````````````````````` example -e cjk-friendly-emphasis -e insert
6*1+︀*6
.
<p>6<em>1+︀</em>6</p>
````````````````````````````````

[CJK character]: https://github.com/tats-u/markdown-cjk-friendly/blob/main/specification.md#cjk-character
[left-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#left-flanking-delimiter-run
[right-flanking delimiter run]: https://spec.commonmark.org/0.31.2/#right-flanking-delimiter-run
[specification]: https://github.com/tats-u/markdown-cjk-friendly/blob/main/specification.md
