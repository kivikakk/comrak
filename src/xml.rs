use std::cmp;
use std::fmt::{self, Write};

use crate::html::TableCellIndexer;
use crate::node_matches;
use crate::nodes::{CalloutFold, ListType, NodeCode, NodeMath, NodeTableRow, NodeValue};
use crate::nodes::{Node, NodeHtmlBlock};
use crate::parser::options::{Options, Plugins};

const MAX_INDENT: u32 = 40;

/// Formats an AST as HTML, modified by the given options.
pub fn format_document(root: Node<'_>, options: &Options, output: &mut dyn Write) -> fmt::Result {
    // Validate the AST as part of the debug build. See https://github.com/kivikakk/comrak/issues/371.
    #[cfg(debug_assertions)]
    root.validate().unwrap_or_else(|e| {
        panic!("The document to format is ill-formed: {:?}", e);
    });

    format_document_with_plugins(root, options, output, &Plugins::default())
}

/// Formats an AST as HTML, modified by the given options. Accepts custom plugins.
pub fn format_document_with_plugins(
    root: Node<'_>,
    options: &Options,
    output: &mut dyn Write,
    plugins: &Plugins,
) -> fmt::Result {
    output.write_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")?;
    output.write_str("<!DOCTYPE document SYSTEM \"CommonMark.dtd\">\n")?;

    XmlFormatter::new(options, output, plugins).format(root, false)
}

struct XmlFormatter<'o, 'c> {
    output: &'o mut dyn Write,
    options: &'o Options<'c>,
    _plugins: &'o Plugins<'o>,
    indent: u32,
    table_cell_indexer: TableCellIndexer,
}

impl<'o, 'c> XmlFormatter<'o, 'c> {
    fn new(options: &'o Options<'c>, output: &'o mut dyn Write, plugins: &'o Plugins) -> Self {
        XmlFormatter {
            options,
            output,
            _plugins: plugins,
            indent: 0,
            table_cell_indexer: TableCellIndexer::default(),
        }
    }

    fn escape(&mut self, buffer: &str) -> fmt::Result {
        crate::html::escape(self.output, buffer)
    }

    fn escape_attr(&mut self, buffer: &str) -> fmt::Result {
        let mut last = 0;
        for (i, byte) in buffer.as_bytes().iter().enumerate() {
            if *byte == b'\t' {
                crate::html::escape(self.output, &buffer[last..i])?;
                self.output.write_str("&#9;")?;
                last = i + 1;
            }
        }
        crate::html::escape(self.output, &buffer[last..])?;
        Ok(())
    }

    fn format(&mut self, node: Node<'_>, plain: bool) -> fmt::Result {
        // Traverse the AST iteratively using a work stack, with pre- and
        // post-child-traversal phases. During pre-order traversal render the
        // opening tags, then push the node back onto the stack for the
        // post-order traversal phase, then push the children in reverse order
        // onto the stack and begin rendering first child.

        enum Phase {
            Pre,
            Post,
        }
        let mut stack = vec![(node, plain, Phase::Pre)];

        while let Some((node, plain, phase)) = stack.pop() {
            match phase {
                Phase::Pre => {
                    let new_plain = if plain {
                        match node.data().value {
                            NodeValue::Text(ref literal) => {
                                self.escape(literal)?;
                            }
                            NodeValue::Code(NodeCode { ref literal, .. })
                            | NodeValue::HtmlInline(ref literal)
                            | NodeValue::Raw(ref literal) => {
                                self.escape(literal)?;
                            }
                            NodeValue::LineBreak | NodeValue::SoftBreak => {
                                self.output.write_str(" ")?;
                            }
                            NodeValue::Math(NodeMath { ref literal, .. }) => {
                                self.escape(literal)?;
                            }
                            _ => (),
                        }
                        plain
                    } else {
                        stack.push((node, false, Phase::Post));
                        self.format_node(node, true)?;
                        false
                    };

                    for ch in node.reverse_children() {
                        stack.push((ch, new_plain, Phase::Pre));
                    }
                }
                Phase::Post => {
                    debug_assert!(!plain);
                    self.format_node(node, false)?;
                }
            }
        }

        Ok(())
    }

    fn indent(&mut self) -> fmt::Result {
        for _ in 0..(cmp::min(self.indent, MAX_INDENT)) {
            self.output.write_str(" ")?;
        }
        Ok(())
    }

    fn format_node(&mut self, node: Node<'_>, entering: bool) -> fmt::Result {
        if !self.options.render.escaped_char_spans && node_matches!(node, NodeValue::Escaped) {
            return Ok(());
        }

        if entering {
            self.indent()?;

            let ast = node.data();

            write!(self.output, "<{}", ast.value.xml_node_name())?;

            if self.options.render.sourcepos && ast.sourcepos.start.line != 0 {
                write!(self.output, " sourcepos=\"{}\"", ast.sourcepos)?;
            }

            let mut was_literal = false;

            match ast.value {
                NodeValue::Document => self
                    .output
                    .write_str(" xmlns=\"http://commonmark.org/xml/1.0\"")?,
                NodeValue::Text(ref literal) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::Code(NodeCode { ref literal, .. })
                | NodeValue::HtmlBlock(NodeHtmlBlock { ref literal, .. })
                | NodeValue::HtmlInline(ref literal)
                | NodeValue::FrontMatter(ref literal)
                | NodeValue::Raw(ref literal) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                #[cfg(feature = "phoenix_heex")]
                NodeValue::HeexBlock(ref nhb) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&nhb.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                #[cfg(feature = "phoenix_heex")]
                NodeValue::HeexInline(ref literal) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::List(ref nl) => {
                    match nl.list_type {
                        ListType::Bullet => {
                            self.output.write_str(" type=\"bullet\"")?;
                        }
                        ListType::Ordered => {
                            write!(
                                self.output,
                                " type=\"ordered\" start=\"{}\" delim=\"{}\"",
                                nl.start,
                                nl.delimiter.xml_name()
                            )?;
                        }
                    }
                    if nl.is_task_list {
                        self.output.write_str(" tasklist=\"true\"")?;
                    }
                    write!(self.output, " tight=\"{}\"", nl.tight)?;
                }
                NodeValue::BlockQuote => {}
                NodeValue::MultilineBlockQuote(..) => {}
                NodeValue::Item(..) => {}
                NodeValue::DescriptionList => {}
                NodeValue::DescriptionItem(ref ndi) => {
                    write!(self.output, " tight=\"{}\"", ndi.tight)?;
                }
                NodeValue::DescriptionTerm => {}
                NodeValue::DescriptionDetails => {}
                NodeValue::Heading(ref nh) => {
                    write!(self.output, " level=\"{}\"", nh.level)?;
                }
                NodeValue::CodeBlock(ref ncb) => {
                    if !ncb.info.is_empty() {
                        self.output.write_str(" info=\"")?;
                        self.escape_attr(&ncb.info)?;
                        self.output.write_str("\"")?;

                        if ncb.is_math(self.options) {
                            self.output.write_str(" math_style=\"display\"")?;
                        }
                    }
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&ncb.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::ThematicBreak(..) => {}
                NodeValue::Paragraph => {}
                NodeValue::LineBreak => {}
                NodeValue::SoftBreak => {}
                NodeValue::Strong(..) => {}
                NodeValue::Emph(..) => {}
                NodeValue::Strikethrough(..) => {}
                NodeValue::Highlight => {}
                NodeValue::Insert => {}
                NodeValue::Superscript => {}
                NodeValue::Link(ref nl) | NodeValue::Image(ref nl) => {
                    self.output.write_str(" destination=\"")?;
                    self.escape(&nl.url)?;
                    self.output.write_str("\" title=\"")?;
                    self.escape(&nl.title)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::LinkReferenceDefinition(ref nlrd) => {
                    self.output.write_str(" label=\"")?;
                    self.escape(&nlrd.label)?;
                    self.output.write_str("\" destination=\"")?;
                    self.escape(&nlrd.url)?;
                    self.output.write_str("\" title=\"")?;
                    self.escape(&nlrd.title)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::Table(..) => {
                    // noop
                }
                NodeValue::TableRow(..) => {
                    // noop
                }
                #[cfg(feature = "grid_table")]
                NodeValue::GridTable(ref ngt) => {
                    self.output.write_str(" alignments=\"")?;
                    for (i, column) in ngt.columns.iter().enumerate() {
                        if i > 0 {
                            self.output.write_str(" ")?;
                        }
                        self.output
                            .write_str(column.alignment.xml_name().unwrap_or("none"))?;
                    }
                    self.output.write_str("\" widths=\"")?;
                    for (i, column) in ngt.columns.iter().enumerate() {
                        if i > 0 {
                            self.output.write_str(" ")?;
                        }
                        write!(self.output, "{}", column.width)?;
                    }
                    self.output.write_str("\"")?;
                }
                #[cfg(feature = "grid_table")]
                NodeValue::GridTableRow(section) => {
                    write!(self.output, " section=\"{}\"", section.xml_name())?;
                }
                #[cfg(feature = "grid_table")]
                NodeValue::GridTableCell(ref ngtc) => {
                    write!(
                        self.output,
                        " column=\"{}\" colspan=\"{}\" rowspan=\"{}\"",
                        ngtc.column, ngtc.colspan, ngtc.rowspan
                    )?;
                }
                NodeValue::TableCell => {
                    let mut ancestors = node.ancestors().skip(1);

                    let header_row = &ancestors.next().unwrap().data().value;
                    let table = &ancestors.next().unwrap().data().value;

                    if let (
                        NodeValue::TableRow(NodeTableRow { header: true }),
                        NodeValue::Table(nt),
                    ) = (header_row, table)
                    {
                        let ix = self.table_cell_indexer.index(node);
                        if let Some(xml_align) = nt.alignments[ix].xml_name() {
                            write!(self.output, " align=\"{}\"", xml_align)?;
                        }
                    }
                }
                NodeValue::FootnoteDefinition(ref fd) => {
                    self.output.write_str(" label=\"")?;
                    self.escape(&fd.name)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::FootnoteReference(ref nfr) => {
                    self.output.write_str(" label=\"")?;
                    self.escape(&nfr.name)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::TaskItem(ref nti) => {
                    if nti.symbol.is_some() {
                        self.output.write_str(" completed=\"true\"")?;
                    } else {
                        self.output.write_str(" completed=\"false\"")?;
                    }
                }
                #[cfg(feature = "shortcodes")]
                NodeValue::ShortCode(ref nsc) => {
                    self.output.write_str(" id=\"")?;
                    self.escape(&nsc.code)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::Escaped => {
                    // noop
                }
                NodeValue::Math(ref math, ..) => {
                    if math.display_math {
                        self.output.write_str(" math_style=\"display\"")?;
                    } else {
                        self.output.write_str(" math_style=\"inline\"")?;
                    }
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&math.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::MathBlock(ref math) => {
                    self.output.write_str(" math_style=\"display\"")?;
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&math.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::WikiLink(ref nl) => {
                    self.output.write_str(" destination=\"")?;
                    self.escape(&nl.url)?;
                    self.output.write_str("\"")?;
                    self.output.write_str(" embed=\"")?;
                    if nl.embed {
                        self.output.write_str("true")?;
                    } else {
                        self.output.write_str("false")?;
                    }
                    self.output.write_str("\"")?;
                }
                NodeValue::Underline => {}
                NodeValue::Subscript => {}
                NodeValue::SpoileredText => {}
                NodeValue::EscapedTag(data) => {
                    self.output.write_str(" tag=\"")?;
                    self.escape(data)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::MultilineComment(ref nmc) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&nmc.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::CommentInline(ref nci) => {
                    self.output.write_str(" xml:space=\"preserve\">")?;
                    self.escape(&nci.literal)?;
                    write!(self.output, "</{}", ast.value.xml_node_name())?;
                    was_literal = true;
                }
                NodeValue::BlockId(ref nb) => {
                    self.output.write_str(" name=\"")?;
                    self.escape(&nb.name)?;
                    self.output.write_str("\"")?;
                }
                NodeValue::Alert(ref alert) => {
                    self.output.write_str(" type=\"")?;
                    self.output
                        .write_str(&alert.alert_type.default_title().to_lowercase())?;
                    self.output.write_str("\"")?;
                    if let Some(title) = &alert.title {
                        self.output.write_str(" title=\"")?;
                        self.escape(title)?;
                        self.output.write_str("\"")?;
                    }

                    if alert.multiline {
                        self.output.write_str(" multiline=\"true\"")?;
                    }
                }
                NodeValue::Subtext => {}
                NodeValue::Callout(ref nc) => {
                    self.output.write_str(" type=\"")?;
                    self.escape_attr(&nc.callout_type)?;
                    self.output.write_str("\"")?;
                    if let Some(meta) = &nc.metadata {
                        self.output.write_str(" metadata=\"")?;
                        self.escape_attr(meta)?;
                        self.output.write_str("\"")?;
                    }
                    let fold = match nc.fold {
                        CalloutFold::None => "none",
                        CalloutFold::Expanded => "expanded",
                        CalloutFold::Collapsed => "collapsed",
                    };
                    write!(self.output, " fold=\"{}\"", fold)?;
                }
                NodeValue::CalloutTitle => {}
                NodeValue::BlockDirective(ref nbd) => {
                    self.output.write_str(" info=\"")?;
                    self.escape(&nbd.info)?;
                    self.output.write_str("\"")?;
                }
            }

            if node.first_child().is_some() {
                self.indent += 2;
            } else if !was_literal {
                self.output.write_str(" /")?;
            }
            self.output.write_str(">\n")?;
        } else if node.first_child().is_some() {
            self.indent -= 2;
            self.indent()?;
            writeln!(self.output, "</{}>", node.data().value.xml_node_name())?;
        }
        Ok(())
    }
}
