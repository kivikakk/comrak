use std::cell::OnceCell;
use std::num::NonZeroUsize;

use crate::matchers::heex_inline_mark_matcher;
use crate::scanners;
use crate::strings;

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
    /// A function or module component tag, with its name (e.g., ".form", "Component").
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

#[derive(Clone, Debug)]
pub(crate) struct Scan {
    skip: usize,
    state: State,
}

#[derive(Clone, Debug)]
enum State {
    Directive,
    MultilineComment,
    Expression(usize),
    Element {
        name: String,
        depth: usize,
        tag: Option<Tag>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Tag {
    Attributes,
    Quote(u8),
    Expression(usize),
}

impl Scan {
    pub(crate) fn open(s: &str) -> Option<(HeexNode, Scan)> {
        let (node, skip, state) = if s.starts_with("<%!--") {
            (HeexNode::MultilineComment, 5, State::MultilineComment)
        } else if s.starts_with("<%#") {
            (HeexNode::Comment, 3, State::Directive)
        } else if s.starts_with("<%") {
            (HeexNode::Directive, 2, State::Directive)
        } else if s.starts_with('{') {
            (HeexNode::Expression, 1, State::Expression(1))
        } else {
            let name = &s[1..=scanners::phoenix_opening_tag(s)?];
            (
                HeexNode::Tag(name.to_string()),
                1 + name.len(),
                State::Element {
                    name: name.to_string(),
                    depth: 1,
                    tag: Some(Tag::Attributes),
                },
            )
        };
        Some((node, Scan { skip, state }))
    }

    pub(crate) fn feed(&mut self, s: &str) -> Option<usize> {
        let mut pos = std::mem::take(&mut self.skip);
        match self.state {
            State::Directive => scanners::phoenix_directive_end(&s[pos..]).map(|end| pos + end),
            State::MultilineComment => {
                scanners::phoenix_multiline_comment_end(&s[pos..]).map(|end| pos + end)
            }
            State::Expression(ref mut depth) => {
                expression_end(&s[pos..], depth).map(|end| pos + end)
            }
            State::Element {
                ref name,
                ref mut depth,
                ref mut tag,
            } => loop {
                let rest = &s[pos..];
                match tag {
                    Some(t) => {
                        let (end, closed) = t.feed(rest)?;
                        pos += end;
                        *tag = None;
                        if closed {
                            *depth -= 1;
                            if *depth == 0 {
                                return Some(pos);
                            }
                        }
                    }
                    None => {
                        let (range, end, open) = scanners::phoenix_element_token(rest)?;
                        pos += end;
                        if rest[range] == **name {
                            if open {
                                *depth += 1;
                                *tag = Some(Tag::Attributes);
                            } else {
                                *depth -= 1;
                                if *depth == 0 {
                                    return Some(pos);
                                }
                            }
                        }
                    }
                }
            },
        }
    }

    pub(crate) fn closer(&self) -> String {
        match self.state {
            State::Directive => "%>".to_string(),
            State::MultilineComment => "--%>".to_string(),
            State::Expression(depth) => "}".repeat(depth),
            State::Element {
                ref name,
                depth,
                tag,
            } => {
                let close = format!("</{name}>");
                let mut closers = vec![close; depth];
                if let Some(tag) = tag {
                    closers[0] = tag.closer();
                }
                closers.join("\n")
            }
        }
    }
}

impl Tag {
    pub(crate) fn feed(&mut self, s: &str) -> Option<(usize, bool)> {
        let mut pos = 0;
        loop {
            let rest = &s[pos..];
            match self {
                Tag::Attributes => {
                    let (end, token) = scanners::phoenix_tag_token(rest)?;
                    pos += end;
                    match token {
                        b'>' => return Some((pos, false)),
                        b'/' => return Some((pos, true)),
                        b'{' => *self = Tag::Expression(1),
                        quote => *self = Tag::Quote(quote),
                    }
                }
                Tag::Quote(quote) => {
                    pos += if *quote == b'"' {
                        scanners::phoenix_double_quote_end(rest)
                    } else {
                        scanners::phoenix_single_quote_end(rest)
                    }?;
                    *self = Tag::Attributes;
                }
                Tag::Expression(depth) => {
                    pos += expression_end(rest, depth)?;
                    *self = Tag::Attributes;
                }
            }
        }
    }

    fn closer(self) -> String {
        match self {
            Tag::Attributes => "/>".to_string(),
            Tag::Quote(quote) => format!("{}/>", quote as char),
            Tag::Expression(depth) => format!("{}/>", "}".repeat(depth)),
        }
    }
}

fn expression_end(s: &str, depth: &mut usize) -> Option<usize> {
    let mut pos = 0;
    loop {
        let (end, open) = scanners::phoenix_expression_brace(&s[pos..])?;
        pos += end;
        if open {
            *depth += 1;
        } else {
            *depth -= 1;
            if *depth == 0 {
                return Some(pos);
            }
        }
    }
}

impl HeexNode {
    pub(crate) fn is_directive(&self) -> bool {
        matches!(
            self,
            HeexNode::Directive | HeexNode::Comment | HeexNode::MultilineComment
        )
    }
}

pub(crate) fn opens_block(line: &str, in_paragraph: bool) -> Option<(HeexNode, Scan)> {
    let (node, scan) = Scan::open(line)?;
    let opens = node.is_directive()
        || match scan.clone().feed(line) {
            None => true,
            Some(end) => {
                strings::is_blank_to_line_end(&line[end..])
                    && !(in_paragraph && node == HeexNode::Expression)
            }
        };
    opens.then_some((node, scan))
}

type End = Option<NonZeroUsize>;

#[derive(Clone, Copy, Default)]
struct Ends {
    expression: End,
    tag: End,
    directive: End,
    multiline_comment: End,
}

#[derive(Default)]
pub(crate) struct InlineEnds(OnceCell<Marks>);

impl InlineEnds {
    pub(crate) fn end(&self, input: &str, start: usize) -> Option<usize> {
        let rest = &input[start..];
        let Some((node, scan)) = Scan::open(rest) else {
            return scanners::phoenix_closing_tag(rest).map(|len| start + len);
        };
        let ends = self
            .0
            .get_or_init(|| Marks::new(input))
            .from(start + scan.skip);
        match node {
            HeexNode::Directive | HeexNode::Comment => ends.directive,
            HeexNode::MultilineComment => ends.multiline_comment,
            HeexNode::Expression => ends.expression,
            HeexNode::Tag(..) => ends.tag,
        }
        .map(NonZeroUsize::get)
    }
}

struct Marks {
    positions: Vec<usize>,
    ends: Vec<Ends>,
}

impl Marks {
    fn new(input: &str) -> Self {
        let bytes = input.as_bytes();
        let positions: Vec<usize> = heex_inline_mark_matcher()
            .iter(bytes)
            .filter(|&pos| {
                !(matches!(bytes[pos], b'{' | b'}') && pos > 0 && bytes[pos - 1] == b'\\')
            })
            .collect();
        let mut marks = Marks {
            ends: vec![Ends::default(); positions.len()],
            positions,
        };
        let mut quote_ends: [End; 2] = [None; 2];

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
                quote @ (b'"' | b'\'') => {
                    let kind = usize::from(quote == b'"');
                    let closed = after(quote_ends[kind]);
                    quote_ends[kind] = NonZeroUsize::new(pos + 1);
                    Ends {
                        tag: closed.tag,
                        ..next
                    }
                }
                b'>' => Ends {
                    tag: NonZeroUsize::new(pos + 1),
                    ..next
                },
                b'%' if bytes.get(pos + 1) == Some(&b'>') => Ends {
                    directive: NonZeroUsize::new(pos + 2),
                    ..next
                },
                b'-' if bytes[pos..].starts_with(b"--%>") => Ends {
                    multiline_comment: NonZeroUsize::new(pos + 4),
                    ..next
                },
                b'%' | b'-' => next,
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
