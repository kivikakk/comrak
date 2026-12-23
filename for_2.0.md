# Changes to make in 2.0

## Maths delimiters as enums

`NodeMath` has two bools for three states: `dollar_math` (false for code maths)
and `latex` (meaningless when `dollar_math` is false). `NodeMathBlock` has
`latex`.

Replace them with enums:

* `NodeMath`: one field covering dollars, LaTeX and code, replacing
  `dollar_math` and `latex`.
* `NodeMathBlock`: one field covering dollars and LaTeX, replacing `latex`.
  (Code doesn't apply, since a maths code block is a `NodeValue::CodeBlock`.)

## Deprecated options

* Remove `render.ignore_empty_links`; superseded by `parse.ignore_empty_links`.
