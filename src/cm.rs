#[cfg(feature = "grid_table")]
use std::cell::Cell;
use std::cmp::{max, min};
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write};
use std::iter;
use std::mem;
use std::ptr;
use std::rc::Rc;
use std::str;

use finl_unicode::categories::CharacterCategories;

use crate::Arena;
use crate::arena_tree::NodeEdge;
use crate::ctype::{isalpha, isdigit, ispunct, ispunct_char, isspace};
use crate::entity;
use crate::nodes::{
    Ast, AstNode, CalloutFold, ListDelimType, ListType, Node, NodeAlert, NodeBlockDirective,
    NodeCallout, NodeCodeBlock, NodeHeading, NodeHtmlBlock, NodeLink, NodeLinkReferenceDefinition,
    NodeList, NodeMath, NodeMathBlock, NodeTaskItem, NodeValue, NodeWikiLink, TableAlignment,
};
use crate::parser::AutolinkType;
#[cfg(all(feature = "phoenix_heex", feature = "attributes"))]
use crate::parser::attributes;
use crate::parser::inlines::cjk::FlankingCheckHelper;
use crate::parser::options::{Extension, Options, Plugins, WikiLinksMode};
#[cfg(feature = "phoenix_heex")]
use crate::parser::phoenix_heex::{self, HeexNode, NodeHeexBlock, Scan};
#[cfg(feature = "shortcodes")]
use crate::parser::shortcodes::{self, NodeShortCode};
use crate::parser::{CODE_INDENT, TAB_STOP, block_ids, is_math_block_fence};
use crate::scanners;
use crate::strings::{Case, ltrim_slice, rtrim_slice, trim_slice, trim_start_match};
use crate::{node_matches, strings};

#[cfg(feature = "grid_table")]
mod grid_table;

const LAZY_PREFIX_THRESHOLD: usize = 64;

const THEMATIC_BREAK_LENGTH: usize = 3;

const MERGED_RUN_DEPTH: usize = 3;
const SUPERSCRIPT_DEPTH: usize = 8;

/// Formats an AST as CommonMark, modified by the given options.
pub fn format_document(root: Node<'_>, options: &Options, output: &mut dyn Write) -> fmt::Result {
    // Formatting an ill-formed AST might lead to invalid output. However, we don't want to pay for
    // validation in normal workflow. As a middleground, we validate the AST in debug builds. See
    // https://github.com/kivikakk/comrak/issues/371.
    #[cfg(debug_assertions)]
    root.validate().unwrap_or_else(|e| {
        panic!("The document to format is ill-formed: {:?}", e);
    });

    format_document_with_plugins(root, options, output, &Plugins::default())
}

/// Formats an AST as CommonMark, modified by the given options. Accepts custom plugins.
pub fn format_document_with_plugins(
    root: Node<'_>,
    options: &Options,
    output: &mut dyn Write,
    _plugins: &Plugins,
) -> fmt::Result {
    if !options.render.experimental_minimize_commonmark {
        return format_internal(root, options, output);
    }

    let mut result = String::new();
    format_internal(root, options, &mut result)?;
    minimize_commonmark(&mut result, options);

    output.write_str(&result)
}

// Doesn't honour experimental_minimize_commonmark.
fn format_internal(root: Node<'_>, options: &Options, output: &mut dyn Write) -> fmt::Result {
    let Some(delimiter) = options
        .extension
        .front_matter_delimiter
        .as_deref()
        .filter(|_| !writes_front_matter(root, options))
    else {
        return CommonMarkFormatter::new(root, options, output).format(root);
    };

    let mut guard = FrontMatterGuard {
        output,
        delimiter,
        first_line: Some(String::new()),
    };
    CommonMarkFormatter::new(root, options, &mut guard).format(root)?;
    guard.flush_first_line()
}

fn writes_front_matter(root: Node<'_>, options: &Options) -> bool {
    root.first_child()
        .is_some_and(|node| match node.data().value {
            NodeValue::FrontMatter(ref front_matter) => {
                front_matter_holds(node, front_matter, options)
            }
            _ => false,
        })
}

fn front_matter_holds(node: Node<'_>, front_matter: &str, options: &Options) -> bool {
    node.previous_sibling().is_none()
        && node
            .parent()
            .is_some_and(|parent| node_matches!(parent, NodeValue::Document))
        && options
            .extension
            .front_matter_delimiter
            .as_deref()
            .and_then(|delimiter| strings::split_off_front_matter(front_matter, delimiter))
            == Some((front_matter, ""))
}

struct FrontMatterGuard<'w, 'd> {
    output: &'w mut dyn Write,
    delimiter: &'d str,
    first_line: Option<String>,
}

impl FrontMatterGuard<'_, '_> {
    fn flush_first_line(&mut self) -> fmt::Result {
        let Some(first_line) = self.first_line.take() else {
            return Ok(());
        };
        if strings::opens_front_matter(&first_line, self.delimiter) {
            self.output.write_char('\n')?;
        }
        self.output.write_str(&first_line)
    }
}

impl Write for FrontMatterGuard<'_, '_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let Some(first_line) = &mut self.first_line else {
            return self.output.write_str(s);
        };
        first_line.push_str(s);
        if s.contains(['\r', '\n']) {
            self.flush_first_line()
        } else {
            Ok(())
        }
    }
}

struct CommonMarkFormatter<'a, 'o, 'c, 'w> {
    node: Node<'a>,
    options: &'o Options<'c>,
    output: &'w mut dyn Write,
    /// Buffer used by wrapping implementation; flushed on newline or wrapping
    /// event.
    wrap_buffer: String,
    /// The last two bytes written (to output or wrap_buffer).
    window: Vec<u8>,
    /// Contains some assortment of:
    ///
    /// * "> " when formatting within a blockquote.
    /// * " "*n when formatting within a list item (n≥2).
    /// * "    " when formatting within a fenced code block.
    /// * "    " when formatting within a footnote definition.
    /// * "> " when formatting within an alert.
    ///
    /// A prefix when non-empty is therefore guaranteed to have a length of at
    /// least two. This is relevant in write_prefix.
    prefix: String,
    column: usize,
    need_cr: u8,
    last_breakable: Breakable,
    begin_line: bool,
    begin_content: bool,
    no_linebreaks: bool,
    in_tight_list_item: bool,
    emphasis_delims: Vec<char>,
    last_emphasis: Option<(Node<'a>, char)>,
    encoded_end: Option<Node<'a>>,
    #[cfg(feature = "grid_table")]
    grid_table_indent: usize,
    #[cfg(feature = "grid_table")]
    grid_area: Rc<Cell<Option<usize>>>,
    custom_escape: Option<fn(Node<'a>, char) -> bool>,
    in_table: bool,
    lazy_continuations: bool,
    lazy_line: bool,
    width: usize,
    footnote_ix: u32,
    analysis: Rc<Analysis<'a>>,
    escape_after_footnote_reference: bool,
    escape_title_after_definition: bool,
    after_dollar_math: bool,
    after_backtick_task_marker: bool,
    raw_block_open: bool,
    line_bullets: usize,
    strikethrough_depth: usize,
    after_tildes: bool,
    after_underscores: bool,
    prefaces_table: bool,
    tildes_written: Vec<bool>,
    ol_stack: Vec<usize>,
    lacks_term: Vec<bool>,
    allow_wrap: bool,
    callout_title_depth: usize,
    callout_title_state_stack: Vec<(bool, bool, Breakable, bool, u8)>,
    escape_braces: bool,
    tag_closes_on_line: bool,
    directive_depth: usize,
}

#[derive(Clone, Copy, Default)]
struct Breakable {
    at: usize,
    run: usize,
}

struct Analysis<'a> {
    #[cfg(feature = "grid_table")]
    root: Node<'a>,
    footnote_labels: HashSet<String>,
    footnote_references: HashSet<String>,
    footnote_spans: [HashSet<String>; 4],
    directive_fences: HashMap<*const AstNode<'a>, usize>,
    blanks: Blanks<'a>,
    links_holding_links: HashSet<*const AstNode<'a>>,
    rebulleted_lists: HashSet<*const AstNode<'a>>,
    encoded_autolinks: HashMap<*const AstNode<'a>, String>,
}

impl<'a> Analysis<'a> {
    fn new(root: Node<'a>, options: &Options) -> Self {
        let (links_holding_links, encoded_autolinks) =
            links_holding_links(root, &options.extension);
        let footnote_spans = if options.extension.footnotes {
            spanned_footnote_names(root)
        } else {
            Default::default()
        };
        let footnote_references = if options.parse.leave_footnote_definitions {
            referenced_footnote_names(root)
        } else {
            HashSet::new()
        };
        let mut unwrapped =
            unlabelled_footnote_definitions(root, options, &footnote_spans, &footnote_references);
        unwrapped.extend(unwritten_block_directives(root, options));
        let directive_fences = if options.extension.block_directive {
            directive_fences(root, &unwrapped)
        } else {
            HashMap::new()
        };
        let blanks = Blanks::new(
            root,
            options.extension.ofm_comments,
            options.ignores_empty_links(),
            unwrapped,
        );
        let rebulleted_lists = rebulleted_lists(root, options, &blanks);
        Analysis {
            #[cfg(feature = "grid_table")]
            root,
            footnote_labels: if options.extension.footnotes {
                written_footnote_labels(root, options, &footnote_spans, &footnote_references)
            } else {
                HashSet::new()
            },
            footnote_references,
            footnote_spans,
            directive_fences,
            blanks,
            links_holding_links,
            rebulleted_lists,
            encoded_autolinks,
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Escaping {
    Literal,
    Normal,
    Url,
    Title,
    WikilinkUrl,
}

impl Write for CommonMarkFormatter<'_, '_, '_, '_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.output(s, false, Escaping::Literal)
    }
}

impl<'a, 'o, 'c, 'w> CommonMarkFormatter<'a, 'o, 'c, 'w> {
    fn new(root: Node<'a>, options: &'o Options<'c>, output: &'w mut dyn Write) -> Self {
        Self::within(Rc::new(Analysis::new(root, options)), root, options, output)
    }

    fn within(
        analysis: Rc<Analysis<'a>>,
        node: Node<'a>,
        options: &'o Options<'c>,
        output: &'w mut dyn Write,
    ) -> Self {
        CommonMarkFormatter {
            node,
            options,
            output,
            wrap_buffer: String::new(),
            window: Vec::with_capacity(2),
            prefix: String::new(),
            column: 0,
            need_cr: 0,
            last_breakable: Breakable::default(),
            begin_line: true,
            begin_content: true,
            no_linebreaks: false,
            in_tight_list_item: false,
            emphasis_delims: vec![],
            last_emphasis: None,
            encoded_end: None,
            #[cfg(feature = "grid_table")]
            grid_table_indent: 0,
            #[cfg(feature = "grid_table")]
            grid_area: Rc::default(),
            custom_escape: None,
            in_table: false,
            lazy_continuations: false,
            lazy_line: false,
            width: options.render.width,
            footnote_ix: 0,
            analysis,
            escape_after_footnote_reference: false,
            escape_title_after_definition: false,
            after_dollar_math: false,
            after_backtick_task_marker: false,
            raw_block_open: false,
            line_bullets: 0,
            strikethrough_depth: 0,
            after_tildes: false,
            after_underscores: false,
            prefaces_table: false,
            tildes_written: vec![],
            ol_stack: vec![],
            lacks_term: vec![],
            allow_wrap: options.render.width > 0 && !options.render.hardbreaks,
            escape_braces: false,
            tag_closes_on_line: false,
            directive_depth: 0,
            callout_title_depth: 0,
            callout_title_state_stack: Vec::new(),
        }
    }

    /// Writes to self.output, or self.buffer if we're wrapping output, and
    /// update self.window.
    fn write(&mut self, s: &str) -> fmt::Result {
        if s.is_empty() {
            return Ok(());
        }
        self.after_dollar_math = false;
        // We maintain a window size of 2 bytes at most.
        if s.len() > 1 {
            self.window.clear();
            self.window.extend_from_slice(&s.as_bytes()[s.len() - 2..]);
        } else {
            assert_eq!(s.len(), 1);
            if self.window.len() == 2 {
                self.window.remove(0);
            } else {
                assert!(self.window.len() < 2);
            }
            self.window.push(s.as_bytes()[0]);
        }

        let last_was_cr = self.window.last() == Some(&b'\n');

        if self.width == 0 {
            self.output.write_str(s)?;
        } else if last_was_cr {
            // Can flush.
            self.output.write_str(&self.wrap_buffer)?;
            self.output.write_str(s)?;
            self.wrap_buffer.clear();
        } else {
            self.wrap_buffer.push_str(s);
        }

        if last_was_cr {
            self.column = 0;
            self.begin_line = true;
            self.begin_content = true;
            self.last_breakable = Breakable::default();
            self.tag_closes_on_line = false;
        }

        Ok(())
    }

    fn write_prefix(&mut self) -> fmt::Result {
        if self.prefix.is_empty() {
            return Ok(());
        }
        if self.width == 0 {
            self.output.write_str(&self.prefix)?;
        } else {
            self.wrap_buffer.push_str(&self.prefix);
        }
        self.window.clear();
        self.window
            .extend_from_slice(&self.prefix.as_bytes()[self.prefix.len().saturating_sub(2)..]);
        Ok(())
    }

    fn breaks_safely(&mut self) -> bool {
        let Breakable { at, ref mut run } = self.last_breakable;
        let (head, rest) = self.wrap_buffer.as_bytes().split_at(at);
        let rest = &rest[1..];
        *run += rest[*run..].iter().take_while(|&&b| b == rest[0]).count();
        !self.tag_closes_on_line
            && !matches!(head.last(), Some(b'>' | b'}'))
            && starts_line_safely(rest, *run)
    }

    fn output(&mut self, s: &str, wrap: bool, escaping: Escaping) -> fmt::Result {
        let bytes = s.as_bytes();
        self.after_tildes &= s.is_empty();
        self.after_underscores &= s.is_empty();
        let wrap = self.allow_wrap && wrap && !self.no_linebreaks;

        if self.in_tight_list_item && self.need_cr > 1 {
            self.need_cr = 1;
        }
        self.escape_title_after_definition &= self.need_cr < 2;

        let mut last_crs_consume = self
            .window
            .iter()
            .rev()
            .take_while(|&&b| b == b'\n')
            .count();
        while self.need_cr > 0 {
            if self.window.is_empty() {
                // nvm
            } else if last_crs_consume > 0 {
                last_crs_consume -= 1;
                if self.need_cr > 1 {
                    self.write_prefix()?;
                    self.column = self.prefix.chars().count();
                }
            } else {
                self.write("\n")?;
                if self.need_cr > 1 {
                    self.write_prefix()?;
                    self.column = self.prefix.chars().count();
                }
            }
            self.need_cr -= 1;
            self.line_bullets = 0;
        }
        self.raw_block_open &= s.is_empty();

        let mut it = s.char_indices();

        while let Some((mut i, c)) = it.next() {
            if escaping == Escaping::Literal && c == '\r' && bytes.get(i + 1) == Some(&b'\n') {
                continue;
            }

            if self.begin_line {
                if self.lazy_line {
                    let indent = self.lazy_indent();
                    if self.width == 0 {
                        self.output.write_str(&indent)?;
                    } else {
                        self.wrap_buffer.push_str(&indent);
                    }
                    self.column = indent.chars().count();
                } else {
                    self.write_prefix()?;
                    self.column = self.prefix.chars().count();
                }
            }
            self.lazy_line = false;

            let encodes_pipe = c == '|'
                && (escaping == Escaping::WikilinkUrl
                    || (escaping == Escaping::Normal && self.options.extension.spoiler));
            if self.custom_escape.is_some_and(|f| f(self.node, c)) && !encodes_pipe {
                let backslashes = bytes[..i].iter().rev().take_while(|&&b| b == b'\\').count();
                if escaping == Escaping::Literal && self.in_table && backslashes % 2 == 1 {
                    self.write("\\")?;
                }
                self.write("\\")?;
            }

            if c == ' ' && wrap {
                if !self.begin_line {
                    let last_nonspace = self.wrap_buffer.len();
                    self.write(" ")?;
                    self.column += 1;
                    self.begin_line = false;
                    self.begin_content = false;
                    while bytes.get(i + 1) == Some(&(b' ')) {
                        (i, _) = it.next().unwrap();
                    }
                    if i + 1 == bytes.len()
                        || starts_line_safely(&bytes[i + 1..], leading_run(&bytes[i + 1..]))
                    {
                        self.last_breakable = Breakable {
                            at: last_nonspace,
                            run: 0,
                        };
                    }
                }
            } else if escaping == Escaping::Literal {
                if (bytes[i] == b'\n' || bytes[i] == b'\r') && self.callout_title_depth > 0 {
                    self.write(" ")?;
                    self.column += 1;
                } else if bytes[i] == b'\n' || bytes[i] == b'\r' {
                    self.write("\n")?;
                    self.lazy_line = self.lazy_prefix();
                } else {
                    let cs = char::to_string(&c);
                    self.write(&cs)?;
                    self.column += cs.chars().count();
                    self.begin_line = false;
                    self.begin_content = self.begin_content && isdigit(bytes[i]);
                }
            } else {
                self.outc(c, escaping, &s[i + c.len_utf8()..])?;
                self.begin_line = false;
                self.begin_content = self.begin_content && isdigit(bytes[i]);
            }

            self.escape_after_footnote_reference = false;
            self.escape_title_after_definition = false;

            if self.width > 0
                && self.column > self.width
                && !self.begin_line
                && self.last_breakable.at > 0
                && self.breaks_safely()
            {
                self.output
                    .write_str(self.wrap_buffer[..self.last_breakable.at].trim_end_matches(' '))?;
                self.output.write_str("\n")?;
                strings::remove_from_start(&mut self.wrap_buffer, self.last_breakable.at + 1);
                if self.lazy_prefix() {
                    let indent = self.lazy_indent();
                    self.wrap_buffer.insert_str(0, &indent);
                } else {
                    self.wrap_buffer.insert_str(0, &self.prefix);
                }
                self.column = self.wrap_buffer.chars().count();
                self.last_breakable = Breakable::default();
                self.begin_line = false;
                self.begin_content = false;
            }
        }
        Ok(())
    }

    fn outc(&mut self, c: char, escaping: Escaping, rest: &str) -> fmt::Result {
        let follows_digit = self.window.last().is_some_and(|&b| isdigit(b));
        let edges_line = self.begin_line
            || self.begin_content
            || match rest.as_bytes().first() {
                Some(&b) => matches!(b, b'\n' | b'\r'),
                None => !node_matches!(self.node, NodeValue::Text(..)),
            };

        let marks_block = rest.is_empty()
            && matches!(c, '\t' | '\x0b' | '\x0c')
            && (c != '\t' || !self.begin_line)
            && self.marks_block(self.analysis.blanks.following_content(self.node));

        let nextb = match rest.as_bytes().first() {
            Some(&b) => b,
            None if escaping == Escaping::Normal => self.next_inline_first_byte(),
            None => 0,
        };

        let begins_entity = c == '&' && (isalpha(nextb) || nextb == b'#');

        let needs_escaping = (c as u64) < 0x80
            && escaping != Escaping::Literal
            && ((escaping == Escaping::Normal
                && (matches!(c, '\0' | '\n' | '\r')
                    || (edges_line && matches!(c, '\t' | '\x0b' | '\x0c') && !marks_block)
                    || c == '*'
                    || c == '_'
                    || c == '['
                    || c == ']'
                    || c == '#'
                    || c == '<'
                    || c == '>'
                    || c == '\\'
                    || c == '`'
                    || c == '~'
                    || c == '!'
                    || (self.options.extension.superscript && c == '^')
                    || (c == '^' && rest.is_empty() && self.caret_opens_inline_footnote())
                    || (self.options.extension.spoiler && c == '|')
                    || (self.options.extension.highlight && c == '=')
                    || (self.options.extension.insert && c == '+')
                    || (self.options.extension.autolink && c == '@')
                    || (self.options.extension.autolink
                        && ((c == ':' && nextb == b'/')
                            || (c == '.' && self.window.eq_ignore_ascii_case(b"ww"))))
                    || ((self.options.extension.math_dollars
                        || self.options.extension.math_dollars_block
                        || self.options.extension.math_code)
                        && c == '$')
                    || (self.options.extension.ofm_comments && c == '%' && nextb == b'%')
                    || (c == '&' && isalpha(nextb))
                    || (c == '{'
                        && (self.escape_braces || phoenix_heex(&self.options.extension)))
                    || (self.escape_after_footnote_reference && matches!(c, '(' | '[' | ':'))
                    || (self.escape_title_after_definition && matches!(c, '"' | '\'' | '('))
                    || (c == ':' && self.colon_begins_shortcode(rest))
                    || (self.after_dollar_math && c.is_ascii_digit())
                    || (self.options.parse.smart
                        && (matches!(c, '\'' | '"')
                            || (matches!(c, '-' | '.')
                                && (nextb == c as u8
                                    || self.window.last() == Some(&(c as u8))))))
                    || (c == '!' && nextb == 0x5b)
                    || (self.begin_content
                        && c == ':'
                        && (self.options.extension.description_lists
                            || (self.options.extension.block_directive
                                && self.colons_fence_directive(rest))))
                    || (self.begin_content
                        && (c == '-' || c == '+' || c == '=')
                        && !follows_digit)
                    || (self.begin_content
                        && (c == '.' || c == ')')
                        && follows_digit
                        && (nextb == 0 || isspace(nextb)))))
                || (escaping == Escaping::Url
                    && (c == '`'
                        || c == '<'
                        || c == '>'
                        || c == ' '
                        || c.is_ascii_control()
                        || c == '\\'
                        || c == ')'
                        || c == '('
                        || begins_entity))
                || (escaping == Escaping::Title
                    && (c == '`'
                        || c == '<'
                        || c == '>'
                        || c == '"'
                        || c == '\\'
                        || c == '\n'
                        || c == '\r'
                        || begins_entity))
                || (escaping == Escaping::WikilinkUrl
                    && (c == '\\'
                        || c == '['
                        || c == ']'
                        || c == '|'
                        || c == '\n'
                        || c == '\r'
                        || begins_entity)));

        if needs_escaping {
            // (c as u64) < 256 is implied.
            let out = if begins_entity && escaping != Escaping::Normal {
                "&amp;".to_string()
            } else if c == '|'
                && (self.in_table || self.prefaces_table)
                && matches!(escaping, Escaping::WikilinkUrl | Escaping::Normal)
            {
                "&#124;".to_string()
            } else if c == '\0' {
                "\u{fffd}".to_string()
            } else if escaping == Escaping::Url && (c == ' ' || c.is_ascii_control()) {
                format!("%{:02X}", c as u8)
            } else if c == '`' && self.after_backtick_task_marker {
                "&#96;".to_string()
            } else if c == '[' && self.options.extension.math_latex {
                "&#91;".to_string()
            } else if c == '(' && self.options.extension.math_latex {
                "&#40;".to_string()
            } else if ispunct_char(c) {
                format!("\\{}", c)
            } else {
                format!("&#{};", c as u8)
            };
            self.write(&out)?;
            self.column += out.chars().count();
        } else if c == '\u{feff}' && escaping == Escaping::Normal && self.window.is_empty() {
            let out = "&#65279;";
            self.write(out)?;
            self.column += out.chars().count();
        } else {
            let cs = char::to_string(&c);
            self.write(&cs)?;
            self.column += cs.chars().count();
        }

        Ok(())
    }

    fn colons_fence_directive(&self, rest: &str) -> bool {
        let after = rest.trim_start_matches(':');
        let run = 1 + rest.len() - after.len();
        let line_ends = match after.trim_start_matches([' ', '\t']).as_bytes().first() {
            Some(&b) => matches!(b, b'\n' | b'\r'),
            None => self
                .analysis
                .blanks
                .following_content(self.node)
                .is_none_or(|next| node_matches!(next, NodeValue::SoftBreak)),
        };
        let extends = after.is_empty() && !line_ends;
        (run >= 3 || extends) && (!line_ends || self.directive_depth > 0)
    }

    fn next_inline_first_byte(&self) -> u8 {
        self.analysis
            .blanks
            .following_content(self.node)
            .map_or(0, |next| match &next.data().value {
                NodeValue::Text(text) => text.as_bytes().first().copied().unwrap_or(0),
                NodeValue::Escaped if self.backslashed_char(next).is_some() => b'\\',
                NodeValue::Escaped => next.collect_text().as_bytes().first().copied().unwrap_or(0),
                NodeValue::CommentInline(_) => b'%',
                #[cfg(feature = "shortcodes")]
                NodeValue::ShortCode(nsc) if self.writes_shortcode(next, nsc) => b':',
                _ => 0,
            })
    }

    #[cfg(feature = "shortcodes")]
    fn colon_begins_shortcode(&self, rest: &str) -> bool {
        if !self.options.extension.shortcodes {
            return false;
        }
        let len = shortcodes::name_len(rest);
        let named = || NodeShortCode::resolve(&rest[..len]).is_some();
        match rest.as_bytes().get(len) {
            Some(&b) => b == b':' && named(),
            None => match self.next_inline_first_byte() {
                b':' => named(),
                b => shortcodes::names(b),
            },
        }
    }

    #[cfg(not(feature = "shortcodes"))]
    fn colon_begins_shortcode(&self, _rest: &str) -> bool {
        false
    }

    fn cr(&mut self) {
        if self.callout_title_depth > 0 {
            return;
        }
        self.need_cr = max(self.need_cr, 1);
    }

    fn blankline(&mut self) {
        if self.callout_title_depth > 0 {
            return;
        }
        self.need_cr = max(self.need_cr, if self.raw_block_open { 1 } else { 2 });
    }

    /// Encode an info string for single-line title output in code fences,
    /// block directive fences, or alert titles.
    ///
    /// Re-escapes `&` and `\` to counteract the parser's `unescape_html`
    /// and `unescape` passes, encodes newlines as character references to
    /// keep the output single-line without altering the value, and optionally
    /// encodes `:` as `&#58;` (for directive fences, since the scanner
    /// rejects literal colons before unescaping).
    fn write_title_info(
        &mut self,
        info: &str,
        escape_colon: bool,
        escape_brace: bool,
    ) -> fmt::Result {
        for c in info.chars() {
            match c {
                '\n' => {
                    write!(self, "&#10;")?;
                }
                '\r' => {
                    write!(self, "&#13;")?;
                }
                '&' => {
                    write!(self, "&amp;")?;
                }
                '\\' => {
                    write!(self, "\\\\")?;
                }
                ':' if escape_colon => {
                    write!(self, "&#58;")?;
                }
                '{' if escape_brace => {
                    write!(self, "\\{{")?;
                }
                _ => {
                    write!(self, "{}", c)?;
                }
            }
        }
        Ok(())
    }

    fn format(&mut self, root: Node<'a>) -> fmt::Result {
        enum Phase {
            Pre,
            Post,
        }
        let mut stack = vec![(root, Phase::Pre)];

        while let Some((node, phase)) = stack.pop() {
            match phase {
                Phase::Pre => {
                    if self.format_node(node, true)? {
                        stack.push((node, Phase::Post));
                        let mut definitions = vec![];
                        for ch in node.reverse_children() {
                            if self.writes_footnote_definition(ch) {
                                definitions.push(ch);
                                continue;
                            }
                            if self.analysis.blanks.is_empty_paragraph(ch) {
                                stack.push((ch, Phase::Pre));
                                continue;
                            }
                            let swallows = match ch.data().value {
                                NodeValue::FootnoteDefinition(..) => ch
                                    .reverse_children()
                                    .find(|&block| !self.analysis.blanks.is_empty_paragraph(block))
                                    .is_some_and(stays_open),
                                _ => stays_open(ch),
                            };
                            if swallows {
                                stack.push((ch, Phase::Pre));
                            }
                            stack.extend(definitions.drain(..).map(|d| (d, Phase::Pre)));
                            if !swallows {
                                stack.push((ch, Phase::Pre));
                            }
                        }
                        stack.extend(definitions.into_iter().map(|d| (d, Phase::Pre)));
                    }
                }
                Phase::Post => {
                    self.format_node(node, false)?;
                }
            }
        }

        if !self.wrap_buffer.is_empty() {
            self.output.write_str(&self.wrap_buffer)?;
        }
        if !self.window.is_empty() && self.window.last() != Some(&b'\n') {
            self.output.write_str("\n")?;
        }
        Ok(())
    }

    fn format_node(&mut self, node: Node<'a>, entering: bool) -> Result<bool, fmt::Error> {
        self.node = node;

        let parent_node = node.parent();
        if (entering && node.data().value.block() && node.previous_sibling().is_some())
            || (!entering && node_matches!(node, NodeValue::List(..)))
        {
            self.in_tight_list_item = parent_node.is_some_and(tight_container);
        }

        let delimits_nothing = is_emphasis_delimiter_node(&node.data().value)
            && !is_starred(node)
            && (self.analysis.blanks.writes_nothing(node) || self.edges_strikethrough(node));
        if delimits_nothing || self.notes_inline(node) {
            return Ok(true);
        }

        match node.data().value {
            NodeValue::Document => (),
            NodeValue::FrontMatter(ref fm) => self.format_front_matter(node, fm, entering)?,
            NodeValue::BlockQuote => self.format_block_quote(entering)?,
            NodeValue::List(..) => self.format_list(node, entering)?,
            NodeValue::Item(..) => self.format_item(node, entering)?,
            NodeValue::DescriptionList => self.format_description_list(node, entering)?,
            NodeValue::DescriptionItem(..) => self.format_description_item(node, entering),
            NodeValue::DescriptionTerm => (),
            NodeValue::DescriptionDetails => self.format_description_details(node, entering)?,
            NodeValue::Heading(ref nh) => self.format_heading(nh, node, entering)?,
            NodeValue::CodeBlock(ref ncb) => self.format_code_block(node, ncb, entering)?,
            NodeValue::HtmlBlock(ref nhb) => self.format_html_block(nhb, entering)?,
            #[cfg(feature = "phoenix_heex")]
            NodeValue::HeexBlock(ref nhb) => self.format_heex_block(node, nhb, entering)?,
            NodeValue::ThematicBreak(..) => self.format_thematic_break(node, entering)?,
            NodeValue::LinkReferenceDefinition(ref nlrd) => {
                self.format_link_reference_definition(node, nlrd, entering)?
            }
            NodeValue::Paragraph => self.format_paragraph(entering),
            NodeValue::Text(ref literal) => self.format_text(literal, node, entering)?,
            NodeValue::LineBreak => self.format_line_break(entering)?,
            NodeValue::SoftBreak => self.format_soft_break(entering)?,
            NodeValue::Code(ref code) => self.format_code(node, &code.literal, entering)?,
            NodeValue::HtmlInline(ref literal) => {
                self.format_html_inline(node, literal, entering)?
            }
            #[cfg(feature = "phoenix_heex")]
            NodeValue::HeexInline(ref literal) => {
                self.format_heex_inline(node, literal, entering)?
            }
            NodeValue::Raw(ref literal) => self.format_raw(literal, entering)?,
            NodeValue::Strong(..) => self.format_emphasis(node, entering, true)?,
            NodeValue::Emph(..) => self.format_emphasis(node, entering, false)?,
            NodeValue::TaskItem(ref nti) => self.format_task_item(nti, node, entering)?,
            NodeValue::Strikethrough(..) => self.format_strikethrough(entering)?,
            NodeValue::Highlight => self.format_highlight(entering)?,
            NodeValue::Insert => self.format_insert(entering)?,
            NodeValue::Superscript => self.format_superscript()?,
            NodeValue::Link(ref nl) => return self.format_link(node, nl, entering),
            NodeValue::Image(ref nl) => self.format_image(node, nl, entering)?,
            #[cfg(feature = "shortcodes")]
            NodeValue::ShortCode(ref ne) => self.format_shortcode(node, ne, entering)?,
            NodeValue::Table(..) | NodeValue::TableRow(..) if !self.options.extension.table => (),
            NodeValue::TableCell if !self.options.extension.table => {
                self.format_paragraph(entering)
            }
            NodeValue::Table(..) => self.format_table(node, entering),
            NodeValue::TableRow(..) => self.format_table_row(node, entering)?,
            NodeValue::TableCell => self.format_table_cell(node, entering)?,
            #[cfg(feature = "grid_table")]
            NodeValue::GridTable(..) | NodeValue::GridTableRow(..)
                if !self.options.extension.grid_table => {}
            #[cfg(feature = "grid_table")]
            NodeValue::GridTable(..) => {
                self.format_grid_table(node)?;
                return Ok(false);
            }
            #[cfg(feature = "grid_table")]
            NodeValue::GridTableRow(..) => unreachable!(),
            #[cfg(feature = "grid_table")]
            NodeValue::GridTableCell(..) => (),
            NodeValue::FootnoteDefinition(ref nfd) => {
                self.format_footnote_definition(node, &nfd.name, entering)?
            }
            NodeValue::FootnoteReference(ref nfr) => {
                self.format_footnote_reference(&nfr.name, entering)?
            }
            NodeValue::MultilineBlockQuote(..) => self.format_block_quote(entering)?,
            NodeValue::Escaped => {
                self.format_escaped(node, Escaping::Normal)?;
                return Ok(false);
            }
            NodeValue::Math(ref math) => self.format_math(math, node, entering)?,
            NodeValue::MathBlock(ref math) => self.format_math_block(node, math, entering)?,
            NodeValue::WikiLink(ref nl) => return self.format_wikilink(node, nl, entering),
            NodeValue::Underline => self.format_underline(entering)?,
            NodeValue::Subscript => self.format_subscript(entering)?,
            NodeValue::SpoileredText => self.format_spoiler()?,
            NodeValue::EscapedTag(net) => self.format_escaped_tag(net)?,
            NodeValue::Alert(ref alert) => self.format_alert(alert, entering)?,
            NodeValue::Callout(ref nc) => self.format_callout(node, nc, entering)?,
            NodeValue::CalloutTitle => self.format_callout_title(node, entering)?,
            NodeValue::Subtext => self.format_subtext(entering)?,
            NodeValue::BlockDirective(ref nbd) => {
                self.format_block_directive(node, nbd, entering)?
            }
            NodeValue::BlockId(ref n) => {
                if entering {
                    if self.options.extension.ofm_block_ids && block_ids::is_id(&n.name) {
                        write!(self, "^{}", n.name)?;
                    } else {
                        self.output("\\^", false, Escaping::Literal)?;
                        self.output(&n.name, false, Escaping::Normal)?;
                    }
                }
            }
            NodeValue::CommentInline(ref comment) => {
                if entering && !self.analysis.blanks.is_empty(node) {
                    write!(self, "%%{}%%", comment.literal)?;
                }
            }
            NodeValue::MultilineComment(ref comment) => {
                if entering
                    && self.options.extension.ofm_comments
                    && multiline_comment_holds(&comment.literal)
                {
                    let first_in_list_item = self.analysis.blanks.follows_marker(node);
                    if !first_in_list_item {
                        self.blankline();
                    }
                    write!(self, "%%{}", comment.literal)?;
                    if comment.closed || self.written_after(node) {
                        if !comment.literal.contains(['\n', '\r']) {
                            self.cr();
                        }
                        write!(self, "%%")?;
                    }
                    let glued = self
                        .analysis
                        .blanks
                        .next_block(node)
                        .is_none_or(|next| node_matches!(next, NodeValue::Paragraph));
                    if glued {
                        self.begin_content = true;
                    } else {
                        self.blankline();
                    }
                }
            }
        };
        Ok(true)
    }

    fn format_front_matter(
        &mut self,
        node: Node<'a>,
        front_matter: &str,
        entering: bool,
    ) -> fmt::Result {
        if entering && front_matter_holds(node, front_matter, self.options) {
            self.output(front_matter, false, Escaping::Literal)?;
            self.cr();
        }
        Ok(())
    }

    fn format_block_quote(&mut self, entering: bool) -> fmt::Result {
        if entering {
            write!(self, "> ")?;
            self.begin_content = true;
            write!(self.prefix, "> ")?;
        } else {
            self.leave_quote()?;
        }
        Ok(())
    }

    fn leave_quote(&mut self) -> fmt::Result {
        let continues_lazily = self.node.parent().is_some_and(tight_container)
            && ends_in_paragraph(self.node)
            && self
                .analysis
                .blanks
                .next_block(self.node)
                .is_some_and(|next| node_matches!(next, NodeValue::Paragraph));
        if continues_lazily {
            self.in_tight_list_item = false;
            self.blankline();
            self.output("", false, Escaping::Literal)?;
        }
        let new_len = self.prefix.len() - 2;
        self.prefix.truncate(new_len);
        let merges = self.node.parent().is_some_and(tight_container)
            && self
                .analysis
                .blanks
                .next_block(self.node)
                .is_some_and(|next| {
                    node_matches!(
                        next,
                        NodeValue::BlockQuote
                            | NodeValue::MultilineBlockQuote(..)
                            | NodeValue::Alert(..)
                            | NodeValue::Callout(..)
                    )
                });
        if merges {
            self.need_cr = 1;
            write!(self, "<!-- end list -->")?;
        }
        self.blankline();
        Ok(())
    }

    fn format_list(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        let ol_start = match node.data().value {
            NodeValue::List(NodeList {
                list_type: ListType::Ordered,
                start,
                ..
            }) => Some(start),
            _ => None,
        };

        if entering {
            if let Some(start) = ol_start {
                self.ol_stack.push(start);
            }
            let interrupts = self
                .analysis
                .blanks
                .previous_block(node)
                .is_some_and(|previous| node_matches!(previous, NodeValue::Paragraph));
            if interrupts
                && node
                    .first_child()
                    .is_some_and(|item| self.bare_bullets(item) == 1)
            {
                self.in_tight_list_item = false;
                self.blankline();
            }
        } else {
            if ol_start.is_some() {
                self.ol_stack.pop();
            }

            let separated =
                self.analysis
                    .blanks
                    .next_block(node)
                    .is_some_and(|next| match next.data().value {
                        NodeValue::CodeBlock(..) | NodeValue::List(..) => true,
                        NodeValue::HtmlBlock(ref nhb) => {
                            nhb.literal.starts_with(' ')
                                && node.last_child().is_some_and(|item| {
                                    self.bare_bullets(item) > 0
                                        || self.opens_with_indented_code(item)
                                })
                        }
                        _ => false,
                    });
            if separated {
                self.cr();
                write!(self, "<!-- end list -->")?;
            }
            self.blankline();
        }
        Ok(())
    }

    fn line_start(&self, node: Node<'a>) -> Option<LineStart> {
        if self.no_linebreaks {
            let opens_title_paragraph = self.callout_title_depth > 0
                && node
                    .parent()
                    .is_some_and(|parent| node_matches!(parent, NodeValue::Paragraph));
            return self
                .text_line_start(node)
                .filter(|start| opens_title_paragraph && matches!(start, LineStart::Block));
        }
        self.text_line_start(node)
    }

    fn edges_strikethrough(&self, node: Node<'a>) -> bool {
        let struck = |node: Node<'a>| node_matches!(node, NodeValue::Strikethrough(..));
        struck(node)
            && node.parent().is_some_and(struck)
            && (self.analysis.blanks.previous_content(node).is_none()
                || self.analysis.blanks.following_content(node).is_none())
    }

    fn ends_table(&self, node: Node<'a>) -> bool {
        let fills_first_line = self.analysis.blanks.previous_content(node).is_none()
            && self.analysis.blanks.line_end(node);
        fills_first_line
            && node
                .parent()
                .filter(|parent| match parent.data().value {
                    NodeValue::Paragraph => true,
                    NodeValue::Heading(ref nh) => self.writes_setext(nh, parent),
                    _ => false,
                })
                .and_then(|block| self.analysis.blanks.previous_block(block))
                .is_some_and(|previous| node_matches!(previous, NodeValue::Table(..)))
            && !node
                .following_siblings()
                .flat_map(|sibling| sibling.descendants())
                .any(|later| node_matches!(later, NodeValue::SpoileredText))
    }

    fn ends_continuation_line(&self, node: Node<'a>) -> bool {
        matches!(self.text_line_start(node), Some(LineStart::Continuation))
            && self.analysis.blanks.line_end(node)
    }

    fn fills_header_cell(&self, node: Node<'a>) -> bool {
        let heads = node
            .parent()
            .filter(|cell| node_matches!(cell, NodeValue::TableCell))
            .and_then(|cell| cell.parent())
            .is_some_and(|row| {
                node_matches!(
                    row,
                    NodeValue::TableRow(crate::nodes::NodeTableRow { header: true, .. })
                )
            });
        heads
            && self.analysis.blanks.previous_content(node).is_none()
            && self.analysis.blanks.following_content(node).is_none()
    }

    fn text_line_start(&self, node: Node<'a>) -> Option<LineStart> {
        self.analysis
            .blanks
            .line_start(node, |line_break| self.writes_line_ending(line_break))
    }

    fn writes_line_ending(&self, line_break: Node<'a>) -> bool {
        line_break
            .descendants()
            .filter(|node| node_matches!(node, NodeValue::SoftBreak | NodeValue::LineBreak))
            .any(|node| !self.skips_soft_break(node) && !self.writes_entity(node))
    }

    fn skips_soft_break(&self, soft_break: Node<'a>) -> bool {
        !self.options.render.hardbreaks
            && node_matches!(soft_break, NodeValue::SoftBreak)
            && self
                .analysis
                .blanks
                .led_block(soft_break)
                .is_some_and(|block| !follows_task_marker(block))
    }

    fn writes_entity(&self, line_break: Node<'a>) -> bool {
        let hard =
            self.options.render.hardbreaks || node_matches!(line_break, NodeValue::LineBreak);
        if hard {
            self.analysis.blanks.ends_emphasis(line_break)
        } else {
            self.analysis.blanks.edges_emphasis(line_break)
        }
    }

    fn ends_list_items(&self, block: Node<'a>) -> bool {
        let mut ended = block;
        let mut at = block;
        while self.analysis.blanks.next_block(at).is_none() {
            match at.parent() {
                Some(parent) if self.analysis.blanks.unwraps(parent) => at = parent,
                Some(parent)
                    if node_matches!(
                        parent,
                        NodeValue::Item(..)
                            | NodeValue::TaskItem(..)
                            | NodeValue::List(..)
                            | NodeValue::DescriptionDetails
                            | NodeValue::DescriptionItem(..)
                            | NodeValue::DescriptionList
                    ) =>
                {
                    ended = parent;
                    at = parent;
                }
                Some(parent) if node_matches!(parent, NodeValue::FootnoteDefinition(..)) => {
                    return true;
                }
                Some(parent) if node_matches!(parent, NodeValue::BlockDirective(..)) => break,
                _ => return false,
            }
        }
        !ended.same_node(block)
    }

    fn written_after(&self, node: Node<'a>) -> bool {
        node.ancestors().any(|ancestor| {
            ancestor.next_sibling().is_some()
                || (node_matches!(ancestor, NodeValue::BlockDirective(..))
                    && !self.analysis.blanks.unwraps(ancestor))
        })
    }

    fn writes_backslash(&self, node: Node<'a>) -> bool {
        node_matches!(node, NodeValue::LineBreak) && !self.analysis.blanks.trails_block(node)
    }

    fn blank_line_follows(&self, block: Node<'a>) -> bool {
        node_matches!(block, NodeValue::Paragraph)
            && !(self.analysis.blanks.next_block(block).is_some()
                && block.parent().is_some_and(tight_container))
            && !block
                .parent()
                .is_some_and(|parent| node_matches!(parent, NodeValue::DescriptionTerm))
    }

    fn following_html_block_indent(&self, item: Node<'a>) -> usize {
        if item.next_sibling().is_some() {
            return 0;
        }
        let next = item
            .parent()
            .and_then(|list| self.analysis.blanks.next_block(list));
        match next {
            Some(next) => match next.data().value {
                NodeValue::HtmlBlock(ref nhb) => {
                    nhb.literal.bytes().take_while(|&b| b == b' ').count()
                }
                _ => 0,
            },
            None => 0,
        }
    }

    fn opens_with_indented_code(&self, item: Node<'a>) -> bool {
        item.first_child()
            .is_some_and(|first| match first.data().value {
                NodeValue::CodeBlock(ref ncb) => self.writes_indented_code(first, ncb),
                _ => false,
            })
    }

    fn opens_below_marker(&self, item: Node<'a>) -> bool {
        !node_matches!(item, NodeValue::TaskItem(..))
            && item.first_child().is_none_or(|first| {
                self.analysis.blanks.is_empty_paragraph(first) || starts_after_blank_line(first)
            })
    }

    fn bare_bullets(&self, item: Node<'a>) -> usize {
        if self.opens_below_marker(item) {
            return 1;
        }
        let nested = item
            .first_child()
            .and_then(|first| match first.data().value {
                NodeValue::List(ref nl) if nl.list_type == ListType::Bullet => first.first_child(),
                _ => None,
            });
        match nested.map(|nested| self.bare_bullets(nested)) {
            Some(bullets) if bullets > 0 => bullets + 1,
            _ => 0,
        }
    }

    fn format_item(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        let parent = match node.parent().unwrap().data().value {
            NodeValue::List(ref nl) => nl.clone(),
            _ => unreachable!(),
        };

        let mut listmarker = String::new();
        let min_width = if self.opens_with_indented_code(node) {
            0
        } else {
            self.following_html_block_indent(node) + 1
        };

        let marker_width = if parent.list_type == ListType::Bullet {
            if self.bare_bullets(node) == 1 {
                2
            } else {
                min_width.max(2)
            }
        } else {
            let list_number = if let Some(last_stack) = self.ol_stack.last_mut() {
                let list_number = *last_stack;
                if entering {
                    *last_stack += 1;
                    list_number
                } else {
                    list_number - 1
                }
            } else {
                match node.data().value {
                    NodeValue::Item(ref ni) => ni.start,
                    NodeValue::TaskItem(_) => parent.start,
                    _ => unreachable!(),
                }
            };
            let list_delim = parent.delimiter;
            write!(
                listmarker,
                "{}{} ",
                list_number,
                if list_delim == ListDelimType::Paren {
                    ")"
                } else {
                    "."
                }
            )?;
            let mut current_len = listmarker.len();

            let ol_width = if self.opens_with_indented_code(node) || self.opens_below_marker(node) {
                0
            } else {
                self.options.render.ol_width.min(12).max(min_width)
            };
            while current_len < ol_width {
                write!(listmarker, " ").unwrap();
                current_len += 1;
            }

            listmarker.len()
        };

        if entering {
            if parent.list_type == ListType::Bullet {
                let style = char::from(self.options.render.list_style as u8);
                let rebulleted = node.parent().is_some_and(|list| {
                    self.analysis
                        .rebulleted_lists
                        .contains(&ptr::from_ref(list))
                });
                let style = match style {
                    '-' if rebulleted => '*',
                    _ if rebulleted => '-',
                    _ => style,
                };
                let bullet = match style {
                    _ if self.callout_title_depth == 0 || self.line_bullets % 2 == 0 => style,
                    '-' => '*',
                    _ => '-',
                };
                write!(self, "{}{}", bullet, " ".repeat(marker_width - 1)).unwrap();
                self.line_bullets = if self.bare_bullets(node) > 1 {
                    self.line_bullets + 1
                } else {
                    0
                };
                if self.line_bullets == THEMATIC_BREAK_LENGTH - 1 {
                    self.cr();
                    self.line_bullets = 0;
                }
            } else {
                self.write_str(&listmarker)?;
            }
            self.begin_content = true;
            for _ in 0..marker_width {
                write!(self.prefix, " ")?;
            }
        } else {
            let new_len = if self.prefix.len() > marker_width {
                self.prefix.len() - marker_width
            } else {
                0
            };
            self.prefix.truncate(new_len);
            if !parent.tight && node.next_sibling().is_some() {
                self.blankline();
            } else {
                self.cr();
            }
        }

        Ok(())
    }

    fn format_description_list(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        if entering {
            self.lacks_term.push(true);
        } else {
            self.lacks_term.pop();
            let joins =
                self.analysis
                    .blanks
                    .next_block(node)
                    .is_some_and(|next| match next.data().value {
                        NodeValue::DescriptionList => true,
                        NodeValue::CodeBlock(ref ncb) => self.writes_indented_code(next, ncb),
                        _ => false,
                    });
            if joins {
                if self.begin_content {
                    self.cr();
                } else {
                    self.in_tight_list_item = false;
                    self.blankline();
                }
                write!(self, "<!-- end list -->")?;
                self.blankline();
            }
        }
        Ok(())
    }

    fn format_description_item(&mut self, node: Node<'a>, entering: bool) {
        let term = node
            .children()
            .find(|child| node_matches!(child, NodeValue::DescriptionTerm));
        if let Some(term) = term
            && entering
        {
            *self.lacks_term.last_mut().unwrap() = term
                .children()
                .all(|block| self.analysis.blanks.is_empty_paragraph(block));
        }
    }

    fn format_description_details(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        let item = node.parent().unwrap();
        let width = (self.following_html_block_indent(item) + 1).max(2);
        if entering {
            if mem::replace(self.lacks_term.last_mut().unwrap(), false) {
                write!(self, "&#32;")?;
                self.blankline();
            }
            if let NodeValue::DescriptionItem(ref ndi) = item.data().value
                && ndi.tight
            {
                self.need_cr = self.need_cr.min(1);
            }
            write!(self, ":{}", " ".repeat(width - 1))?;
            self.begin_content = true;
            self.prefix.push_str(&" ".repeat(width));
        } else {
            self.prefix.truncate(self.prefix.len() - width);
            self.cr();
        }
        Ok(())
    }

    fn format_heading(&mut self, nh: &NodeHeading, node: Node<'a>, entering: bool) -> fmt::Result {
        let setext = self.writes_setext(nh, node);
        if entering {
            if !setext {
                for _ in 0..nh.level {
                    write!(self, "#")?;
                }
                write!(self, " ")?;
                self.no_linebreaks = true;
            }
            self.continue_lazily(setext);
            self.begin_content = true;
            self.escape_braces = self.header_attributes();
        } else {
            self.escape_braces = false;
            #[cfg(feature = "attributes")]
            if self.header_attributes()
                && attribute_parts(node).is_empty()
                && self.ends_in_brace(node)
            {
                self.write_str(" {}")?;
            } else {
                self.format_attributes(node, self.header_attributes(), true)?;
            }
            self.continue_lazily(false);
            if setext {
                self.cr();
                self.write_str(if nh.level == 1 { "===" } else { "---" })?;
            }
            self.no_linebreaks = false;
            self.blankline();
        }
        Ok(())
    }

    fn format_code_block(
        &mut self,
        node: Node<'a>,
        ncb: &NodeCodeBlock,
        entering: bool,
    ) -> fmt::Result {
        if !entering {
            return Ok(());
        }

        let first_in_list_item = self.analysis.blanks.follows_marker(node);

        if !first_in_list_item {
            self.blankline();
        }

        let info = ncb.info.as_bytes();
        let literal = ncb.literal.as_bytes();

        if self.callout_title_depth > 0 {
            if ncb.fenced {
                let fence_byte = self.fence_byte(node, &ncb.info);
                let numticks = max(3, longest_byte_sequence(literal, fence_byte) + 1);
                let fence_str = (fence_byte as char).to_string().repeat(numticks);
                write!(self, "{}", fence_str)?;
                if info.first() == Some(&fence_byte) {
                    write!(self, " ")?;
                }
                if !ncb.info.is_empty() {
                    self.write_title_info(&ncb.info, false, self.fenced_code_attributes())?;
                }
                #[cfg(feature = "attributes")]
                self.format_attributes(node, self.fenced_code_attributes(), !info.is_empty())?;
            } else {
                write!(self, "    ")?;
                let content = ncb.literal.strip_suffix('\n').unwrap_or(&ncb.literal);
                self.write_str(content)?;
            }
        } else if self.writes_indented_code(node, ncb) {
            let adjoins = self
                .analysis
                .blanks
                .previous_block(node)
                .is_some_and(|previous| match previous.data().value {
                    NodeValue::CodeBlock(ref ncb) => self.writes_indented_code(previous, ncb),
                    NodeValue::FootnoteDefinition(..) => true,
                    _ => false,
                });
            if adjoins {
                write!(self, "<!-- end code -->")?;
                self.blankline();
            }
            let continues_quote = self.in_tight_list_item
                && node
                    .previous_sibling()
                    .is_some_and(|previous| match previous.data().value {
                        NodeValue::BlockQuote | NodeValue::Callout(..) => true,
                        NodeValue::Alert(ref alert) => !alert.multiline,
                        _ => false,
                    });
            if continues_quote {
                write!(self, ">")?;
                self.cr();
            }
            write!(self, "    ")?;
            write!(self.prefix, "    ")?;
            self.write_str(&ncb.literal)?;
            let new_len = self.prefix.len() - 4;
            self.prefix.truncate(new_len);
        } else {
            let fence_byte = self.fence_byte(node, &ncb.info);
            let numticks = max(3, longest_byte_sequence(literal, fence_byte) + 1);
            for _ in 0..numticks {
                write!(self, "{}", fence_byte as char)?;
            }
            if info.first() == Some(&fence_byte) {
                write!(self, " ")?;
            }
            if !info.is_empty() {
                self.write_title_info(&ncb.info, false, self.fenced_code_attributes())?;
            }
            #[cfg(feature = "attributes")]
            self.format_attributes(node, self.fenced_code_attributes(), !info.is_empty())?;
            self.cr();
            self.write_str(&ncb.literal)?;
            self.cr();
            for _ in 0..numticks {
                write!(self, "{}", fence_byte as char)?;
            }
        }
        self.blankline();

        Ok(())
    }

    fn writes_indented_code(&self, node: Node<'a>, ncb: &NodeCodeBlock) -> bool {
        let info = ncb.info.as_bytes();
        let literal = ncb.literal.as_bytes();
        let keeps_default_off = keeps_default_info_off(node, ncb, self.options);
        #[allow(clippy::len_zero)]
        let fenced = info.len() > 0
            || literal.len() <= 2
            || isspace(literal[0])
            || self.analysis.blanks.follows_marker(node)
            || (node.previous_sibling().is_some() && self.in_tight_list_item)
            || self
                .analysis
                .blanks
                .previous_block(node)
                .is_some_and(|previous| {
                    node_matches!(
                        previous,
                        NodeValue::CodeBlock(..)
                            | NodeValue::DescriptionList
                            | NodeValue::FootnoteDefinition(..)
                    )
                })
            || self.options.render.prefer_fenced
            || self.fenced_code_attributes() && has_attributes(node)
            || isspace(literal[literal.len() - 1]) && isspace(literal[literal.len() - 2]);
        keeps_default_off || !fenced
    }

    fn format_html_block(&mut self, nhb: &NodeHtmlBlock, entering: bool) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        if !(self.begin_content && nhb.literal.starts_with('<')) {
            self.blankline();
        }
        let closer = html_block_open(nhb).then(|| html_block_closer(nhb));
        self.write_raw_block(&nhb.literal, closer)
    }

    fn write_raw_block(&mut self, literal: &str, closer: Option<String>) -> fmt::Result {
        let indent = literal
            .bytes()
            .take_while(|&b| strings::is_space_or_tab(b))
            .count();
        let literal = if indent >= CODE_INDENT || literal[..indent].contains('\t') {
            &literal[indent..]
        } else {
            literal
        };
        if self.callout_title_depth > 0 {
            self.write_str(literal.strip_suffix('\n').unwrap_or(literal))?;
        } else {
            self.write_str(literal)?;
        }
        if let Some(ref closer) = closer
            && self.precedes_swallowed_block(self.node)
        {
            self.cr();
            self.write_str(closer)?;
        }
        self.raw_block_open = closer.is_some() && self.ends_list_items(self.node);
        self.blankline();
        Ok(())
    }

    #[cfg(feature = "phoenix_heex")]
    fn format_heex_block(
        &mut self,
        node: Node<'a>,
        nhb: &NodeHeexBlock,
        entering: bool,
    ) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        if !self.begin_content {
            self.blankline();
        } else if self.analysis.blanks.follows_marker(node) && heex_block_leaves_marker(nhb) {
            self.cr();
        }
        let absorbed = self
            .analysis
            .blanks
            .previous_block(node)
            .is_some_and(|previous| {
                node_matches!(previous, NodeValue::List(..) | NodeValue::DescriptionList)
            });
        let literal = if absorbed || self.callout_title_depth > 0 {
            nhb.literal.trim_start_matches([' ', '\t'])
        } else {
            &nhb.literal
        };
        self.write_raw_block(literal, heex_block_closer(nhb))
    }

    fn format_thematic_break(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        if entering {
            let opens_item = self.begin_content && self.opens_item(node);
            let leads_task_item = self.leads_tight_task_item(node);
            let underlines = opens_item
                || leads_task_item
                || (self.in_tight_list_item && self.analysis.blanks.previous_block(node).is_some());
            if !opens_item && !leads_task_item {
                self.blankline();
            }
            write!(self, "{}", if underlines { "_____" } else { "-----" })?;
            self.blankline();
        }
        Ok(())
    }

    fn format_link_reference_definition(
        &mut self,
        node: Node<'a>,
        nlrd: &NodeLinkReferenceDefinition,
        entering: bool,
    ) -> fmt::Result {
        if entering {
            if node.previous_sibling().is_some_and(absorbs_following_line) {
                self.in_tight_list_item = false;
                self.blankline();
            }
            write!(self, "[{}]: ", nlrd.label)?;
            if nlrd.url.is_empty() {
                write!(self, "<>")?;
            } else {
                self.output(&nlrd.url, false, Escaping::Url)?;
            }
            if !nlrd.title.is_empty() {
                write!(self, " \"")?;
                self.output(&nlrd.title, false, Escaping::Title)?;
                write!(self, "\"")?;
            }
            self.escape_title_after_definition = nlrd.title.is_empty();
            let precedes_definition = node
                .next_sibling()
                .is_some_and(|next| node_matches!(next, NodeValue::LinkReferenceDefinition(..)));
            if precedes_definition && self.long_prefix() {
                self.cr();
                self.lazy_line = true;
            } else {
                self.blankline();
            }
        }
        Ok(())
    }

    fn leads_tight_task_item(&self, block: Node<'a>) -> bool {
        self.analysis.blanks.previous_block(block).is_none()
            && self
                .analysis
                .blanks
                .written_parent(block)
                .is_some_and(|parent| {
                    node_matches!(parent, NodeValue::TaskItem(..)) && tight_container(parent)
                })
    }

    fn opens_item(&self, node: Node<'a>) -> bool {
        self.analysis
            .blanks
            .written_parent(node)
            .is_some_and(|parent| node_matches!(parent, NodeValue::Item(..)))
    }

    fn format_paragraph(&mut self, entering: bool) {
        self.continue_lazily(entering);
        self.prefaces_table = entering
            && self
                .analysis
                .blanks
                .next_block(self.node)
                .is_some_and(|next| node_matches!(next, NodeValue::Table(..)));
        if !entering {
            self.after_backtick_task_marker = false;
            self.blankline();
        }
    }

    fn continue_lazily(&mut self, lazily: bool) {
        self.lazy_continuations = lazily;
        self.lazy_line = false;
    }

    fn lazy_prefix(&self) -> bool {
        self.lazy_continuations && self.long_prefix()
    }

    fn long_prefix(&self) -> bool {
        self.prefix.len() > LAZY_PREFIX_THRESHOLD
    }

    fn lazy_indent(&self) -> String {
        let outer = self
            .prefix
            .bytes()
            .take(LAZY_PREFIX_THRESHOLD)
            .take_while(|&b| b == b' ')
            .count();
        let width = if outer + CODE_INDENT > LAZY_PREFIX_THRESHOLD {
            0
        } else {
            outer + CODE_INDENT
        };
        " ".repeat(width)
    }

    fn format_text(&mut self, literal: &str, node: Node<'a>, entering: bool) -> fmt::Result {
        if entering {
            if literal == "|" && self.ends_table(node) {
                return self.output(literal, false, Escaping::Literal);
            }

            // Entity encode a leading or trailing whitespace character if this
            // is the first or last child of an emphasis node respectively,
            // otherwise flankingness rules will cause the emph to not be
            // parsed! Likewise a space or tab at the start or end of a line,
            // which would otherwise be stripped. (Note that both is possible.)
            let in_emphasis = node.parent().is_some_and(|n| {
                is_emphasis_delimiter_node(&n.data().value)
                    || node_matches!(n, NodeValue::WikiLink(..))
                    || self.ignored_as_empty(n)
            });
            let previous = self.analysis.blanks.previous_content(node);
            let next = self.analysis.blanks.following_content(node);
            if matches!(literal, "\x0b" | "\x0c") && self.marks_block(next) {
                return self.output(literal, false, Escaping::Literal);
            }
            let leading = literal.chars().next().filter(|&c| {
                (in_emphasis && previous.is_none() && c.is_whitespace())
                    || (self.text_line_start(node).is_some()
                        && matches!(c, ' ' | '\t' | '\x0b' | '\x0c'))
                    || (is_word_char(written_char(c))
                        && self
                            .seen_before(node)
                            .is_some_and(|previous| self.needs_punctuation_after(previous)))
            });
            let trailing = literal.chars().next_back().filter(|&c| {
                (in_emphasis && next.is_none() && c.is_whitespace())
                    || (self.analysis.blanks.line_end(node)
                        && matches!(c, ' ' | '\t' | '\x0b' | '\x0c'))
                    || (is_word_char(written_char(c))
                        && self
                            .seen_after(node)
                            .is_some_and(|next| self.needs_punctuation_before(next)))
            });

            if trailing.is_some() || leading.is_some_and(|c| c.len_utf8() == literal.len()) {
                self.encoded_end = Some(node);
            }

            if let Some(leading) = leading {
                write!(self, "&#{};", leading as u32)?;

                if leading.len_utf8() == literal.len() {
                    // Deleterious case: the text node is a single whitespace
                    // character, alone in its emphasis or on its line. Then, leading
                    // and trailing are actually the same (only) character, and the
                    // string slice below will fail.
                    // We can just stop!
                    return Ok(());
                }
            }

            let mut body = &literal[leading.map_or(0, char::len_utf8)
                ..literal.len() - trailing.map_or(0, char::len_utf8)];
            let delimits_table = self.options.extension.table
                && leading.is_none()
                && !body.is_empty()
                && (self.ends_continuation_line(node)
                    || (self.fills_header_cell(node) && !body.starts_with('|')))
                && scanners::table_start(&format!("{literal}\n")).is_some();
            if delimits_table {
                let first = body.chars().next().unwrap().len_utf8();
                self.output("\\", true, Escaping::Literal)?;
                self.output(&body[..first], true, Escaping::Literal)?;
                body = &body[first..];
            }
            if body.starts_with('{')
                && self
                    .analysis
                    .blanks
                    .previous_content(node)
                    .is_some_and(|previous| self.takes_inline_attributes(previous))
            {
                self.output("\\{", true, Escaping::Literal)?;
                body = &body[1..];
            }
            if body.starts_with('^')
                && previous.is_none()
                && node
                    .parent()
                    .is_some_and(|parent| node_matches!(parent, NodeValue::Image(..)))
            {
                self.output("\\^", true, Escaping::Literal)?;
                body = &body[1..];
            }
            match block_ids::trailing_marker_caret(body).filter(|_| {
                self.options.extension.ofm_block_ids
                    && node.parent().is_some_and(|p| p.data().value.block())
            }) {
                Some(caret) => {
                    self.output(&body[..caret], true, Escaping::Normal)?;
                    self.output("\\^", true, Escaping::Literal)?;
                    self.output(&body[caret + 1..], true, Escaping::Normal)?;
                }
                None => self.output(body, true, Escaping::Normal)?,
            }

            if let Some(trailing) = trailing {
                write!(self, "&#{};", trailing as u32)?;
            }
        }
        Ok(())
    }

    fn format_line_break(&mut self, entering: bool) -> fmt::Result {
        if entering && self.writes_entity(self.node) {
            write!(self, "&#10;")?;
        } else if entering {
            let before_block = self
                .node
                .next_sibling()
                .is_some_and(|next| next.data().value.block());
            if !before_block && !self.analysis.blanks.trails_block(self.node) {
                // If the next element is a block, or no more of this block
                // follows, a backslash means a literal backslash instead of
                // a line break. In this case we can just skip the line break
                // since it's meaningless there.
                write!(self, "\\")?;
            }
            self.cr();
            self.lazy_line = self.lazy_prefix();
        }
        Ok(())
    }

    fn format_soft_break(&mut self, entering: bool) -> fmt::Result {
        if self.options.render.hardbreaks {
            return self.format_line_break(entering);
        }
        if entering && self.skips_soft_break(self.node) {
            return Ok(());
        }
        if entering {
            if self.writes_entity(self.node) {
                write!(self, "&#10;")?;
            } else if !self.no_linebreaks && self.width == 0 {
                self.cr();
                self.lazy_line = self.lazy_prefix();
            } else {
                self.output(" ", true, Escaping::Literal)?;
            }
        }
        Ok(())
    }

    fn write_code_span(&mut self, literal: &str) -> fmt::Result {
        let literal = &*strings::line_endings_to_spaces(literal);
        let literal_bytes = literal.as_bytes();
        let least = if self.after_backtick_task_marker {
            2
        } else {
            1
        };
        let numticks = shortest_unused_sequence(literal_bytes, b'`', least);
        for _ in 0..numticks {
            write!(self, "`")?;
        }

        let all_space = literal_bytes.iter().all(|&c| c == b' ');
        let has_edge_space = literal.starts_with(' ') || literal.ends_with(' ');
        let has_edge_backtick = literal.starts_with('`') || literal.ends_with('`');

        let pad = literal.is_empty() || has_edge_backtick || (!all_space && has_edge_space);
        if pad {
            write!(self, " ")?
        }
        self.output(literal, false, Escaping::Literal)?;
        if pad {
            write!(self, " ")?;
        }
        for _ in 0..numticks {
            write!(self, "`")?;
        }
        Ok(())
    }

    fn format_code(&mut self, node: Node<'a>, literal: &str, entering: bool) -> fmt::Result {
        if entering {
            let adjoins = self
                .analysis
                .blanks
                .previous_content(node)
                .is_some_and(|previous| node_matches!(previous, NodeValue::Code(..)));
            if adjoins {
                write!(self, "<!-- end code -->")?;
            }
            self.write_code_span(literal)?;
            #[cfg(feature = "attributes")]
            self.format_attributes(node, self.inline_code_attributes(), false)?;
        }
        #[cfg(not(feature = "attributes"))]
        let _ = node;

        Ok(())
    }

    fn format_html_inline(&mut self, node: Node<'a>, literal: &str, entering: bool) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        let opens_block = opens_heex_tag(&self.options.extension, literal);
        self.write_inline_markup(node, literal, opens_block)
    }

    fn markup_line_start(&self, node: Node<'a>) -> Option<LineStart> {
        self.line_start(node).or_else(|| {
            let unwritten = !self.no_linebreaks && (self.need_cr > 0 || self.begin_line);
            unwritten.then_some(if self.begin_content {
                LineStart::Block
            } else {
                LineStart::Continuation
            })
        })
    }

    fn following_in_block(&self, inline: Node<'a>) -> Result<Node<'a>, Option<Node<'a>>> {
        let mut inner = inline;
        loop {
            if let Some(next) = self.analysis.blanks.following_content(inner) {
                return Ok(next);
            }
            match inner.parent() {
                Some(parent) if !parent.data().value.block() => inner = parent,
                block => return Err(block),
            }
        }
    }

    fn write_inline_markup(
        &mut self,
        node: Node<'a>,
        literal: &str,
        opens_block: bool,
    ) -> fmt::Result {
        let literal = literal.replace("\r\n", "\n").replace('\r', "\n");
        let first_line = literal.split('\n').next().unwrap();
        let first_line_ended = format!("{first_line}\n");
        let line_start = self.markup_line_start(node);
        let interrupts = opens_block || scanners::html_block_start(&first_line_ended).is_some();
        let alone = scanners::html_block_start_7(&first_line_ended).is_some()
            && (first_line.len() < literal.len()
                || match self.following_in_block(node) {
                    Ok(next) => {
                        self.analysis.blanks.is_line_break(next) && !self.writes_backslash(next)
                    }
                    Err(block) => !block.is_some_and(|block| self.blank_line_follows(block)),
                });
        if matches!(line_start, Some(LineStart::Block)) && (interrupts || alone) {
            return self.output(&literal, false, Escaping::Normal);
        }

        for (index, line) in literal.split('\n').enumerate() {
            let indented = if index == 0 {
                matches!(line_start, Some(LineStart::Continuation)) && interrupts
            } else {
                self.write_str("\n")?;
                may_interrupt_paragraph(line)
            };
            if indented {
                self.write_indented(line)?;
            } else {
                self.write_str(line)?;
            }
        }
        Ok(())
    }

    fn marks_block(&self, node: Option<Node<'a>>) -> bool {
        self.options.extension.ofm_block_ids
            && node.is_some_and(|node| match node.data().value {
                NodeValue::BlockId(ref id) => block_ids::is_id(&id.name),
                _ => false,
            })
    }

    fn write_indented(&mut self, literal: &str) -> fmt::Result {
        let len = self.prefix.len();
        self.prefix.push_str(&" ".repeat(CODE_INDENT));
        let result = self.write_str(literal);
        self.prefix.truncate(len);
        result
    }

    #[cfg(feature = "phoenix_heex")]
    fn format_heex_inline(&mut self, node: Node<'a>, literal: &str, entering: bool) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        #[cfg(feature = "attributes")]
        if self.reads_as_attributes(node, literal) {
            return self.output(literal, false, Escaping::Normal);
        }
        let first_line = literal.split(['\r', '\n']).next().unwrap();
        let line_start = self.markup_line_start(node);
        let in_paragraph = matches!(line_start, Some(LineStart::Continuation));
        let opens = line_start.and_then(|_| phoenix_heex::opens_block(first_line, in_paragraph));
        let opens_block = opens.as_ref().is_some_and(|(kind, scan)| {
            kind.is_directive()
                || first_line.len() < literal.len()
                || !self.heex_stays_inline(node, scan.clone(), first_line)
        });
        self.tag_closes_on_line |= !opens_block && matches!(opens, Some((HeexNode::Tag(..), _)));
        self.write_inline_markup(node, literal, opens_block)
    }

    #[cfg(all(feature = "phoenix_heex", feature = "attributes"))]
    fn reads_as_attributes(&self, node: Node<'a>, literal: &str) -> bool {
        self.analysis
            .blanks
            .previous_content(node)
            .is_some_and(|previous| self.takes_inline_attributes(previous))
            && attributes::parse(literal).is_some()
    }

    #[cfg(feature = "phoenix_heex")]
    fn heex_stays_inline(&self, node: Node<'a>, mut scan: Scan, first_line: &str) -> bool {
        let mut closed = scan.feed(first_line).is_some();
        for sibling in node.following_siblings().skip(1) {
            if self.analysis.blanks.is_empty(sibling) {
                continue;
            }
            if closed {
                return match sibling.data().value {
                    NodeValue::Text(ref text)
                        if text.bytes().all(strings::is_space_or_tab)
                            && !self.analysis.blanks.line_end(sibling) =>
                    {
                        continue;
                    }
                    NodeValue::SoftBreak | NodeValue::LineBreak => self.writes_backslash(sibling),
                    NodeValue::HtmlInline(ref literal) | NodeValue::HeexInline(ref literal) => {
                        !literal.starts_with(['\r', '\n'])
                    }
                    _ => true,
                };
            }
            if sibling.descendants().any(ends_line) {
                return false;
            }
            if let NodeValue::HeexInline(ref literal) = sibling.data().value {
                closed = scan.feed(literal).is_some();
            }
        }
        false
    }

    fn format_raw(&mut self, literal: &str, entering: bool) -> fmt::Result {
        if entering {
            self.write_str(literal)?;
        }
        Ok(())
    }

    fn format_emphasis(&mut self, node: Node<'a>, entering: bool, strong: bool) -> fmt::Result {
        let quirk = strong
            && self.options.render.gfm_quirks
            && node
                .parent()
                .is_some_and(|p| node_matches!(p, NodeValue::Strong(..)));
        let written = !quirk && !self.analysis.blanks.writes_nothing(node);
        let delim = if entering {
            let delim = if written {
                let adjoins = self.after_underscores && self.need_cr == 0;
                self.emphasis_delimiter(node, adjoins)
            } else {
                self.emphasis_delims.last().copied().unwrap_or('*')
            };
            self.emphasis_delims.push(delim);
            delim
        } else {
            let delim = self.emphasis_delims.pop().unwrap();
            if written {
                self.last_emphasis = Some((node, delim));
            }
            delim
        };
        if written {
            self.write_char(delim)?;
            if strong {
                self.write_char(delim)?;
            }
            self.after_underscores = delim == '_';
        }
        Ok(())
    }

    fn emphasis_delimiter(&self, node: Node<'a>, after_underscores: bool) -> char {
        if self.options.extension.underline
            && (node_matches!(node, NodeValue::Strong(..))
                || after_underscores
                || self.underscore_joins(node))
        {
            return '*';
        }

        let adjoining = self
            .analysis
            .blanks
            .previous_content(node)
            .and_then(|previous| {
                self.last_emphasis
                    .filter(|&(last, _)| last.same_node(previous))
                    .map(|(_, delim)| delim)
            });
        let enclosing = self
            .edged_emphasis(node)
            .and_then(|_| self.emphasis_delims.last().copied());
        let starred = self.options.extension.underline
            && self
                .analysis
                .blanks
                .following_content(node)
                .is_some_and(|next| {
                    self.writes_stars(next)
                        && (node_matches!(next, NodeValue::Strong(..))
                            || self.underscore_joins(next))
                });
        let taken = |delim: char| {
            adjoining == Some(delim) || enclosing == Some(delim) || (starred && delim == '*')
        };
        let star_costs = self.holds_star(node) || self.precedes_star(node);
        let underscore_costs = !self.takes_underscore(node);

        if !taken('*') && !star_costs {
            '*'
        } else if !taken('_') && !underscore_costs {
            '_'
        } else if !taken('*') {
            '*'
        } else if !taken('_') {
            '_'
        } else {
            '*'
        }
    }

    fn underscore_joins(&self, node: Node<'a>) -> bool {
        let underlined = |node: Node<'a>| node_matches!(node, NodeValue::Underline);
        let written = |child: &Node<'a>| !self.analysis.blanks.is_empty(child);
        let first = node
            .first_child()
            .and_then(|first| first.following_siblings().find(written));
        let last = node
            .last_child()
            .and_then(|last| last.preceding_siblings().find(written));
        let closes_into = match self.analysis.blanks.following_content(node) {
            Some(next) => underlined(next),
            None => node.parent().is_some_and(|parent| {
                underlined(parent)
                    || (is_starred(parent) && self.emphasis_delims.last() == Some(&'_'))
            }),
        };
        first.is_some_and(underlined) || last.is_some_and(underlined) || closes_into
    }

    fn edged_emphasis(&self, node: Node<'a>) -> Option<Node<'a>> {
        let parent = node.parent().filter(|&parent| is_starred(parent))?;
        let strong = node_matches!(node, NodeValue::Strong(..));
        let like = strong == node_matches!(parent, NodeValue::Strong(..));
        let before = self.analysis.blanks.previous_content(node);
        let after = self.analysis.blanks.following_content(node);
        let collides = match (before, after) {
            (None, None) => !strong,
            _ if !like => false,
            (None, Some(after)) => {
                let outside = match self.analysis.blanks.following_content(parent) {
                    Some(next) => self.facing_char(next, End::First),
                    None if parent
                        .parent()
                        .is_some_and(|outer| outer.data().value.block()) =>
                    {
                        '\n'
                    }
                    None => '*',
                };
                self.closer_opens(node, self.facing_char(after, End::First))
                    || self.closer_opens(parent, outside)
            }
            (Some(_), None) => true,
            (Some(before), Some(_)) => !self.facing_char(before, End::Last).is_whitespace(),
        };
        collides.then_some(parent)
    }

    fn closer_opens(&self, node: Node<'a>, next: char) -> bool {
        !next.is_whitespace()
            && (is_word_char(next) || !is_word_char(self.inner_char(node, End::Last)))
    }

    fn facing_char(&self, node: Node<'a>, end: End) -> char {
        if self.analysis.blanks.is_line_break(node) {
            return '\n';
        }
        let encoded =
            matches!(end, End::Last) && self.encoded_end.is_some_and(|text| text.same_node(node));
        let c = match node.data().value {
            _ if encoded => Some(';'),
            NodeValue::Text(ref literal) => self.flanking_char(literal, end),
            #[cfg(feature = "shortcodes")]
            NodeValue::ShortCode(ref ne) if self.writes_shortcode(node, ne) => Some(':'),
            #[cfg(feature = "shortcodes")]
            NodeValue::ShortCode(ref ne) => self.flanking_char(&ne.emoji, end),
            NodeValue::HtmlInline(ref literal) | NodeValue::Raw(ref literal) => end.of(literal),
            _ if self.seen_through(node) => return self.inner_char(node, end),
            _ => None,
        };
        c.map_or('*', written_char)
    }

    fn flanking_char(&self, literal: &str, end: End) -> Option<char> {
        let c = end.of(literal)?;
        let seen_past = matches!(end, End::Last)
            && self.options.extension.cjk_friendly_emphasis
            && c.is_non_emoji_general_purpose_vs();
        if seen_past {
            Some(literal.chars().rev().nth(1).unwrap_or('*'))
        } else {
            Some(c)
        }
    }

    fn seen_through(&self, node: Node<'a>) -> bool {
        node_matches!(
            node,
            NodeValue::Strikethrough(..)
                | NodeValue::Subscript
                | NodeValue::Highlight
                | NodeValue::Insert
        ) && !self.analysis.blanks.writes_nothing(node)
    }

    fn seen_before(&self, node: Node<'a>) -> Option<Node<'a>> {
        self.seen_beside(node, |node| self.analysis.blanks.previous_content(node))
    }

    fn seen_after(&self, node: Node<'a>) -> Option<Node<'a>> {
        self.seen_beside(node, |node| self.analysis.blanks.following_content(node))
    }

    fn seen_beside(
        &self,
        node: Node<'a>,
        beside: impl Fn(Node<'a>) -> Option<Node<'a>>,
    ) -> Option<Node<'a>> {
        let mut inner = node;
        for _ in 0..MERGED_RUN_DEPTH {
            match (beside(inner), inner.parent()) {
                (None, Some(parent)) if self.seen_through(parent) => inner = parent,
                (seen, _) => return seen,
            }
        }
        None
    }

    fn inner_char(&self, node: Node<'a>, end: End) -> char {
        let written = |child: &Node<'a>| !self.analysis.blanks.is_empty(child);
        let mut holder = node;
        for _ in 0..MERGED_RUN_DEPTH {
            let child = match end {
                End::First => holder
                    .first_child()
                    .and_then(|first| first.following_siblings().find(written)),
                End::Last => holder
                    .last_child()
                    .and_then(|last| last.preceding_siblings().find(written)),
            };
            match child {
                Some(child) if self.writes_stars(child) && self.edged_emphasis(child).is_none() => {
                    holder = child;
                }
                Some(child) if self.seen_through(child) => holder = child,
                Some(child) => {
                    let c = self.facing_char(child, end);
                    return if c.is_whitespace() { '*' } else { c };
                }
                None => return '*',
            }
        }
        'a'
    }

    fn writes_stars(&self, node: Node<'a>) -> bool {
        is_starred(node) && !self.analysis.blanks.writes_nothing(node)
    }

    fn takes_underscore(&self, node: Node<'a>) -> bool {
        let before = self
            .seen_before(node)
            .map(|previous| self.facing_char(previous, End::Last));
        let after = self
            .seen_after(node)
            .map(|next| self.facing_char(next, End::First));
        !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
    }

    fn needs_punctuation_before(&self, node: Node<'a>) -> bool {
        let written = !self.analysis.blanks.writes_nothing(node);
        let underscored = (self.writes_stars(node) && self.emphasis_delimiter(node, false) == '_')
            || (written && node_matches!(node, NodeValue::Underline));
        underscored
            || ((self.writes_stars(node) || self.writes_flanked(node))
                && !is_word_char(self.inner_char(node, End::First)))
    }

    fn writes_flanked(&self, node: Node<'a>) -> bool {
        node_matches!(
            node,
            NodeValue::Strikethrough(..) | NodeValue::Highlight | NodeValue::Insert
        ) && !self.analysis.blanks.writes_nothing(node)
            && !self.edges_strikethrough(node)
    }

    fn needs_punctuation_after(&self, node: Node<'a>) -> bool {
        self.last_emphasis
            .filter(|&(last, _)| last.same_node(node))
            .is_some_and(|(_, delim)| {
                delim == '_' || !is_word_char(self.inner_char(node, End::Last))
            })
    }

    fn holds_star(&self, node: Node<'a>) -> bool {
        node.children()
            .filter(|&child| self.writes_stars(child))
            .any(|child| self.edged_emphasis(child).is_some() && self.takes_star(child))
    }

    fn precedes_star(&self, node: Node<'a>) -> bool {
        self.analysis
            .blanks
            .following_content(node)
            .is_some_and(|next| self.writes_stars(next) && self.takes_star(next))
    }

    fn takes_star(&self, node: Node<'a>) -> bool {
        !self.takes_underscore(node)
            || (self.options.extension.underline
                && (node_matches!(node, NodeValue::Strong(..)) || self.underscore_joins(node)))
    }

    fn format_task_item(
        &mut self,
        nti: &NodeTaskItem,
        node: Node<'a>,
        entering: bool,
    ) -> fmt::Result {
        if node
            .parent()
            .map(|p| node_matches!(p, NodeValue::List(_)))
            .unwrap_or_default()
        {
            self.format_item(node, entering)?;
        }
        if entering {
            write!(self, "[{}]", nti.symbol.unwrap_or(' '))?;
            let lead = self
                .analysis
                .blanks
                .first_block(node)
                .filter(|lead| !node_matches!(lead, NodeValue::Paragraph));
            match lead {
                Some(lead) if tight_container(node) && self.interrupts_paragraph(lead) => {
                    self.in_tight_list_item = true;
                    self.cr();
                }
                Some(_) => {
                    self.in_tight_list_item = false;
                    self.blankline();
                }
                None if self.hangs_loosely(node)
                    || (nti.symbol == Some('`') && holds_backtick_span(node)) =>
                {
                    self.in_tight_list_item = false;
                    self.blankline();
                }
                None => {
                    self.after_backtick_task_marker = nti.symbol == Some('`');
                    write!(self, " ")?;
                }
            }
        } else {
            self.after_backtick_task_marker = false;
        }
        Ok(())
    }

    fn hangs_loosely(&self, item: Node<'a>) -> bool {
        let unspaced = item.next_sibling().is_none()
            && item
                .preceding_siblings()
                .skip(1)
                .all(|earlier| self.ends_open(earlier));
        let blocks = item
            .children()
            .filter(|&child| !self.analysis.blanks.is_empty_paragraph(child))
            .count();
        unspaced && blocks == 1 && item.parent().is_some_and(|list| !tight_container(list))
    }

    fn ends_open(&self, item: Node<'a>) -> bool {
        let mut last = item;
        loop {
            let Some(block) = last
                .reverse_children()
                .find(|&child| !self.analysis.blanks.is_empty_paragraph(child))
            else {
                return false;
            };
            match block.data().value {
                NodeValue::List(..)
                | NodeValue::Item(..)
                | NodeValue::TaskItem(..)
                | NodeValue::DescriptionList
                | NodeValue::DescriptionItem(..)
                | NodeValue::DescriptionDetails => last = block,
                _ => return stays_open(block),
            }
        }
    }

    fn interrupts_paragraph(&self, block: Node<'a>) -> bool {
        match block.data().value {
            NodeValue::List(ref nl) => {
                (nl.list_type == ListType::Bullet || nl.start == 1)
                    && block.first_child().is_some_and(|item| {
                        node_matches!(item, NodeValue::TaskItem(..)) || self.bare_bullets(item) != 1
                    })
            }
            NodeValue::CodeBlock(ref ncb) => ncb.fenced,
            NodeValue::ThematicBreak(..)
            | NodeValue::BlockQuote
            | NodeValue::MultilineBlockQuote(..)
            | NodeValue::Alert(..)
            | NodeValue::Callout(..)
            | NodeValue::BlockDirective(..)
            | NodeValue::MultilineComment(..)
            | NodeValue::MathBlock(..)
            | NodeValue::Subtext
            | NodeValue::Table(..) => true,
            NodeValue::HtmlBlock(ref nhb) => {
                let first_line = nhb.literal.split(['\r', '\n']).next().unwrap();
                scanners::html_block_start(&format!("{}\n", first_line.trim_start())).is_some()
            }
            NodeValue::Heading(ref nh) => !self.writes_setext(nh, block),
            #[cfg(feature = "phoenix_heex")]
            NodeValue::HeexBlock(ref nhb) => {
                let first_line = nhb.literal.split(['\r', '\n']).next().unwrap();
                phoenix_heex::opens_block(first_line.trim_start_matches([' ', '\t']), true)
                    .is_some()
            }
            _ => false,
        }
    }

    fn writes_setext(&self, nh: &NodeHeading, node: Node<'a>) -> bool {
        nh.level <= 2
            && node.descendants().any(ends_line)
            && !self.analysis.blanks.writes_nothing(node)
    }

    fn format_strikethrough(&mut self, entering: bool) -> fmt::Result {
        if !entering {
            self.strikethrough_depth -= 1;
            self.last_emphasis = Some((self.node, '~'));
        }
        let nested = self.strikethrough_depth % 2 == 1 && !self.options.extension.subscript;
        if entering {
            self.strikethrough_depth += 1;
        }
        self.write_tildes(if nested { "~" } else { "~~" }, entering)
    }

    fn write_tildes(&mut self, tildes: &str, entering: bool) -> fmt::Result {
        let written = if entering {
            let adjoins = self.after_tildes && self.need_cr == 0;
            let written = !adjoins && !self.ends_tilde_parent(self.node);
            self.tildes_written.push(written);
            written
        } else {
            self.tildes_written.pop().unwrap()
        };
        if written {
            self.write_str(tildes)?;
            self.after_tildes = true;
        }
        Ok(())
    }

    fn ends_tilde_parent(&self, node: Node<'a>) -> bool {
        node.parent().is_some_and(|parent| {
            node_matches!(parent, NodeValue::Strikethrough(..) | NodeValue::Subscript)
        }) && self.analysis.blanks.following_content(node).is_none()
    }

    fn format_highlight(&mut self, entering: bool) -> fmt::Result {
        self.write_flanked("==", '=', entering)
    }

    fn format_insert(&mut self, entering: bool) -> fmt::Result {
        self.write_flanked("++", '+', entering)
    }

    fn write_flanked(&mut self, delimiters: &str, delim: char, entering: bool) -> fmt::Result {
        if !entering {
            self.last_emphasis = Some((self.node, delim));
        }
        self.write_str(delimiters)
    }

    fn caret_opens_inline_footnote(&self) -> bool {
        self.options.extension.footnotes
            && self.options.extension.inline_footnotes
            && self
                .analysis
                .blanks
                .following_content(self.node)
                .is_some_and(writes_bracket)
    }

    fn notes_inline(&self, node: Node<'a>) -> bool {
        self.options.extension.inline_footnotes
            && node_matches!(node, NodeValue::Superscript)
            && (self.opens_bracket(node) || self.precedes_bracket(node))
    }

    fn opens_bracket(&self, node: Node<'a>) -> bool {
        let mut inner = node;
        for _ in 0..SUPERSCRIPT_DEPTH {
            let lead = inner
                .children()
                .find(|&child| !self.analysis.blanks.is_empty(child));
            match lead {
                Some(lead) if node_matches!(lead, NodeValue::Superscript) => inner = lead,
                Some(lead) => return writes_bracket(lead),
                None => return false,
            }
        }
        true
    }

    fn precedes_bracket(&self, node: Node<'a>) -> bool {
        let mut outer = node;
        for _ in 0..SUPERSCRIPT_DEPTH {
            match (
                self.analysis.blanks.following_content(outer),
                outer.parent(),
            ) {
                (Some(next), _) if node_matches!(next, NodeValue::Superscript) => {
                    return self.opens_bracket(next);
                }
                (Some(next), _) => return writes_bracket(next),
                (None, Some(parent)) if node_matches!(parent, NodeValue::Superscript) => {
                    outer = parent;
                }
                (None, _) => return false,
            }
        }
        true
    }

    fn format_superscript(&mut self) -> fmt::Result {
        write!(self, "^")?;
        Ok(())
    }

    fn format_underline(&mut self, entering: bool) -> fmt::Result {
        self.write_flanked("__", '_', entering)?;
        self.after_underscores = true;
        Ok(())
    }

    fn format_subscript(&mut self, entering: bool) -> fmt::Result {
        self.write_tildes("~", entering)
    }

    fn format_spoiler(&mut self) -> fmt::Result {
        write!(self, "||")?;
        Ok(())
    }

    fn format_escaped(&mut self, node: Node<'a>, escaping: Escaping) -> fmt::Result {
        match self.backslashed_char(node) {
            Some(c) if self.custom_escape.is_some_and(|escapes| escapes(node, c)) => {
                write!(self, "{c}")
            }
            Some(c) => write!(self, "\\{c}"),
            None if escaping == Escaping::Normal => {
                self.format_text(&node.collect_text(), node, true)
            }
            None => self.output(&node.collect_text(), false, escaping),
        }
    }

    fn backslashed_char(&self, node: Node<'a>) -> Option<char> {
        escaped_char(node).filter(|c| match c {
            '[' | '(' => !self.options.extension.math_latex,
            '`' => !self.after_backtick_task_marker,
            _ => true,
        })
    }

    fn format_escaped_tag(&mut self, net: &str) -> fmt::Result {
        self.output(net, false, Escaping::Normal)
    }

    fn format_link(
        &mut self,
        node: Node<'a>,
        nl: &NodeLink,
        entering: bool,
    ) -> Result<bool, fmt::Error> {
        if self.ignored_as_empty(node) {
            return Ok(true);
        }

        if self
            .analysis
            .links_holding_links
            .contains(&ptr::from_ref(node))
        {
            if entering {
                self.output("[", false, Escaping::Normal)?;
            } else {
                write!(self, "\\](")?;
                self.output(&nl.url, false, Escaping::Normal)?;
                if !nl.title.is_empty() {
                    write!(self, " \"")?;
                    self.output(&nl.title, false, Escaping::Normal)?;
                    write!(self, "\"")?;
                }
                write!(self, ")")?;
            }
            return Ok(true);
        }

        let autolink = self
            .analysis
            .encoded_autolinks
            .get(&ptr::from_ref(node))
            .cloned()
            .or_else(|| is_autolink(node, nl).then(|| format!("<{}>", autolink_address(nl))))
            .map(|written| written.replace('\0', "\u{fffd}"))
            .filter(|written| !opens_heex_tag(&self.options.extension, written));
        let line_start = autolink
            .as_deref()
            .filter(|written| scanners::html_block_start(written).is_some())
            .and_then(|_| self.markup_line_start(node));
        match (autolink, line_start) {
            (Some(written), None) if entering => {
                self.write_str(&written)?;
                return Ok(false);
            }
            (Some(written), Some(LineStart::Continuation)) if entering => {
                self.write_indented(&written)?;
                return Ok(false);
            }
            (Some(_), None | Some(LineStart::Continuation)) => return Ok(true),
            _ => {}
        }

        if entering {
            write!(self, "[")?;
        } else {
            self.write_link_end(node, nl)?;
        }

        Ok(true)
    }

    fn ignored_as_empty(&self, node: Node<'a>) -> bool {
        self.options.ignores_empty_links()
            && node_matches!(node, NodeValue::Link(..))
            && node.children().all(|child| match child.data().value {
                NodeValue::Text(ref text) => strings::is_blank(text),
                _ => self.analysis.blanks.breaks(child).is_some(),
            })
    }

    fn write_link_end(&mut self, node: Node<'a>, nl: &NodeLink) -> fmt::Result {
        if self.text_reads_as_wikilink(node) {
            write!(self, " ")?;
        }
        write!(self, "](")?;
        self.write_destination(nl)?;
        write!(self, ")")?;
        #[cfg(feature = "attributes")]
        self.format_attributes(node, self.link_attributes(), false)?;
        Ok(())
    }

    fn text_reads_as_wikilink(&self, node: Node<'a>) -> bool {
        let mut written = node
            .children()
            .filter(|&child| !self.analysis.blanks.is_empty(child));
        let sole = written.next().filter(|_| written.next().is_none());
        self.options.extension.wikilinks().is_some()
            && sole.is_some_and(|sole| match sole.data().value {
                NodeValue::FootnoteReference(ref nfr) => {
                    self.footnote_reference_label(&nfr.name).is_some()
                }
                _ => false,
            })
    }

    fn write_destination(&mut self, nl: &NodeLink) -> fmt::Result {
        if nl.title.is_empty() {
            return self.output(&nl.url, false, Escaping::Url);
        }

        if nl.url.is_empty() {
            write!(self, "<>")?;
        } else {
            self.output(&nl.url, false, Escaping::Url)?;
        }
        self.output(" \"", true, Escaping::Literal)?;
        match nl.title.strip_suffix('\\') {
            Some(title) => {
                self.output(title, false, Escaping::Title)?;
                write!(self, "&#92;\"")
            }
            None => {
                self.output(&nl.title, false, Escaping::Title)?;
                write!(self, "\"")
            }
        }
    }

    fn output_wikilink_url(&mut self, url: &str) -> fmt::Result {
        let held = ltrim_slice(url);
        let (leading, held) = (&url[..url.len() - held.len()], rtrim_slice(held));
        let trailing = &url[leading.len() + held.len()..];
        for b in leading.bytes() {
            write!(self, "&#{b};")?;
        }
        self.output(held, false, Escaping::WikilinkUrl)?;
        for b in trailing.bytes() {
            write!(self, "&#{b};")?;
        }
        Ok(())
    }

    fn format_wikilink(
        &mut self,
        node: Node<'a>,
        nl: &NodeWikiLink,
        entering: bool,
    ) -> Result<bool, fmt::Error> {
        let Some(mode) = self.options.extension.wikilinks() else {
            if entering {
                write!(self, "{}[", if nl.embed { "!" } else { "" })?;
            } else {
                write!(self, "](")?;
                self.output(&nl.url, false, Escaping::Url)?;
                write!(self, ")")?;
            }
            return Ok(true);
        };
        let title_is_url = node.first_child().is_some()
            && node
                .children()
                .all(|child| node_matches!(child, NodeValue::Text(_) | NodeValue::Escaped))
            && node.collect_text() == nl.url
            && trim_slice(&nl.url) == nl.url;
        if entering {
            if nl.embed {
                write!(self, "!")?;
            }
            write!(self, "[[")?;
            if title_is_url {
                for child in node.children() {
                    match child.data().value {
                        NodeValue::Text(ref text) => {
                            self.output(text, false, Escaping::WikilinkUrl)?
                        }
                        NodeValue::Escaped => self.format_escaped(child, Escaping::WikilinkUrl)?,
                        _ => unreachable!(),
                    }
                }
                write!(self, "]]")?;
                return Ok(false);
            }
            if !self.in_table {
                self.custom_escape = Some(wikilink_title_escape);
            }
            if mode == WikiLinksMode::UrlFirst {
                self.output_wikilink_url(&nl.url)?;
                write!(self, "|")?;
            }
            let plain_label = node
                .children()
                .all(|child| node_matches!(child, NodeValue::Text(_) | NodeValue::Escaped));
            if !plain_label {
                for (i, segment) in node.collect_text().split('|').enumerate() {
                    if i > 0 {
                        write!(self, "\\|")?;
                    }
                    self.output(segment, false, Escaping::Normal)?;
                }
                self.format_wikilink(node, nl, false)?;
                return Ok(false);
            }
        } else {
            if mode == WikiLinksMode::TitleFirst {
                write!(self, "|")?;
                self.output_wikilink_url(&nl.url)?;
            }
            write!(self, "]]")?;
            if !self.in_table {
                self.custom_escape = None;
            }
        }

        Ok(true)
    }

    fn format_image(&mut self, node: Node<'a>, nl: &NodeLink, entering: bool) -> fmt::Result {
        if entering {
            write!(self, "![")
        } else {
            self.write_link_end(node, nl)
        }
    }

    fn header_attributes(&self) -> bool {
        #[cfg(feature = "attributes")]
        return self.options.extension.header_attributes;
        #[cfg(not(feature = "attributes"))]
        return false;
    }

    fn fence_byte(&self, node: Node<'a>, info: &str) -> u8 {
        if info.contains('`') || self.fence_attributes_hold_backtick(node) {
            b'~'
        } else {
            b'`'
        }
    }

    #[cfg(feature = "attributes")]
    fn fence_attributes_hold_backtick(&self, node: Node<'a>) -> bool {
        self.fenced_code_attributes() && attribute_parts(node).iter().any(|part| part.contains('`'))
    }

    #[cfg(not(feature = "attributes"))]
    fn fence_attributes_hold_backtick(&self, _node: Node<'a>) -> bool {
        false
    }

    fn fenced_code_attributes(&self) -> bool {
        fenced_code_attributes(self.options)
    }

    fn inline_code_attributes(&self) -> bool {
        #[cfg(feature = "attributes")]
        return self.options.extension.inline_code_attributes;
        #[cfg(not(feature = "attributes"))]
        return false;
    }

    fn link_attributes(&self) -> bool {
        #[cfg(feature = "attributes")]
        return self.options.extension.link_attributes;
        #[cfg(not(feature = "attributes"))]
        return false;
    }

    fn takes_inline_attributes(&self, node: Node<'a>) -> bool {
        match node.data().value {
            NodeValue::Code(..) => self.inline_code_attributes(),
            NodeValue::Link(..) | NodeValue::Image(..) => self.link_attributes(),
            _ => false,
        }
    }

    #[cfg(feature = "attributes")]
    fn format_attributes(&mut self, node: Node<'a>, enabled: bool, space: bool) -> fmt::Result {
        let parts = attribute_parts(node);
        if !enabled || parts.is_empty() {
            return Ok(());
        }
        if space {
            self.write_str(" ")?;
        }
        write!(self, "{{{}}}", parts.join(" "))
    }

    #[cfg(feature = "attributes")]
    fn ends_in_brace(&self, block: Node<'a>) -> bool {
        let mut last = block;
        while let Some(child) = last.last_child().and_then(|child| {
            child.preceding_siblings().find(|&c| {
                !self.analysis.blanks.is_empty(c) && !self.analysis.blanks.trails_block(c)
            })
        }) {
            last = child;
        }
        match last.data().value {
            NodeValue::Raw(ref literal) | NodeValue::HtmlInline(ref literal) => {
                literal.ends_with('}')
            }
            #[cfg(feature = "phoenix_heex")]
            NodeValue::HeexInline(ref literal) => literal.ends_with('}'),
            _ => false,
        }
    }

    #[cfg(feature = "shortcodes")]
    fn format_shortcode(
        &mut self,
        node: Node<'a>,
        ne: &NodeShortCode,
        entering: bool,
    ) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        if self.writes_shortcode(node, ne) {
            write!(self, ":{}:", ne.code)
        } else {
            self.format_text(&ne.emoji, node, entering)
        }
    }

    #[cfg(feature = "shortcodes")]
    fn writes_shortcode(&self, node: Node<'a>, ne: &NodeShortCode) -> bool {
        let follows_reference =
            self.analysis
                .blanks
                .previous_content(node)
                .is_some_and(|previous| match previous.data().value {
                    NodeValue::FootnoteReference(ref nfr) => {
                        self.footnote_reference_label(&nfr.name).is_some()
                    }
                    _ => false,
                });
        self.options.extension.shortcodes
            && !follows_reference
            && NodeShortCode::resolve(&ne.code).as_ref() == Some(ne)
    }

    fn footnote_reference_label(&self, name: &str) -> Option<String> {
        let extension = &self.options.extension;
        spanned_footnote_label(name, extension, &self.analysis.footnote_spans).filter(|label| {
            self.analysis
                .footnote_labels
                .contains(&strings::normalize_label(label, Case::Fold))
        })
    }

    fn format_table(&mut self, node: Node<'a>, entering: bool) {
        self.in_table = entering;
        self.no_linebreaks = entering;
        if entering {
            self.custom_escape = Some(table_escape);
        } else {
            self.custom_escape = None;
        }
        if !(entering && self.begin_content && self.opens_item(node)) {
            self.blankline();
        }
    }

    fn format_table_row(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        if entering {
            let follows_marker = self.begin_content
                && node.previous_sibling().is_none()
                && node.parent().is_some_and(|table| self.opens_item(table));
            if !follows_marker {
                self.cr();
            }
            write!(self, "|")?;
        }
        Ok(())
    }

    fn format_table_cell(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        if entering {
            write!(self, " ")?;
        } else {
            write!(self, " |")?;

            let row = &node.parent().unwrap().data().value;
            let in_header = match *row {
                NodeValue::TableRow(ref ntr) => ntr.header,
                _ => panic!(),
            };

            if in_header && node.next_sibling().is_none() {
                let table = &node.parent().unwrap().parent().unwrap().data().value;
                let alignments = match table {
                    NodeValue::Table(nt) => &nt.alignments,
                    _ => panic!(),
                };

                self.cr();
                write!(self, "|")?;
                for a in alignments {
                    write!(
                        self,
                        " {} |",
                        match *a {
                            TableAlignment::Left => ":--",
                            TableAlignment::Center => ":-:",
                            TableAlignment::Right => "--:",
                            TableAlignment::None => "---",
                        }
                    )?;
                }
                self.cr();
            }
        }
        Ok(())
    }

    fn precedes_swallowed_block(&self, node: Node<'a>) -> bool {
        let mut node = node;
        loop {
            if self.precedes_written_block(node) {
                return true;
            }
            match node.parent() {
                Some(parent) if self.analysis.blanks.unwraps(parent) => node = parent,
                Some(parent) => return node_matches!(parent, NodeValue::BlockDirective(..)),
                None => return false,
            }
        }
    }

    fn precedes_written_block(&self, node: Node<'a>) -> bool {
        node.following_siblings().skip(1).any(|next| {
            let empty = self.analysis.blanks.is_empty_paragraph(next)
                || (node_matches!(next, NodeValue::FootnoteDefinition(..))
                    && next.first_child().is_none());
            !empty && !self.writes_footnote_definition(next)
        })
    }

    fn writes_footnote_definition(&self, node: Node<'a>) -> bool {
        match node.data().value {
            NodeValue::FootnoteDefinition(ref nfd) => written_footnote_definition_label(
                node,
                &nfd.name,
                self.options,
                &self.analysis.footnote_spans,
                &self.analysis.footnote_references,
            )
            .is_some(),
            _ => false,
        }
    }

    fn format_footnote_definition(
        &mut self,
        node: Node<'a>,
        name: &str,
        entering: bool,
    ) -> fmt::Result {
        let Some(label) = written_footnote_definition_label(
            node,
            name,
            self.options,
            &self.analysis.footnote_spans,
            &self.analysis.footnote_references,
        ) else {
            return Ok(());
        };
        if entering {
            self.footnote_ix += 1;
            writeln!(self, "[^{}]:", label)?;
            write!(self.prefix, "    ")?;
        } else {
            let new_len = self.prefix.len() - 4;
            self.prefix.truncate(new_len);
            self.cr();
        }
        Ok(())
    }

    fn format_footnote_reference(&mut self, name: &str, entering: bool) -> fmt::Result {
        if !entering {
            return Ok(());
        }
        match self.footnote_reference_label(name) {
            Some(label) => {
                write!(self, "[^{}]", label)?;
                self.escape_after_footnote_reference = true;
                Ok(())
            }
            None => self.output(&format!("[^{name}]"), false, Escaping::Normal),
        }
    }

    fn format_math(&mut self, math: &NodeMath, node: Node<'a>, entering: bool) -> fmt::Result {
        if !entering {
            return Ok(());
        }

        if !math.dollar_math {
            self.output("$", false, Escaping::Literal)?;
            self.write_code_span(&math.literal)?;
            return self.output("$", false, Escaping::Literal);
        }

        let literal = &*strings::line_endings_to_spaces(&math.literal);
        let extension = &self.options.extension;
        let dollars = extension.math_dollars
            && dollar_math_holds(literal, math.display_math, extension.math_code);
        let latex = extension.math_latex && latex_math_holds(literal, math.display_math);
        let precedes_digit = !math.display_math
            && self
                .analysis
                .blanks
                .following_content(node)
                .is_some_and(|next| match next.data().value {
                    NodeValue::Text(ref text) => {
                        text.as_bytes().first().is_some_and(|&b| isdigit(b))
                    }
                    _ => false,
                });
        let use_latex = latex && (math.latex || !dollars || precedes_digit);
        let (start_fence, end_fence) = match (math.display_math, use_latex) {
            (true, true) => ("\\[", "\\]"),
            (false, true) => ("\\(", "\\)"),
            (true, false) => ("$$", "$$"),
            (false, false) => ("$", "$"),
        };

        if use_latex || dollars {
            self.output(start_fence, false, Escaping::Literal)?;
            self.output(literal, false, Escaping::Literal)?;
            self.output(end_fence, false, Escaping::Literal)?;
            self.after_dollar_math = end_fence == "$";
            Ok(())
        } else {
            self.output(
                &format!("{start_fence}{literal}{end_fence}"),
                false,
                Escaping::Normal,
            )
        }
    }

    fn format_math_block(
        &mut self,
        node: Node<'a>,
        math: &NodeMathBlock,
        entering: bool,
    ) -> fmt::Result {
        if !entering {
            return Ok(());
        }

        let absorbed = self
            .analysis
            .blanks
            .previous_block(node)
            .is_some_and(|previous| {
                node_matches!(previous, NodeValue::List(..) | NodeValue::DescriptionList)
            });
        let fence_offset = if absorbed || self.analysis.blanks.follows_marker(node) {
            0
        } else {
            math.fence_offset
        };
        let Some(latex) = [math.latex, !math.latex]
            .into_iter()
            .find(|&latex| self.math_block_holds(&math.literal, latex, fence_offset))
        else {
            let ncb = NodeCodeBlock::fenced("math", math.literal.clone());
            return self.format_code_block(node, &ncb, entering);
        };

        let (open, close) = NodeMathBlock::fences(latex);
        if self.callout_title_depth > 0 {
            return self.write_str(open);
        }

        let first_in_list_item = self.analysis.blanks.follows_marker(node);
        if !first_in_list_item {
            self.blankline();
        }
        // Restore the indentation stripped by the parser so literal
        // fences do not become closing fences on reparse.
        let indent = " ".repeat(fence_offset);
        self.write_str(&indent)?;
        self.write_str(open)?;
        let prefix_len = self.prefix.len();
        self.prefix.push_str(&indent);
        self.cr();
        self.write_str(&math.literal)?;
        if !math.literal.is_empty() && !math.literal.ends_with('\n') {
            self.cr();
        }
        self.write_str(close)?;
        self.prefix.truncate(prefix_len);
        self.blankline();

        Ok(())
    }

    fn math_block_holds(&self, literal: &str, latex: bool, fence_offset: usize) -> bool {
        let extension = &self.options.extension;
        let close = NodeMathBlock::fences(latex).1;
        let enabled = if latex {
            extension.math_latex && extension.math_latex_block
        } else {
            extension.math_dollars && extension.math_dollars_block
        };
        enabled
            && fence_offset <= 3
            && !literal.split(['\r', '\n']).any(|line| {
                let content = line.trim_start_matches([' ', '\t']);
                let start = self.prefix.len() + fence_offset;
                let end =
                    line[..line.len() - content.len()]
                        .bytes()
                        .fold(start, |column, b| match b {
                            b'\t' => column + TAB_STOP - column % TAB_STOP,
                            _ => column + 1,
                        });
                fence_offset + end - start <= 3 && is_math_block_fence(content, close)
            })
    }

    fn format_alert(&mut self, alert: &NodeAlert, entering: bool) -> fmt::Result {
        if !self.options.extension.alerts {
            if entering {
                self.format_block_quote(true)?;
                let title = alert
                    .title
                    .as_deref()
                    .unwrap_or(alert.alert_type.default_title());
                self.output(title, false, Escaping::Normal)?;
                self.blankline();
                return Ok(());
            }
            return self.format_block_quote(false);
        }
        if entering {
            write!(
                self,
                "> [!{}]",
                alert.alert_type.default_title().to_uppercase()
            )?;
            let callouts = self.options.extension.ofm_callouts;
            let title = alert
                .title
                .as_deref()
                .or_else(|| callouts.then(|| alert.alert_type.default_title()));
            if let Some(mut title) = title {
                let space = title.chars().next().filter(|c| c.is_whitespace());
                if !callouts {
                    write!(self, " ")?;
                } else if title.starts_with(['+', '-']) {
                    write!(self, "\\")?;
                } else if let Some(space) = space {
                    write!(self, "&#{};", space as u32)?;
                    title = &title[space.len_utf8()..];
                }
                self.write_title_info(title, false, false)?;
            }
            writeln!(self)?;
            write!(self, "> ")?;
            self.begin_content = true;
            write!(self.prefix, "> ")?;
        } else {
            self.leave_quote()?;
        }
        Ok(())
    }

    fn format_callout(&mut self, node: Node<'a>, nc: &NodeCallout, entering: bool) -> fmt::Result {
        if !callout_header_holds(nc, &self.options.extension) {
            return self.format_block_quote(entering);
        }
        if entering {
            let mut header = String::from("[!");
            header.push_str(&nc.callout_type);
            match &nc.metadata {
                Some(meta) => {
                    header.push('|');
                    header.push_str(meta);
                }
                None => {
                    if nc.callout_type.is_empty() {
                        header.push(' ');
                    }
                }
            }
            header.push(']');
            match nc.fold {
                CalloutFold::Expanded => header.push('+'),
                CalloutFold::Collapsed => header.push('-'),
                CalloutFold::None => {}
            }
            write!(self, "> ")?;
            self.output(&header, false, Escaping::Literal)?;
            self.begin_content = true;
            write!(self.prefix, "> ")?;
            // No title container: body starts on the next line.
            let has_title = node
                .first_child()
                .is_some_and(|ch| node_matches!(ch, NodeValue::CalloutTitle));
            if !has_title && self.callout_title_depth > 0 {
                write!(self, " ")?;
            } else if !has_title {
                self.cr();
            }
        } else {
            self.leave_quote()?;
        }
        Ok(())
    }

    fn format_callout_title(&mut self, node: Node<'a>, entering: bool) -> fmt::Result {
        let transparent = node
            .parent()
            .is_some_and(|parent| match parent.data().value {
                NodeValue::Callout(ref nc) => !callout_header_holds(nc, &self.options.extension),
                _ => false,
            });
        if transparent {
            return Ok(());
        }
        if entering {
            // Save state and enter single-line title mode.
            self.callout_title_state_stack.push((
                self.no_linebreaks,
                self.in_tight_list_item,
                self.last_breakable,
                self.allow_wrap,
                self.need_cr,
            ));
            self.callout_title_depth += 1;
            self.no_linebreaks = true;
            self.allow_wrap = false;
            self.last_breakable = Breakable::default();
            self.need_cr = 0;
            write!(self, " ")?;
            self.begin_content = true;
        } else {
            self.callout_title_depth -= 1;
            if let Some((no_lb, tight, lb, wrap, cr)) = self.callout_title_state_stack.pop() {
                self.no_linebreaks = no_lb;
                self.in_tight_list_item = tight;
                self.last_breakable = lb;
                self.allow_wrap = wrap;
                self.need_cr = cr;
            }
            if self.callout_title_depth > 0 {
                // Still inside an outer title; stay on the same line.
            } else {
                self.cr();
            }
        }
        Ok(())
    }

    fn format_subtext(&mut self, entering: bool) -> fmt::Result {
        if entering {
            write!(self, "-# ")?;
            self.begin_content = true;
            self.no_linebreaks = true;
        } else {
            self.no_linebreaks = false;
            self.blankline();
        }
        Ok(())
    }

    fn format_block_directive(
        &mut self,
        node: Node<'a>,
        nbd: &NodeBlockDirective,
        entering: bool,
    ) -> fmt::Result {
        if self.analysis.blanks.unwraps(node) {
            return Ok(());
        }
        if entering {
            self.directive_depth += 1;
        } else {
            self.directive_depth -= 1;
        }
        let fence = ":".repeat(self.analysis.directive_fences[&ptr::from_ref(node)]);
        if entering {
            if self.callout_title_depth > 0 {
                write!(self, "{fence}")?;
                self.write_title_info(&nbd.info, true, false)?;
            } else {
                write!(self, "{fence}")?;
                if nbd.info.starts_with(':') {
                    write!(self, " ")?;
                }
                self.write_title_info(&nbd.info, false, false)?;
                writeln!(self)?;
            }
            self.begin_content = true;
        } else if self.callout_title_depth == 0 {
            self.cr();
            if node.ancestors().skip(1).any(tight_container) {
                self.need_cr = min(self.need_cr, 1);
            }
            write!(self, "{fence}")?;
            self.blankline();
        }
        Ok(())
    }
}

fn directive_fences<'a>(
    node: Node<'a>,
    unwrapped: &HashSet<*const AstNode<'a>>,
) -> HashMap<*const AstNode<'a>, usize> {
    let mut fences = HashMap::new();
    let mut runs = vec![0];
    for edge in node.traverse() {
        match edge {
            NodeEdge::Start(_) => runs.push(0),
            NodeEdge::End(node) => {
                let inner = runs.pop().unwrap();
                let run = match node.data().value {
                    NodeValue::BlockDirective(..) if unwrapped.contains(&ptr::from_ref(node)) => {
                        inner
                    }
                    NodeValue::BlockDirective(ref nbd) => {
                        let fence = max(3, nbd.fence_length).max(inner + 1);
                        fences.insert(ptr::from_ref(node), fence);
                        fence
                    }
                    ref value => inner.max(literal_colon_run(value)),
                };
                let outer = runs.last_mut().unwrap();
                *outer = max(*outer, run);
            }
        }
    }
    fences
}

fn literal_colon_run(value: &NodeValue) -> usize {
    let literal = match *value {
        NodeValue::CodeBlock(ref ncb) => &ncb.literal,
        NodeValue::HtmlBlock(ref nhb) => &nhb.literal,
        NodeValue::MathBlock(ref nmb) => &nmb.literal,
        NodeValue::MultilineComment(ref ncb) => &ncb.literal,
        NodeValue::HtmlInline(ref literal) | NodeValue::Raw(ref literal) => literal,
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexBlock(ref nhb) => &nhb.literal,
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexInline(ref literal) => literal,
        _ => return 0,
    };
    longest_byte_sequence(literal.as_bytes(), b':')
}

fn longest_byte_sequence(buffer: &[u8], ch: u8) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for c in buffer {
        if *c == ch {
            current += 1;
        } else {
            if current > longest {
                longest = current;
            }
            current = 0;
        }
    }
    if current > longest {
        longest = current;
    }
    longest
}

fn shortest_unused_sequence(buffer: &[u8], f: u8, least: usize) -> usize {
    let mut used = HashSet::<usize>::new();
    let mut current = 0;
    for c in buffer {
        if *c == f {
            current += 1;
        } else {
            if current > 0 {
                used.insert(current);
            }
            current = 0;
        }
    }

    if current > 0 {
        used.insert(current);
    }

    let mut i = least;
    while used.contains(&i) {
        i += 1;
    }
    i
}

fn autolink_address(nl: &NodeLink) -> &str {
    trim_start_match(&nl.url, "mailto:")
}

fn is_autolink(node: Node<'_>, nl: &NodeLink) -> bool {
    if nl.url.is_empty() || scanners::scheme(&nl.url).is_none() || has_attributes(node) {
        return false;
    }

    if !nl.title.is_empty() {
        return false;
    }

    let link_text = match node
        .first_child()
        .filter(|child| child.next_sibling().is_none())
    {
        None => return false,
        Some(child) => match child.data().value {
            NodeValue::Text(ref t) => t.clone(),
            _ => return false,
        },
    };

    let candidate = autolink_address(nl);
    if candidate != link_text {
        return false;
    }

    let delimited = format!("{candidate}>");
    let kind = match scanners::autolink_uri(&delimited) {
        Some(len) if len == delimited.len() => AutolinkType::Uri,
        Some(_) => return false,
        None if scanners::autolink_email(&delimited) == Some(delimited.len()) => {
            AutolinkType::Email
        }
        None => return false,
    };

    strings::clean_autolink(candidate, kind) == nl.url
        && entity::unescape_html(candidate) == candidate
}

#[cfg(feature = "attributes")]
fn has_attributes(node: Node<'_>) -> bool {
    !attribute_parts(node).is_empty()
}

#[cfg(feature = "attributes")]
fn attribute_parts(node: Node<'_>) -> Vec<String> {
    let ast = node.data();
    let Some(attrs) = ast.attrs.as_deref() else {
        return vec![];
    };
    let id = attrs
        .id
        .iter()
        .map(|id| format!("#{}", attribute_value(id)));
    let classes = attrs
        .classes
        .iter()
        .filter(|class| !class.is_empty())
        .map(|class| format!(".{}", attribute_value(class)));
    let pairs = attrs
        .pairs
        .iter()
        .filter(|(key, _)| attribute_key_holds(key))
        .map(|(key, value)| format!("{key}={}", attribute_value(value)));
    id.chain(classes).chain(pairs).collect()
}

#[cfg(not(feature = "attributes"))]
fn has_attributes(_node: Node<'_>) -> bool {
    false
}

#[cfg(feature = "attributes")]
fn attribute_key_holds(key: &str) -> bool {
    let mut chars = key.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | ':'))
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        && !key.eq_ignore_ascii_case("id")
        && !key.eq_ignore_ascii_case("class")
}

#[cfg(feature = "attributes")]
fn attribute_value(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '%'))
    {
        return value.to_string();
    }
    let mut quoted = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '&' => quoted.push_str("&amp;"),
            '\n' => quoted.push_str("&#10;"),
            '\r' => quoted.push_str("&#13;"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

fn escaped_char(node: Node<'_>) -> Option<char> {
    let child = node
        .first_child()
        .filter(|child| child.next_sibling().is_none())?;
    match child.data().value {
        NodeValue::Text(ref literal) => match *literal.as_bytes() {
            [b] if ispunct(b) => Some(b as char),
            _ => None,
        },
        _ => None,
    }
}

fn wikilink_title_escape(node: Node<'_>, c: char) -> bool {
    c == '|' && !node_matches!(node, NodeValue::WikiLink(..))
}

fn table_escape(node: Node<'_>, c: char) -> bool {
    match node.data().value {
        NodeValue::Table(..) | NodeValue::TableRow(..) | NodeValue::TableCell => false,
        _ => c == '|',
    }
}

const MINIMIZE_BUDGET: usize = 1 << 22;

fn minimize_commonmark(text: &mut String, original_options: &Options) {
    let mut options = original_options.clone();
    options.render.experimental_minimize_commonmark = false;

    let ixs: Vec<usize> = text
        .as_bytes()
        .iter()
        .enumerate()
        .filter_map(|(ix, &c)| if c == b'\\' { Some(ix) } else { None })
        .collect();
    if ixs.len().saturating_mul(text.len()) > MINIMIZE_BUDGET {
        return;
    }

    let original_arena = Arena::new();
    let original = crate::parse_document(&original_arena, text, &options);

    let mut adjust = 0;
    for ix in ixs {
        text.remove(ix - adjust);

        let arena = Arena::new();
        let root = crate::parse_document(&arena, text, &options);

        if same_document(original, root) {
            adjust += 1;
        } else {
            text.insert(ix - adjust, '\\');
        }
    }
}

fn same_document(a: Node<'_>, b: Node<'_>) -> bool {
    let mut a = a.traverse();
    let mut b = b.traverse();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(NodeEdge::Start(x)), Some(NodeEdge::Start(y)))
            | (Some(NodeEdge::End(x)), Some(NodeEdge::End(y))) => {
                if !same_node(&x.data(), &y.data()) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

fn same_node(x: &Ast, y: &Ast) -> bool {
    #[cfg(feature = "attributes")]
    if x.attrs != y.attrs {
        return false;
    }
    match (&x.value, &y.value) {
        (NodeValue::TaskItem(t), NodeValue::TaskItem(u)) => t.symbol == u.symbol,
        (v, w) => v == w,
    }
}

/// Escapes the input, rendering it suitable for inclusion in a CommonMark
/// document in a place where regular inline parsing is occurring. Note that
/// this is not minimal --- there will be more escaping backslashes in the
/// output than is strictly necessary. The rendering will not be affected,
/// however.
pub fn escape_inline(text: &str) -> String {
    let mut result = String::with_capacity(text.len() * 3 / 2);

    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c < '\x20'
            || c == '*'
            || c == '_'
            || c == '['
            || c == ']'
            || c == '#'
            || c == '<'
            || c == '>'
            || c == '\\'
            || c == '`'
            || c == '~'
            || c == '^'
            || c == '!'
            || c == '&'
            || (c == '%' && chars.peek() == Some(&'%'))
            || c == '!'
            || c == '-'
            || c == '+'
            || c == '='
            || c == '.'
            || c == '('
            || c == ')'
            || c == '"'
        {
            if ispunct(c as u8) {
                write!(&mut result, "\\{}", c).unwrap();
            } else {
                write!(&mut result, "&#{};", c as u8).unwrap();
            }
        } else {
            result.push(c);
        }
    }

    result
}

/// Escapes the input URL, rendering it suitable for inclusion as a [link
/// destination] per the CommonMark spec.
///
/// [link destination]: https://spec.commonmark.org/0.31.2/#link-destination
pub fn escape_link_destination(url: &str) -> String {
    let mut result = String::with_capacity(url.len() * 3 / 2);

    result.push('<');
    for c in url.chars() {
        match c {
            '<' | '>' => {
                result.push('\\');
                result.push(c);
            }
            '\n' => result.push_str("%0A"),
            '\r' => result.push_str("%0D"),
            _ => result.push(c),
        }
    }
    result.push('>');

    result
}

fn dollar_math_holds(literal: &str, display_math: bool, math_code: bool) -> bool {
    let literal = literal.as_bytes();
    let (Some(&first), Some(&last)) = (literal.first(), literal.last()) else {
        return false;
    };
    let escaped = |end: usize| {
        literal[..end]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 1
    };
    if first == b'$' || escaped(literal.len()) {
        return false;
    }
    if display_math {
        return literal.iter().enumerate().all(|(i, &b)| {
            b != b'$' || escaped(i) || literal.get(i + 1).is_some_and(|&n| n != b'$')
        });
    }
    !isspace(first)
        && (!math_code || first != b'`')
        && !isspace(last)
        && literal
            .iter()
            .enumerate()
            .all(|(i, &b)| b != b'$' || escaped(i))
}

fn latex_math_holds(literal: &str, display_math: bool) -> bool {
    let closer = if display_math { b']' } else { b')' };
    let literal = literal.as_bytes();
    let mut i = 0;
    while i < literal.len() {
        if literal[i] == b'\\' {
            if literal.get(i + 1) == Some(&closer) {
                return false;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    !literal.is_empty() && i == literal.len()
}

fn inline_comment_holds(literal: &str) -> bool {
    !literal.contains(['\n', '\r']) && !literal.contains("%%") && !literal.ends_with('%')
}

fn multiline_comment_holds(literal: &str) -> bool {
    let first_line = literal.split(['\n', '\r']).next().unwrap();
    !first_line.contains('%') && !literal.contains("%%") && !literal.ends_with('%')
}

fn footnote_label(name: &str, extension: &Extension, spans: [bool; 4]) -> Option<String> {
    if name.is_empty() || name.contains(']') || (extension.math_latex && name.contains('[')) {
        return None;
    }
    let [angle_spans, backtick_spans, dollar_spans, percent_spans] = spans;
    let escape_backticks = backtick_spans && !backtick_runs_pair(name);
    let mut label = String::with_capacity(name.len());
    let mut chars = name.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let escaped = match chars.peek() {
            Some(&(_, next)) if c == '\\' && next.is_ascii_punctuation() => Some(next),
            _ => None,
        };
        if let Some(next) = escaped {
            label.push('\\');
            label.push(next);
            chars.next();
            continue;
        }
        let escape = match c {
            '[' => true,
            '\\' => chars.peek().is_none(),
            '<' => angle_spans && (phoenix_heex(extension) || angle_may_span(&name[i + 1..])),
            '`' => escape_backticks,
            '$' => dollar_spans && (extension.math_dollars || extension.math_code),
            '%' => percent_spans && extension.ofm_comments,
            '{' | '}' => phoenix_heex(extension),
            _ => false,
        };
        if escape {
            label.push('\\');
        }
        label.push(match c {
            ' ' | '\t' | '\r' | '\n' => '\u{a0}',
            _ => c,
        });
    }
    Some(label)
}

#[cfg(feature = "phoenix_heex")]
fn phoenix_heex(extension: &Extension) -> bool {
    extension.phoenix_heex
}

#[cfg(not(feature = "phoenix_heex"))]
fn phoenix_heex(_extension: &Extension) -> bool {
    false
}

#[cfg(feature = "phoenix_heex")]
fn opens_heex_tag(extension: &Extension, s: &str) -> bool {
    extension.phoenix_heex && (s.starts_with("<%") || scanners::phoenix_opening_tag(s).is_some())
}

#[cfg(not(feature = "phoenix_heex"))]
fn opens_heex_tag(_extension: &Extension, _s: &str) -> bool {
    false
}

fn angle_may_span(after: &str) -> bool {
    after.starts_with(['!', '?'])
        || (scanners::scheme(after).is_some() && scanners::autolink_uri(after).is_none())
}

fn backtick_runs_pair(s: &str) -> bool {
    let mut runs = s
        .as_bytes()
        .chunk_by(|a, b| a == b)
        .filter(|run| run[0] == b'`')
        .map(<[u8]>::len);
    while let Some(open) = runs.next() {
        if !runs.any(|close| close == open) {
            return false;
        }
    }
    true
}

const SPAN_OPENERS: [char; 4] = ['<', '`', '$', '%'];

const SPAN_CLOSERS: [char; 4] = ['>', '`', '$', '%'];

fn spanned_footnote_names(root: Node<'_>) -> [HashSet<String>; 4] {
    let mut spanned: [HashSet<String>; 4] = Default::default();
    let mut pending: [Vec<String>; 4] = Default::default();
    for node in root.descendants() {
        let closers = match node.data().value {
            ref value if value.block() => {
                pending.iter_mut().for_each(Vec::clear);
                continue;
            }
            NodeValue::Text(ref literal) => SPAN_CLOSERS.map(|c| literal.contains(c)),
            NodeValue::FootnoteReference(ref nfr) => SPAN_CLOSERS.map(|c| nfr.name.contains(c)),
            NodeValue::SoftBreak
            | NodeValue::LineBreak
            | NodeValue::Emph(..)
            | NodeValue::Strong(..)
            | NodeValue::Strikethrough(..) => continue,
            _ => [true; 4],
        };
        for (i, _) in closers.iter().enumerate().filter(|&(_, &closes)| closes) {
            spanned[i].extend(pending[i].drain(..));
        }
        if let NodeValue::FootnoteReference(ref nfr) = node.data().value
            && nfr.name.contains(SPAN_OPENERS)
        {
            let name = strings::normalize_label(&nfr.name, Case::Fold);
            for (i, &closes) in closers.iter().enumerate() {
                if closes && SPAN_CLOSERS[i] != '`' {
                    spanned[i].insert(name.clone());
                } else {
                    pending[i].push(name.clone());
                }
            }
        }
    }
    spanned
}

fn referenced_footnote_names(root: Node<'_>) -> HashSet<String> {
    root.descendants()
        .filter_map(|node| match node.data().value {
            NodeValue::FootnoteReference(ref nfr) => {
                Some(strings::normalize_label(&nfr.name, Case::Fold))
            }
            _ => None,
        })
        .collect()
}

fn unlabelled_footnote_definitions<'a>(
    root: Node<'a>,
    options: &Options,
    spanned: &[HashSet<String>; 4],
    referenced: &HashSet<String>,
) -> HashSet<*const AstNode<'a>> {
    root.descendants()
        .filter(|&node| match node.data().value {
            NodeValue::FootnoteDefinition(ref nfd) => {
                written_footnote_definition_label(node, &nfd.name, options, spanned, referenced)
                    .is_none()
            }
            _ => false,
        })
        .map(ptr::from_ref)
        .collect()
}

fn unwritten_block_directives<'a>(
    root: Node<'a>,
    options: &Options,
) -> impl Iterator<Item = *const AstNode<'a>> {
    root.descendants()
        .filter(|&node| match node.data().value {
            NodeValue::BlockDirective(ref nbd) => {
                !options.extension.block_directive || nbd.info.bytes().all(isspace)
            }
            _ => false,
        })
        .map(ptr::from_ref)
}

fn written_footnote_labels(
    root: Node<'_>,
    options: &Options,
    spanned: &[HashSet<String>; 4],
    referenced: &HashSet<String>,
) -> HashSet<String> {
    root.descendants()
        .filter_map(|node| match node.data().value {
            NodeValue::FootnoteDefinition(ref nfd) => {
                written_footnote_definition_label(node, &nfd.name, options, spanned, referenced)
                    .map(|label| strings::normalize_label(&label, Case::Fold))
            }
            _ => None,
        })
        .collect()
}

fn written_footnote_definition_label(
    node: Node<'_>,
    name: &str,
    options: &Options,
    spanned: &[HashSet<String>; 4],
    referenced: &HashSet<String>,
) -> Option<String> {
    let extension = &options.extension;
    if !extension.footnotes || in_callout_title(node, extension) {
        return None;
    }
    let scans = !name.is_empty() && !name.contains([']', ' ', '\t', '\r', '\n']);
    let left_unreferenced = options.parse.leave_footnote_definitions
        && scans
        && !referenced.contains(&strings::normalize_label(name, Case::Fold));
    if left_unreferenced {
        return Some(name.to_string());
    }
    spanned_footnote_label(name, extension, spanned)
}

fn spanned_footnote_label(
    name: &str,
    extension: &Extension,
    spanned: &[HashSet<String>; 4],
) -> Option<String> {
    if !name.contains(SPAN_OPENERS) {
        return footnote_label(name, extension, [false; 4]);
    }
    let name_folded = strings::normalize_label(name, Case::Fold);
    let spans = [0, 1, 2, 3].map(|i| spanned[i].contains(&name_folded));
    footnote_label(name, extension, spans)
}

fn callout_header_holds(nc: &NodeCallout, extension: &Extension) -> bool {
    let header_safe = |s: &str| !s.contains([']', '\r', '\n']);
    extension.ofm_callouts
        && header_safe(&nc.callout_type)
        && nc.metadata.as_deref().is_none_or(header_safe)
}

fn in_callout_title(node: Node<'_>, extension: &Extension) -> bool {
    node.ancestors().any(|ancestor| {
        node_matches!(ancestor, NodeValue::CalloutTitle)
            && ancestor
                .parent()
                .is_some_and(|parent| match parent.data().value {
                    NodeValue::Callout(ref nc) => callout_header_holds(nc, extension),
                    _ => false,
                })
    })
}

#[derive(Clone, Copy)]
enum LineStart {
    Block,
    Continuation,
}

fn follows_task_marker(block: Node<'_>) -> bool {
    block.previous_sibling().is_none()
        && block
            .parent()
            .is_some_and(|parent| node_matches!(parent, NodeValue::TaskItem(..)))
}

fn is_starred(node: Node<'_>) -> bool {
    node_matches!(node, NodeValue::Emph(..) | NodeValue::Strong(..))
}

#[derive(Clone, Copy)]
enum End {
    First,
    Last,
}

impl End {
    fn of(self, literal: &str) -> Option<char> {
        match self {
            End::First => literal.chars().next(),
            End::Last => literal.chars().next_back(),
        }
    }
}

fn written_char(c: char) -> char {
    if c == '\0' { '\u{fffd}' } else { c }
}

fn html_block_closer(nhb: &NodeHtmlBlock) -> String {
    match nhb.block_type {
        1 => {
            let name: String = nhb
                .literal
                .trim_start()
                .chars()
                .skip(1)
                .take_while(char::is_ascii_alphabetic)
                .collect();
            format!("</{name}>")
        }
        2 => "-->".to_string(),
        3 => "?>".to_string(),
        4 => ">".to_string(),
        _ => "]]>".to_string(),
    }
}

fn leading_run(s: &[u8]) -> usize {
    s.iter().take_while(|&b| s.first() == Some(b)).count()
}

fn starts_line_safely(rest: &[u8], run: usize) -> bool {
    let Some(&first) = rest.first() else {
        return false;
    };
    let worded = |b: u8| b.is_ascii_alphabetic() || !b.is_ascii();
    let longest_run = match first {
        _ if worded(first) => return true,
        b'\\' | b'&' | b'(' | b')' | b'"' | b'\'' | b',' | b'.' | b';' | b'?' | b'/' | b'!'
        | b'@' | b']' | b'^' => return true,
        b'*' | b'_' | b'-' | b'+' | b'=' | b'#' | b'|' | b'[' => usize::MAX,
        b'`' | b'~' | b':' => 2,
        b'$' | b'%' => 1,
        _ => return false,
    };
    run <= longest_run && rest.get(run).is_some_and(|&b| worded(b) || isdigit(b))
}

fn stays_open(block: Node<'_>) -> bool {
    match block.data().value {
        NodeValue::HtmlBlock(ref nhb) => html_block_open(nhb),
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexBlock(ref nhb) => heex_block_closer(nhb).is_some(),
        _ => false,
    }
}

#[cfg(feature = "phoenix_heex")]
fn heex_block_closer(nhb: &NodeHeexBlock) -> Option<String> {
    let literal = nhb.literal.trim_start_matches([' ', '\t']);
    let (_, mut scan) = Scan::open(literal)?;
    let closed = literal
        .split(['\r', '\n'])
        .any(|line| scan.feed(line.trim_start_matches([' ', '\t'])).is_some());
    (!closed).then(|| scan.closer())
}

fn html_block_open(nhb: &NodeHtmlBlock) -> bool {
    let last_line = nhb.literal.lines().next_back().unwrap_or("");
    match nhb.block_type {
        1 => !scanners::html_block_end_1(last_line),
        2 => !scanners::html_block_end_2(last_line),
        3 => !scanners::html_block_end_3(last_line),
        4 => !scanners::html_block_end_4(last_line),
        5 => !scanners::html_block_end_5(last_line),
        _ => false,
    }
}

fn is_word_char(c: char) -> bool {
    !c.is_whitespace() && !c.is_punctuation() && !c.is_symbol()
}

fn ends_in_paragraph(block: Node<'_>) -> bool {
    let mut last = block;
    loop {
        match last.last_child() {
            Some(child) if node_matches!(child, NodeValue::Paragraph) => return true,
            Some(child) if child.data().value.block() => last = child,
            _ => return false,
        }
    }
}

fn writes_bracket(node: Node<'_>) -> bool {
    node_matches!(
        node,
        NodeValue::Link(..) | NodeValue::WikiLink(..) | NodeValue::FootnoteReference(..)
    )
}

fn rebulleted_lists<'a>(
    root: Node<'a>,
    options: &Options,
    blanks: &Blanks<'a>,
) -> HashSet<*const AstNode<'a>> {
    let bullet = options.render.list_style as u8;
    root.descendants()
        .filter_map(|node| {
            let NodeValue::CodeBlock(ref ncb) = node.data().value else {
                return None;
            };
            let item = blanks.marked_item(node)?;
            let continues = keeps_default_info_off(node, ncb, options)
                && continues_thematic_break(&ncb.literal, bullet, blanks.bullets_on_line(item));
            if continues { item.parent() } else { None }
        })
        .filter(|list| node_matches!(list, NodeValue::List(..)))
        .map(ptr::from_ref)
        .collect()
}

fn continues_thematic_break(literal: &str, bullet: u8, bullets_before: usize) -> bool {
    let line = literal
        .split(['\r', '\n'])
        .next()
        .unwrap_or_default()
        .as_bytes();
    let bullets = line.iter().filter(|&&b| b == bullet).count();
    matches!(bullet, b'-' | b'*')
        && bullets > 0
        && bullets_before + bullets >= THEMATIC_BREAK_LENGTH
        && line
            .iter()
            .all(|&b| b == bullet || matches!(b, b' ' | b'\t'))
}

fn keeps_default_info_off(node: Node<'_>, ncb: &NodeCodeBlock, options: &Options) -> bool {
    !(ncb.fenced || strings::is_blank_to_line_end(&ncb.literal))
        && ncb.info.is_empty()
        && options.parse.default_info().is_some()
        && !options.render.prefer_fenced
        && !(fenced_code_attributes(options) && has_attributes(node))
}

fn fenced_code_attributes(options: &Options) -> bool {
    #[cfg(feature = "attributes")]
    return options.extension.fenced_code_attributes;
    #[cfg(not(feature = "attributes"))]
    return false;
}

fn starts_after_blank_line(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::HtmlBlock(ref nhb) => !nhb.literal.starts_with('<'),
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexBlock(ref nhb) => heex_block_leaves_marker(nhb),
        _ => false,
    }
}

#[cfg(feature = "phoenix_heex")]
fn heex_block_leaves_marker(nhb: &NodeHeexBlock) -> bool {
    nhb.literal.starts_with([' ', '\t'])
}

fn encoded_autolink(node: Node<'_>, nl: &NodeLink) -> Option<String> {
    if !nl.title.is_empty() || has_attributes(node) {
        return None;
    }
    let child = node
        .first_child()
        .filter(|child| child.next_sibling().is_none())?;
    let NodeValue::Text(ref text) = child.data().value else {
        return None;
    };
    let mut encoded = String::new();
    for c in text.chars() {
        if c == '\0' {
            encoded.push('\u{fffd}');
        } else if c.is_ascii_control() || matches!(c, ' ' | '<' | '>' | '&') {
            write!(encoded, "&#{};", c as u32).unwrap();
        } else {
            encoded.push(c);
        }
    }
    let delimited = format!("{encoded}>");
    (scanners::autolink_uri(&delimited) == Some(delimited.len())
        && strings::clean_autolink(&encoded, AutolinkType::Uri) == nl.url.replace('\0', "\u{fffd}"))
    .then(|| format!("<{encoded}>"))
}

fn links_holding_links<'a>(
    root: Node<'a>,
    extension: &Extension,
) -> (
    HashSet<*const AstNode<'a>>,
    HashMap<*const AstNode<'a>, String>,
) {
    let mut holding = HashSet::new();
    let mut encoded = HashMap::new();
    let mut open = vec![];
    for edge in root.traverse() {
        let (node, entering) = match edge {
            NodeEdge::Start(node) => (node, true),
            NodeEdge::End(node) => (node, false),
        };
        let NodeValue::Link(ref nl) = node.data().value else {
            continue;
        };
        if entering {
            open.push(false);
            continue;
        }
        let holds = open.pop().unwrap();
        if holds {
            holding.insert(ptr::from_ref(node));
        }
        if let Some(outer) = open.last_mut() {
            let autolink = if is_autolink(node, nl) {
                !opens_heex_tag(extension, &format!("<{}>", autolink_address(nl)))
            } else {
                encoded_autolink(node, nl)
                    .filter(|written| !opens_heex_tag(extension, written))
                    .map(|written| encoded.insert(ptr::from_ref(node), written))
                    .is_some()
            };
            *outer |= holds || !autolink;
        }
    }
    (holding, encoded)
}

fn is_line_break(node: Node<'_>) -> bool {
    node_matches!(node, NodeValue::SoftBreak | NodeValue::LineBreak)
}

struct Blanks<'a> {
    comments: bool,
    empty_links: bool,
    unwrapped: HashSet<*const AstNode<'a>>,
    containers: HashMap<*const AstNode<'a>, bool>,
    leading: HashSet<*const AstNode<'a>>,
    trailing: HashSet<*const AstNode<'a>>,
}

impl<'a> Blanks<'a> {
    fn new(
        root: Node<'a>,
        comments: bool,
        empty_links: bool,
        unwrapped: HashSet<*const AstNode<'a>>,
    ) -> Self {
        let mut blanks = Blanks {
            comments,
            empty_links,
            unwrapped,
            containers: HashMap::new(),
            leading: HashSet::new(),
            trailing: HashSet::new(),
        };
        for edge in root.traverse() {
            let NodeEdge::End(node) = edge else {
                continue;
            };
            let container = node_matches!(node, NodeValue::Paragraph)
                || is_emphasis_delimiter_node(&node.data().value)
                || node_matches!(node, NodeValue::Escaped)
                || (blanks.empty_links && node_matches!(node, NodeValue::Link(..)));
            if !container {
                continue;
            }
            let breaks = node
                .children()
                .try_fold(false, |breaks, child| Some(blanks.breaks(child)? || breaks));
            if let Some(breaks) = breaks
                && !(breaks && node_matches!(node, NodeValue::SpoileredText))
            {
                blanks.containers.insert(ptr::from_ref(node), breaks);
            }
        }
        for block in root.descendants().filter(|node| node.data().value.block()) {
            let leading: Vec<_> = block
                .descendants()
                .skip(1)
                .take_while(|&node| blanks.breaks(node).is_some())
                .filter(|&node| is_line_break(node))
                .map(ptr::from_ref)
                .collect();
            let trailing: Vec<_> = block
                .reverse_traverse()
                .skip(1)
                .filter_map(|edge| match edge {
                    NodeEdge::End(node) => Some(node),
                    NodeEdge::Start(_) => None,
                })
                .take_while(|&node| blanks.breaks(node).is_some())
                .filter(|&node| is_line_break(node))
                .map(ptr::from_ref)
                .collect();
            blanks.leading.extend(leading);
            blanks.trailing.extend(trailing);
        }
        blanks
    }

    fn breaks(&self, node: Node<'a>) -> Option<bool> {
        match node.data().value {
            NodeValue::Text(ref text) if text.is_empty() => Some(false),
            NodeValue::CommentInline(ref comment)
                if !(self.comments && inline_comment_holds(&comment.literal)) =>
            {
                Some(false)
            }
            NodeValue::SoftBreak | NodeValue::LineBreak => Some(true),
            _ => self.containers.get(&ptr::from_ref(node)).copied(),
        }
    }

    fn is_empty(&self, node: Node<'a>) -> bool {
        self.breaks(node) == Some(false)
    }

    fn is_line_break(&self, node: Node<'a>) -> bool {
        self.breaks(node) == Some(true)
    }

    fn writes_nothing(&self, node: Node<'a>) -> bool {
        if node_matches!(node, NodeValue::SpoileredText) {
            return self.is_empty(node);
        }
        node.children().all(|child| self.breaks(child).is_some())
    }

    fn previous_content(&self, node: Node<'a>) -> Option<Node<'a>> {
        node.preceding_siblings()
            .skip(1)
            .find(|&previous| !self.is_empty(previous))
    }

    fn following_content(&self, node: Node<'a>) -> Option<Node<'a>> {
        node.following_siblings()
            .skip(1)
            .find(|&next| !self.is_empty(next))
    }

    fn unwraps(&self, node: Node<'a>) -> bool {
        self.unwrapped.contains(&ptr::from_ref(node))
    }

    fn is_empty_paragraph(&self, node: Node<'a>) -> bool {
        node_matches!(node, NodeValue::Paragraph) && self.breaks(node).is_some()
    }

    fn previous_block(&self, node: Node<'a>) -> Option<Node<'a>> {
        self.adjacent_block(
            node,
            |node| node.preceding_siblings(),
            |node| node.reverse_children(),
        )
    }

    fn next_block(&self, node: Node<'a>) -> Option<Node<'a>> {
        self.adjacent_block(
            node,
            |node| node.following_siblings(),
            |node| node.children(),
        )
    }

    fn first_block(&self, node: Node<'a>) -> Option<Node<'a>> {
        node.children()
            .find_map(|child| self.written_block(child, |node| node.children()))
    }

    fn written_block<C>(&self, node: Node<'a>, children: fn(Node<'a>) -> C) -> Option<Node<'a>>
    where
        C: Iterator<Item = Node<'a>>,
    {
        if self.unwraps(node) {
            children(node).find_map(|child| self.written_block(child, children))
        } else {
            (!self.is_empty_paragraph(node)).then_some(node)
        }
    }

    fn written_parent(&self, node: Node<'a>) -> Option<Node<'a>> {
        node.ancestors()
            .skip(1)
            .find(|&ancestor| !self.unwraps(ancestor))
    }

    fn marked_item(&self, node: Node<'a>) -> Option<Node<'a>> {
        let mut node = node;
        loop {
            if node.previous_sibling().is_some() {
                return None;
            }
            let parent = node.parent()?;
            if !self.unwraps(parent) {
                return node_matches!(
                    parent,
                    NodeValue::Item(..) | NodeValue::TaskItem(..) | NodeValue::DescriptionDetails
                )
                .then_some(parent);
            }
            node = parent;
        }
    }

    fn follows_marker(&self, node: Node<'a>) -> bool {
        self.marked_item(node).is_some()
    }

    fn bullets_on_line(&self, item: Node<'a>) -> usize {
        iter::successors(Some(item), |item| self.marked_item(item.parent()?))
            .take_while(|item| {
                matches!(item.data().value, NodeValue::Item(ref nl) if nl.list_type == ListType::Bullet)
            })
            .count()
    }

    fn adjacent_block<S, C>(
        &self,
        node: Node<'a>,
        siblings: fn(Node<'a>) -> S,
        children: fn(Node<'a>) -> C,
    ) -> Option<Node<'a>>
    where
        S: Iterator<Item = Node<'a>>,
        C: Iterator<Item = Node<'a>>,
    {
        let mut from = node;
        loop {
            let adjacent = siblings(from)
                .skip(1)
                .find_map(|sibling| self.written_block(sibling, children));
            match (adjacent, from.parent()) {
                (None, Some(parent)) if self.unwraps(parent) => from = parent,
                (adjacent, _) => return adjacent,
            }
        }
    }

    fn led_block(&self, node: Node<'a>) -> Option<Node<'a>> {
        self.leading
            .contains(&ptr::from_ref(node))
            .then(|| {
                node.ancestors()
                    .find(|ancestor| ancestor.data().value.block())
            })
            .flatten()
    }

    fn trails_block(&self, node: Node<'a>) -> bool {
        self.trailing.contains(&ptr::from_ref(node))
    }

    fn edges_emphasis(&self, node: Node<'a>) -> bool {
        self.edges_emphasis_by(node, |node| self.previous_content(node)) || self.ends_emphasis(node)
    }

    fn ends_emphasis(&self, node: Node<'a>) -> bool {
        self.edges_emphasis_by(node, |node| self.following_content(node))
    }

    fn edges_emphasis_by(
        &self,
        node: Node<'a>,
        neighbour: impl Fn(Node<'a>) -> Option<Node<'a>>,
    ) -> bool {
        let mut inner = node;
        loop {
            if neighbour(inner).is_some() {
                return false;
            }
            match inner.parent() {
                Some(parent) if is_emphasis_delimiter_node(&parent.data().value) => {
                    if self.breaks(parent).is_none() {
                        return !node_matches!(parent, NodeValue::SpoileredText);
                    }
                    inner = parent;
                }
                _ => return false,
            }
        }
    }

    fn line_start(
        &self,
        node: Node<'a>,
        writes_line_ending: impl Fn(Node<'a>) -> bool,
    ) -> Option<LineStart> {
        let mut preceding = node
            .preceding_siblings()
            .skip(1)
            .filter(|&previous| !self.is_empty(previous))
            .peekable();
        let mut ends_line = false;
        while let Some(line_break) = preceding.next_if(|&previous| self.is_line_break(previous)) {
            if writes_line_ending(line_break) {
                ends_line = true;
                break;
            }
        }
        if ends_line {
            return Some(LineStart::Continuation);
        }
        let in_block = node
            .parent()
            .is_some_and(|parent| parent.data().value.block());
        (preceding.peek().is_none() && in_block).then_some(LineStart::Block)
    }

    fn line_end(&self, node: Node<'a>) -> bool {
        match self.following_content(node) {
            Some(next) => self.is_line_break(next),
            None => node
                .parent()
                .is_some_and(|parent| parent.data().value.block()),
        }
    }
}

fn may_interrupt_paragraph(line: &str) -> bool {
    let line = line.trim_start();
    match line.bytes().next() {
        Some(b'|') => line
            .bytes()
            .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'\t')),
        Some(b'%') => line.starts_with("%%"),
        Some(b) => b.is_ascii_digit() || b">#-+*_=`~<{:$[".contains(&b),
        None => false,
    }
}

fn ends_line(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::SoftBreak | NodeValue::LineBreak => true,
        NodeValue::HtmlInline(ref literal) | NodeValue::Raw(ref literal) => {
            literal.contains(['\r', '\n'])
        }
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexInline(ref literal) => literal.contains(['\r', '\n']),
        _ => false,
    }
}

fn absorbs_following_line(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::Paragraph | NodeValue::Table(..) => true,
        NodeValue::HtmlBlock(ref nhb) => nhb.block_type >= 6,
        _ => node.last_child().is_some_and(absorbs_following_line),
    }
}

fn holds_backtick_span(item: Node<'_>) -> bool {
    let Some(lead) = item.first_child() else {
        return false;
    };
    lead.descendants().any(|node| match node.data().value {
        NodeValue::Text(..) => false,
        NodeValue::Code(ref code) => holds_lone_backtick(&code.literal),
        NodeValue::Math(ref math) => !math.dollar_math || holds_lone_backtick(&math.literal),
        NodeValue::HtmlInline(ref literal) | NodeValue::Raw(ref literal) => {
            holds_lone_backtick(literal)
        }
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexInline(ref literal) => holds_lone_backtick(literal),
        NodeValue::Link(ref nl) | NodeValue::Image(ref nl) => {
            holds_lone_backtick(&nl.url) || holds_lone_backtick(&nl.title)
        }
        NodeValue::WikiLink(ref nl) => holds_lone_backtick(&nl.url),
        NodeValue::FootnoteReference(ref nfr) => holds_lone_backtick(&nfr.name),
        _ => false,
    })
}

fn holds_lone_backtick(s: &str) -> bool {
    s.split(|c| c != '`').any(|run| run.len() == 1)
}

fn tight_container(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::List(ref nl) => nl.tight,
        NodeValue::Item(..) | NodeValue::TaskItem(..) => node.parent().is_some_and(tight_container),
        NodeValue::DescriptionItem(ref ndi) => ndi.tight,
        NodeValue::DescriptionDetails => node.parent().is_some_and(tight_container),
        _ => false,
    }
}

#[inline]
fn is_emphasis_delimiter_node(value: &NodeValue) -> bool {
    matches!(
        value,
        NodeValue::Emph(..)
            | NodeValue::Strong(..)
            | NodeValue::Strikethrough(..)
            | NodeValue::Highlight
            | NodeValue::Insert
            | NodeValue::Superscript
            | NodeValue::Subscript
            | NodeValue::SpoileredText
            | NodeValue::Underline
    )
}
