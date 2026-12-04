use comrak::html::escape_href;
use comrak::nodes::NodeValue;
use comrak::{format_commonmark, format_html, parse_document, Arena, Node, Options};

pub fn options() -> Options<'static> {
    let mut options = Options::default();
    options.render.r#unsafe = true;
    options
}

pub struct Reading<'a> {
    pub commonmark: String,
    pub written: Node<'a>,
    pub read: Node<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Escalation {
    Kind(&'static str),
    Raw(String),
    Url(String),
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
    }
}

pub fn poison(root: Node<'_>, poisons: &[(u8, &str)]) {
    let count: usize = root
        .descendants()
        .map(|node| strings(&mut node.data_mut().value).len())
        .sum();
    if count == 0 {
        return;
    }

    for &(index, poison) in poisons {
        let mut index = index as usize % count;
        for node in root.descendants() {
            let mut ast = node.data_mut();
            let mut strings = strings(&mut ast.value);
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

    pub fn escalation(&self) -> Option<Escalation> {
        let written_kinds: Vec<&str> = kinds(self.written).collect();
        let written_raw: String = raw(self.written).collect();
        let written_urls: Vec<String> = urls(self.written).collect();

        let kind = kinds(self.read)
            .find(|kind| !written_kinds.contains(kind) && !UNREMARKABLE.contains(kind))
            .map(Escalation::Kind);
        let raw = raw(self.read)
            .find(|raw| !written_raw.contains(raw.as_str()))
            .map(Escalation::Raw);
        let url = urls(self.read)
            .find(|url| !written_urls.contains(url))
            .map(Escalation::Url);

        kind.or(raw).or(url)
    }
}

const LIST_SEPARATOR: &str = "<!-- end list -->";

const CODE_SEPARATOR: &str = "<!-- end code -->";

const UNREMARKABLE: [&str; 3] = ["paragraph", "text", "softbreak"];

fn detach_separators(root: Node<'_>) {
    let separators: Vec<_> = root
        .descendants()
        .filter(|node| match node.data().value {
            NodeValue::HtmlBlock(ref block) => block.literal.trim_end() == LIST_SEPARATOR,
            NodeValue::HtmlInline(ref literal) => literal == CODE_SEPARATOR,
            _ => false,
        })
        .collect();

    for separator in separators {
        separator.detach();
    }
}

fn strings(value: &mut NodeValue) -> Vec<&mut String> {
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
        _ => vec![],
    }
}

fn kinds<'a>(root: Node<'a>) -> impl Iterator<Item = &'static str> + 'a {
    root.descendants()
        .map(|node| match node.data().value.xml_node_name() {
            "html_block" | "html_inline" | "heex_block" | "heex_inline" => "raw",
            "strong" => "emph",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn reading<'a>(arena: &'a Arena<'a>, written: &str, read: &str) -> Reading<'a> {
        let options = options();
        Reading {
            commonmark: read.to_string(),
            written: parse_document(arena, written, &options),
            read: parse_document(arena, read, &options),
        }
    }

    fn first_string(root: Node<'_>, kind: &str) -> String {
        let node = root
            .descendants()
            .find(|node| node.data().value.xml_node_name() == kind)
            .unwrap();
        let mut ast = node.data_mut();
        strings(&mut ast.value)[0].clone()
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
    fn allows_emphasis_to_become_strong() {
        let arena = Arena::new();
        assert_eq!(reading(&arena, "*a*", "**a**").escalation(), None);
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
