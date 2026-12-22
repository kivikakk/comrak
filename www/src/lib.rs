use std::collections::BTreeSet;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use clap::{Parser, ValueEnum};
use comrak::adapters::{SyntaxHighlightMeta, SyntaxHighlighterAdapter};
use comrak::cli::OptionArgs;
use comrak::nodes::{NodeHtmlBlock, NodeValue};
use comrak::options::{BrokenLinkReference, Plugins};
use comrak::plugins::syntect::SyntectAdapter;
use comrak::{
    Anchorizer, Arena, Node, Options, ResolvedReference, format_commonmark,
    format_html_with_plugins, format_xml, markdown_to_html_with_plugins, parse_document,
};
use yaml_rust::YamlLoader;

pub const SNAP: &str = "COMRAK_SNAP";

pub const DOC_HEAD: &str = r#"
    <link rel="stylesheet" href="/katex/katex.min.css">
    <script defer src="/katex/katex.min.js"></script>
    <script defer src="/examples.js"></script>
    <noscript><style>.example-view[hidden] { display: block; }</style></noscript>
"#;

const GROUPS: [&str; 3] = ["extensions", "options", "combinations"];

static HIGHLIGHTER: LazyLock<SyntectAdapter> = LazyLock::new(|| SyntectAdapter::new(None));

#[derive(Debug)]
pub struct Doc {
    pub path: PathBuf,
    pub title: String,
    pub draft: bool,
    pub lede: Option<String>,
    pub covers: Vec<String>,
    pub source: String,
    pub examples: Vec<Example>,
    pub headings: Vec<Heading>,
    terms: BTreeSet<String>,
}

#[derive(Debug)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub id: String,
}

#[derive(Debug)]
pub struct Example {
    pub line: usize,
    pub number: usize,
    pub flags: String,
    pub input: String,
    pub expected: String,
    expected_lines: Range<usize>,
}

#[derive(Parser)]
struct ExampleArgs {
    #[arg(short = 't', long = "to", value_enum, default_value_t = Format::Html)]
    format: Format,

    #[command(flatten)]
    options: OptionArgs,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Format {
    Html,

    Xml,

    #[value(name = "commonmark")]
    CommonMark,
}

pub fn page_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.front_matter_delimiter = Some("---".into());
    options.extension.header_id_prefix = Some("".into());
    options.extension.footnotes = true;
    options.parse.smart = true;
    options
}

pub fn plugins() -> Plugins<'static> {
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&*HIGHLIGHTER);
    plugins
}

fn example_flags(node: Node<'_>) -> Option<String> {
    let NodeValue::CodeBlock(ref cb) = node.data().value else {
        return None;
    };
    let rest = cb.info.strip_prefix("example")?;
    (cb.fenced && (rest.is_empty() || rest.starts_with(' '))).then(|| rest.trim().to_string())
}

fn is_definition(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::Link(ref link) if link.url == "@")
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn term_slug(term: &str) -> String {
    Anchorizer::new().anchorize(&collapse_whitespace(term))
}

fn visible_tabs(text: &str) -> String {
    text.replace('\t', "→")
}

impl Doc {
    pub fn load_all(root: &Path) -> Vec<Doc> {
        let mut paths = vec![];
        collect_markdown(root, Path::new(""), &mut paths);
        paths.sort_by_cached_key(|path| (group_rank(path), path.clone()));
        paths
            .into_iter()
            .map(|path| Doc::load(root, path))
            .collect()
    }

    pub fn load(root: &Path, path: PathBuf) -> Doc {
        let source = fs::read_to_string(root.join(&path))
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));

        let arena = Arena::new();
        let document = parse_document(&arena, &source, &page_options());

        let lede = document
            .children()
            .find(|node| !matches!(node.data().value, NodeValue::FrontMatter(_)))
            .filter(|node| matches!(node.data().value, NodeValue::Paragraph))
            .map(|node| collapse_whitespace(&node.collect_text()));

        let mut front_matter = None;
        let mut examples = vec![];
        let mut terms = BTreeSet::new();
        let mut anchorizer = Anchorizer::new();
        let mut headings = vec![];
        for node in document.descendants() {
            if let NodeValue::FrontMatter(ref yaml) = node.data().value {
                front_matter = Some(FrontMatter::parse(&path, yaml));
            } else if let NodeValue::Heading(ref heading) = node.data().value {
                let text = node.collect_text();
                headings.push(Heading {
                    level: heading.level,
                    id: anchorizer.anchorize(&text),
                    text,
                });
            } else if is_definition(node) {
                let slug = term_slug(&node.collect_text());
                assert!(
                    terms.insert(slug.clone()),
                    "{}:{}: term `{slug}` defined twice",
                    path.display(),
                    node.data().sourcepos.start.line
                );
            } else if let Some(flags) = example_flags(node) {
                examples.push(Example::from_node(&path, node, examples.len() + 1, flags));
            }
        }

        for id in terms
            .iter()
            .cloned()
            .chain(examples.iter().map(Example::id))
        {
            assert!(
                !headings.iter().any(|heading| heading.id == id),
                "{}: `#{id}` is also a heading's id",
                path.display()
            );
        }

        let FrontMatter {
            title,
            draft,
            extensions,
        } = front_matter.unwrap_or_else(|| panic!("{}: no front matter", path.display()));
        let covers = extensions
            .unwrap_or_else(|| vec![path.file_stem().unwrap().to_str().unwrap().to_string()]);

        Doc {
            title,
            draft,
            lede,
            covers,
            path,
            source,
            examples,
            headings,
            terms,
        }
    }

    pub fn display_title(&self) -> String {
        if self.draft {
            format!("{} (draft)", self.title)
        } else {
            self.title.clone()
        }
    }

    pub fn html_path(&self) -> PathBuf {
        self.path.with_extension("html")
    }

    pub fn failures(&self) -> Vec<String> {
        self.examples
            .iter()
            .filter_map(|example| {
                let at = format!("{}:{}", self.path.display(), example.line);
                match example.render() {
                    Ok(actual) if actual == example.expected => None,
                    Ok(actual) => Some(format!(
                        "{at}: output differs\n--- expected\n{}--- actual\n{actual}",
                        example.expected
                    )),
                    Err(e) => Some(format!("{at}: {e}")),
                }
            })
            .collect()
    }

    pub fn snap(&self) -> String {
        let mut lines: Vec<&str> = self.source.split_inclusive('\n').collect();
        let rendered: Vec<_> = self
            .examples
            .iter()
            .map(|example| example.render().map(|actual| visible_tabs(&actual)))
            .collect();
        for (example, actual) in self.examples.iter().zip(&rendered).rev() {
            if let Ok(actual) = actual {
                lines.splice(example.expected_lines.clone(), actual.split_inclusive('\n'));
            }
        }
        lines.concat()
    }

    pub fn render_page(&self) -> String {
        let mut options = page_options();
        options.render.r#unsafe = true;
        options.parse.broken_link_callback = Some(Arc::new(|reference: BrokenLinkReference| {
            let slug = term_slug(reference.normalized);
            self.terms
                .contains(&slug)
                .then(|| ResolvedReference::new(format!("#{slug}"), String::new()))
        }));

        let arena = Arena::new();
        let document = parse_document(&arena, &self.source, &options);

        let mut examples = self.examples.iter();
        let mut definitions = vec![];
        for node in document.descendants() {
            if example_flags(node).is_some() {
                let mut nhb = NodeHtmlBlock::new(examples.next().unwrap().html());
                nhb.block_type = 6;
                node.data_mut().value = NodeValue::HtmlBlock(nhb);
            } else if is_definition(node) {
                definitions.push(node);
            }
        }

        for node in definitions {
            let slug = term_slug(&node.collect_text());
            match node.data_mut().value {
                NodeValue::Link(ref mut link) => link.url = format!("#{slug}"),
                _ => unreachable!(),
            }
            node.insert_before(
                arena.alloc(NodeValue::HtmlInline(format!(r#"<dfn id="{slug}">"#)).into()),
            );
            node.insert_after(arena.alloc(NodeValue::HtmlInline("</dfn>".into()).into()));
        }

        let mut html = String::new();
        format_html_with_plugins(document, &options, &mut html, &plugins()).unwrap();
        html
    }
}

pub fn render_with_slots(source: &str, slots: &[(&str, Option<&str>)]) -> String {
    let mut options = page_options();
    options.render.r#unsafe = true;

    let arena = Arena::new();
    let document = parse_document(&arena, source, &options);

    let marker_paragraphs = |marker: &str| -> Vec<Node<'_>> {
        document
            .descendants()
            .filter(|node| {
                matches!(node.data().value, NodeValue::Paragraph) && node.collect_text() == marker
            })
            .collect()
    };

    for &(name, html) in slots {
        let marker = format!("{{{{{name}}}}}");
        let [paragraph] = marker_paragraphs(&marker)[..] else {
            panic!("`{marker}` must be its own paragraph exactly once");
        };

        let open_marker = format!("{{{{#{name}}}}}");
        let close_marker = format!("{{{{/{name}}}}}");
        let section = match (
            &marker_paragraphs(&open_marker)[..],
            &marker_paragraphs(&close_marker)[..],
        ) {
            ([], []) => None,
            (&[open], &[close]) => Some((open, close)),
            _ => panic!(
                "`{open_marker}` and `{close_marker}` must each be their own paragraph exactly once"
            ),
        };

        match (html, section) {
            (Some(html), section) => {
                let mut nhb = NodeHtmlBlock::new(html.to_string());
                nhb.block_type = 6;
                paragraph.insert_after(arena.alloc(NodeValue::HtmlBlock(nhb).into()));
                paragraph.detach();
                if let Some((open, close)) = section {
                    open.detach();
                    close.detach();
                }
            }
            (None, Some((open, close))) => {
                let body: Vec<_> = open.following_siblings().collect();
                let end = body
                    .iter()
                    .position(|&node| std::ptr::eq(node, close))
                    .unwrap_or_else(|| {
                        panic!("`{close_marker}` must follow `{open_marker}` as a sibling")
                    });
                assert!(
                    body[..end]
                        .iter()
                        .any(|&node| std::ptr::eq(node, paragraph)),
                    "`{marker}` must be within `{open_marker}` and `{close_marker}`"
                );
                for node in &body[..=end] {
                    node.detach();
                }
            }
            (None, None) => {
                panic!("empty `{marker}` must be within `{open_marker}` and `{close_marker}`")
            }
        }
    }

    let mut html = String::new();
    format_html_with_plugins(document, &options, &mut html, &plugins()).unwrap();
    html
}

fn group_rank(path: &Path) -> usize {
    GROUPS
        .iter()
        .position(|group| path.parent() == Some(Path::new(group)))
        .unwrap_or_else(|| panic!("{}: directory not in GROUPS", path.display()))
}

fn collect_markdown(root: &Path, dir: &Path, paths: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root.join(dir)).unwrap() {
        let entry = entry.unwrap();
        let path = dir.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            collect_markdown(root, &path, paths);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            paths.push(path);
        }
    }
}

struct FrontMatter {
    title: String,
    draft: bool,
    extensions: Option<Vec<String>>,
}

impl FrontMatter {
    fn parse(path: &Path, front_matter: &str) -> FrontMatter {
        let yaml: String = front_matter
            .lines()
            .skip(1)
            .take_while(|line| *line != "---")
            .flat_map(|line| [line, "\n"])
            .collect();
        let docs = YamlLoader::load_from_str(&yaml)
            .unwrap_or_else(|e| panic!("{}: front matter: {e}", path.display()));
        let doc = &docs[0];
        let title = doc["title"]
            .as_str()
            .unwrap_or_else(|| panic!("{}: front matter has no title", path.display()))
            .to_string();
        let draft = !doc["draft"].is_badvalue()
            && doc["draft"]
                .as_bool()
                .unwrap_or_else(|| panic!("{}: `draft` must be a boolean", path.display()));
        let extensions = (!doc["extensions"].is_badvalue()).then(|| {
            doc["extensions"]
                .as_vec()
                .unwrap_or_else(|| panic!("{}: `extensions` must be a list", path.display()))
                .iter()
                .map(|name| {
                    name.as_str()
                        .unwrap_or_else(|| {
                            panic!("{}: `extensions` must list names", path.display())
                        })
                        .to_string()
                })
                .collect()
        });
        FrontMatter {
            title,
            draft,
            extensions,
        }
    }
}

impl Example {
    fn from_node(path: &Path, node: Node<'_>, number: usize, flags: String) -> Example {
        let data = node.data();
        let NodeValue::CodeBlock(ref cb) = data.value else {
            unreachable!()
        };
        let line = data.sourcepos.start.line;
        assert!(
            cb.closed && matches!(node.parent().unwrap().data().value, NodeValue::Document),
            "{}:{line}: examples must be closed, top-level blocks",
            path.display()
        );

        let lines: Vec<&str> = cb.literal.split_inclusive('\n').collect();
        let separator = lines
            .iter()
            .position(|l| *l == ".\n")
            .unwrap_or_else(|| panic!("{}:{line}: example has no `.` line", path.display()));

        Example {
            line,
            number,
            flags,
            input: lines[..separator].concat().replace('→', "\t"),
            expected: lines[separator + 1..].concat().replace('→', "\t"),
            expected_lines: line + separator + 1..line + lines.len(),
        }
    }

    pub fn id(&self) -> String {
        format!("example-{}", self.number)
    }

    fn args(&self) -> Result<ExampleArgs, String> {
        let args = shell_words::split(&self.flags).map_err(|e| e.to_string())?;
        ExampleArgs::try_parse_from(std::iter::once("comrak".into()).chain(args))
            .map_err(|e| e.to_string())
    }

    pub fn options(&self) -> Result<Options<'static>, String> {
        Ok(self.args()?.options.to_options())
    }

    pub fn render(&self) -> Result<String, String> {
        let mut out = match self.args()?.format {
            Format::Html => {
                markdown_to_html_with_plugins(&self.input, &self.options()?, &plugins())
            }
            Format::Xml => self.formatted(format_xml),
            Format::CommonMark => self.formatted(format_commonmark),
        };
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        Ok(out)
    }

    fn formatted(&self, formatter: Formatter) -> String {
        let options = self.options().unwrap();
        let arena = Arena::new();
        let document = parse_document(&arena, &self.input, &options);
        let mut out = String::new();
        formatter(document, &options, &mut out).unwrap();
        out
    }

    fn views(&self, invocation: &mut String) -> (String, String) {
        let views = [
            (
                "rendered",
                "",
                format!(
                    r#"<div class="example-rendered"><template shadowrootmode="open">
                        <link rel="stylesheet" href="/katex/katex.min.css">
                        <link rel="stylesheet" href="/reference.css">
                        <link rel="stylesheet" href="/syntax.css">
                        {}
                    </template></div>"#,
                    self.expected
                ),
            ),
            (
                "html",
                "",
                pre(&highlight("html", &visible_tabs(&self.expected))),
            ),
            (
                "commonmark",
                " -t commonmark",
                pre(&highlight(
                    "markdown",
                    &visible_tabs(&self.formatted(format_commonmark)),
                )),
            ),
            (
                "xml",
                " -t xml",
                pre(&highlight(
                    "xml",
                    &visible_tabs(&self.formatted(format_xml)),
                )),
            ),
        ];

        let mut tabs = String::new();
        let mut panes = String::new();
        for (i, (view, flag, body)) in views.iter().enumerate() {
            let hidden = if i == 0 { "" } else { " hidden" };
            if !flag.is_empty() {
                invocation.push_str(&format!(
                    r#"<span class="example-flag" data-view="{view}" hidden>{flag}</span>"#
                ));
            }
            tabs.push_str(&format!(
                r#"<button type="button" data-view="{view}" aria-pressed="{}">{view}</button>"#,
                i == 0
            ));
            panes.push_str(&format!(
                r#"<div class="example-view" data-view="{view}"{hidden}>{body}</div>"#
            ));
        }

        (
            format!(r#"<div class="example-tabs" hidden>{tabs}</div>"#),
            panes,
        )
    }

    fn html(&self) -> String {
        let mut invocation = String::from("$ comrak");
        if !self.flags.is_empty() {
            invocation.push(' ');
            invocation.push_str(&self.flags);
        }
        let mut invocation = escape(&invocation);
        let (tabs, panes) = match self.args().unwrap().format {
            Format::Html => self.views(&mut invocation),
            Format::Xml => (
                String::new(),
                pre(&highlight("xml", &visible_tabs(&self.expected))),
            ),
            Format::CommonMark => (
                String::new(),
                pre(&highlight("markdown", &visible_tabs(&self.expected))),
            ),
        };

        format!(
            r##"
            <div class="example" id="{id}">
                <div class="example-header">
                    <a class="example-number" href="#{id}">Example {number}</a>
                    <pre class="example-invocation"><code>{invocation}</code></pre>
                    {tabs}
                </div>

                <div class="example-panes">
                    <pre class="example-markdown"><code>{}</code></pre>
                    <div class="example-output">
                        {panes}
                    </div>
                </div>
            </div>"##,
            highlight("markdown", &visible_tabs(&self.input)),
            id = self.id(),
            number = self.number,
        )
    }
}

type Formatter = for<'a> fn(Node<'a>, &Options, &mut dyn std::fmt::Write) -> std::fmt::Result;

fn pre(code: &str) -> String {
    format!("<pre><code>{code}</code></pre>")
}

fn highlight(lang: &str, code: &str) -> String {
    let mut out = String::new();
    HIGHLIGHTER
        .write_highlighted(&mut out, &SyntaxHighlightMeta::new(lang, "", code))
        .unwrap();
    out
}

pub fn escape(text: &str) -> String {
    let mut out = String::new();
    comrak::html::escape(&mut out, text).unwrap();
    out
}
