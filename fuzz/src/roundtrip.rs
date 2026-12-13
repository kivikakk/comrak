use comrak::html::escape_href;
use comrak::nodes::{Ast, NodeValue};
use comrak::options::{AlertStyleType, ListStyleType};
use comrak::{format_commonmark, format_html, parse_document, Arena, Node, Options};

pub fn options() -> Options<'static> {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.superscript = true;
    options.extension.subscript = true;
    options.extension.underline = true;
    options.extension.highlight = true;
    options.extension.insert = true;
    options.extension.spoiler = true;
    options.extension.description_lists = true;
    options.extension.multiline_block_quotes = true;
    options.extension.alerts = true;
    options.extension.greentext = true;
    options.extension.subtext = true;
    options.extension.math_dollars = true;
    options.extension.math_code = true;
    options.extension.wikilinks_title_after_pipe = true;
    options.extension.ofm_callouts = true;
    options.extension.ofm_comments = true;
    options.extension.ofm_block_ids = true;
    options.extension.math_dollars_block = true;
    options.extension.math_latex = true;
    options.extension.shortcodes = true;
    options.extension.cjk_friendly_emphasis = true;
    options.extension.inline_footnotes = true;
    options.extension.phoenix_heex = true;
    options.extension.block_directive = true;
    options.extension.wikilinks_ignore_embeds = true;
    options.extension.header_attributes = true;
    options.extension.fenced_code_attributes = true;
    options.extension.inline_code_attributes = true;
    options.extension.link_attributes = true;
    options.render.attributes = true;
    options.extension.grid_table = true;
    options.extension.front_matter_delimiter = Some("---".to_string());
    options.extension.header_id_prefix = Some("h-".to_string());
    options.parse.relaxed_tasklist_matching = true;
    options.parse.tasklist_in_table = true;
    options.render.tasklist_classes = true;
    options.render.figure_with_caption = true;
    options.render.full_info_string = true;
    options.parse.relaxed_autolinks = true;
    options.render.gfm_quirks = true;
    options.render.github_pre_lang = true;
    options.render.ignore_empty_links = true;
    options.parse.escaped_char_spans = true;
    options.parse.smart = true;
    options.parse.default_info_string = Some("rust".to_string());
    options.extension.header_id_prefix_in_href = true;
    options
}

type Variant = fn(&mut Options<'static>);

const VARIANTS: [Variant; 12] = [
    |options| options.render.hardbreaks = true,
    |options| options.render.escape = true,
    |options| options.parse.ignore_setext = true,
    |options| options.parse.leave_footnote_definitions = true,
    |options| options.render.list_style = ListStyleType::Star,
    |options| options.render.list_style = ListStyleType::Plus,
    |options| options.render.ol_width = 5,
    |options| {
        options.render.prefer_fenced = true;
        options.parse.default_info_string = None;
    },
    |options| options.render.alert_style = AlertStyleType::Semantic,
    |options| {
        options.extension.wikilinks_title_after_pipe = false;
        options.extension.wikilinks_title_before_pipe = true;
    },
    |options| options.render.experimental_minimize_commonmark = true,
    |options| options.render.width = 20,
];

pub fn variant(selector: u16) -> Options<'static> {
    let mut options = options();
    for (bit, apply) in VARIANTS.iter().enumerate() {
        if selector & (1 << bit) != 0 {
            apply(&mut options);
        }
    }
    options
}

pub struct Reading<'a> {
    pub commonmark: String,
    pub written: Node<'a>,
    pub read: Node<'a>,
    hardbreaks: bool,
    minimized: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Escalation {
    Kind(&'static str),
    Raw(String),
    Url(String),
    Attribute(String),
}

pub fn read_back<'a>(arena: &'a Arena<'a>, written: Node<'a>, options: &Options) -> Reading<'a> {
    let mut commonmark = String::new();
    format_commonmark(written, options, &mut commonmark).unwrap();
    let read = parse_document(arena, &commonmark, options);

    detach_separators(written);
    detach_separators(read);

    Reading {
        commonmark,
        written,
        read,
        hardbreaks: options.render.hardbreaks,
        minimized: options.render.experimental_minimize_commonmark,
    }
}

pub fn poison(root: Node<'_>, poisons: &[(u8, &str)]) {
    let count: usize = root
        .descendants()
        .map(|node| strings(&mut node.data_mut()).len())
        .sum();
    if count == 0 {
        return;
    }

    for &(index, poison) in poisons {
        let mut index = index as usize % count;
        for node in root.descendants() {
            let mut ast = node.data_mut();
            let mut strings = strings(&mut ast);
            if index < strings.len() {
                *strings[index] = poison.to_string();
                break;
            }
            index -= strings.len();
        }
    }
}

impl Reading<'_> {
    pub fn html(&self, options: &Options) -> [String; 2] {
        [self.written, self.read].map(|root| {
            let mut html = String::new();
            format_html(root, options, &mut html).unwrap();
            html
        })
    }

    pub fn strict_html(&self, options: &Options) -> Option<[String; 2]> {
        let unwritable = options.render.width > 0
            || opens_with_block_tag(self.written, options)
            || (options.extension.underline && adjoins_emphasis(self.written))
            || self.written.descendants().any(|node| {
                opens_with_tab(node)
                    || precedes_empty_item_tightly(node)
                    || names_footnote_with_span_opener(node)
                    || adjoins_literal_caret(node)
                    || delimits_only_breaks(node)
                    || breaks_escaped_tag(node)
                    || marks_block_without_space(node)
                    || adjoins_span_of_one_character(node)
                    || opens_with_link_holding_label_end(node)
                    || ends_item_with_empty_details(node)
                    || holds_indented_fence(node)
                    || holds_lone_block_loosely(node)
                    || (options.extension.inline_footnotes && adjoins_bracket(node))
                    || quotes_heex_expression(node)
                    || holds_autolink_opening_heex(node)
                    || nests_link_unlike_its_address(node)
                    || nests_link_in_escaped_tag(node)
                    || ends_directive_with_raw_block(node)
                    || holds_only_footnote_reference(node)
                    || follows_span_as_attributes(node)
                    || (options.extension.header_id_prefix.is_some()
                        && heads_with_emoji_after_reference(node))
                    || (options.parse.leave_footnote_definitions
                        && defines_footnote_out_of_place(node))
            });
        if unwritable {
            return None;
        }
        if self.minimized && self.read.descendants().any(nests_link_in_escaped_tag) {
            return None;
        }
        if nests_emphasis(self.written) {
            flatten_emphasis(self.written);
            flatten_emphasis(self.read);
        }
        join_math_lines(self.written);
        end_math_blocks(self.written);
        trim_note_breaks(self.written);
        trim_note_breaks(self.read);
        trim_raw_indents(self.written);
        trim_raw_indents(self.read);
        Some(self.html(options))
    }

    pub fn escalation(&self) -> Option<Escalation> {
        let written_kinds: Vec<&str> = kinds(self.written).collect();
        let written_raw: String = raw(self.written).collect();
        let written_urls: Vec<String> = urls(self.written).collect();

        let kind = kinds(self.read)
            .filter(|kind| !written_kinds.contains(kind) && !UNREMARKABLE.contains(kind))
            .filter(|&kind| !(self.hardbreaks && kind == "linebreak"))
            .find(|&kind| !(self.minimized && kind == "escaped_tag"))
            .map(Escalation::Kind);
        let raw = raw(self.read)
            .find(|raw| !written_raw.contains(raw.as_str()) && !written_raw.contains(unclosed(raw)))
            .map(Escalation::Raw);
        let url = urls(self.read)
            .find(|url| !written_urls.contains(url))
            .map(Escalation::Url);
        let written_attributes: Vec<String> = attributes(self.written).collect();
        let attribute = attributes(self.read)
            .find(|attribute| !written_attributes.contains(attribute))
            .map(Escalation::Attribute);

        kind.or(raw).or(url).or(attribute)
    }
}

const LIST_SEPARATOR: &str = "<!-- end list -->";

const CODE_SEPARATOR: &str = "<!-- end code -->";

const UNREMARKABLE: [&str; 4] = ["paragraph", "text", "softbreak", "escaped"];

fn detach_separators(root: Node<'_>) {
    let separators: Vec<_> = root
        .descendants()
        .filter(|node| match node.data().value {
            NodeValue::HtmlBlock(ref block) => {
                [LIST_SEPARATOR, CODE_SEPARATOR].contains(&block.literal.trim())
            }
            NodeValue::HtmlInline(ref literal) => literal == CODE_SEPARATOR,
            _ => false,
        })
        .collect();

    for separator in separators {
        separator.detach();
    }
}

fn is_emphasis(node: Node<'_>) -> bool {
    matches!(
        node.data().value,
        NodeValue::Emph(..)
            | NodeValue::Strong(..)
            | NodeValue::Strikethrough(..)
            | NodeValue::Underline
            | NodeValue::Subscript
            | NodeValue::Superscript
            | NodeValue::Highlight
            | NodeValue::Insert
            | NodeValue::SpoileredText
            | NodeValue::EscapedTag(..)
    )
}

fn nests_emphasis(root: Node<'_>) -> bool {
    root.descendants()
        .any(|node| is_emphasis(node) && node.parent().is_some_and(is_emphasis))
}

fn flatten_emphasis(root: Node<'_>) {
    let nodes: Vec<_> = root.descendants().collect();
    for node in nodes {
        if is_emphasis(node) {
            let children: Vec<_> = node.children().collect();
            for child in children {
                node.insert_before(child);
            }
            node.detach();
        } else if let NodeValue::Text(ref mut text) = node.data_mut().value {
            text.to_mut()
                .retain(|c| !matches!(c, '*' | '_' | '~' | '^' | '=' | '+' | '|'));
        }
    }
}

fn join_math_lines(root: Node<'_>) {
    for node in root.descendants() {
        if let NodeValue::Math(ref mut math) = node.data_mut().value {
            math.literal = math.literal.replace("\r\n", " ").replace(['\r', '\n'], " ");
        }
    }
}

fn end_math_blocks(root: Node<'_>) {
    for node in root.descendants() {
        if let NodeValue::MathBlock(ref mut math) = node.data_mut().value {
            if !math.literal.is_empty() && !math.literal.ends_with('\n') {
                math.literal.push('\n');
            }
        }
    }
}

fn trim_note_breaks(root: Node<'_>) {
    let is_break = |node: Node<'_>| {
        matches!(
            node.data().value,
            NodeValue::SoftBreak | NodeValue::LineBreak
        )
    };
    let paragraphs: Vec<_> = root
        .descendants()
        .filter(|node| matches!(node.data().value, NodeValue::FootnoteDefinition(..)))
        .flat_map(|definition| definition.children())
        .filter(|node| matches!(node.data().value, NodeValue::Paragraph))
        .collect();

    for paragraph in paragraphs {
        while let Some(edge) = paragraph.first_child().filter(|&first| is_break(first)) {
            edge.detach();
        }
        while let Some(edge) = paragraph.last_child().filter(|&last| is_break(last)) {
            edge.detach();
        }
    }
}

fn trim_raw_indents(root: Node<'_>) {
    for node in root.descendants() {
        match node.data_mut().value {
            NodeValue::HeexBlock(ref mut block) => {
                block.literal = block.literal.trim().to_string();
            }
            NodeValue::HeexInline(ref mut literal) | NodeValue::HtmlInline(ref mut literal) => {
                *literal = literal
                    .split_inclusive(['\r', '\n'])
                    .map(|line| line.trim_start_matches([' ', '\t']))
                    .collect();
            }
            _ => {}
        }
    }
}

fn follows_span_as_attributes(node: Node<'_>) -> bool {
    let expression = match node.data().value {
        NodeValue::HeexInline(ref literal) => literal.starts_with('{'),
        _ => false,
    };
    expression
        && node.previous_sibling().is_some_and(|previous| {
            matches!(
                previous.data().value,
                NodeValue::Link(..) | NodeValue::Image(..) | NodeValue::Code(..)
            )
        })
}

fn holds_only_footnote_reference(node: Node<'_>) -> bool {
    let sole = node
        .first_child()
        .filter(|child| child.next_sibling().is_none());
    matches!(node.data().value, NodeValue::Link(..))
        && sole.is_some_and(|sole| matches!(sole.data().value, NodeValue::FootnoteReference(..)))
}

fn nests_link_unlike_its_address(node: Node<'_>) -> bool {
    let unlike = match node.data().value {
        NodeValue::Link(ref link) => {
            let text = node.collect_text();
            (link.url != text && link.url.strip_prefix("mailto:") != Some(text.as_str()))
                || !opens_with_scheme(&link.url)
        }
        _ => false,
    };
    unlike
        && node
            .ancestors()
            .skip(1)
            .any(|ancestor| matches!(ancestor.data().value, NodeValue::Link(..)))
}

fn opens_with_scheme(url: &str) -> bool {
    let scheme = url
        .bytes()
        .take_while(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
        .count();
    (2..=32).contains(&scheme)
        && url.as_bytes()[0].is_ascii_alphabetic()
        && url.as_bytes().get(scheme) == Some(&b':')
}

fn defines_footnote_out_of_place(node: Node<'_>) -> bool {
    let raw = |block: Node<'_>| {
        matches!(
            block.data().value,
            NodeValue::HtmlBlock(..) | NodeValue::HeexBlock(..)
        )
    };
    let titles = node
        .parent()
        .is_some_and(|parent| matches!(parent.data().value, NodeValue::CalloutTitle));
    matches!(node.data().value, NodeValue::FootnoteDefinition(..))
        && (titles
            || node.preceding_siblings().skip(1).any(|previous| {
                raw(previous)
                    || (matches!(previous.data().value, NodeValue::FootnoteDefinition(..))
                        && previous.last_child().is_some_and(raw))
            }))
}

fn nests_link_in_escaped_tag(node: Node<'_>) -> bool {
    let tagged = matches!(node.data().value, NodeValue::Link(..))
        && node
            .parent()
            .is_some_and(|parent| matches!(parent.data().value, NodeValue::EscapedTag(..)));
    tagged
        && node
            .ancestors()
            .skip(1)
            .any(|ancestor| matches!(ancestor.data().value, NodeValue::Link(..)))
}

fn holds_autolink_opening_heex(node: Node<'_>) -> bool {
    let opens_heex = match node.data().value {
        NodeValue::Link(ref link) => link
            .url
            .trim_start_matches("mailto:")
            .starts_with(|c: char| c.is_ascii_uppercase() || c == '%' || c == '.'),
        _ => false,
    };
    opens_heex
        && node
            .ancestors()
            .skip(1)
            .any(|ancestor| matches!(ancestor.data().value, NodeValue::Link(..)))
}

fn quotes_heex_expression(node: Node<'_>) -> bool {
    let unquotable = match node.data().value {
        NodeValue::HeexBlock(ref block) => {
            let literal = block.literal.trim_start();
            literal.starts_with('{') || literal.starts_with("<%")
        }
        _ => false,
    };
    unquotable
        && node
            .ancestors()
            .any(|ancestor| match ancestor.data().value {
                NodeValue::MultilineBlockQuote(..) => true,
                NodeValue::Alert(ref alert) => alert.multiline,
                _ => false,
            })
}

fn heads_with_emoji_after_reference(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::ShortCode(..))
        && node.previous_sibling().is_some_and(|previous| {
            matches!(previous.data().value, NodeValue::FootnoteReference(..))
        })
        && node
            .ancestors()
            .any(|ancestor| matches!(ancestor.data().value, NodeValue::Heading(..)))
}

fn ends_directive_with_raw_block(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::BlockDirective(..))
        && node.last_child().is_some_and(|last| {
            matches!(
                last.data().value,
                NodeValue::HtmlBlock(..) | NodeValue::HeexBlock(..)
            )
        })
}

fn writes_bracket(node: Node<'_>) -> bool {
    matches!(
        node.data().value,
        NodeValue::Link(..) | NodeValue::WikiLink(..) | NodeValue::FootnoteReference(..)
    )
}

fn opens_bracket(node: Node<'_>) -> bool {
    let mut lead = Some(node);
    while let Some(inner) = lead {
        if !matches!(inner.data().value, NodeValue::Superscript) {
            return writes_bracket(inner);
        }
        lead = inner.first_child();
    }
    false
}

fn adjoins_bracket(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::Superscript)
        && (opens_bracket(node) || node.next_sibling().is_some_and(opens_bracket))
}

fn opens_with_block_tag(root: Node<'_>, options: &Options) -> bool {
    root.descendants().any(|node| {
        let opens_line = match node.data().value {
            NodeValue::Paragraph => true,
            NodeValue::Heading(ref heading) => heading.setext,
            _ => false,
        };
        opens_line
            && node
                .children()
                .find(|child| {
                    !matches!(
                        child.data().value,
                        NodeValue::SoftBreak | NodeValue::LineBreak
                    )
                })
                .is_some_and(|first| {
                    let bared = matches!(first.data().value, NodeValue::Superscript)
                        && first.next_sibling().is_some_and(is_emphasis);
                    let first = first.first_child().filter(|_| bared).unwrap_or(first);
                    opens_raw_block(first, options)
                })
    })
}

fn opens_with_tab(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::HtmlBlock(ref block) => indented_with_tab(&block.literal),
        NodeValue::HeexBlock(ref block) => indented_with_tab(&block.literal),
        _ => false,
    }
}

fn indented_with_tab(literal: &str) -> bool {
    literal
        .chars()
        .take_while(|c| c.is_whitespace())
        .any(|c| c == '\t')
}

fn names_footnote_with_span_opener(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::FootnoteReference(ref reference) => {
            reference.name.contains(['<', '`', '$', '%', '{', '}'])
        }
        _ => false,
    }
}

fn delimits_only_breaks(node: Node<'_>) -> bool {
    is_emphasis(node)
        && node.first_child().is_some()
        && node.descendants().skip(1).all(|inner| {
            is_emphasis(inner)
                || matches!(
                    inner.data().value,
                    NodeValue::SoftBreak | NodeValue::LineBreak
                )
        })
}

fn breaks_escaped_tag(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::EscapedTag(..))
        && node.descendants().any(|inner| {
            matches!(
                inner.data().value,
                NodeValue::SoftBreak | NodeValue::LineBreak
            )
        })
}

fn marks_block_without_space(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::BlockId(..))
        && !node
            .previous_sibling()
            .is_some_and(|previous| match previous.data().value {
                NodeValue::Text(ref text) => {
                    text.ends_with(char::is_whitespace) && !text.trim().is_empty()
                }
                _ => false,
            })
}

fn ends_item_with_empty_details(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::DescriptionDetails)
        && node.first_child().is_none()
        && node
            .ancestors()
            .any(|ancestor| matches!(ancestor.data().value, NodeValue::Item(..)))
}

fn holds_indented_fence(node: Node<'_>) -> bool {
    match node.data().value {
        NodeValue::MathBlock(ref math) => math
            .literal
            .lines()
            .any(|line| line.starts_with([' ', '\t']) && line.trim() == "$$"),
        _ => false,
    }
}

fn holds_lone_block_loosely(node: Node<'_>) -> bool {
    let loose = match node.data().value {
        NodeValue::List(ref list) => !list.tight,
        _ => false,
    };
    let blocks = node
        .children()
        .flat_map(|item| item.children())
        .filter(|block| !matches!(block.data().value, NodeValue::MultilineComment(..)))
        .count();
    loose
        && node
            .first_child()
            .is_some_and(|item| item.next_sibling().is_none())
        && blocks <= 1
}

fn opens_with_link_holding_label_end(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::Link(..))
        && node.previous_sibling().is_none()
        && node.descendants().any(|inner| match inner.data().value {
            NodeValue::Code(ref code) => code.literal.contains("]:"),
            NodeValue::Math(ref math) => math.literal.contains("]:"),
            NodeValue::HtmlInline(ref literal) => literal.contains("]:"),
            NodeValue::HeexInline(ref literal) => literal.contains("]:"),
            _ => false,
        })
}

fn adjoins_span_of_one_character(node: Node<'_>) -> bool {
    let one_character = node
        .first_child()
        .filter(|child| child.next_sibling().is_none())
        .is_some_and(|child| match child.data().value {
            NodeValue::Text(ref text) => text.chars().count() == 1,
            _ => false,
        });
    is_emphasis(node) && one_character && node.next_sibling().is_some_and(is_emphasis)
}

fn adjoins_emphasis(root: Node<'_>) -> bool {
    let starred = |node: Node<'_>| {
        matches!(
            node.data().value,
            NodeValue::Emph(..) | NodeValue::Strong(..) | NodeValue::Underline
        )
    };
    root.descendants()
        .any(|node| starred(node) && node.next_sibling().is_some_and(starred))
}

fn adjoins_literal_caret(node: Node<'_>) -> bool {
    let caret = |sibling: Option<Node<'_>>, edge: fn(&str) -> bool| {
        sibling.is_some_and(|sibling| match sibling.data().value {
            NodeValue::Text(ref text) => edge(text),
            _ => false,
        })
    };
    matches!(node.data().value, NodeValue::Superscript)
        && (caret(node.previous_sibling(), |text| text.ends_with('^'))
            || caret(node.next_sibling(), |text| text.starts_with('^')))
}

fn precedes_empty_item_tightly(node: Node<'_>) -> bool {
    let tight = |container: Node<'_>| match container.data().value {
        NodeValue::List(ref list) => list.tight,
        NodeValue::DescriptionItem(ref item) => item.tight,
        _ => false,
    };
    let opens_empty = |list: Node<'_>| {
        matches!(list.data().value, NodeValue::List(..))
            && list
                .first_child()
                .is_some_and(|item| item.first_child().is_none())
    };
    match node.data().value {
        NodeValue::Paragraph => {
            node.parent()
                .and_then(|item| item.parent())
                .is_some_and(tight)
                && node.next_sibling().is_some_and(opens_empty)
        }
        NodeValue::TaskItem(..) => {
            node.parent().is_some_and(tight) && node.first_child().is_some_and(opens_empty)
        }
        _ => false,
    }
}

fn opens_raw_block(inline: Node<'_>, options: &Options) -> bool {
    let (NodeValue::HtmlInline(ref literal) | NodeValue::HeexInline(ref literal)) =
        inline.data().value
    else {
        return false;
    };
    let ends_line = !inline.next_sibling().is_some_and(|next| {
        !matches!(
            next.data().value,
            NodeValue::SoftBreak | NodeValue::LineBreak
        )
    });
    let line = if ends_line {
        literal.clone()
    } else {
        format!("{literal}a")
    };
    let arena = Arena::new();
    parse_document(&arena, &line, options)
        .first_child()
        .is_some_and(|block| {
            matches!(
                block.data().value,
                NodeValue::HtmlBlock(..) | NodeValue::HeexBlock(..)
            )
        })
}

fn strings(ast: &mut Ast) -> Vec<&mut String> {
    let mut strings = value_strings(&mut ast.value);
    if let Some(attrs) = ast.attrs.as_deref_mut() {
        strings.extend(attrs.id.iter_mut());
        strings.extend(attrs.classes.iter_mut());
        for (key, value) in attrs.pairs.iter_mut() {
            strings.push(key);
            strings.push(value);
        }
    }
    strings
}

fn value_strings(value: &mut NodeValue) -> Vec<&mut String> {
    match value {
        NodeValue::Text(text) => vec![text.to_mut()],
        NodeValue::Code(code) => vec![&mut code.literal],
        NodeValue::CodeBlock(block) => vec![&mut block.info, &mut block.literal],
        NodeValue::Link(link) | NodeValue::Image(link) => vec![&mut link.url, &mut link.title],
        NodeValue::WikiLink(link) => vec![&mut link.url],
        NodeValue::Math(math) => vec![&mut math.literal],
        NodeValue::MathBlock(block) => vec![&mut block.literal],
        NodeValue::FootnoteDefinition(definition) => vec![&mut definition.name],
        NodeValue::FootnoteReference(reference) => vec![&mut reference.name],
        NodeValue::BlockId(id) => vec![&mut id.name],
        NodeValue::CommentInline(comment) => vec![&mut comment.literal],
        NodeValue::MultilineComment(comment) => vec![&mut comment.literal],
        NodeValue::Alert(alert) => alert.title.iter_mut().collect(),
        NodeValue::Callout(callout) => std::iter::once(&mut callout.callout_type)
            .chain(callout.metadata.iter_mut())
            .collect(),
        NodeValue::BlockDirective(directive) => vec![&mut directive.info],
        NodeValue::FrontMatter(front_matter) => vec![front_matter],
        _ => vec![],
    }
}

fn kinds<'a>(root: Node<'a>) -> impl Iterator<Item = &'static str> + 'a {
    root.descendants()
        .map(|node| match node.data().value.xml_node_name() {
            "html_block" | "html_inline" | "heex_block" | "heex_inline" => "raw",
            "strong" => "emph",
            "multiline_block_quote" => "block_quote",
            "math_block" => "code_block",
            "callout" => "block_quote",
            "alert" => "block_quote",
            kind => kind,
        })
}

fn raw<'a>(root: Node<'a>) -> impl Iterator<Item = String> + 'a {
    root.descendants().filter_map(|node| {
        let ast = node.data();
        let literal = match ast.value {
            NodeValue::HtmlBlock(ref block) => &block.literal,
            NodeValue::HeexBlock(ref block) => &block.literal,
            NodeValue::HtmlInline(ref literal)
            | NodeValue::HeexInline(ref literal)
            | NodeValue::Raw(ref literal) => literal,
            _ => return None,
        };
        Some(literal.chars().filter(|c| !c.is_whitespace()).collect())
    })
}

fn unclosed(raw: &str) -> &str {
    let mut open = raw;
    while let Some(start) = open.rfind("</").filter(|&start| {
        open[start + 2..]
            .strip_suffix('>')
            .is_some_and(|name| !name.contains(['<', '>']))
    }) {
        open = &open[..start];
    }
    if open.len() < raw.len() {
        return open;
    }
    ["-->", "?>", "]]>", "--%>", "%>", "}", ">"]
        .iter()
        .find_map(|closer| raw.strip_suffix(closer))
        .unwrap_or(raw)
}

fn urls<'a>(root: Node<'a>) -> impl Iterator<Item = String> + 'a {
    root.descendants().filter_map(|node| {
        let ast = node.data();
        let url = match ast.value {
            NodeValue::Link(ref link) | NodeValue::Image(ref link) => &link.url,
            NodeValue::WikiLink(ref link) => &link.url,
            _ => return None,
        };
        let mut href = String::new();
        escape_href(&mut href, url, false).unwrap();
        Some(href)
    })
}

fn attributes<'a>(root: Node<'a>) -> impl Iterator<Item = String> + 'a {
    root.descendants().flat_map(|node| {
        let ast = node.data();
        let Some(attrs) = ast.attrs.as_deref() else {
            return vec![];
        };
        let id = attrs.id.iter().map(|id| format!("#{id}"));
        let classes = attrs.classes.iter().map(|class| format!(".{class}"));
        let pairs = attrs
            .pairs
            .iter()
            .map(|(key, value)| format!("{key}={value}"));
        id.chain(classes).chain(pairs).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading<'a>(arena: &'a Arena<'a>, written: &str, read: &str) -> Reading<'a> {
        let options = options();
        Reading {
            commonmark: read.to_string(),
            written: parse_document(arena, written, &options),
            read: parse_document(arena, read, &options),
            hardbreaks: options.render.hardbreaks,
            minimized: options.render.experimental_minimize_commonmark,
        }
    }

    #[test]
    fn passes_soft_breaks_read_back_hard_under_hardbreaks() {
        let options = variant(1);
        let arena = Arena::new();
        let reading = read_back(&arena, parse_document(&arena, "a\nb", &options), &options);

        assert!(reading.commonmark.contains('\\'));
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn passes_text_read_back_as_an_escaped_tag_when_minimized() {
        let options = variant(1 << 10);
        let arena = Arena::new();
        let reading = read_back(&arena, parse_document(&arena, "|L\\|", &options), &options);

        assert_eq!(reading.commonmark, "|L|\n");
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn reports_kind_read_back_after_a_hard_break_under_hardbreaks() {
        let arena = Arena::new();
        let reading = Reading {
            hardbreaks: true,
            ..reading(&arena, "a\nb c", "a\\\nb `c`")
        };

        assert_eq!(reading.escalation(), Some(Escalation::Kind("code")));
    }

    #[test]
    fn reports_kind_read_back_after_an_escaped_tag_when_minimized() {
        let arena = Arena::new();
        let reading = Reading {
            minimized: true,
            ..reading(&arena, "\\|a\\| c", "|a| `c`")
        };

        assert_eq!(reading.escalation(), Some(Escalation::Kind("code")));
    }

    #[test]
    fn leaves_out_left_definitions_after_raw_blocks() {
        let options = variant(0b1000);
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "a^[b]\n\n<O", &options),
            &options,
        );

        assert_eq!(reading.strict_html(&options), None);
    }

    #[test]
    fn leaves_out_left_definitions_in_callout_titles() {
        let options = variant(0b1000);
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "> [!note] [^a]:", &options),
            &options,
        );

        assert_eq!(reading.strict_html(&options), None);
    }

    #[test]
    fn leaves_out_opening_links_holding_a_label_end_in_a_heex_tag() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[[]<X]:.\n>]()", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn variant_applies_only_the_selected_bits() {
        let base = variant(0);
        assert!(!base.render.hardbreaks);
        assert!(!base.parse.ignore_setext);

        let selected = variant(0b101);
        assert!(selected.render.hardbreaks);
        assert!(!selected.render.escape);
        assert!(selected.parse.ignore_setext);

        let past = variant(1 << 15);
        assert!(!past.render.hardbreaks);
    }

    fn first_string(root: Node<'_>, kind: &str) -> String {
        let node = root
            .descendants()
            .find(|node| node.data().value.xml_node_name() == kind)
            .unwrap();
        let mut ast = node.data_mut();
        strings(&mut ast)[0].clone()
    }

    #[test]
    fn reads_back_what_was_written() {
        let options = options();
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "*a* `b`", &options),
            &options,
        );

        assert_eq!(reading.commonmark, "*a* `b`\n");
        let [written, read] = reading.html(&options);
        assert_eq!(read, written);
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn leaves_out_list_separators() {
        let options = options();
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "- a\n\n+ b\n", &options),
            &options,
        );

        assert!(reading.commonmark.contains(LIST_SEPARATOR));
        let [written, read] = reading.html(&options);
        assert_eq!(read, written);
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn leaves_out_indented_list_separators() {
        let options = options();
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "*\n\t*\n\t\t+\n\t\t*\n\t<?", &options),
            &options,
        );

        assert!(reading.commonmark.contains(&format!(" {LIST_SEPARATOR}")));
        let [written, read] = reading.html(&options);
        assert_eq!(read, written);
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn leaves_out_code_separators() {
        let options = options();
        let arena = Arena::new();
        let written = parse_document(&arena, "`a`b`c`", &options);
        poison(written, &[(1, "")]);
        let reading = read_back(&arena, written, &options);

        assert!(reading.commonmark.contains(CODE_SEPARATOR));
        let [written, read] = reading.html(&options);
        assert_eq!(read, written);
        assert_eq!(reading.escalation(), None);
    }

    #[test]
    fn holds_emphasis_that_is_not_nested_to_its_delimiters() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "*a*", "\\*a\\*")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn allows_nested_emphasis_to_keep_its_delimiters_as_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "*_a_ b*", "*\\_a\\_ b*")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
    }

    #[test]
    fn allows_strikethrough_in_emphasis_to_keep_its_delimiters_as_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "*~a~ b*", "*\\~a\\~ b*")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
    }

    #[test]
    fn holds_strikethrough_that_is_not_nested_to_its_delimiters() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "~a~", "\\~a\\~")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_nested_emphasis_to_its_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "*_a_ b*", "*_a_ c*")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_paragraphs_opening_with_a_tag_alone_on_its_line() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[d]: e\n<f>\ng", "<f>\ng").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_paragraphs_opening_with_a_block_tag_before_text() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[d]: e\n     <pre>g", "<pre>g").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_setext_headings_opening_with_a_tag_alone_on_its_line() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[d]: e\n<f>\ng\n---", "<f>\ng\n---").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_atx_headings_opening_with_a_tag() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "# <f>", "# \\<f>")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_html_blocks_opening_with_a_tab() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "> \t<!a>", ">   <!a>").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_html_blocks_opening_with_spaces() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "  <!a>", "<!a>")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_footnotes_named_with_a_span_opener() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(
                &arena,
                "[^`a]: b\n\n[^`a] [c](d)",
                "[^\\`a] [c](d)\n\n[^\\`a]:\n    b"
            )
            .strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_footnotes_named_with_a_dollar() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[^a$]: b\n\n[^a$]", "[^a\\$]: b\n\n[^a\\$]").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_footnotes_named_with_a_percent_sign() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[^a%]: b\n\n[^a%]", "[^a\\%]: b\n\n[^a\\%]").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_inline_footnotes_ending_in_a_line_break_to_their_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "^[\na\n]", "[^__inline_1]\n\n[^__inline_1]: a")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
        let [written, read] = reading(&arena, "^[a\n]", "[^__inline_1]\n\n[^__inline_1]: c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_superscripts_beside_a_bracket() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "^<http://a>^", "c").strict_html(&options),
            None
        );
        assert_eq!(
            reading(&arena, "^a^<http://b>", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_superscripts_beside_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "^a^ <http://b>", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_heex_to_its_text_past_indentation() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "a <%\n:%>", "a <%\n    :%>")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
        let [written, read] = reading(&arena, "- a\n\n <K", "- a\n\n<K")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
        let [written, read] = reading(&arena, "a <%\n:%>", "a <%\n    ;%>")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_footnotes_named_with_a_brace() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[^a}]: b\n\n[^a}]", "[^a\\}]: b\n\n[^a\\}]").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_escaped_tags_holding_a_line_break() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "|||||a||\nb|\n|||", "c").strict_html(&options),
            None
        );
        let [written, read] = reading(&arena, "|||a||", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_links_holding_autolinks_that_open_heex() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[<PP:{>]()", "c").strict_html(&options),
            None
        );
        let [written, read] = reading(&arena, "[<pp:{>]()", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_links_holding_relaxed_autolinks() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[www.a.b c]()", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_links_holding_relaxed_autolinks_without_a_scheme() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[://\n]()", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_block_tags_in_superscripts_before_emphasis() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "^<A>^^^^^^^^^^|^^^^^^^^^", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_links_holding_autolinks_in_escaped_tags() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[|<d@d>|]()", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_links_read_back_holding_autolinks_in_escaped_tags_when_minimized() {
        let options = variant(1 << 10);
        let arena = Arena::new();
        let reading = read_back(
            &arena,
            parse_document(&arena, "[\\|<tK:>|]()", &options),
            &options,
        );

        assert_eq!(reading.commonmark, "[|<tK:>|]()\n");
        assert_eq!(reading.strict_html(&options), None);
    }

    #[test]
    fn leaves_out_inline_footnotes_opening_with_a_tag_after_a_line_break() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(reading(&arena, "^[\n<n>]", "c").strict_html(&options), None);
    }

    #[test]
    fn leaves_out_links_holding_only_a_footnote_reference() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[^[a]](b)", "[^[a] ](b)").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_links_holding_a_footnote_reference_beside_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "[^[a]c](b)", "[^[a]c ](b)")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_heex_blocks_opening_with_a_tab() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "> \t<K>", ">   <K>").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_paragraphs_opening_with_heex_that_opens_a_block() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[d]: e\n     <K>", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_heex_expressions_in_multiline_block_quotes() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, ">>>\n{a}\n>>>", "c").strict_html(&options),
            None
        );
        let [written, read] = reading(&arena, ">>>\n<K/>\n>>>", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_heex_expressions_in_multiline_alerts() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, ">>>[!tip]\n{a}\n>>>", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_headings_holding_a_shortcode_after_a_footnote_reference() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "# ^[a]:b:", "c").strict_html(&options),
            None
        );
        let [written, read] = reading(&arena, "# ^[a] :b:", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_block_directives_ending_in_a_raw_block() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, ":::d\n<!--", "c").strict_html(&options),
            None
        );
        assert_eq!(reading(&arena, ":::d\n{", "c").strict_html(&options), None);
        let [written, read] = reading(&arena, ":::d\n{a}\n\nb", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_math_blocks_left_open_to_their_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "$$\na", "$$\na\n$$")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
        let [written, read] = reading(&arena, "$$\na", "$$\nb\n$$")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_math_written_on_one_line_to_its_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "$a\nb$", "$a b$")
            .strict_html(&options)
            .unwrap();
        assert_eq!(read, written);
        let [written, read] = reading(&arena, "$a\nb$", "$a c$")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_footnotes_named_without_a_span_opener() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "[^a]: b\n\n[^a]", "[^c]: b\n\n[^c]")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_the_spans_it_cannot_hold_to_their_form() {
        let options = options();
        let arena = Arena::new();
        for written in [
            "^^^T^%^",
            "||\n||T",
            "*a***b**",
            "_[___$\0\0\0____/[O____",
            "\u{17}==J==*=\u{1}*",
            "~~[~~]Sv==A==~~=~~\u{1}=A",
            "- [ ]  ^8",
        ] {
            assert_eq!(reading(&arena, written, "c").strict_html(&options), None);
        }
    }

    #[test]
    fn holds_spans_beside_those_it_leaves_out() {
        let options = options();
        let arena = Arena::new();
        for written in [
            "^T^ ^",
            "||a\n||T",
            "![|a|](b) |c|",
            "*a* **b**",
            "__a__ __b__",
            "==JK==*=a*",
        ] {
            let [written, read] = reading(&arena, written, "c").strict_html(&options).unwrap();
            assert_ne!(read, written);
        }
    }

    #[test]
    fn leaves_out_links_that_would_read_as_reference_definitions() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[[]`]:()`)]()", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_links_that_hold_code() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "[`a`](b)", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_empty_description_details_in_list_items() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "- a\n  : [b]: c\n- d", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_description_details_in_list_items() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "- a\n  : b\n- d", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_math_blocks_holding_an_indented_fence() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "$$\n\t$$\na", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_math_blocks_holding_no_fence() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "$$\n  a\n$$", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_loose_lists_of_one_block() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "- a\n\n  %%\n  b\n  %%", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_loose_lists_of_two_blocks() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "- a\n\n  b", "c")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_block_ids_that_follow_no_space() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "www..\u{c}^N", "c").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_block_ids_that_follow_a_space() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "a ^N", "a ^M")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn leaves_out_empty_items_after_paragraphs_in_tight_lists() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "- a\n  - [b]: c", "- a\n\n  -").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_empty_items_after_paragraphs_in_tight_description_details() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "a\n: b\n  - [c]: d", "a\n: b\n\n  -").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_empty_items_opening_task_items_in_tight_lists() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "- [ ]\n  - [b]: c", "- [ ]\n\n  -").strict_html(&options),
            None
        );
    }

    #[test]
    fn leaves_out_heex_expressions_that_follow_a_link() {
        let options = options();
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "a@b.c{}", "[a@b.c](mailto:a@b.c)\\{}").strict_html(&options),
            None
        );
    }

    #[test]
    fn holds_heex_expressions_that_follow_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "a{<}", "a\\{<}")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_items_after_paragraphs_in_tight_lists() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "- a\n  - b", "- a\n\n  - b")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn holds_paragraphs_opening_with_a_tag_before_text() {
        let options = options();
        let arena = Arena::new();
        let [written, read] = reading(&arena, "<f>g", "\\<f>g")
            .strict_html(&options)
            .unwrap();
        assert_ne!(read, written);
    }

    #[test]
    fn finds_a_kind_that_was_not_written() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "a", "# a").escalation(),
            Some(Escalation::Kind("heading"))
        );
    }

    #[test]
    fn allows_kinds_that_were_written() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "# a\n\nb", "# a\n\n# b").escalation(), None);
    }

    #[test]
    fn allows_text_to_split_into_paragraphs_and_lines() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "a", "a\nb\n\nc").escalation(), None);
    }

    #[test]
    fn allows_inline_html_to_become_an_html_block() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "a <b>", "<b>").escalation(), None);
    }

    #[test]
    fn allows_multiline_block_quotes_to_become_block_quotes() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, ">>>\na\n>>>", "> a").escalation(), None);
    }

    #[test]
    fn allows_math_blocks_to_become_code_blocks() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "$$\na\n$$", "```math\na\n```").escalation(),
            None
        );
    }

    #[test]
    fn allows_alerts_to_become_callouts() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, ">[!TIP]a\n> b", "> [!tip]\n> b").escalation(),
            None
        );
    }

    #[test]
    fn allows_callouts_to_become_block_quotes() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "> [!note]\n> a", "> a").escalation(), None);
    }

    #[test]
    fn allows_emphasis_to_become_strong() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "*a*", "**a**").escalation(), None);
    }

    #[test]
    fn allows_html_blocks_to_gain_their_end() {
        let arena = Arena::new();
        for (written, read) in [
            ("<?\n\n[a]: b", "<?\n?>"),
            ("<!--\n\n[a]: b", "<!--\n-->"),
            ("<pre>\n\n[a]: b", "<pre>\n</pre>"),
            ("<!a\n\n[a]: b", "<!a\n>"),
            ("<![CDATA[\n\n[a]: b", "<![CDATA[\n]]>"),
        ] {
            assert_eq!(reading(&arena, written, read).escalation(), None);
        }
    }

    #[test]
    fn allows_heex_blocks_to_gain_their_end() {
        let arena = Arena::new();
        for (written, read) in [
            ("<K", "<K\n</K>"),
            ("<K>\n<K>", "<K>\n<K>\n</K>\n</K>"),
            ("{x", "{x\n}"),
            ("<%= x", "<%= x\n%>"),
            ("<%!-- x", "<%!-- x\n--%>"),
        ] {
            assert_eq!(reading(&arena, written, read).escalation(), None);
        }
    }

    #[test]
    fn finds_raw_html_past_the_end_of_an_html_block() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "<?\n\n[a]: b", "<?\n?>c").escalation(),
            Some(Escalation::Raw("<??>c".to_string()))
        );
    }

    #[test]
    fn finds_raw_html_that_was_not_written() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "<b>\n\nc", "<b>\nc").escalation(),
            Some(Escalation::Raw("<b>c".to_string()))
        );
    }

    #[test]
    fn finds_a_url_that_was_not_written() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[a](b)", "[a](c)").escalation(),
            Some(Escalation::Url("c".to_string()))
        );
    }

    #[test]
    fn allows_a_url_to_be_escaped() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "[a](<b c>)", "[a](b%20c)").escalation(),
            None
        );
    }

    #[test]
    fn finds_an_attribute_that_was_not_written() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "`a`\\{b=c}", "`a`{b=c}").escalation(),
            Some(Escalation::Attribute("b=c".to_string()))
        );
    }

    #[test]
    fn allows_attributes_that_were_written() {
        let arena = Arena::new();
        assert_eq!(
            reading(&arena, "`a`{#b .c d=e}", "`a`{d=\"e\" .c #b}").escalation(),
            None
        );
    }

    #[test]
    fn poisons_attributes_after_the_strings_of_their_node() {
        let options = options();
        let arena = Arena::new();
        let root = parse_document(&arena, "`a`{#b .c d=e}", &options);

        poison(root, &[(1, "x"), (2, "y"), (3, "k"), (4, "z")]);

        assert_eq!(attributes(root).collect::<Vec<_>>(), ["#x", ".y", "k=z"]);
    }

    #[test]
    fn poisons_strings_in_document_order() {
        let options = options();
        let arena = Arena::new();
        let root = parse_document(&arena, "a `b` [c](d \"e\")", &options);

        poison(root, &[(1, "x"), (3, "y")]);

        assert_eq!(first_string(root, "code"), "x");
        assert_eq!(first_string(root, "link"), "y");
        assert_eq!(first_string(root, "text"), "a ");
    }

    #[test]
    fn poisons_past_the_last_string_from_the_first() {
        let options = options();
        let arena = Arena::new();
        let root = parse_document(&arena, "a `b`", &options);

        poison(root, &[(2, "x")]);

        assert_eq!(first_string(root, "text"), "x");
    }
}
