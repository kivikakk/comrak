use arbitrary::{Arbitrary, Unstructured};
use comrak::Options;
use comrak_fuzz::scaling;
use comrak_fuzz::shape::Markdown;
use comrak_fuzz::sourcepos::options;
use std::env;
use std::process::{Command, Stdio};
use std::thread;

#[cfg(not(instrumented))]
compile_error!("these tests count work: run them with `make fuzz-test`");

const TOKENS: &[&str] = &[
    "a",
    " ",
    "\n",
    "\n\n",
    "\t",
    "    ",
    "\\",
    "é",
    "*",
    "**",
    "_",
    "~",
    "~~",
    "^",
    "=",
    "==",
    "+",
    "++",
    "||",
    "$",
    "$$",
    "`",
    "``",
    "\"",
    "'",
    "[",
    "]",
    "![",
    "(",
    ")",
    "](",
    "<",
    ">",
    "&",
    ":",
    "!",
    "{",
    "}",
    "|",
    "[[",
    "]]",
    "[^",
    "^[",
    "%%",
    "#",
    "-",
    ".",
    "/",
    "@",
    ";",
    "<!--",
    "-->",
    "<a",
    "</a>",
    "<A ",
    "<%",
    "%>",
    "<%!--",
    "--%>",
    "<?",
    "<![CDATA[",
    "://",
    "www.",
    "http://a",
    "&#",
    "&amp;",
    "> ",
    "- ",
    "1. ",
    "# ",
    "```",
    "~~~",
    "---",
    "===",
    ": ",
    ">>>",
    ":::",
    "|-",
    "[a]:",
    "[^a]:",
    "- [ ] ",
    "+-",
    "<div>",
    "{.a",
    "k=",
];

const CONTAINERS: &[&str] = &[">", "> ", "- ", "1. ", "    ", ">>>\n", ":::d\n"];

const FAMILIES: &[(&str, &[&str])] = &[
    ("emphasis", &["*", "_", "a", " "]),
    ("smart punctuation", &["\"", "'", "a", " "]),
    ("dashes and ellipses", &["-", ".", "a", " "]),
    ("links", &["[", "]", "(", ")", "a"]),
    ("images", &["![", "](", ")", "a"]),
    ("reference definitions", &["[", "]:", "a", "\n"]),
    ("code spans", &["`", "a", " ", "\n"]),
    ("dollar math", &["$", "`", "a", " "]),
    ("latex math", &["\\(", "\\)", "a", " "]),
    ("inline html", &["<", ">", "/", "a"]),
    ("html comments", &["<!--", "-->", "a", "\n"]),
    ("html blocks", &["<div>", "</div>", "a", "\n"]),
    ("autolinks", &["www.", "://", "a", ".", "_"]),
    ("email autolinks", &["@", ".", "a", "-"]),
    ("entities", &["&", "#", ";", "a"]),
    ("escapes", &["\\", "*", "a", "\n"]),
    ("block quotes and lists", &[">", "- ", "a", "\n"]),
    ("ordered lists and tasks", &["1. ", "[ ] ", "a", "\n"]),
    ("atx headings", &["#", " ", "a", "\n"]),
    ("setext headings", &["=", "-", "a", "\n"]),
    ("fences", &["```", "~~~", "a", "\n"]),
    ("indentation", &["\t", " ", "a", "\n"]),
    ("tables", &["|", "-", "a", "\n"]),
    ("grid tables", &["+", "-", "|", "\n"]),
    ("grid table rows", &["+-+\n", "+=+\n", "|a|\n", "\n"]),
    ("footnotes", &["[^a]", "[^a]:", "a", "\n"]),
    ("inline footnotes", &["^[", "]", "[", "a"]),
    ("strikethrough and scripts", &["~", "^", "a", " "]),
    ("highlight, insert and spoiler", &["=", "+", "|", "a"]),
    ("wikilinks", &["[[", "]]", "|", "a"]),
    ("description lists and shortcodes", &[":", "a", " ", "\n"]),
    (
        "directives and multiline quotes",
        &[":::", ">>>", "a", "\n"],
    ),
    ("alerts and callouts", &["> ", "[!note]", "a", "\n"]),
    ("comments and block ids", &["%%", "^", "a", "\n"]),
    ("front matter", &["---", ":", "a", "\n"]),
    ("attributes", &["{", "}", ".a", "k="]),
    ("heex expressions", &["{", "}", "\"", "a"]),
    ("heex tags", &["<A", "</A>", ">", " "]),
    ("heex directives", &["<%", "%>", "<%!--", "--%>"]),
    ("multibyte text", &["é", "中", "*", " "]),
];

const NESTS: &[(&str, &str)] = &[
    ("*a **b ", "c** d*"),
    ("_a __b ", "c__ d_"),
    ("~~a ~b ", "c~ d~~"),
    ("==a ++b ", "c++ d=="),
    ("*a ||b ", "c|| d*"),
    ("*a ^b ", "c^ d*"),
    ("[a ", "b](u)"),
    ("![a ", "b](u)"),
    ("[[a ", "b]]"),
    ("^[a ", "b]"),
    ("*a <A> ", "</A> b*"),
    ("<A>\n", "</A>\n"),
    ("> ", "\n"),
    ("- ", "\n"),
    (">>>\n", ">>>\n"),
    (":::d\n", ":::\n"),
];

const SUBSETS: u64 = 8;

const DEPTH: usize = 3;

fn units(tokens: &[&str]) -> Vec<String> {
    let mut units = vec![];
    let mut longest = vec![String::new()];
    for _ in 0..DEPTH {
        longest = longest
            .iter()
            .flat_map(|unit| tokens.iter().map(move |token| format!("{unit}{token}")))
            .collect();
        units.extend(longest.iter().cloned());
    }
    units
}

fn sandwich(prefix: &str, suffix: &str) -> Markdown {
    Markdown::Sandwich {
        prefix: prefix.to_string(),
        markdown: "a".to_string(),
        suffix: suffix.to_string(),
    }
}

fn tree(prefix: &str, markdown: &str) -> Markdown {
    Markdown::Tree {
        prefix: prefix.to_string(),
        markdown: markdown.to_string(),
    }
}

fn pairs() -> Vec<Markdown> {
    let mut shapes = vec![];
    for (index, first) in TOKENS.iter().enumerate() {
        for second in &TOKENS[index..] {
            shapes.push(Markdown::Markdown {
                markdown: format!("{first}{second}"),
            });
        }
        for second in TOKENS {
            shapes.push(sandwich(first, second));
            shapes.push(tree(first, second));
        }
    }
    shapes
}

fn families() -> Vec<Markdown> {
    let mut shapes = vec![];
    for (_, tokens) in FAMILIES {
        let units = units(tokens);
        for first in &units {
            shapes.push(Markdown::Markdown {
                markdown: first.clone(),
            });
            for container in CONTAINERS {
                shapes.push(sandwich(container, first));
                shapes.push(tree(container, first));
            }
            for second in &units {
                shapes.push(sandwich(first, second));
            }
        }
    }
    shapes
}

fn triples() -> Vec<Markdown> {
    let mut shapes = vec![];
    for (prefix, suffix) in NESTS {
        for token in TOKENS {
            for middle in [
                format!("{token}\n"),
                format!("{token}a\n"),
                format!("a{token} "),
            ] {
                shapes.push(Markdown::Triple {
                    prefix: prefix.to_string(),
                    middle,
                    suffix: suffix.to_string(),
                });
            }
        }
    }
    shapes
}

static ONES: [u8; 4096] = [0xff; 4096];

fn everything() -> Options<'static> {
    let mut options = Options::arbitrary(&mut Unstructured::new(&ONES)).unwrap();
    assert!(options.extension.table && options.parse.smart && options.render.sourcepos);

    options.extension.header_id_prefix = Some("user-content-".to_string());
    options.extension.front_matter_delimiter = Some("---".to_string());
    options.parse.default_info_string = Some("rust".to_string());
    options.render.width = 20;
    options.render.ol_width = 4;
    options.render.experimental_minimize_commonmark = false;
    options
}

type Sets = Vec<(String, Options<'static>)>;

fn sweeps() -> Vec<(Vec<Markdown>, Sets)> {
    let composites: Sets = options::composite_names()
        .into_iter()
        .map(|name| (name.to_string(), options::named(name)))
        .collect();
    let everything = ("everything".to_string(), everything());
    let subsets: Sets = (0..SUBSETS)
        .map(options::subset)
        .map(|(toggles, options)| (toggles.join(","), options))
        .collect();

    vec![
        (
            pairs(),
            composites.into_iter().chain([everything.clone()]).collect(),
        ),
        (
            families(),
            vec![("cm".to_string(), options::named("cm")), everything],
        ),
        (triples(), subsets),
    ]
}

fn shard(index: usize, count: usize) {
    for (shapes, sets) in sweeps() {
        for shape in shapes.iter().skip(index).step_by(count) {
            for (name, options) in &sets {
                if scaling::superlinear(shape, options).is_some() {
                    println!("[{name}] {shape:?}");
                }
            }
        }
    }
}

fn main() {
    if let Ok(shard_of) = env::var("SCALING_SHARD") {
        let (index, count) = shard_of.split_once('/').unwrap();
        return shard(index.parse().unwrap(), count.parse().unwrap());
    }

    let count = thread::available_parallelism().unwrap().get();
    let shards: Vec<_> = (0..count)
        .map(|index| {
            Command::new(env::current_exe().unwrap())
                .env("SCALING_SHARD", format!("{index}/{count}"))
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let superlinear: String = shards
        .into_iter()
        .map(|shard| {
            let output = shard.wait_with_output().unwrap();
            assert!(output.status.success());
            String::from_utf8(output.stdout).unwrap()
        })
        .collect();

    assert!(
        superlinear.is_empty(),
        "comrak's work grows faster than its input on:\n{}",
        superlinear
    );
}
