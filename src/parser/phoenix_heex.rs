use std::cell::OnceCell;
use std::num::NonZeroUsize;

use crate::matchers::heex_inline_mark_matcher;
use crate::scanners;

/// Represents the type of Phoenix HEEx node.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum HeexNode {
    /// A directive like `<% %>` or `<%= %>`.
    Directive,
    /// A comment like `<%# %>`.
    Comment,
    /// A multiline comment like `<%!-- --%>`.
    MultilineComment,
    /// An expression like `{ }`.
    Expression,
    /// A tag or component with a name (e.g., "div", ".form", "Component").
    Tag(String),
}

/// The metadata of a Phoenix HEEx block-level element.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct NodeHeexBlock {
    /// The literal contents of the Phoenix block element, including delimiters.
    pub literal: String,
    /// The type of HEEx node.
    pub node: HeexNode,
}

impl NodeHeexBlock {
    /// Create a new `NodeHeexBlock` with the given literal content and node type.
    pub fn new(literal: impl Into<String>, node: HeexNode) -> Self {
        NodeHeexBlock {
            literal: literal.into(),
            node,
        }
    }
}

type End = Option<NonZeroUsize>;

#[derive(Clone, Copy, Default)]
struct Ends {
    expression: End,
    tag: End,
    directive: End,
    comment: End,
    multiline_comment: End,
}

#[derive(Default)]
pub(crate) struct InlineEnds(OnceCell<Marks>);

impl InlineEnds {
    pub(crate) fn end(&self, input: &str, start: usize) -> Option<usize> {
        let rest = &input[start..];
        let bytes = rest.as_bytes();

        let end = if bytes.starts_with(b"{") {
            self.from(input, start + 1).expression
        } else if bytes.starts_with(b"<%") && bytes.len() >= 4 {
            match bytes[2] {
                b'!' if bytes.len() >= 7 => {
                    if !bytes.starts_with(b"<%!--") {
                        return None;
                    }
                    self.from(input, start + 5).multiline_comment
                }
                b'#' => self.from(input, start + 3).comment,
                _ => self.from(input, start + 2).directive,
            }
        } else if let Some(name_len) = scanners::phoenix_opening_tag(rest) {
            self.from(input, start + 1 + name_len).tag
        } else {
            return scanners::phoenix_closing_tag(rest).map(|len| start + len);
        };

        end.map(NonZeroUsize::get)
    }

    fn from(&self, input: &str, pos: usize) -> Ends {
        self.0.get_or_init(|| Marks::new(input)).from(pos)
    }
}

struct Marks {
    positions: Vec<usize>,
    ends: Vec<Ends>,
}

impl Marks {
    fn new(input: &str) -> Self {
        let bytes = input.as_bytes();
        let positions: Vec<usize> = heex_inline_mark_matcher().iter(bytes).collect();
        let mut marks = Marks {
            ends: vec![Ends::default(); positions.len()],
            positions,
        };
        let mut string_ends: [End; 2] = [None; 2];

        for i in (0..marks.positions.len()).rev() {
            let pos = marks.positions[i];
            let next = marks.ends.get(i + 1).copied().unwrap_or_default();
            let after = |end: End| end.map_or_else(Ends::default, |end| marks.from(end.get()));

            marks.ends[i] = match bytes[pos] {
                b'{' => {
                    let closed = after(next.expression);
                    Ends {
                        expression: closed.expression,
                        tag: closed.tag,
                        ..next
                    }
                }
                b'}' => Ends {
                    expression: NonZeroUsize::new(pos + 1),
                    ..next
                },
                byte @ (b'"' | b'\'') => {
                    let kind = usize::from(byte == b'"');
                    let closed = after(string_ends[kind]);
                    let escaped = bytes[..pos]
                        .iter()
                        .rev()
                        .take_while(|&&b| b == b'\\')
                        .count()
                        % 2
                        == 1;
                    if !escaped {
                        string_ends[kind] = NonZeroUsize::new(pos + 1);
                    }
                    Ends {
                        expression: closed.expression,
                        tag: closed.tag,
                        directive: closed.directive,
                        ..next
                    }
                }
                b'>' => Ends {
                    tag: NonZeroUsize::new(pos + 1),
                    ..next
                },
                b'%' => match bytes.get(pos + 1) {
                    Some(b'>') => Ends {
                        directive: NonZeroUsize::new(pos + 2),
                        comment: NonZeroUsize::new(pos + 2),
                        ..next
                    },
                    Some(_) => Ends {
                        comment: marks.from(pos + 2).comment,
                        ..next
                    },
                    None => next,
                },
                b'-' => Ends {
                    multiline_comment: match (bytes.get(pos + 1), bytes.get(pos + 2)) {
                        (Some(b'-'), Some(b'%')) if bytes.get(pos + 3) == Some(&b'>') => {
                            NonZeroUsize::new(pos + 4)
                        }
                        (Some(b'-'), Some(b'%')) | (Some(b'-'), None) | (None, _) => None,
                        (Some(b'-'), Some(_)) => marks.from(pos + 3).multiline_comment,
                        (Some(_), _) => marks.from(pos + 2).multiline_comment,
                    },
                    ..next
                },
                _ => unreachable!(),
            };
        }

        marks
    }

    fn from(&self, pos: usize) -> Ends {
        let i = self.positions.partition_point(|&mark| mark < pos);
        self.ends.get(i).copied().unwrap_or_default()
    }
}
