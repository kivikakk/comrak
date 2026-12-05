#[cfg(feature = "attributes")]
mod attributes;
mod autolink;
pub(crate) mod block_ids;
mod callouts;
#[cfg(feature = "grid_table")]
mod fragments;
#[cfg(feature = "grid_table")]
mod grid_table;
mod inlines;
pub mod options;
#[cfg(feature = "phoenix_heex")]
pub mod phoenix_heex;
#[cfg(feature = "shortcodes")]
pub mod shortcodes;
mod table;

use std::borrow::Cow;
use std::cell::Cell;
use std::cmp::{Ordering, min};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt::Debug;
use std::mem;
use std::str;

use smallvec::SmallVec;

use crate::Arena;
use crate::ctype::{isdigit, isspace};
use crate::entity;
use crate::matchers::cr_or_lf_matcher;
use crate::node_matches;
use crate::nodes::{
    self, AlertType, Ast, BlockLines, LineColumn, ListDelimType, ListType, Node, NodeAlert,
    NodeBlockDirective, NodeCallout, NodeCodeBlock, NodeCommentBlock, NodeDescriptionItem,
    NodeFootnoteDefinition, NodeHeading, NodeHtmlBlock, NodeLinkReferenceDefinition, NodeList,
    NodeMathBlock, NodeMultilineBlockQuote, NodeTaskItem, NodeThematicBreak, NodeValue, Sourcepos,
};
use crate::parser::inlines::RefMap;
pub use crate::parser::options::Options;
use crate::scanners;
use crate::strings::{self, Case, split_off_front_matter};

pub(crate) const TAB_STOP: usize = 4;
pub(crate) const CODE_INDENT: usize = 4;

// Very deeply nested lists can cause quadratic performance issues.
// This limits the ancestor count for lists, footnote definitions,
// description items, and fenced containers.
// It is unlikely that a non-contrived markdown document will
// be nested this deeply.
const MAX_NESTING_DEPTH: usize = 100;

const MAX_REF_SIZE_FLOOR: usize = 100_000;

/// Parse a Markdown document to an AST.
///
/// See the documentation of the crate root for an example.
pub fn parse_document<'a>(arena: &'a Arena<'a>, md: &str, options: &Options) -> Node<'a> {
    parse_cancellable(arena, md, options, None).unwrap()
}

/// Like [`parse_document`], but returns [`ParseCancelled`] once `should_cancel`
/// returns `true`. It's called every 256 steps, where a step is a line, an
/// inline or a node.
///
/// ```rust
/// # use std::time::{Duration, Instant};
/// # use comrak::{Arena, Options, try_parse_document};
/// let arena = Arena::new();
/// let deadline = Instant::now() + Duration::from_secs(1);
/// let past_deadline = || Instant::now() >= deadline;
/// let root = try_parse_document(&arena, "Hello, *world*!", &Options::default(), &past_deadline);
/// assert!(root.is_ok());
/// ```
pub fn try_parse_document<'a>(
    arena: &'a Arena<'a>,
    md: &str,
    options: &Options,
    should_cancel: &dyn Fn() -> bool,
) -> Result<Node<'a>, ParseCancelled> {
    parse_cancellable(arena, md, options, Some(should_cancel))
}

fn parse_cancellable<'a>(
    arena: &'a Arena<'a>,
    md: &str,
    options: &Options,
    should_cancel: Option<&dyn Fn() -> bool>,
) -> Result<Node<'a>, ParseCancelled> {
    let root = arena.alloc(
        Ast {
            value: NodeValue::Document,
            sourcepos: (1, 1, 1, 1).into(),
            #[cfg(feature = "attributes")]
            attrs: None,
            open: true,
            last_line_blank: false,
            table_visited: false,
            lines: None,
        }
        .into(),
    );
    let delimiter_arena = typed_arena::Arena::new();
    Parser::new(arena, root, options, should_cancel, &delimiter_arena).parse(md)
}

/// Returned by [`try_parse_document`] when the parse is cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseCancelled;

impl std::fmt::Display for ParseCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("parse cancelled")
    }
}

impl std::error::Error for ParseCancelled {}

const CANCEL_CHECK_INTERVAL: u32 = 256;

pub(crate) struct Cancellation<'o> {
    callback: Option<&'o dyn Fn() -> bool>,
    countdown: Cell<u32>,
    cancelled: Cell<bool>,
}

impl<'o> Cancellation<'o> {
    pub(crate) fn new(callback: Option<&'o dyn Fn() -> bool>) -> Self {
        Cancellation {
            callback,
            countdown: Cell::new(0),
            cancelled: Cell::new(false),
        }
    }

    #[inline]
    pub(crate) fn step(&self) -> bool {
        if self.callback.is_none() {
            return false;
        }
        let countdown = self.countdown.get();
        if countdown > 0 {
            self.countdown.set(countdown - 1);
            return false;
        }
        self.ask()
    }

    #[inline(never)]
    fn ask(&self) -> bool {
        if !self.cancelled.get() {
            let cancel = self.callback.is_some_and(|callback| callback());
            self.cancelled.set(cancel);
            if !cancel {
                self.countdown.set(CANCEL_CHECK_INTERVAL - 1);
            }
        }
        self.cancelled.get()
    }

    pub(crate) fn check(&self) -> Result<(), ParseCancelled> {
        if self.cancelled.get() {
            Err(ParseCancelled)
        } else {
            Ok(())
        }
    }
}

fn is_literal_block(value: &NodeValue) -> bool {
    match value {
        NodeValue::CodeBlock(..)
        | NodeValue::HtmlBlock(..)
        | NodeValue::MathBlock(..)
        | NodeValue::MultilineComment(..) => true,
        #[cfg(feature = "phoenix_heex")]
        NodeValue::HeexBlock(..) => true,
        _ => false,
    }
}

fn ends_with_its_contents(value: &NodeValue) -> bool {
    match value {
        NodeValue::List(..)
        | NodeValue::Item(..)
        | NodeValue::DescriptionList
        | NodeValue::DescriptionItem(..)
        | NodeValue::DescriptionDetails
        | NodeValue::FootnoteDefinition(..)
        | NodeValue::MultilineBlockQuote(..)
        | NodeValue::BlockDirective(..) => true,
        NodeValue::Alert(alert) => alert.multiline,
        _ => false,
    }
}

pub(crate) fn is_math_block_fence(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.starts_with(b"$$")
        && bytes.get(2).is_none_or(|&b| b != b'$')
        && bytes[2..]
            .iter()
            .all(|&b| strings::is_space_or_tab(b) || strings::is_line_end_byte(b))
}

/// Convert all byte-based column values in the AST's sourcepos to char-based.
fn convert_sourcepos_columns_to_chars(
    document: Node<'_>,
    md: &str,
    cancellation: &Cancellation<'_>,
) {
    let lines = strings::lines_with_endings(md);
    let mut columns = vec![None; lines.len()];

    let mut convert = |lc: &mut nodes::LineColumn| {
        if lc.column == 0 {
            return;
        }
        let Some(line) = lines.get(lc.line.wrapping_sub(1)) else {
            return;
        };
        let columns = columns[lc.line - 1].get_or_insert_with(|| CharColumns::new(line));
        lc.column = columns.char_col(lc.column);
    };

    for node in document.descendants() {
        if cancellation.step() {
            return;
        }
        let mut ast = node.data_mut();
        convert(&mut ast.sourcepos.start);
        convert(&mut ast.sourcepos.end);
    }
}

#[derive(Clone)]
enum CharColumns {
    Ascii(usize),
    Starts(Vec<usize>),
}

impl CharColumns {
    fn new(line: &str) -> Self {
        if line.is_ascii() {
            return CharColumns::Ascii(line.len());
        }
        let mut starts = Vec::with_capacity(line.len() + 1);
        let mut count = 0;
        starts.push(count);
        for &b in line.as_bytes() {
            if !is_utf8_continuation(b) {
                count += 1;
            }
            starts.push(count);
        }
        CharColumns::Starts(starts)
    }

    fn char_col(&self, byte_col: usize) -> usize {
        match self {
            CharColumns::Ascii(len) => byte_col.min(len + 1),
            CharColumns::Starts(starts) => match starts.get(byte_col) {
                Some(&count) => count,
                None => starts.last().unwrap() + 1,
            },
        }
    }
}

fn is_utf8_continuation(b: u8) -> bool {
    b & 0xc0 == 0x80
}

#[derive(Clone, Copy)]
struct MarkerRun {
    start: usize,
    end: usize,
    blank_after: bool,
    alert: Option<(AlertType, usize)>,
}

fn alert_after_run(
    line: &str,
    mut pos: usize,
    content_column: usize,
) -> Option<(AlertType, usize)> {
    let bytes = line.as_bytes();
    let mut column = content_column;
    loop {
        match bytes.get(pos) {
            Some(b' ') => column += 1,
            Some(b'\t') => column += TAB_STOP - column % TAB_STOP,
            _ => break,
        }
        pos += 1;
    }
    if column - content_column > CODE_INDENT {
        return None;
    }

    let (alert_type, len) = scanners::alert_type(&line[pos..])?;
    Some((alert_type, pos + len))
}

fn nesting_fits(container: Node<'_>) -> bool {
    container.ancestors().nth(MAX_NESTING_DEPTH).is_none()
}

/// Return whether the byte at the given offset passes the callback.
///
/// Returns `false` if the offset is out of bounds.
fn byte_matches<F>(bytes: &[u8], offset: usize, predicate: F) -> bool
where
    F: Fn(u8) -> bool,
{
    bytes.get(offset).is_some_and(|&b| predicate(b))
}

pub struct Parser<'a: 'd, 'o, 'c, 'd> {
    arena: &'a Arena<'a>,
    delimiter_arena: &'d typed_arena::Arena<inlines::Delimiter<'a, 'd>>,
    options: &'o Options<'c>,
    refmap: RefMap,
    link_ref_defs: Vec<LinkRefDefs<'a>>,
    inline_tables: inlines::ByteTables,
    footnote_defs: inlines::FootnoteDefs<'a>,
    escaped_pipes: Vec<table::EscapedPipes<'a>>,
    root: Node<'a>,
    current: Node<'a>,
    last_matched_container: Node<'a>,
    line_number: usize,
    offset: usize,
    column: usize,
    thematic_break_kill_pos: usize,
    marker_run: Option<MarkerRun>,
    autocompleted_cells: usize,
    max_autocompleted_cells: usize,
    first_nonspace: usize,
    first_nonspace_column: usize,
    indent: usize,
    blank: bool,
    partially_consumed_tab: bool,
    working_content: String,
    crlf_lines: Vec<usize>,
    curline_len: usize,
    curline_end_col: usize,
    last_line_length: usize,
    last_content_line_end: nodes::LineColumn,
    pending_callout_titles: Vec<Node<'a>>,
    #[cfg(feature = "phoenix_heex")]
    heex_block_depth: usize,
    #[cfg(feature = "phoenix_heex")]
    heex_paragraph_scan: (*const (), usize, bool),
    #[cfg(feature = "grid_table")]
    grid_table: Option<grid_table::Pending<'a>>,
    #[cfg(feature = "grid_table")]
    grid_table_suppressed: bool,
    #[cfg(feature = "grid_table")]
    grid_table_depth: usize,
    #[cfg(feature = "grid_table")]
    cell_line_ends: Vec<grid_table::CellLineEnd>,
    cancellation: Cancellation<'o>,
}

/// A reference link's resolved details.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ResolvedReference {
    /// The destination URL of the reference link.
    pub url: String,

    /// The text of the link.
    pub title: String,
}

impl ResolvedReference {
    /// Create a new `ResolvedReference` with the given URL and title.
    pub fn new(url: impl Into<String>, title: impl Into<String>) -> Self {
        ResolvedReference {
            url: url.into(),
            title: title.into(),
        }
    }
}

struct LinkRefDefs<'a> {
    anchor: LinkRefDefAnchor<'a>,
    defs: Vec<Ast>,
}

#[derive(Clone, Copy)]
enum LinkRefDefAnchor<'a> {
    Before(Node<'a>),
    After(Node<'a>),
    FirstIn(Node<'a>),
}

#[derive(Default)]
struct LineCursor {
    line: usize,
    start: usize,
}

impl LineCursor {
    fn seek(
        &mut self,
        content: &[u8],
        offsets: &[usize],
        start_line: usize,
        ix: usize,
    ) -> LineColumn {
        while let Some(newline) = content[self.start..ix].iter().position(|&b| b == b'\n') {
            self.line += 1;
            self.start += newline + 1;
        }
        LineColumn {
            line: start_line + self.line,
            column: offsets[self.line] + ix - self.start + 1,
        }
    }
}

struct ParsedLinkRefDef {
    label: String,
    normalized_label: String,
    reference: ResolvedReference,
}

struct FootnoteDefinition<'a> {
    ix: Option<u32>,
    walked: bool,
    node: Node<'a>,
    name: String,
    total_references: u32,
}

impl<'a: 'd, 'o, 'c, 'd> Parser<'a, 'o, 'c, 'd>
where
    'c: 'o,
{
    fn new(
        arena: &'a Arena<'a>,
        root: Node<'a>,
        options: &'o Options<'c>,
        should_cancel: Option<&'o dyn Fn() -> bool>,
        delimiter_arena: &'d typed_arena::Arena<inlines::Delimiter<'a, 'd>>,
    ) -> Self {
        Parser {
            arena,
            delimiter_arena,
            options,
            refmap: RefMap::new(),
            link_ref_defs: vec![],
            inline_tables: inlines::ByteTables::new(options),
            footnote_defs: inlines::FootnoteDefs::new(),
            escaped_pipes: vec![],
            root,
            current: root,
            last_matched_container: root,
            line_number: 0,
            offset: 0,
            column: 0,
            thematic_break_kill_pos: 0,
            marker_run: None,
            autocompleted_cells: 0,
            max_autocompleted_cells: table::MAX_AUTOCOMPLETED_CELLS,
            first_nonspace: 0,
            first_nonspace_column: 0,
            indent: 0,
            blank: false,
            partially_consumed_tab: false,
            working_content: String::new(),
            crlf_lines: Vec::new(),
            curline_len: 0,
            curline_end_col: 0,
            last_line_length: 0,
            last_content_line_end: nodes::LineColumn::default(),
            pending_callout_titles: Vec::new(),
            #[cfg(feature = "phoenix_heex")]
            heex_block_depth: 0,
            #[cfg(feature = "phoenix_heex")]
            heex_paragraph_scan: (std::ptr::null(), 0, false),
            #[cfg(feature = "grid_table")]
            grid_table: None,
            #[cfg(feature = "grid_table")]
            grid_table_suppressed: false,
            #[cfg(feature = "grid_table")]
            grid_table_depth: 0,
            #[cfg(feature = "grid_table")]
            cell_line_ends: vec![],
            cancellation: Cancellation::new(should_cancel),
        }
    }

    fn parse(mut self, md: &str) -> Result<Node<'a>, ParseCancelled> {
        let mut s = md;
        if let Some(delimiter) = &self.options.extension.front_matter_delimiter
            && let Some((front_matter, rest)) = split_off_front_matter(s, delimiter)
        {
            self.handle_front_matter(front_matter);
            s = rest;
        }

        let s = s;
        let sb = s.as_bytes();

        let end = s.len();
        self.refmap.max_ref_size = end.max(MAX_REF_SIZE_FLOOR);
        self.max_autocompleted_cells = end.max(table::MAX_AUTOCOMPLETED_CELLS);

        let mut ix = 0;
        let matcher = cr_or_lf_matcher();
        let mut matches = matcher.iter(sb);

        while ix < end {
            if self.cancellation.step() {
                return Err(ParseCancelled);
            }

            let mut eol = matches.next().unwrap_or(end);
            if eol < end {
                if sb[eol] == b'\r' {
                    eol += 1;
                    if eol < end && sb[eol] == b'\n' {
                        eol += 1;
                        self.crlf_lines.push(self.line_number + 1);
                    }
                } else if sb[eol] == b'\n' {
                    eol += 1;
                }
            }

            self.process_line(&s[ix..eol], 0);

            ix = eol;
            matches.advance_to(ix);
        }

        self.finalize_document()?;
        self.postprocess_text_nodes(self.root);
        #[cfg(feature = "grid_table")]
        self.place_cell_line_ends();
        self.cancellation.check()?;
        if self.options.parse.sourcepos_chars {
            convert_sourcepos_columns_to_chars(self.root, md, &self.cancellation);
            self.cancellation.check()?;
        }
        Ok(self.root)
    }

    fn handle_front_matter(&mut self, front_matter: &str) {
        let node = self.add_child(
            self.root,
            NodeValue::FrontMatter(front_matter.to_string()),
            1,
        );
        self.finalize(node).unwrap();

        let mut lines = strings::lines_with_endings(front_matter);
        if lines
            .last()
            .is_some_and(|line| strings::newlines_of(line) == line.len())
        {
            lines.pop();
        }
        let closer = lines[lines.len() - 1];
        node.data_mut().sourcepos = Sourcepos {
            start: nodes::LineColumn { line: 1, column: 1 },
            end: nodes::LineColumn {
                line: lines.len(),
                column: closer.len() - strings::newlines_of(closer),
            },
        };
        let without_final_newline =
            &front_matter[..front_matter.len() - strings::newlines_of(front_matter)];
        let (newlines, last_line_length) = strings::count_newlines(without_final_newline);
        self.line_number += newlines + 1;
        self.last_line_length = last_line_length;
    }

    fn process_line(&mut self, line: &str, column: usize) {
        let bytes = line.as_bytes();

        self.curline_len = line.len();
        self.curline_end_col = line.len();
        if self.curline_end_col > 0 && bytes[self.curline_end_col - 1] == b'\n' {
            self.curline_end_col -= 1;
        }
        if self.curline_end_col > 0 && bytes[self.curline_end_col - 1] == b'\r' {
            self.curline_end_col -= 1;
        }

        self.start_line(column);

        if self.line_number == 0 && line.len() >= 3 && line.starts_with('\u{feff}') {
            self.offset += 3;
        }

        self.line_number += 1;

        if let Some((last_matched_container, all_matched)) =
            self.check_open_blocks_resolving(line, column)
        {
            self.last_matched_container = last_matched_container;
            let mut container = last_matched_container;
            let lazy_callout = self.lazy_callout_candidate(all_matched);
            self.open_new_blocks(&mut container, line, all_matched, lazy_callout.is_some());
            self.add_text_to_container(container, line, lazy_callout);

            self.finish_callout_titles();
        }

        self.last_line_length = self.curline_end_col;
        if !self.blank {
            self.last_content_line_end = (self.line_number, self.curline_end_col).into();
        }

        self.curline_len = 0;
        self.curline_end_col = 0;
    }

    fn start_line(&mut self, column: usize) {
        self.offset = 0;
        self.column = column;
        self.first_nonspace = 0;
        self.first_nonspace_column = 0;
        self.indent = 0;
        self.thematic_break_kill_pos = 0;
        self.marker_run = None;
        self.blank = false;
        self.partially_consumed_tab = false;
    }

    ///////////////////////
    // Check open blocks //
    ///////////////////////

    fn check_open_blocks_resolving(
        &mut self,
        line: &str,
        column: usize,
    ) -> Option<(Node<'a>, bool)> {
        let matched = self.check_open_blocks(line)?;
        if self.reject_ended_grid_table(matched.0) {
            self.start_line(column);
            return self.check_open_blocks(line);
        }
        Some(matched)
    }

    fn check_open_blocks(&mut self, line: &str) -> Option<(Node<'a>, bool)> {
        let (all_matched, mut container) = self.check_open_blocks_inner(self.root, line)?;

        if !all_matched {
            container = container.parent().unwrap();
        }

        Some((container, all_matched))
    }

    fn check_open_blocks_inner(
        &mut self,
        mut container: Node<'a>,
        line: &str,
    ) -> Option<(bool, Node<'a>)> {
        let mut all_matched = false;

        loop {
            if !container.last_child_is_open() {
                all_matched = true;
                break;
            }
            container = container.last_child().unwrap();
            let ast = &mut container.data_mut();

            self.find_first_nonspace(line);

            match ast.value {
                NodeValue::BlockQuote | NodeValue::Callout(_) => {
                    if !self.parse_block_quote_prefix(line) {
                        break;
                    }
                }
                NodeValue::Item(ref nl) => {
                    if !self.parse_node_item_prefix(line, container, nl) {
                        break;
                    }
                }
                NodeValue::DescriptionItem(ref di) => {
                    if !self.parse_description_item_prefix(line, container, di) {
                        break;
                    }
                }
                NodeValue::CodeBlock(..) => {
                    if !self.parse_code_block_prefix(line, container, ast)? {
                        break;
                    }
                }
                NodeValue::MathBlock(..) => {
                    self.parse_math_block_prefix(line, container, ast)?;
                }
                NodeValue::HtmlBlock(ref nhb) => {
                    if !self.parse_html_block_prefix(nhb.block_type) {
                        break;
                    }
                }
                NodeValue::Paragraph => {
                    if self.blank {
                        break;
                    }
                }
                NodeValue::Table(..) => {
                    if !table::matches(&line[self.first_nonspace..], self.options.extension.spoiler)
                    {
                        break;
                    }
                }
                NodeValue::Heading(..)
                | NodeValue::TableRow(..)
                | NodeValue::TableCell
                | NodeValue::Subtext => {
                    break;
                }
                NodeValue::FootnoteDefinition(..) => {
                    if !self.parse_footnote_definition_block_prefix(line) {
                        break;
                    }
                }
                NodeValue::MultilineBlockQuote(..) => {
                    self.parse_multiline_block_quote_prefix(line, container, ast)?;
                }
                NodeValue::Alert(ref alert) => {
                    if alert.multiline {
                        self.parse_multiline_block_quote_prefix(line, container, ast)?;
                    } else if !self.parse_block_quote_prefix(line) {
                        break;
                    }
                }
                NodeValue::BlockDirective(..) => {
                    self.parse_block_directive_prefix(line, container, ast)?;
                }
                #[cfg(feature = "grid_table")]
                NodeValue::GridTable(..) => {
                    if !self.grid_table_continues(line) {
                        break;
                    }
                }
                _ => {}
            }
        }

        Some((all_matched, container))
    }

    fn find_first_nonspace(&mut self, line: &str) {
        let mut chars_to_tab = TAB_STOP - (self.column % TAB_STOP);
        let bytes = line.as_bytes();

        if self.first_nonspace <= self.offset {
            self.first_nonspace = self.offset;
            self.first_nonspace_column = self.column;

            loop {
                match bytes.get(self.first_nonspace) {
                    Some(b' ') => {
                        self.first_nonspace += 1;
                        self.first_nonspace_column += 1;
                        chars_to_tab -= 1;
                        if chars_to_tab == 0 {
                            chars_to_tab = TAB_STOP;
                        }
                    }
                    Some(b'\t') => {
                        self.first_nonspace += 1;
                        self.first_nonspace_column += chars_to_tab;
                        chars_to_tab = TAB_STOP;
                    }
                    _ => break,
                }
            }
        }

        self.indent = self.first_nonspace_column - self.column;
        self.blank = bytes
            .get(self.first_nonspace)
            .is_none_or(|&b| strings::is_line_end_byte(b));
    }

    fn parse_block_quote_prefix(&mut self, line: &str) -> bool {
        let bytes = line.as_bytes();
        let indent = self.indent;

        // When already inside a blockquote, always treat `>` as a blockquote marker,
        // even if it's a lone `>` (which represents a blank line in the blockquote).
        // This allows multi-paragraph blockquotes without requiring a space after `>`.
        if indent <= 3 && bytes.get(self.first_nonspace) == Some(&b'>') {
            self.advance_offset(line, indent + 1, true);

            if byte_matches(bytes, self.offset, strings::is_space_or_tab) {
                self.advance_offset(line, 1, true);
            }

            return true;
        }

        false
    }

    fn is_greentext(&self, line: &str) -> bool {
        if !self.options.extension.greentext {
            return false;
        }

        !byte_matches(
            line.as_bytes(),
            self.first_nonspace + 1,
            strings::is_space_or_tab,
        )
    }

    fn parse_node_item_prefix(&mut self, line: &str, container: Node<'a>, nl: &NodeList) -> bool {
        if self.indent >= nl.marker_offset + nl.padding {
            self.advance_offset(line, nl.marker_offset + nl.padding, true);
            true
        } else if self.blank && container.first_child().is_some() {
            let offset = self.first_nonspace - self.offset;
            self.advance_offset(line, offset, false);
            true
        } else {
            false
        }
    }

    fn parse_description_item_prefix(
        &mut self,
        line: &str,
        container: Node<'a>,
        di: &NodeDescriptionItem,
    ) -> bool {
        if self.indent >= di.marker_offset + di.padding {
            self.advance_offset(line, di.marker_offset + di.padding, true);
            true
        } else if self.blank
            && container
                .last_child()
                .is_some_and(|details| details.first_child().is_some())
        {
            let offset = self.first_nonspace - self.offset;
            self.advance_offset(line, offset, false);
            true
        } else {
            false
        }
    }

    fn parse_code_block_prefix(
        &mut self,
        line: &str,
        container: Node<'a>,
        ast: &mut Ast,
    ) -> Option<bool> {
        let (fenced, fence_char, fence_length, fence_offset) = match ast.value {
            NodeValue::CodeBlock(ref ncb) => (
                ncb.fenced,
                ncb.fence_char,
                ncb.fence_length,
                ncb.fence_offset,
            ),
            _ => unreachable!(),
        };

        if !fenced {
            if self.indent >= CODE_INDENT {
                self.advance_offset(line, CODE_INDENT, true);
                return Some(true);
            } else if self.blank {
                let offset = self.first_nonspace - self.offset;
                self.advance_offset(line, offset, false);
                return Some(true);
            }
            return Some(false);
        }

        let bytes = line.as_bytes();
        let matched = if self.indent <= 3 && bytes.get(self.first_nonspace) == Some(&fence_char) {
            scanners::close_code_fence(&line[self.first_nonspace..]).unwrap_or(0)
        } else {
            0
        };

        if matched >= fence_length {
            let NodeValue::CodeBlock(ref mut ncb) = ast.value else {
                unreachable!();
            };
            ncb.closed = true;
            self.advance_offset(line, matched, false);
            self.current = self.finalize_borrowed(container, ast).unwrap();
            return None;
        }

        let mut i = fence_offset;
        while i > 0 && byte_matches(bytes, self.offset, strings::is_space_or_tab) {
            self.advance_offset(line, 1, true);
            i -= 1;
        }
        Some(true)
    }

    fn parse_math_block_prefix(
        &mut self,
        line: &str,
        container: Node<'a>,
        ast: &mut Ast,
    ) -> Option<bool> {
        let fence_offset = match ast.value {
            NodeValue::MathBlock(ref nmb) => nmb.fence_offset,
            _ => unreachable!(),
        };

        let bytes = line.as_bytes();
        if self.indent <= 3 && is_math_block_fence(&line[self.first_nonspace..]) {
            let NodeValue::MathBlock(ref mut nmb) = ast.value else {
                unreachable!();
            };
            nmb.closed = true;
            ast.sourcepos.end = (self.line_number, self.curline_end_col).into();
            self.current = self.finalize_borrowed(container, ast).unwrap();
            return None;
        }

        let mut i = fence_offset;
        while i > 0 && byte_matches(bytes, self.offset, strings::is_space_or_tab) {
            self.advance_offset(line, 1, true);
            i -= 1;
        }
        Some(true)
    }

    fn parse_html_block_prefix(&self, t: u8) -> bool {
        match t {
            1..=5 => true,
            6 | 7 => !self.blank,
            _ => unreachable!(),
        }
    }

    fn parse_footnote_definition_block_prefix(&mut self, line: &str) -> bool {
        if self.indent >= 4 {
            self.advance_offset(line, 4, true);
            true
        } else {
            self.blank
        }
    }

    fn parse_multiline_block_quote_prefix(
        &mut self,
        line: &str,
        container: Node<'a>,
        ast: &mut Ast,
    ) -> Option<()> {
        // XXX: refactoring revealed that, unlike parse_code_block_prefix, this
        // function never fails to match without signalling 'should_continue'
        // (which is a `Some(false)` in that function). Is that odd?

        let (fence_length, fence_offset) = match ast.value {
            NodeValue::MultilineBlockQuote(ref node_value) => {
                (node_value.fence_length, node_value.fence_offset)
            }
            NodeValue::Alert(ref node_value) => (node_value.fence_length, node_value.fence_offset),
            _ => unreachable!(),
        };

        let bytes = line.as_bytes();
        let matched = match self.marker_run(line) {
            Some(run) if self.indent <= 3 && run.blank_after => run.end - self.first_nonspace,
            _ => 0,
        };

        if matched >= fence_length {
            self.advance_offset(line, matched, false);

            self.close_blocks_down_to(container);

            self.current = self.finalize_borrowed(container, ast).unwrap();
            ast.sourcepos.end = (self.line_number, self.curline_end_col).into();
            return None;
        }

        let mut i = fence_offset;
        while i > 0 && byte_matches(bytes, self.offset, strings::is_space_or_tab) {
            self.advance_offset(line, 1, true);
            i -= 1;
        }
        Some(())
    }

    fn parse_block_directive_prefix(
        &mut self,
        line: &str,
        container: Node<'a>,
        ast: &mut Ast,
    ) -> Option<()> {
        let (fence_length, fence_offset) = match ast.value {
            NodeValue::BlockDirective(ref nbd) => (nbd.fence_length, nbd.fence_offset),
            _ => unreachable!(),
        };

        let bytes = line.as_bytes();
        let matched = if self.indent <= 3 && bytes.get(self.first_nonspace) == Some(&b':') {
            scanners::close_block_directive_fence(&line[self.first_nonspace..]).unwrap_or(0)
        } else {
            0
        };

        if matched >= fence_length {
            self.advance_offset(line, matched, false);

            self.close_blocks_down_to(container);

            self.current = self.finalize_borrowed(container, ast).unwrap();
            ast.sourcepos.end = (self.line_number, self.curline_end_col).into();
            return None;
        }

        let mut i = fence_offset;
        while i > 0 && byte_matches(bytes, self.offset, strings::is_space_or_tab) {
            self.advance_offset(line, 1, true);
            i -= 1;
        }
        Some(())
    }

    /////////////////////
    // Open new blocks //
    /////////////////////

    fn lazy_callout_candidate(&self, all_matched: bool) -> Option<Node<'a>> {
        if all_matched || self.blank {
            return None;
        }
        if !node_matches!(self.current, NodeValue::Callout(_)) {
            return None;
        }
        let callout = self.current;
        if callout.data().sourcepos.start.line != self.line_number - 1 {
            return None;
        }
        let no_body = callout
            .children()
            .all(|ch| node_matches!(ch, NodeValue::CalloutTitle));
        if !no_body {
            return None;
        }
        Some(callout)
    }

    fn open_new_blocks(
        &mut self,
        container: &mut Node<'a>,
        line: &str,
        all_matched: bool,
        allow_lazy_callout: bool,
    ) {
        let mut maybe_lazy =
            node_matches!(self.current, NodeValue::Paragraph) || allow_lazy_callout;

        while !node_matches!(
            container,
            NodeValue::CodeBlock(..)
                | NodeValue::HtmlBlock(..)
                | NodeValue::MathBlock(..)
                | NodeValue::MultilineComment(..)
        ) && !{
            #[cfg(feature = "phoenix_heex")]
            {
                node_matches!(container, NodeValue::HeexBlock(..))
            }
            #[cfg(not(feature = "phoenix_heex"))]
            {
                false
            }
        } && !{
            #[cfg(feature = "grid_table")]
            {
                node_matches!(container, NodeValue::GridTable(..))
            }
            #[cfg(not(feature = "grid_table"))]
            {
                false
            }
        } {
            if self.cancellation.step() {
                break;
            }
            self.find_first_nonspace(line);
            let indented = self.indent >= CODE_INDENT;

            if !((!indented
                && (self.handle_block_directive(container, line)
                    || self.handle_callout(container, line)
                    || self.handle_alert(container, line)
                    || self.handle_multiline_blockquote(container, line)
                    || self.handle_blockquote(container, line)
                    || self.handle_atx_heading(container, line)
                    || self.handle_atx_subtext(container, line)
                    || self.handle_ofm_comment(container, line)
                    || self.handle_code_fence(container, line)
                    || self.handle_math_block(container, line)
                    || self.handle_heex_directive_block(container, line)
                    || self.handle_heex_expression_block(container, line)
                    || self.handle_heex_block(container, line)
                    || self.handle_html_block(container, line)
                    || self.handle_setext_heading(container, line)
                    || self.handle_thematic_break(container, line, all_matched)
                    || self.handle_footnote(container, line)
                    || self.handle_description_list(container, line)))
                || self.handle_list(container, line, indented)
                || self.handle_code_block(container, line, indented, maybe_lazy)
                || self.handle_grid_table(container, line, indented, maybe_lazy)
                || self.handle_table(container, line, indented))
            {
                break;
            }

            if container.data().value.accepts_lines() {
                break;
            }

            maybe_lazy = false;
        }
    }

    fn handle_block_directive(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_block_directive(line) else {
            return false;
        };
        if !nesting_fits(container) {
            return false;
        }

        let first_nonspace = self.first_nonspace;
        let offset = self.offset;

        let info_start = first_nonspace + matched;
        let mut info_end = info_start;
        while info_end < line.len() && !strings::is_line_end_byte(line.as_bytes()[info_end]) {
            info_end += 1;
        }

        let mut info = entity::unescape_html(&line[info_start..info_end]);
        strings::trim(&mut info);
        strings::unescape(&mut info);

        let nbd = NodeBlockDirective {
            fence_length: matched,
            fence_offset: self.indent,
            info,
        };

        *container = self.add_child(
            container,
            NodeValue::BlockDirective(Box::new(nbd)),
            self.first_nonspace + 1,
        );

        let line_to_consume = line.len() - offset;
        self.advance_offset(line, line_to_consume, false);

        true
    }

    fn detect_block_directive(&self, line: &str) -> Option<usize> {
        if self.options.extension.block_directive {
            scanners::open_block_directive_fence(&line[self.first_nonspace..])
        } else {
            None
        }
    }

    fn handle_callout(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !self.options.extension.ofm_callouts {
            return false;
        }

        let quote_start = self.first_nonspace;
        let bytes = line.as_bytes();
        if bytes.get(quote_start) != Some(&b'>') {
            return false;
        }

        let mut content_start = quote_start + 1;
        if bytes.get(content_start) == Some(&b' ') {
            content_start += 1;
        }

        let line_end = self.curline_end_col;
        let header_input = &line[content_start..line_end];
        let Some(header) = callouts::parse_callout_header(header_input) else {
            return false;
        };

        let nc = NodeCallout {
            callout_type: callouts::normalize_callout_type(header.raw_type),
            metadata: header.metadata.map(str::to_owned),
            fold: header.fold,
        };

        // Absolute title start in the original line.
        let title_start = content_start + header.title_start;

        self.advance_offset(line, title_start - self.offset, false);

        let callout = self.add_child(container, NodeValue::Callout(Box::new(nc)), quote_start + 1);

        if title_start < line_end {
            let title = self.add_child(callout, NodeValue::CalloutTitle, title_start + 1);
            self.pending_callout_titles.push(title);
            *container = title;
        } else {
            *container = callout;
        }

        true
    }

    fn finish_callout_titles(&mut self) {
        while let Some(title) = self.pending_callout_titles.last().copied() {
            while !self.current.same_node(title) {
                self.current = self.finalize(self.current).unwrap();
            }
            self.current = self.finalize(self.current).unwrap();
            self.pending_callout_titles.pop();

            // Remove empty title containers (no block children were produced).
            if title.first_child().is_none() {
                title.detach();
            }
        }
    }

    fn handle_alert(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some((alert_type, fence_length, title_startpos)) = self.detect_alert(line) else {
            return false;
        };

        let alert_startpos = self.first_nonspace;

        if fence_length == 2
            || (fence_length >= 3
                && (!self.options.extension.multiline_block_quotes || !nesting_fits(container)))
        {
            return false;
        }

        // anything remaining on this line is considered an alert title
        let mut title = entity::unescape_html(&line[title_startpos..]);
        strings::trim(&mut title);
        strings::unescape(&mut title);

        let na = NodeAlert {
            alert_type,
            multiline: fence_length >= 3,
            fence_length,
            fence_offset: self.indent,
            title: if title.is_empty() { None } else { Some(title) },
        };

        let offset = self.curline_len - self.offset - strings::newlines_of(line);
        self.advance_offset(line, offset, false);

        *container = self.add_child(
            container,
            NodeValue::Alert(Box::new(na)),
            alert_startpos + 1,
        );

        true
    }

    fn detect_alert(&mut self, line: &str) -> Option<(AlertType, usize, usize)> {
        if !self.options.extension.alerts {
            return None;
        }

        let run = self.marker_run(line)?;
        let (alert_type, title_startpos) = run.alert?;
        Some((alert_type, run.end - self.first_nonspace, title_startpos))
    }

    fn handle_multiline_blockquote(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_multiline_blockquote(line) else {
            return false;
        };
        if !nesting_fits(container) {
            return false;
        }

        let first_nonspace = self.first_nonspace;
        let offset = self.offset;
        let nmbc = NodeMultilineBlockQuote {
            fence_length: matched,
            fence_offset: self.indent,
        };

        *container = self.add_child(
            container,
            NodeValue::MultilineBlockQuote(nmbc),
            self.first_nonspace + 1,
        );

        self.advance_offset(line, first_nonspace + matched - offset, false);

        true
    }

    fn detect_multiline_blockquote(&mut self, line: &str) -> Option<usize> {
        if !self.options.extension.multiline_block_quotes {
            return None;
        }
        let run = self.marker_run(line)?;
        let fence_length = run.end - self.first_nonspace;
        (fence_length >= 3 && run.blank_after).then_some(fence_length)
    }

    fn marker_run(&mut self, line: &str) -> Option<MarkerRun> {
        let start = self.first_nonspace;
        if let Some(run) = self.marker_run
            && (run.start..run.end).contains(&start)
        {
            return Some(run);
        }

        let bytes = line.as_bytes();
        let end = start + bytes[start..].iter().take_while(|&&b| b == b'>').count();
        if end == start {
            return None;
        }
        let run = MarkerRun {
            start,
            end,
            blank_after: bytes[end..]
                .iter()
                .find(|&&b| !strings::is_space_or_tab(b))
                .is_none_or(|&b| strings::is_line_end_byte(b)),
            alert: if self.options.extension.alerts {
                alert_after_run(line, end, self.first_nonspace_column + end - start)
            } else {
                None
            },
        };
        self.marker_run = Some(run);
        Some(run)
    }

    fn handle_blockquote(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !self.detect_blockquote(line) {
            return false;
        }

        let blockquote_startpos = self.first_nonspace;

        let offset = self.first_nonspace + 1 - self.offset;
        self.advance_offset(line, offset, false);
        if byte_matches(line.as_bytes(), self.offset, strings::is_space_or_tab) {
            self.advance_offset(line, 1, true);
        }
        *container = self.add_child(container, NodeValue::BlockQuote, blockquote_startpos + 1);

        true
    }

    fn detect_blockquote(&self, line: &str) -> bool {
        line.as_bytes().get(self.first_nonspace) == Some(&b'>') && !self.is_greentext(line)
    }

    fn handle_atx_heading(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_atx_heading(line) else {
            return false;
        };

        let heading_startpos = self.first_nonspace;
        let offset = self.offset;
        self.advance_offset(line, heading_startpos + matched - offset, false);
        *container = self.add_child(
            container,
            NodeValue::Heading(NodeHeading::default()),
            heading_startpos + 1,
        );

        let bytes = line.as_bytes();
        let mut hashpos = bytes[self.first_nonspace..]
            .iter()
            .position(|&c| c == b'#')
            .unwrap()
            + self.first_nonspace;
        let mut level = 0;
        while hashpos < bytes.len() && bytes[hashpos] == b'#' {
            level += 1;
            hashpos += 1;
        }

        let container_ast = &mut container.data_mut();
        container_ast.value = NodeValue::Heading(NodeHeading {
            level,
            setext: false,
            closed: false,
        });

        true
    }

    fn detect_atx_heading(&self, line: &str) -> Option<usize> {
        scanners::atx_heading_start(&line[self.first_nonspace..])
    }

    fn handle_atx_subtext(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_atx_subtext(line) else {
            return false;
        };

        let heading_startpos = self.first_nonspace;
        let offset = self.offset;
        self.advance_offset(line, heading_startpos + matched - offset, false);
        *container = self.add_child(container, NodeValue::Subtext, heading_startpos + 1);

        let container_ast = &mut container.data_mut();
        container_ast.value = NodeValue::Subtext;

        true
    }

    fn detect_atx_subtext(&self, line: &str) -> Option<usize> {
        if self.options.extension.subtext {
            scanners::atx_subtext_start(&line[self.first_nonspace..])
        } else {
            None
        }
    }

    fn handle_ofm_comment(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !self.options.extension.ofm_comments
            || !line[self.first_nonspace..].starts_with("%%")
            || line[self.first_nonspace + 2..].contains('%')
        {
            return false;
        }

        let nbc = NodeCommentBlock {
            literal: String::new(),
            closed: false,
        };
        *container = self.add_child(
            container,
            NodeValue::MultilineComment(nbc),
            self.first_nonspace + 1,
        );
        self.advance_offset(line, self.first_nonspace + 2 - self.offset, false);
        true
    }

    fn handle_code_fence(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_code_fence(line) else {
            return false;
        };

        let first_nonspace = self.first_nonspace;
        let offset = self.offset;
        let ncb = NodeCodeBlock {
            fenced: true,
            fence_char: line.as_bytes()[first_nonspace],
            fence_length: matched,
            fence_offset: self.indent,
            info: String::new(),
            literal: String::new(),
            closed: false,
        };
        *container = self.add_child(
            container,
            NodeValue::CodeBlock(Box::new(ncb)),
            self.first_nonspace + 1,
        );
        container.data_mut().sourcepos.end = (self.line_number, self.curline_end_col).into();
        self.advance_offset(line, first_nonspace + matched - offset, false);

        true
    }

    fn detect_code_fence(&self, line: &str) -> Option<usize> {
        scanners::open_code_fence(&line[self.first_nonspace..])
    }

    fn handle_math_block(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !(self.options.extension.math_dollars && self.options.extension.math_dollars_block)
            || self.indent > 3
            || !is_math_block_fence(&line[self.first_nonspace..])
        {
            return false;
        }

        let nmb = NodeMathBlock {
            fence_offset: self.indent,
            literal: String::new(),
            closed: false,
        };
        *container = self.add_child(
            container,
            NodeValue::MathBlock(Box::new(nmb)),
            self.first_nonspace + 1,
        );
        container.data_mut().sourcepos.end = (self.line_number, self.curline_end_col).into();
        self.advance_offset(line, self.first_nonspace + 2 - self.offset, false);

        true
    }

    fn handle_html_block(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_html_block(container, line) else {
            return false;
        };

        let nhb = NodeHtmlBlock {
            block_type: matched as u8,
            literal: String::new(),
        };

        *container = self.add_child(
            container,
            NodeValue::HtmlBlock(nhb),
            self.first_nonspace + 1,
        );

        true
    }

    fn detect_html_block(&self, container: Node<'a>, line: &str) -> Option<usize> {
        scanners::html_block_start(&line[self.first_nonspace..]).or_else(|| {
            if !node_matches!(container, NodeValue::Paragraph) {
                scanners::html_block_start_7(&line[self.first_nonspace..])
            } else {
                None
            }
        })
    }

    #[cfg(feature = "phoenix_heex")]
    fn handle_heex_block(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(tag_name_len) = self.detect_heex_block(line) else {
            return false;
        };

        let tag_name =
            line[self.first_nonspace + 1..=self.first_nonspace + tag_name_len].to_string();

        let nhb = phoenix_heex::NodeHeexBlock {
            literal: String::new(),
            node: phoenix_heex::HeexNode::Tag(tag_name),
        };

        self.heex_block_depth = 0;

        *container = self.add_child(
            container,
            NodeValue::HeexBlock(Box::new(nhb)),
            self.first_nonspace + 1,
        );

        true
    }

    #[cfg(not(feature = "phoenix_heex"))]
    fn handle_heex_block(&mut self, _container: &mut Node<'a>, _line: &str) -> bool {
        false
    }

    #[cfg(feature = "phoenix_heex")]
    fn detect_heex_block(&self, line: &str) -> Option<usize> {
        if !self.options.extension.phoenix_heex {
            return None;
        }

        let tag_name_len = scanners::phoenix_opening_tag(&line[self.first_nonspace..])?;
        let tag_name = &line[self.first_nonspace + 1..=self.first_nonspace + tag_name_len];

        if let Some(end_pos) =
            scanners::phoenix_closing_tag_end(&line[self.first_nonspace..], tag_name)
        {
            let after_closing = &line[self.first_nonspace + end_pos..];
            if !after_closing.trim().is_empty() {
                return None;
            }
        }

        if let Some(end_pos) = scanners::phoenix_self_closing_tag_end(&line[self.first_nonspace..])
        {
            let after_closing = &line[self.first_nonspace + end_pos..];
            if !after_closing.trim().is_empty() {
                return None;
            }
        }

        Some(tag_name_len)
    }

    #[cfg(feature = "phoenix_heex")]
    fn is_heex_opening_self_closing_tag(&self, line: &str, expected_tag_name: &str) -> bool {
        let Some(tag_name_len) = scanners::phoenix_opening_tag(&line[self.first_nonspace..]) else {
            return false;
        };

        let line_tag_name = &line[self.first_nonspace + 1..=self.first_nonspace + tag_name_len];

        if line_tag_name != expected_tag_name {
            return false;
        }

        let bytes = &line.as_bytes()[self.first_nonspace..];
        let mut end = bytes.len();
        while end > 0 && strings::is_line_end_byte(bytes[end - 1]) {
            end -= 1;
        }

        end >= 2 && bytes[end - 2] == b'/' && bytes[end - 1] == b'>'
    }

    #[cfg(feature = "phoenix_heex")]
    fn is_heex_opening_same_name_tag(&self, line: &str, tag_name: &str) -> bool {
        if let Some(opening_len) = scanners::phoenix_opening_tag(&line[self.first_nonspace..]) {
            let opening_name = &line[self.first_nonspace + 1..=self.first_nonspace + opening_len];
            opening_name == tag_name && !self.is_heex_opening_self_closing_tag(line, tag_name)
        } else {
            false
        }
    }

    #[cfg(feature = "phoenix_heex")]
    fn heex_block_matches_end(&mut self, line: &str, node: &phoenix_heex::HeexNode) -> bool {
        let rest = &line[self.first_nonspace..];
        match node {
            phoenix_heex::HeexNode::Tag(tag_name) => self.heex_tag_matches_end(line, tag_name),
            phoenix_heex::HeexNode::Directive => scanners::phoenix_block_directive_end(rest),
            phoenix_heex::HeexNode::Comment => scanners::phoenix_block_comment_end(rest),
            phoenix_heex::HeexNode::MultilineComment => {
                scanners::phoenix_block_multiline_comment_end(rest)
            }
            phoenix_heex::HeexNode::Expression => scanners::phoenix_block_expression_end(rest),
        }
    }

    #[cfg(feature = "phoenix_heex")]
    fn heex_tag_matches_end(&mut self, line: &str, tag_name: &str) -> bool {
        if self.is_heex_opening_same_name_tag(line, tag_name) {
            self.heex_block_depth += 1;
        }

        let matched = if let Some(closing_tag_name_len) =
            scanners::phoenix_block_closing_tag(&line[self.first_nonspace..])
        {
            let closing_tag_name =
                &line[self.first_nonspace + 2..self.first_nonspace + 2 + closing_tag_name_len];
            if closing_tag_name == tag_name {
                self.heex_block_depth = self.heex_block_depth.saturating_sub(1);
                true
            } else {
                false
            }
        } else if self.is_heex_opening_self_closing_tag(line, tag_name) {
            true
        } else if scanners::phoenix_closing_tag_end(&line[self.first_nonspace..], tag_name)
            .is_some()
        {
            self.heex_block_depth = self.heex_block_depth.saturating_sub(1);
            true
        } else {
            false
        };

        matched && self.heex_block_depth == 0
    }

    #[cfg(feature = "phoenix_heex")]
    fn handle_heex_directive_block(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !self.detect_heex_directive_block(container, line) {
            return false;
        }

        let bytes = &line.as_bytes()[self.first_nonspace..];
        let node = if bytes.len() >= 4 && bytes[2] == b'!' && bytes[3] == b'-' {
            phoenix_heex::HeexNode::MultilineComment
        } else if bytes.len() >= 3 && bytes[2] == b'#' {
            phoenix_heex::HeexNode::Comment
        } else {
            phoenix_heex::HeexNode::Directive
        };

        let nhb = phoenix_heex::NodeHeexBlock {
            literal: String::new(),
            node,
        };

        *container = self.add_child(
            container,
            NodeValue::HeexBlock(Box::new(nhb)),
            self.first_nonspace + 1,
        );

        true
    }

    #[cfg(not(feature = "phoenix_heex"))]
    fn handle_heex_directive_block(&mut self, _container: &mut Node<'a>, _line: &str) -> bool {
        false
    }

    #[cfg(feature = "phoenix_heex")]
    fn detect_heex_directive_block(&self, container: Node<'a>, line: &str) -> bool {
        if !self.options.extension.phoenix_heex {
            return false;
        }

        if node_matches!(container, NodeValue::HeexBlock(..)) {
            return false;
        }

        if self.first_nonspace > 0 {
            let before = &line.as_bytes()[..self.first_nonspace];
            if before
                .iter()
                .any(|&b| !strings::is_space_or_tab(b) && !strings::is_line_end_byte(b))
            {
                return false;
            }
        }

        if scanners::phoenix_block_directive_start(&line[self.first_nonspace..]).is_none() {
            return false;
        }

        if node_matches!(container, NodeValue::Paragraph) {
            !scanners::phoenix_block_directive_end(&line[self.first_nonspace..])
        } else {
            true
        }
    }

    #[cfg(feature = "phoenix_heex")]
    fn handle_heex_expression_block(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        if !self.detect_heex_expression_block(container, line) {
            return false;
        }

        let nhb = phoenix_heex::NodeHeexBlock {
            literal: String::new(),
            node: phoenix_heex::HeexNode::Expression,
        };

        *container = self.add_child(
            container,
            NodeValue::HeexBlock(Box::new(nhb)),
            self.first_nonspace + 1,
        );

        true
    }

    #[cfg(not(feature = "phoenix_heex"))]
    fn handle_heex_expression_block(&mut self, _container: &mut Node<'a>, _line: &str) -> bool {
        false
    }

    #[cfg(feature = "phoenix_heex")]
    fn has_unclosed_heex_directive(&mut self, node: Node<'a>) -> bool {
        let data = node.data();
        let content = &data.lines.as_ref().unwrap().content;
        let key = std::ptr::from_ref(node).cast();

        let (scanned_node, scanned, mut unclosed) = self.heex_paragraph_scan;
        let from = if scanned_node == key && scanned <= content.len() {
            scanned
        } else {
            unclosed = false;
            0
        };

        let added = &content[from..];
        if let Some(open) = added.rfind("<%") {
            unclosed = !added[open + 2..].contains("%>");
        } else if unclosed {
            unclosed = !added.contains("%>");
        }

        self.heex_paragraph_scan = (key, content.len(), unclosed);
        unclosed
    }

    #[cfg(feature = "phoenix_heex")]
    fn detect_heex_expression_block(&self, container: Node<'a>, line: &str) -> bool {
        if !self.options.extension.phoenix_heex {
            return false;
        }

        if node_matches!(container, NodeValue::HeexBlock(..)) {
            return false;
        }

        if self.first_nonspace > 0 {
            let before = &line.as_bytes()[..self.first_nonspace];
            if before
                .iter()
                .any(|&b| !strings::is_space_or_tab(b) && !strings::is_line_end_byte(b))
            {
                return false;
            }
        }

        if scanners::phoenix_block_expression_start(&line[self.first_nonspace..]).is_none() {
            return false;
        }

        if node_matches!(container, NodeValue::Paragraph) {
            !scanners::phoenix_block_expression_end(&line[self.first_nonspace..])
        } else {
            true
        }
    }

    fn handle_setext_heading(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(sc) = self.detect_setext_heading(container, line) else {
            return false;
        };

        let has_content = {
            let mut ast = container.data_mut();
            self.resolve_reference_link_definitions(container, &mut ast)
        };
        if has_content {
            container.data_mut().value = NodeValue::Heading(NodeHeading {
                level: match sc {
                    scanners::SetextChar::Equals => 1,
                    scanners::SetextChar::Hyphen => 2,
                },
                setext: true,
                closed: false,
            });
            let adv = line.len() - strings::newlines_of(line) - self.offset;
            self.advance_offset(line, adv, false);
        }

        true
    }

    fn detect_setext_heading(
        &self,
        container: Node<'a>,
        line: &str,
    ) -> Option<scanners::SetextChar> {
        if node_matches!(container, NodeValue::Paragraph) && !self.options.parse.ignore_setext {
            scanners::setext_heading_line(&line[self.first_nonspace..])
        } else {
            None
        }
    }

    fn handle_thematic_break(
        &mut self,
        container: &mut Node<'a>,
        line: &str,
        all_matched: bool,
    ) -> bool {
        let Some(_matched) = self.detect_thematic_break(container, line, all_matched) else {
            return false;
        };

        *container = self.add_child(
            container,
            NodeValue::ThematicBreak(NodeThematicBreak::default()),
            self.first_nonspace + 1,
        );

        let adv = line.len() - strings::newlines_of(line) - self.offset;
        container.data_mut().sourcepos.end = (self.line_number, self.curline_end_col).into();
        self.advance_offset(line, adv, false);

        true
    }

    fn detect_thematic_break(
        &mut self,
        container: Node<'a>,
        line: &str,
        all_matched: bool,
    ) -> Option<usize> {
        if !matches!(
            (&container.data().value, all_matched),
            (&NodeValue::Paragraph, false)
        ) && self.thematic_break_kill_pos <= self.first_nonspace
        {
            let (offset, found) = self.scan_thematic_break_inner(line);
            if !found {
                self.thematic_break_kill_pos = offset;
                None
            } else {
                Some(offset)
            }
        } else {
            None
        }
    }

    fn scan_thematic_break_inner(&self, line: &str) -> (usize, bool) {
        let mut i = self.first_nonspace;

        if i >= line.len() {
            return (i, false);
        }

        let bytes = line.as_bytes();
        let b = bytes[i];
        if b != b'*' && b != b'_' && b != b'-' {
            return (i, false);
        }

        let mut count = 1;
        let mut nextb;
        loop {
            i += 1;
            if i >= line.len() {
                nextb = 255;
                break;
            }
            nextb = bytes[i];

            if nextb == b {
                count += 1;
            } else if nextb != b' ' && nextb != b'\t' {
                break;
            }
        }

        if count >= 3 && (nextb == 255 || nextb == b'\r' || nextb == b'\n') {
            ((i - self.first_nonspace) + 1, true)
        } else {
            (i, false)
        }
    }

    fn handle_footnote(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let Some(matched) = self.detect_footnote(container, line) else {
            return false;
        };

        let mut c = &line[self.first_nonspace + 2..self.first_nonspace + matched];
        c = c.split(']').next().unwrap();
        let offset = self.first_nonspace + matched - self.offset;
        self.advance_offset(line, offset, false);
        *container = self.add_child(
            container,
            NodeValue::FootnoteDefinition(NodeFootnoteDefinition {
                name: c.to_string(),
                total_references: 0,
            }),
            self.first_nonspace + 1,
        );

        true
    }

    fn detect_footnote(&self, container: Node<'a>, line: &str) -> Option<usize> {
        if self.options.extension.footnotes {
            scanners::footnote_definition(&line[self.first_nonspace..])
                .filter(|_| nesting_fits(container))
        } else {
            None
        }
    }

    fn handle_description_list(&mut self, container: &mut Node<'a>, line: &str) -> bool {
        let bytes = line.as_bytes();
        if !self.options.extension.description_lists
            || !matches!(bytes.get(self.first_nonspace), Some(b':' | b'~'))
            || !bytes
                .get(self.first_nonspace + 1)
                .is_none_or(|&b| strings::is_space_or_tab(b) || strings::is_line_end_byte(b))
            || !nesting_fits(container)
        {
            return false;
        }

        let saved = (self.offset, self.column, self.partially_consumed_tab);
        let offset = self.first_nonspace + 1 - self.offset;
        self.advance_offset(line, offset, false);
        let padding = self.marker_padding(line, 1);

        if !self.parse_desc_list_details(container, padding) {
            (self.offset, self.column, self.partially_consumed_tab) = saved;
            return false;
        }

        true
    }

    fn parse_desc_list_details(&mut self, container: &mut Node<'a>, padding: usize) -> bool {
        let mut tight = false;
        let last_child = match container.last_child() {
            Some(lc) => lc,
            None => {
                // Happens when the detail line is directly after the term,
                // without a blank line between.
                if !node_matches!(container, NodeValue::Paragraph) {
                    // If the container is not a paragraph, then this can't
                    // be a description list item.
                    return false;
                }

                let Some(parent) = container.parent() else {
                    return false;
                };

                tight = true;
                *container = parent;
                container.last_child().unwrap()
            }
        };

        if node_matches!(last_child, NodeValue::Paragraph) {
            // We have found the details after the paragraph for the term.
            //
            // This paragraph is moved as a child of a new DescriptionTerm node.
            //
            // If the node before the paragraph is a description list, the item
            // is added to it. If not, create a new list.

            last_child.detach();
            if tight {
                last_child.data_mut().sourcepos.end =
                    (self.line_number - 1, self.last_line_length).into();
            }
            let last_child_sourcepos = last_child.data().sourcepos;

            let list = match container.last_child() {
                Some(lc) if node_matches!(lc, NodeValue::DescriptionList) => {
                    reopen_ast_nodes(lc);
                    self.reanchor_link_ref_defs(
                        |anchor| match anchor {
                            LinkRefDefAnchor::Before(node) => node.same_node(last_child),
                            LinkRefDefAnchor::After(node) => node.same_node(lc),
                            LinkRefDefAnchor::FirstIn(_) => false,
                        },
                        LinkRefDefAnchor::After(lc.last_child().unwrap()),
                    );
                    lc
                }
                _ => {
                    let list = self.add_child(
                        container,
                        NodeValue::DescriptionList,
                        self.first_nonspace + 1,
                    );
                    list.data_mut().sourcepos.start = last_child_sourcepos.start;
                    self.reanchor_link_ref_defs(
                        |anchor| {
                            matches!(anchor, LinkRefDefAnchor::Before(node) if node.same_node(last_child))
                        },
                        LinkRefDefAnchor::Before(list),
                    );
                    list
                }
            };

            let metadata = NodeDescriptionItem {
                marker_offset: self.indent,
                padding,
                tight,
            };

            let item = self.add_child(
                list,
                NodeValue::DescriptionItem(metadata),
                self.first_nonspace + 1,
            );
            item.data_mut().sourcepos.start = last_child_sourcepos.start;
            let term = self.add_child(item, NodeValue::DescriptionTerm, self.first_nonspace + 1);
            let details =
                self.add_child(item, NodeValue::DescriptionDetails, self.first_nonspace + 1);

            term.data_mut().sourcepos = last_child_sourcepos;

            term.append(last_child);

            *container = details;

            true
        } else if node_matches!(last_child, NodeValue::DescriptionItem(..)) {
            let parent = last_child.parent().unwrap();
            let tight = match last_child.data().value {
                NodeValue::DescriptionItem(ref ndi) => ndi.tight,
                _ => false,
            };

            let metadata = NodeDescriptionItem {
                marker_offset: self.indent,
                padding,
                tight,
            };

            let item = self.add_child(
                parent,
                NodeValue::DescriptionItem(metadata),
                self.first_nonspace + 1,
            );

            let details =
                self.add_child(item, NodeValue::DescriptionDetails, self.first_nonspace + 1);

            *container = details;

            true
        } else {
            false
        }
    }

    fn handle_list(&mut self, container: &mut Node<'a>, line: &str, indented: bool) -> bool {
        let Some((matched, mut nl)) = self.detect_list(container, line, indented) else {
            return false;
        };

        let offset = self.first_nonspace + matched - self.offset;
        self.advance_offset(line, offset, false);
        nl.padding = self.marker_padding(line, matched);
        nl.marker_offset = self.indent;

        if match container.data().value {
            NodeValue::List(ref mnl) => !lists_match(&nl, mnl),
            _ => true,
        } {
            *container = self.add_child(
                container,
                NodeValue::List(nl.clone()),
                self.first_nonspace + 1,
            );
        }

        *container = self.add_child(container, NodeValue::Item(nl), self.first_nonspace + 1);

        true
    }

    fn marker_padding(&mut self, line: &str, marker_width: usize) -> usize {
        let (save_partially_consumed_tab, save_offset, save_column) =
            (self.partially_consumed_tab, self.offset, self.column);

        let bytes = line.as_bytes();
        while self.column - save_column <= 5
            && byte_matches(bytes, self.offset, strings::is_space_or_tab)
        {
            self.advance_offset(line, 1, true);
        }

        let i = self.column - save_column;
        if !(1..5).contains(&i) || byte_matches(bytes, self.offset, strings::is_line_end_byte) {
            self.offset = save_offset;
            self.column = save_column;
            self.partially_consumed_tab = save_partially_consumed_tab;
            if i > 0 {
                self.advance_offset(line, 1, true);
            }
            marker_width + 1
        } else {
            marker_width + i
        }
    }

    fn detect_list(
        &self,
        container: Node<'a>,
        line: &str,
        indented: bool,
    ) -> Option<(usize, NodeList)> {
        if (!indented || node_matches!(container, NodeValue::List(..))) && self.indent < 4 {
            parse_list_marker(
                line,
                self.first_nonspace,
                node_matches!(container, NodeValue::Paragraph),
            )
            .filter(|_| nesting_fits(container))
        } else {
            None
        }
    }

    fn handle_code_block(
        &mut self,
        container: &mut Node<'a>,
        line: &str,
        indented: bool,
        maybe_lazy: bool,
    ) -> bool {
        if !self.detect_code_block(indented, maybe_lazy) {
            return false;
        }

        self.advance_offset(line, CODE_INDENT, true);
        let ncb = NodeCodeBlock {
            fenced: false,
            fence_char: 0,
            fence_length: 0,
            fence_offset: 0,
            info: String::new(),
            literal: String::new(),
            closed: true,
        };
        *container = self.add_child(
            container,
            NodeValue::CodeBlock(Box::new(ncb)),
            self.offset + 1,
        );

        true
    }

    fn detect_code_block(&self, indented: bool, maybe_lazy: bool) -> bool {
        indented && !maybe_lazy && !self.blank
    }

    #[cfg(not(feature = "grid_table"))]
    fn reject_ended_grid_table(&mut self, _matched: Node<'a>) -> bool {
        false
    }

    #[cfg(not(feature = "grid_table"))]
    fn handle_grid_table(
        &mut self,
        _container: &mut Node<'a>,
        _line: &str,
        _indented: bool,
        _maybe_lazy: bool,
    ) -> bool {
        false
    }

    fn handle_table(&mut self, container: &mut Node<'a>, line: &str, indented: bool) -> bool {
        let Some((new_container, replace, mark_visited)) =
            self.detect_table(container, line, indented)
        else {
            return false;
        };

        if replace {
            container.insert_after(new_container);
            container.detach();
            *container = new_container;
        } else {
            *container = new_container;
        }
        if mark_visited {
            container.data_mut().table_visited = true;
        }

        true
    }

    fn detect_table(
        &mut self,
        container: Node<'a>,
        line: &str,
        indented: bool,
    ) -> Option<(Node<'a>, bool, bool)> {
        if !indented && self.options.extension.table {
            table::try_opening_block(self, container, line)
        } else {
            None
        }
    }

    //////////
    // Core //
    //////////

    fn advance_offset(&mut self, line: &str, mut count: usize, columns: bool) {
        let bytes = line.as_bytes();
        while count > 0 {
            match bytes[self.offset] {
                b'\t' => {
                    let chars_to_tab = TAB_STOP - (self.column % TAB_STOP);
                    if columns {
                        self.partially_consumed_tab = chars_to_tab > count;
                        let chars_to_advance = min(count, chars_to_tab);
                        self.column += chars_to_advance;
                        if !self.partially_consumed_tab {
                            self.offset += 1;
                        };
                        count -= chars_to_advance;
                    } else {
                        self.partially_consumed_tab = false;
                        self.column += chars_to_tab;
                        self.offset += 1;
                        count -= 1;
                    }
                }
                _ => {
                    self.partially_consumed_tab = false;
                    self.offset += 1;
                    self.column += 1;
                    count -= 1;
                }
            }
        }
    }

    fn add_child(
        &mut self,
        mut parent: Node<'a>,
        value: NodeValue,
        start_column: usize,
    ) -> Node<'a> {
        while !parent.can_contain_type(&value) {
            self.close_unmatched_blocks();
            parent = self.finalize(parent).unwrap();
        }

        assert!(start_column > 0);

        let mut child = Ast::new(value, (self.line_number, start_column).into());
        child.sourcepos.end = (self.line_number, self.curline_end_col).into();
        if child.value.has_block_lines() {
            child.lines = Some(Box::default());
        }
        let node = self.arena.alloc(child.into());
        parent.append(node);
        node
    }

    fn close_unmatched_blocks(&mut self) {
        self.close_blocks_down_to(self.last_matched_container);
    }

    fn close_blocks_down_to(&mut self, container: Node<'a>) {
        while !self.current.same_node(container) {
            self.current = self.finalize(self.current).unwrap();
        }
    }

    fn add_text_to_container(
        &mut self,
        mut container: Node<'a>,
        line: &str,
        lazy_callout: Option<Node<'a>>,
    ) {
        self.find_first_nonspace(line);

        if self.blank
            && let Some(last_child) = container.last_child()
        {
            last_child.data_mut().last_line_blank = true;
        }

        let comment_blank = node_matches!(container, NodeValue::MultilineComment(..))
            && container.data().sourcepos.start.line != self.line_number
            && (self.blank || container.data().last_line_blank);
        container.data_mut().last_line_blank = comment_blank
            || self.blank
                && match container.data().value {
                    NodeValue::BlockQuote
                    | NodeValue::Callout(_)
                    | NodeValue::CalloutTitle
                    | NodeValue::Heading(..)
                    | NodeValue::ThematicBreak(..)
                    | NodeValue::MultilineComment(..)
                    | NodeValue::Subtext => false,
                    NodeValue::CodeBlock(ref ncb) => !ncb.fenced,
                    NodeValue::MathBlock(..) => false,
                    NodeValue::Item(..) => {
                        container.first_child().is_some()
                            || container.data().sourcepos.start.line != self.line_number
                    }
                    NodeValue::MultilineBlockQuote(..) => false,
                    NodeValue::Alert(..) => false,
                    _ => true,
                };

        let mut tmp = container;
        while let Some(parent) = tmp.parent() {
            parent.data_mut().last_line_blank = false;
            tmp = parent;
        }

        if !self.current.same_node(self.last_matched_container)
            && container.same_node(self.last_matched_container)
            && !self.blank
            && !self.options.extension.greentext
            && (node_matches!(self.current, NodeValue::Paragraph)
                || lazy_callout.is_some_and(|c| c.same_node(self.current)))
        {
            self.advance_offset(line, self.first_nonspace - self.offset, false);
            if let Some(callout) = lazy_callout.filter(|c| c.same_node(self.current)) {
                let para = self.add_child(callout, NodeValue::Paragraph, self.first_nonspace + 1);
                self.add_line(para, line);
                self.current = para;
            } else {
                self.add_line(self.current, line);
            }
        } else {
            self.close_unmatched_blocks();

            let add_text_result = match container.data().value {
                NodeValue::CodeBlock(..) | NodeValue::MathBlock(..) => AddTextResult::LiteralText,
                NodeValue::HtmlBlock(ref nhb) => AddTextResult::HtmlBlock(nhb.block_type),
                #[cfg(feature = "phoenix_heex")]
                NodeValue::HeexBlock(ref nhb) => {
                    AddTextResult::HeexBlock(self.heex_block_matches_end(line, &nhb.node))
                }
                NodeValue::MultilineComment(..) => AddTextResult::CommentBlock,
                #[cfg(feature = "grid_table")]
                NodeValue::GridTable(..) => AddTextResult::GridTable,
                _ => AddTextResult::Otherwise,
            };

            match add_text_result {
                AddTextResult::LiteralText => {
                    self.add_line(container, line);
                }
                #[cfg(feature = "grid_table")]
                AddTextResult::GridTable => {
                    self.add_grid_table_line(line);
                }
                AddTextResult::HtmlBlock(block_type) => {
                    self.add_line(container, line);

                    let matches_end_condition = match block_type {
                        1 => scanners::html_block_end_1(&line[self.first_nonspace..]),
                        2 => scanners::html_block_end_2(&line[self.first_nonspace..]),
                        3 => scanners::html_block_end_3(&line[self.first_nonspace..]),
                        4 => scanners::html_block_end_4(&line[self.first_nonspace..]),
                        5 => scanners::html_block_end_5(&line[self.first_nonspace..]),
                        _ => false,
                    };

                    if matches_end_condition {
                        container = self.finalize(container).unwrap();
                    }
                }
                #[cfg(feature = "phoenix_heex")]
                AddTextResult::HeexBlock(matches_end) => {
                    self.add_line(container, line);

                    if matches_end {
                        container = self.finalize(container).unwrap();
                    }
                }
                AddTextResult::CommentBlock => {
                    let end_marker = line[self.offset..].find("%%");
                    if let Some(idx) = end_marker {
                        let end_offset = idx + self.offset;
                        self.add_line(container, &line[..end_offset]);
                        self.advance_offset(line, end_offset + 2 - self.offset, false);
                        {
                            let mut ast = container.data_mut();
                            if let NodeValue::MultilineComment(ref mut ncb) = ast.value {
                                ncb.closed = true;
                            }
                            ast.sourcepos.end = (self.line_number, self.offset).into();
                        }
                        container = self.finalize(container).unwrap();
                        self.current = container;
                        self.find_first_nonspace(line);
                        if self.blank {
                            return;
                        }
                        self.last_matched_container = container;
                        self.open_new_blocks(&mut container, line, true, false);
                        self.add_text_to_container(container, line, None);
                        return;
                    } else {
                        self.add_line(container, line);
                    }
                }
                _ => {
                    if self.blank {
                        // do nothing
                    } else if container.data().value.accepts_lines() {
                        let mut line = line;
                        if let NodeValue::Heading(ref mut nh) = container.data_mut().value
                            && !nh.setext
                        {
                            let (new_line, closed) = strings::chop_trailing_hashes(line);
                            line = new_line;
                            nh.closed = closed;
                        };

                        #[cfg(feature = "phoenix_heex")]
                        let preserve_heex_whitespace = if self.options.extension.phoenix_heex {
                            node_matches!(container, NodeValue::Paragraph)
                                && self.has_unclosed_heex_directive(container)
                        } else {
                            false
                        };
                        #[cfg(not(feature = "phoenix_heex"))]
                        let preserve_heex_whitespace = false;

                        let count = self.first_nonspace - self.offset;

                        // In some cases the `chop_trailing_hashes` above
                        // can leave the line shorter than the recorded
                        // `first_nonspace` This happens with ATX headers
                        // containing no header text, multiple spaces and
                        // trailing hashes, e.g
                        //
                        // ###     ###
                        //
                        // In this case `first_nonspace` indexes into the
                        // second set of hashes, while `chop_trailing_hashtags`
                        // truncates `line` to just `###` (the first three
                        // hashes). In this case there's no text to add, and no
                        // further processing to be done.
                        let have_line_text = self.first_nonspace <= line.len();

                        if have_line_text {
                            if !preserve_heex_whitespace {
                                self.advance_offset(line, count, false);
                            } else if self.partially_consumed_tab {
                                self.advance_offset(line, 1, false);
                            }
                            self.add_line(container, line);
                        }
                    } else {
                        container = self.add_child(
                            container,
                            NodeValue::Paragraph,
                            self.first_nonspace + 1,
                        );
                        let count = self.first_nonspace - self.offset;
                        self.advance_offset(line, count, false);
                        self.add_line(container, line);
                    }
                }
            }

            self.current = container;
        }
    }

    fn add_line(&mut self, node: Node<'a>, line: &str) {
        let mut ast = node.data_mut();
        assert!(ast.open);
        // Keep the original end column before expanding tabs or trimming trailing blanks.
        if !self.blank && is_literal_block(&ast.value) {
            ast.sourcepos.end = (self.line_number, self.curline_end_col).into();
        }
        let lines = ast.lines_mut();
        if lines.content.capacity() == 0 {
            mem::swap(&mut lines.content, &mut self.working_content);
        }
        if self.partially_consumed_tab {
            self.offset += 1;
            let chars_to_tab = TAB_STOP - (self.column % TAB_STOP);
            lines.content.reserve(chars_to_tab);
            for _ in 0..chars_to_tab {
                lines.content.push(' ');
            }
        }
        if self.offset < line.len() {
            // Since whitespace is stripped off the beginning of lines, we need
            // to keep track of how much was stripped off. This allows us to
            // properly calculate inline sourcepos during inline processing.
            lines.offsets.push(self.offset);

            let rest = &line[self.offset..];
            match rest
                .strip_suffix("\r\n")
                .or_else(|| rest.strip_suffix('\r'))
            {
                Some(body) => {
                    lines.content.push_str(body);
                    lines.content.push('\n');
                }
                None => lines.content.push_str(rest),
            }
        }
    }

    fn finalize_document(&mut self) -> Result<(), ParseCancelled> {
        self.finalize_blocks()?;
        self.insert_link_ref_defs();

        if self.options.extension.footnotes {
            self.define_footnote_labels();
            self.cancellation.check()?;
        }

        self.process_inlines();
        self.cancellation.check()?;

        if self.options.extension.footnotes {
            // Append auto-generated inline footnote definitions
            if self.options.extension.inline_footnotes {
                self.root.extend(self.footnote_defs.take());
            }

            self.process_footnotes();
            self.cancellation.check()?;
        }

        for escaped_pipes in mem::take(&mut self.escaped_pipes) {
            escaped_pipes.restore(self.arena);
        }

        Ok(())
    }

    fn finalize_blocks(&mut self) -> Result<(), ParseCancelled> {
        while !self.current.same_node(self.root) {
            if self.cancellation.step() {
                return Err(ParseCancelled);
            }
            self.current = self.finalize(self.current).unwrap();
        }

        self.finalize(self.root);
        self.cancellation.check()
    }

    fn finalize(&mut self, node: Node<'a>) -> Option<Node<'a>> {
        self.finalize_borrowed(node, &mut node.data_mut())
    }

    fn resolve_reference_link_definitions(&mut self, node: Node<'a>, ast: &mut Ast) -> bool {
        let leave = self.options.parse.leave_link_reference_definitions;
        let start_line = ast.sourcepos.start.line;
        let lines = ast.lines_mut();
        let content = &mut lines.content;
        let mut pos = 0;
        let mut indent = 0;
        let mut defs = vec![];
        let mut cursor = LineCursor::default();

        let bytes = content.as_bytes();
        while pos < content.len() && bytes[pos] == b'[' {
            if self.cancellation.step() {
                break;
            }
            if let Some((offset, def)) = self.parse_reference_inline(&content[pos..]) {
                if let Some(def) = def {
                    if leave {
                        let end = pos + offset - usize::from(bytes[pos + offset - 1] == b'\n') - 1;
                        let sourcepos = Sourcepos {
                            start: cursor.seek(bytes, &lines.offsets, start_line, pos),
                            end: cursor.seek(bytes, &lines.offsets, start_line, end),
                        };
                        defs.push(Ast {
                            open: false,
                            ..Ast::new_with_sourcepos(
                                NodeValue::LinkReferenceDefinition(Box::new(
                                    NodeLinkReferenceDefinition::new(
                                        &def.label,
                                        def.reference.url.clone(),
                                        def.reference.title.clone(),
                                    ),
                                )),
                                sourcepos,
                            )
                        });
                    }
                    self.refmap.insert(def.normalized_label, def.reference);
                }
                pos += offset;
                indent = bytes[pos..]
                    .iter()
                    .take_while(|&&b| b == b' ' || b == b'\t')
                    .count();
                pos += indent;
            } else {
                break;
            }
        }

        if pos == 0 {
            return !strings::is_blank_to_line_end(content);
        }

        let (consumed_lines, _) = strings::count_newlines(&content[..pos]);
        strings::remove_from_start(content, pos);
        let has_content = !strings::is_blank_to_line_end(content);
        lines.offsets.drain(..consumed_lines);
        let column = lines
            .offsets
            .first_mut()
            .map(|offset| {
                *offset += indent;
                *offset
            })
            .unwrap_or(self.first_nonspace);
        ast.sourcepos.start = (start_line + consumed_lines, column + 1).into();

        if !defs.is_empty() {
            let anchor = if has_content {
                LinkRefDefAnchor::Before(node)
            } else if let Some(previous) = node.previous_sibling() {
                LinkRefDefAnchor::After(previous)
            } else {
                LinkRefDefAnchor::FirstIn(node.parent().unwrap())
            };
            self.link_ref_defs.push(LinkRefDefs { anchor, defs });
        }

        has_content
    }

    fn reanchor_link_ref_defs<F>(&mut self, moved: F, anchor: LinkRefDefAnchor<'a>)
    where
        F: Fn(&LinkRefDefAnchor<'a>) -> bool,
    {
        for group in self.link_ref_defs.iter_mut().rev() {
            if !moved(&group.anchor) {
                break;
            }
            group.anchor = anchor;
        }
    }

    fn insert_link_ref_defs(&mut self) {
        for LinkRefDefs { anchor, defs } in mem::take(&mut self.link_ref_defs).into_iter().rev() {
            let end = defs.last().unwrap().sourcepos.end;
            let mut defs = defs.into_iter().map(|ast| &*self.arena.alloc(ast.into()));
            let parent = match anchor {
                LinkRefDefAnchor::Before(node) => {
                    for def in defs {
                        node.insert_before(def);
                    }
                    node.parent().unwrap()
                }
                LinkRefDefAnchor::After(node) => {
                    let mut cursor = node;
                    for def in defs {
                        cursor.insert_after(def);
                        cursor = def;
                    }
                    node.parent().unwrap()
                }
                LinkRefDefAnchor::FirstIn(parent) => {
                    let mut cursor = defs.next().unwrap();
                    parent.prepend(cursor);
                    for def in defs {
                        cursor.insert_after(def);
                        cursor = def;
                    }
                    parent
                }
            };
            for ancestor in parent.ancestors() {
                let mut ast = ancestor.data_mut();
                if ast.sourcepos.end >= end {
                    break;
                }
                ast.sourcepos.end = end;
            }
        }
    }

    fn finalize_borrowed(&mut self, node: Node<'a>, ast: &mut Ast) -> Option<Node<'a>> {
        assert!(ast.open);
        ast.open = false;

        let parent = node.parent();
        let last_content_end = ast.sourcepos.end;

        if matches!(
            ast.value,
            NodeValue::ThematicBreak(..)
                | NodeValue::TableRow(..)
                | NodeValue::Table(..)
                | NodeValue::MultilineComment(..)
        ) {
            // sourcepos.end set by itself or managed below.
        } else if ends_with_its_contents(&ast.value) {
            ast.sourcepos.end = match node.last_child() {
                Some(last_child) => last_child.data().sourcepos.end,
                None => last_content_end.max(self.last_content_line_end),
            };
        } else if self.curline_len == 0 {
            ast.sourcepos.end = (self.line_number, self.last_line_length).into();
        } else if match ast.value {
            NodeValue::Document => true,
            NodeValue::CodeBlock(ref ncb) => ncb.fenced && ncb.closed,
            NodeValue::MathBlock(ref nmb) => nmb.closed,
            _ => false,
        } || (!self.pending_callout_titles.is_empty()
            && ast.sourcepos.start.line == self.line_number)
        {
            ast.sourcepos.end = (self.line_number, self.curline_end_col).into();
        } else {
            ast.sourcepos.end = (self.line_number - 1, self.last_line_length).into();
        }

        match ast.value {
            NodeValue::Paragraph => {
                let has_content = self.resolve_reference_link_definitions(node, ast);
                if has_content {
                    let content = &mut ast.lines_mut().content;
                    *content = self.take_content(content);
                } else {
                    self.working_content = mem::take(&mut ast.lines_mut().content);
                    self.working_content.clear();
                    ast.lines = None;
                    node.detach();
                }
            }
            NodeValue::CodeBlock(ref mut ncb) => {
                let mut lines = ast.lines.take().unwrap();
                let content = &mut lines.content;
                if !ncb.fenced || !ncb.closed {
                    ast.sourcepos.end = last_content_end;
                }
                if !ncb.fenced {
                    strings::remove_trailing_blank_lines(content);
                    content.push('\n');
                } else {
                    let mut pos = 0;
                    while pos < content.len() {
                        if strings::is_line_end_byte(content.as_bytes()[pos]) {
                            break;
                        }
                        pos += 1;
                    }

                    #[cfg_attr(not(feature = "attributes"), allow(unused_mut))]
                    let mut raw_info = content[..pos].to_string();

                    #[cfg(feature = "attributes")]
                    if self.options.extension.fenced_code_attributes
                        && let Some(attrs) = attributes::parse_off(&mut raw_info)
                    {
                        ast.attrs = Some(Box::new(attrs));
                    }

                    let mut info = entity::unescape_html(&raw_info);
                    strings::trim(&mut info);
                    strings::unescape(&mut info);

                    if info.is_empty() {
                        ncb.info = self
                            .options
                            .parse
                            .default_info()
                            .map_or(info, str::to_string);
                    } else {
                        ncb.info = info;
                    }

                    if content.as_bytes().get(pos) == Some(&b'\n') {
                        pos += 1;
                    }

                    strings::remove_from_start(content, pos);
                    if !content.is_empty() && !content.ends_with('\n') {
                        content.push('\n');
                    }
                }
                ncb.literal = self.take_content(content);
            }
            NodeValue::MathBlock(ref mut nmb) => {
                let mut lines = ast.lines.take().unwrap();
                let content = &mut lines.content;
                if !nmb.closed {
                    ast.sourcepos.end = last_content_end;
                }
                let first_line_end = content.find('\n').map_or(content.len(), |pos| pos + 1);
                strings::remove_from_start(content, first_line_end);
                nmb.literal = self.take_content(content);
            }
            NodeValue::HtmlBlock(ref mut nhb) => {
                let mut lines = ast.lines.take().unwrap();
                ast.sourcepos.end = last_content_end;

                nhb.literal = self.take_content(&mut lines.content);
            }
            #[cfg(feature = "phoenix_heex")]
            NodeValue::HeexBlock(ref mut nhb) => {
                let mut lines = ast.lines.take().unwrap();
                ast.sourcepos.end = last_content_end;

                nhb.literal = self.take_content(&mut lines.content);
            }
            NodeValue::List(ref mut nl) => {
                nl.tight = self.determine_list_tight(node);
            }
            NodeValue::DescriptionItem(ref mut ndi) => {
                if ndi.tight {
                    ndi.tight = !Self::loosen_description_item(node);
                }
            }
            NodeValue::Heading(_) => {
                #[cfg(feature = "attributes")]
                if self.options.extension.header_attributes
                    && let Some(attrs) = attributes::parse_off(&mut ast.lines_mut().content)
                {
                    ast.attrs = Some(Box::new(attrs));
                }
                let content = &mut ast.lines_mut().content;
                *content = self.take_content(content);
            }
            NodeValue::Subtext => {
                let content = &mut ast.lines_mut().content;
                *content = self.take_content(content);
            }
            NodeValue::MultilineComment(ref mut ncb) => {
                let mut lines = ast.lines.take().unwrap();
                let content = &mut lines.content;
                ncb.literal = self.take_content(content);
            }
            #[cfg(feature = "grid_table")]
            NodeValue::GridTable(..) => {
                self.finalize_grid_table(node, ast);
            }
            _ => (),
        }

        parent
    }

    fn take_content(&mut self, content: &mut String) -> String {
        let exact = content.clone();
        self.working_content = mem::take(content);
        self.working_content.clear();
        exact
    }

    fn determine_list_tight(&self, node: Node<'a>) -> bool {
        let mut ch = node.first_child();

        while let Some(item) = ch {
            if item.data().last_line_blank && item.next_sibling().is_some() {
                return false;
            }

            let mut subch = item.first_child();
            while let Some(subitem) = subch {
                if (item.next_sibling().is_some() || subitem.next_sibling().is_some())
                    && subitem.ends_with_blank_line()
                {
                    return false;
                }
                subch = subitem.next_sibling();
            }

            ch = item.next_sibling();
        }

        true
    }

    fn loosen_description_item(item: Node<'a>) -> bool {
        let starts_group =
            |item: Node<'a>| node_matches!(item.first_child().unwrap(), NodeValue::DescriptionTerm);
        let is_loose = |item: Node<'a>| matches!(item.data().value, NodeValue::DescriptionItem(ref ndi) if !ndi.tight);

        let gap = item
            .last_child()
            .unwrap()
            .children()
            .any(|block| block.next_sibling().is_some() && block.ends_with_blank_line());

        if !gap {
            return !starts_group(item) && item.previous_sibling().is_some_and(is_loose);
        }

        let mut current = item;
        while !starts_group(current)
            && let Some(previous) = current.previous_sibling()
            && !is_loose(previous)
        {
            if let NodeValue::DescriptionItem(ref mut ndi) = previous.data_mut().value {
                ndi.tight = false;
            }
            current = previous;
        }
        true
    }

    fn process_inlines(&mut self) {
        for node in self.root.descendants() {
            if self.cancellation.step() {
                return;
            }
            if node.data().value.contains_inlines() {
                self.parse_inlines(node);
            }
        }
    }

    fn parse_inlines(&mut self, node: Node<'a>) {
        let (lines, line) = {
            let mut node_data = node.data_mut();
            (
                node_data.lines.take().unwrap(),
                node_data.sourcepos.start.line,
            )
        };
        let BlockLines {
            mut content,
            offsets,
            escaped_pipes,
        } = *lines;
        let may_label =
            self.options.extension.ofm_block_ids && !block_ids::ends_with_whitespace(&content);
        strings::rtrim(&mut content);

        let marker = if may_label {
            block_ids::take_trailing_marker(&mut content)
        } else {
            None
        }
        .map(|m| {
            let line = node.data().sourcepos.start.line + m.line;
            let column = offsets.get(m.line).copied().unwrap_or(0) + m.column;
            let sourcepos = Sourcepos {
                start: (line, column).into(),
                end: (line, column + m.name.len()).into(),
            };
            block_ids::marker_node(self.arena, &m.name, sourcepos)
        });

        let footnote_defs_before = self.footnote_defs.len();
        let mut subj = inlines::Subject::new(
            self.arena,
            self.options,
            content,
            line,
            &mut self.refmap,
            &self.inline_tables,
            &self.crlf_lines,
            &mut self.footnote_defs,
            self.delimiter_arena,
            &self.cancellation,
            0,
        );

        while subj.parse_inline(node, line, &offsets) && !self.cancellation.step() {}
        subj.process_emphasis(0);
        subj.clear_brackets();

        if let Some(marker) = marker {
            node.append(marker);
        }

        if !escaped_pipes.is_empty() {
            self.escaped_pipes.push(table::EscapedPipes {
                block: node,
                footnote_defs: self
                    .footnote_defs
                    .added_since(footnote_defs_before)
                    .to_vec(),
                positions: escaped_pipes,
            });
        }
    }

    fn define_footnote_labels(&mut self) {
        let mut stack = vec![self.root];
        while let Some(node) = stack.pop() {
            if self.cancellation.step() {
                return;
            }
            if let NodeValue::FootnoteDefinition(ref nfd) = node.data().value {
                self.footnote_defs.define_label(&nfd.name);
            }
            stack.extend(node.reverse_children());
        }
    }

    fn process_footnotes(&mut self) {
        let leave = self.options.parse.leave_footnote_definitions;

        let mut defs = HashMap::new();
        let mut in_document_order = vec![];
        let mut duplicates = vec![];
        let mut stack = vec![self.root];
        while let Some(node) = stack.pop() {
            if self.cancellation.step() {
                return;
            }
            if let NodeValue::FootnoteDefinition(ref nfd) = node.data().value {
                match defs.entry(strings::normalize_label(&nfd.name, Case::Fold)) {
                    Entry::Occupied(_) => duplicates.push(node),
                    Entry::Vacant(entry) => {
                        in_document_order.push(entry.key().clone());
                        entry.insert(FootnoteDefinition {
                            ix: None,
                            walked: false,
                            node,
                            name: strings::normalize_label(&nfd.name, Case::Preserve),
                            total_references: 0,
                        });
                    }
                }
            }
            stack.extend(node.reverse_children());
        }

        let mut order = vec![];
        self.number_footnote_references(self.root, &mut defs, &mut order);
        let mut next = 0;
        let mut unwalked = 0;
        loop {
            while let Some(label) = order.get(next) {
                let fd = defs.get_mut(label).unwrap();
                fd.walked = true;
                let node = fd.node;
                next += 1;
                self.number_footnote_references(node, &mut defs, &mut order);
            }
            if !leave {
                break;
            }
            while unwalked < in_document_order.len() && defs[&in_document_order[unwalked]].walked {
                unwalked += 1;
            }
            let Some(label) = in_document_order.get(unwalked) else {
                break;
            };
            let fd = defs.get_mut(label).unwrap();
            fd.walked = true;
            let node = fd.node;
            self.number_footnote_references(node, &mut defs, &mut order);
        }

        if self.cancellation.check().is_err() {
            return;
        }

        for label in &order {
            let fd = &defs[label];
            let NodeValue::FootnoteDefinition(ref mut nfd) = fd.node.data_mut().value else {
                unreachable!()
            };
            nfd.name = fd.name.clone();
            nfd.total_references = fd.total_references;
            if !leave {
                self.root.append(fd.node);
            }
        }

        if !leave {
            for fd in defs.values() {
                if fd.ix.is_none() {
                    fd.node.detach();
                }
            }
            for node in duplicates {
                node.detach();
            }
        }
    }

    fn number_footnote_references(
        &self,
        container: Node<'a>,
        defs: &mut HashMap<String, FootnoteDefinition<'a>>,
        order: &mut Vec<String>,
    ) {
        let mut stack: Vec<_> = container.reverse_children().collect();
        while let Some(node) = stack.pop() {
            if self.cancellation.step() {
                return;
            }
            match node.data_mut().value {
                NodeValue::FootnoteDefinition(_) => {}
                NodeValue::FootnoteReference(ref mut nfr) => {
                    let label = strings::normalize_label(&nfr.name, Case::Fold);
                    let fd = defs.get_mut(&label).unwrap();
                    let ix = match fd.ix {
                        Some(ix) => ix,
                        None => {
                            order.push(label);
                            let ix = u32::try_from(order.len()).unwrap();
                            fd.ix = Some(ix);
                            ix
                        }
                    };
                    fd.total_references += 1;
                    nfr.ref_num = fd.total_references;
                    nfr.ix = ix;
                    nfr.name = fd.name.clone();
                }
                _ => stack.extend(node.reverse_children()),
            }
        }
    }

    fn postprocess_text_nodes(&mut self, root: Node<'a>) {
        let mut stack = vec![(root, false)];
        let mut children = vec![];
        let coalesce_escaped = !self.options.keeps_escaped();

        while let Some((parent, in_bracket_context)) = stack.pop() {
            if self.cancellation.step() {
                return;
            }
            let mut it = parent.first_child();
            let mut escaped_to_coalesce = vec![];

            while let Some(node) = it {
                if self.cancellation.step() {
                    return;
                }
                let mut child_in_bracket_context = in_bracket_context;
                let mut emptied = false;
                let ast = &mut node.data_mut();

                let sourcepos = ast.sourcepos;
                match ast.value {
                    NodeValue::Text(ref mut text) => {
                        let sourcepos = self.postprocess_text_node_with_context(
                            node,
                            sourcepos,
                            text,
                            in_bracket_context,
                        );
                        emptied = text.is_empty();
                        ast.sourcepos = sourcepos;
                    }
                    NodeValue::Link(..) | NodeValue::Image(..) | NodeValue::WikiLink(..) => {
                        // Recurse into links, images, and wikilinks to join adjacent text nodes,
                        // but mark the context so autolinks won't be generated within them.
                        child_in_bracket_context = true;
                    }
                    NodeValue::Escaped => {
                        if coalesce_escaped {
                            escaped_to_coalesce.push(node);
                        }
                    }
                    _ => {}
                }

                if !emptied {
                    children.push((node, child_in_bracket_context));
                }

                it = node.next_sibling();

                if emptied {
                    node.detach();
                }
            }

            // Remove Escaped from the tree, coalescing with adjacent nodes.
            for node in escaped_to_coalesce {
                if self.cancellation.step() {
                    return;
                }
                let escaped_text = node.first_child().unwrap();
                node.insert_before(escaped_text);
                node.detach();

                let mut target = escaped_text;

                // We only need look one left and one right, as all adjacent
                // Text nodes are coalesced already.
                if let Some(before) = target.previous_sibling() {
                    let mut before_mut = before.data_mut();
                    if let Some(before_text) = before_mut.value.text_mut() {
                        let target_data = target.data();
                        let target_text = target_data.value.text().unwrap();
                        before_text.to_mut().push_str(target_text);
                        before_mut.sourcepos.end = target_data.sourcepos.end;
                        target.detach();

                        target = before;
                    }
                }

                if let Some(after) = target.next_sibling()
                    && let Some(after_text) = after.data().value.text()
                {
                    let mut target_mut = target.data_mut();
                    target_mut
                        .value
                        .text_mut()
                        .unwrap()
                        .to_mut()
                        .push_str(after_text);
                    target_mut.sourcepos.end = after.data().sourcepos.end;
                    after.detach();
                }
            }

            // Push children onto work stack in reverse order so they are
            // traversed in order
            stack.extend(children.drain(..).rev());
        }
    }

    fn postprocess_text_node_with_context(
        &mut self,
        node: Node<'a>,
        mut sourcepos: Sourcepos,
        root: &mut Cow<'static, str>,
        in_bracket_context: bool,
    ) -> Sourcepos {
        // Join adjacent text nodes together, then post-process.
        // Record the original list of sourcepos and bytecounts
        // for the post-processing step.

        let needs_spx = self.options.extension.tasklist
            || (self.options.extension.autolink && !in_bracket_context);

        let mut spxv = SmallVec::new();
        if needs_spx {
            spxv.push((sourcepos, root.len()));
        }

        while let Some(ns) = node.next_sibling() {
            if self.cancellation.step() {
                return sourcepos;
            }
            let mut ns_data = ns.data_mut();
            let sp = ns_data.sourcepos;
            let NodeValue::Text(ref mut adj) = ns_data.value else {
                break;
            };
            let adj = mem::take(adj);
            drop(ns_data);
            root.to_mut().push_str(&adj);
            if needs_spx {
                spxv.push((sp, adj.len()));
            }
            sourcepos.end = sp.end;
            ns.detach();
        }

        if needs_spx {
            self.postprocess_text_node_with_context_inner(
                node,
                root,
                &mut sourcepos,
                spxv,
                in_bracket_context,
            );
        }

        sourcepos
    }

    fn postprocess_text_node_with_context_inner(
        &mut self,
        node: Node<'a>,
        text: &mut Cow<'static, str>,
        sourcepos: &mut Sourcepos,
        spxv: SmallVec<[(Sourcepos, usize); 4]>,
        in_bracket_context: bool,
    ) {
        let mut spx = Spx {
            items: spxv,
            front: 0,
        };
        if self.options.extension.tasklist {
            self.process_tasklist(node, text, sourcepos, &mut spx);
        }

        if self.options.extension.autolink && !in_bracket_context {
            autolink::process_email_autolinks(
                self.arena,
                node,
                text,
                self.options.parse.relaxed_autolinks,
                sourcepos,
                &mut spx,
                &self.cancellation,
            );
        }
    }

    // Processes tasklist items in a text node.  This function
    // must not detach `node`, as we iterate through siblings in
    // `postprocess_text_nodes_with_context` and may end up relying on it
    // remaining in place.
    //
    // `text` is the mutably borrowed textual content of `node`.  If it is empty
    // after the call to `process_tasklist`, it will be properly cleaned up.
    fn process_tasklist(
        &mut self,
        node: Node<'a>,
        text: &mut Cow<'static, str>,
        sourcepos: &mut Sourcepos,
        spx: &mut Spx,
    ) {
        let (end, matched, symbol_range) = match scanners::tasklist(text) {
            Some(p) => p,
            None => return,
        };

        let mut chars = matched.chars();
        let Some(symbol) = chars.next() else {
            return;
        };

        // There must be at most one `char`'s worth of content in `matched`,
        // otherwise we ignore it.
        if chars.next().is_some() {
            return;
        }

        if !self.options.parse.relaxed_tasklist_matching && !matches!(symbol, ' ' | 'x' | 'X') {
            return;
        }

        if text.as_bytes()[end - 1] == b']'
            && node.next_sibling().is_some_and(|next| {
                !node_matches!(next, NodeValue::SoftBreak | NodeValue::LineBreak)
            })
        {
            return;
        }

        if !spx.literal_cursor().is_literal_at(0, end) {
            return;
        }

        let parent = node.parent().unwrap();

        if node_matches!(parent, NodeValue::TableCell) {
            if !self.options.parse.tasklist_in_table {
                return;
            }

            if node.previous_sibling().is_some() || node.next_sibling().is_some() {
                return;
            }

            // For now, require the task item is the only content of the table cell.
            // If we want to relax this later, we can.
            if end != text.len() {
                return;
            }

            let symbol_sourcepos = spx.peek_sourcepos(sourcepos.start.line, symbol_range);
            strings::remove_from_start(text.to_mut(), end);
            parent.prepend(
                self.arena.alloc(
                    Ast::new_with_sourcepos(
                        NodeValue::TaskItem(NodeTaskItem {
                            symbol: if symbol == ' ' { None } else { Some(symbol) },
                            symbol_sourcepos,
                        }),
                        *sourcepos,
                    )
                    .into(),
                ),
            );
        } else if node_matches!(parent, NodeValue::Paragraph) {
            if node.previous_sibling().is_some() || parent.previous_sibling().is_some() {
                return;
            }

            let grandparent = parent.parent().unwrap();
            if !node_matches!(grandparent, NodeValue::Item(..)) {
                return;
            }

            let great_grandparent = grandparent.parent().unwrap();
            if !node_matches!(great_grandparent, NodeValue::List(..)) {
                return;
            }

            // These are sound only because the exact text that we've matched and
            // the count thereof (i.e. "end") will precisely map to characters in
            // the source document.
            let symbol_sourcepos = spx.peek_sourcepos(sourcepos.start.line, symbol_range);
            strings::remove_from_start(text.to_mut(), end);

            let adjust = spx.consume(end) + 1;
            assert_eq!(sourcepos.start.column, parent.data().sourcepos.start.column);

            // See tests::fuzz::echaw9. The paragraph doesn't exist in the source,
            // so we remove it.
            if sourcepos.end.column < adjust && node.next_sibling().is_none() {
                parent.detach();
            } else {
                sourcepos.start.column = spx.next_column().unwrap_or(adjust);
                parent.data_mut().sourcepos.start.column = adjust;
            }

            grandparent.data_mut().value = NodeValue::TaskItem(NodeTaskItem {
                symbol: if symbol == ' ' { None } else { Some(symbol) },
                symbol_sourcepos,
            });

            if let NodeValue::List(list) = &mut great_grandparent.data_mut().value {
                list.is_task_list = true;
            }
        }
    }

    fn parse_reference_inline(&self, content: &str) -> Option<(usize, Option<ParsedLinkRefDef>)> {
        let mut scanner = inlines::Scanner::new();

        let lab: String = match scanner.link_label(content) {
            Some(lab) if !lab.is_empty() => lab.to_string(),
            _ => return None,
        };

        if scanner.peek_byte(content) != Some(b':') {
            return None;
        }

        scanner.pos += 1;
        scanner.spnl(content);
        let (url, matchlen) = match inlines::manual_scan_link_url(&content[scanner.pos..]) {
            Some((url, matchlen)) => (url.to_string(), matchlen),
            None => return None,
        };
        scanner.pos += matchlen;

        let beforetitle = scanner.pos;
        scanner.spnl(content);
        let title_search = if scanner.pos == beforetitle {
            None
        } else {
            scanners::link_title(&content[scanner.pos..])
        };
        let mut title = match title_search {
            Some(matchlen) => {
                let t = &content[scanner.pos..scanner.pos + matchlen];
                scanner.pos += matchlen;
                t
            }
            _ => {
                scanner.pos = beforetitle;
                ""
            }
        };

        scanner.skip_spaces(content);
        if !scanner.skip_line_end(content) {
            if !title.is_empty() {
                title = "";
                scanner.pos = beforetitle;
                scanner.skip_spaces(content);
                if !scanner.skip_line_end(content) {
                    return None;
                }
            } else {
                return None;
            }
        }

        let normalized_label = strings::normalize_label(&lab, Case::Fold);
        if normalized_label.is_empty() {
            return Some((scanner.pos, None));
        }
        Some((
            scanner.pos,
            Some(ParsedLinkRefDef {
                label: lab,
                normalized_label,
                reference: ResolvedReference {
                    url: strings::clean_url(&url).into(),
                    title: strings::clean_title(title).into(),
                },
            }),
        ))
    }
}

enum AddTextResult {
    LiteralText,
    HtmlBlock(u8),
    #[cfg(feature = "phoenix_heex")]
    HeexBlock(bool),
    #[cfg(feature = "grid_table")]
    GridTable,
    CommentBlock,
    Otherwise,
}

fn parse_list_marker(
    line: &str,
    mut pos: usize,
    interrupts_paragraph: bool,
) -> Option<(usize, NodeList)> {
    let bytes = line.as_bytes();
    if pos >= line.len() {
        return None;
    }
    let mut c = bytes[pos];
    let startpos = pos;

    if c == b'*' || c == b'-' || c == b'+' {
        pos += 1;
        if !bytes.get(pos).is_none_or(|&b| isspace(b)) {
            return None;
        }

        if interrupts_paragraph {
            // "However, an empty list item cannot interrupt a paragraph:"
            let mut i = pos;
            if i == bytes.len() {
                return None;
            }

            while strings::is_space_or_tab(bytes[i]) {
                i += 1;
                if i == bytes.len() {
                    return None;
                }
            }
            if strings::is_line_end_byte(bytes[i]) {
                return None;
            }
        }

        return Some((
            pos - startpos,
            NodeList {
                list_type: ListType::Bullet,
                marker_offset: 0,
                padding: 0,
                start: 1,
                delimiter: ListDelimType::Period,
                bullet_char: c,
                tight: false,
                is_task_list: false,
            },
        ));
    } else if isdigit(c) {
        let mut start: usize = 0;
        let mut digits = 0;

        loop {
            start = (10 * start) + (bytes[pos] - b'0') as usize;
            pos += 1;
            digits += 1;

            if pos == bytes.len() {
                return None;
            }

            if !(digits < 9 && isdigit(bytes[pos])) {
                break;
            }
        }

        if interrupts_paragraph && start != 1 {
            return None;
        }

        c = bytes[pos];
        if c != b'.' && c != b')' {
            return None;
        }

        pos += 1;

        if !bytes.get(pos).is_none_or(|&b| isspace(b)) {
            return None;
        }

        if interrupts_paragraph {
            let mut i = pos;
            if i == bytes.len() {
                return None;
            }

            while strings::is_space_or_tab(bytes[i]) {
                i += 1;
                if i == bytes.len() {
                    return None;
                }
            }
            if strings::is_line_end_byte(bytes[i]) {
                return None;
            }
        }

        return Some((
            pos - startpos,
            NodeList {
                list_type: ListType::Ordered,
                marker_offset: 0,
                padding: 0,
                start,
                delimiter: if c == b'.' {
                    ListDelimType::Period
                } else {
                    ListDelimType::Paren
                },
                bullet_char: 0,
                tight: false,
                is_task_list: false,
            },
        ));
    }

    None
}

fn lists_match(list_data: &NodeList, item_data: &NodeList) -> bool {
    list_data.list_type == item_data.list_type
        && list_data.delimiter == item_data.delimiter
        && list_data.bullet_char == item_data.bullet_char
}

fn reopen_ast_nodes(mut ast: Node<'_>) {
    loop {
        ast.data_mut().open = true;
        ast = match ast.parent() {
            Some(p) => p,
            None => return,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutolinkType {
    Uri,
    Email,
}

pub(crate) struct LiteralCursor<'s> {
    items: &'s [(Sourcepos, usize)],
    pos: usize,
}

impl LiteralCursor<'_> {
    pub(crate) fn is_literal_at(&mut self, start: usize, len: usize) -> bool {
        while let [(_, x), rest @ ..] = self.items
            && self.pos + x <= start
        {
            self.pos += x;
            self.items = rest;
        }

        let end = start + len;
        let mut pos = self.pos;
        for &(sp, x) in self.items {
            if pos >= end {
                return true;
            }
            if sp.start.line != sp.end.line || sp.end.column - sp.start.column + 1 != x {
                return false;
            }
            pos += x;
        }
        assert!(pos >= end);
        true
    }
}

#[derive(Clone)]
pub(crate) struct Spx {
    items: SmallVec<[(Sourcepos, usize); 4]>,
    front: usize,
}

impl Spx {
    // Sourcepos end column `e` of a node determined by advancing through `spx`
    // until `i` bytes of input are seen.
    //
    // For each element `(sp, x)` in `spx`:
    // - if remaining `i` is greater than the byte count `x`,
    //     set `i -= x` and continue.
    // - if remaining `i` is equal to the byte count `x`,
    //     set `e = sp.end.column` and finish.
    // - if remaining `i` is less than the byte count `x`,
    //     assert `sp.end.column - sp.start.column + 1 == x || i == 0` (1),
    //     set `e = sp.start.column + i - 1` and finish.
    //
    // (1) If `x` doesn't equal the range covered between the start and end column,
    //     there's no way to determine sourcepos within the range. This is a bug if
    //     it happens; it suggests we've matched an email autolink with some smart
    //     punctuation in it, or worse.
    //
    //     The one exception is if `i == 0`. Given nothing to consume, we can
    //     happily restore what we read, returning `sp.start.column - 1` for the
    //     end column of the original node.
    pub(crate) fn consume(&mut self, mut rem: usize) -> usize {
        loop {
            let Some(&(sp, x)) = self.items.get(self.front) else {
                unreachable!();
            };
            match rem.cmp(&x) {
                Ordering::Greater => {
                    self.front += 1;
                    rem -= x;
                }
                Ordering::Equal => {
                    self.front += 1;
                    return sp.end.column;
                }
                Ordering::Less => {
                    assert!((sp.end.column - sp.start.column + 1 == x) || rem == 0);
                    self.items[self.front] = (
                        (
                            sp.start.line,
                            sp.start.column + rem,
                            sp.end.line,
                            sp.end.column,
                        )
                            .into(),
                        x - rem,
                    );
                    return sp.start.column + rem - 1;
                }
            }
        }
    }

    pub(crate) fn literal_cursor(&self) -> LiteralCursor<'_> {
        LiteralCursor {
            items: &self.items[self.front..],
            pos: 0,
        }
    }

    pub(crate) fn next_column(&self) -> Option<usize> {
        self.items.get(self.front).map(|(sp, _)| sp.start.column)
    }

    fn peek_sourcepos(&self, line: usize, range: std::ops::Range<usize>) -> Sourcepos {
        let mut spx = self.clone();
        spx.consume(range.start);
        let start = spx.next_column().unwrap();
        let end = spx.consume(range.len());
        (line, start, line, end).into()
    }
}
