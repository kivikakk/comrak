#![feature(int_roundings)]
#![no_main]
use comrak::{
    markdown_to_commonmark, markdown_to_commonmark_xml, markdown_to_html, options, Options,
};
use comrak_fuzz::work::{self, Sample};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[cfg(not(instrumented))]
compile_error!(
    "the quadratic fuzz target counts work, not time: run it with `make fuzz-quadratic`"
);

// A fuzz target which discovers quadratic parsing and rendering behaviour in
// comrak. This works differently to regular fuzz targets. Instead of trying to
// uncover memory errors, it counts the work comrak does on fuzz inputs to
// infer if that work grows faster than the input does. If this is detected,
// the fuzz harness explicitly calls `panic`.
//
// Work is counted, not timed, so the same input always gives the same answer.
// Steps are the sum of the counters that `-C instrument-coverage` adds to
// every crate built for the fuzzer, and allocated bytes come from a counting
// global allocator; see `comrak_fuzz::work`. Work done inside the prebuilt
// standard library and libc (`str::find`, `memmove`) isn't counted.
//
// The algorithm is roughly:
// 1. Generate an input of N bytes, render it with comrak to HTML, CommonMark
//    and XML, and count the steps and allocated bytes each render took per
//    byte of input.
// 2. Double the input size to 2*N bytes and count again.
// 3. Compare the two sets of counts to determine if any of them grew per
//    byte, which means that work scales superlinearly.
// 4. Repeat up to 16*N to confirm that the same count keeps growing at every
//    doubling.

/// Markdown input to the fuzzer. Based on previous quadratic parsing bugs, the
/// inputs which trigger quadratic parsing issues have common structures which is
/// represented by this enum.
#[derive(Arbitrary, Debug)]
enum Markdown {
    // <markdown> - a literal markdown string repeated, e.g.
    // foo
    // foofoo
    // foofoofoo
    // foofoofoofoo
    #[allow(clippy::enum_variant_names)]
    Markdown {
        markdown: String,
    },

    // <prefix>*N + <markdown> + <suffix>*N - a piece of markdown surrounded by a prefix/suffix pair, e.g.
    // foo
    // {foo}
    // {{foo}}
    // {{{foo}}}
    Sandwich {
        prefix: String,
        markdown: String,
        suffix: String,
    },

    // <prefix>*0 + <markdown> + <prefix>*1 + <markdown> + <prefix>*2 + <markdown> + ..., e.g.
    // foo
    // - foo
    // - - foo
    // - - - foo
    Tree {
        prefix: String,
        markdown: String,
    },
}

impl Markdown {
    /// Expand the markdown input into a string of up to size `num_bytes`
    fn render(&self, num_bytes: usize) -> String {
        let output = match self {
            Markdown::Markdown { markdown } => {
                // Repeat `markdown` but avoiding truncating the output
                let iterations = num_bytes.div_floor(markdown.len());
                markdown.repeat(iterations)
            }
            Markdown::Sandwich {
                prefix,
                markdown,
                suffix,
            } => {
                let mut output = String::with_capacity(num_bytes);
                if markdown.len() <= num_bytes {
                    let mut iterations = 0;

                    // Calculate how many "iterations" can fit into a string of size `num_bytes`
                    loop {
                        let bytes_for_iteration = prefix.len() * (iterations + 1)
                            + markdown.len()
                            + suffix.len() * (iterations + 1);
                        if bytes_for_iteration > num_bytes {
                            break;
                        }
                        iterations += 1;
                    }

                    // Place the markdown in `output`
                    for _ in 0..iterations {
                        output.push_str(prefix)
                    }
                    output.push_str(markdown);
                    for _ in 0..iterations {
                        output.push_str(suffix)
                    }
                }
                output
            }
            Markdown::Tree { prefix, markdown } => {
                let mut output = String::with_capacity(num_bytes);
                if markdown.len() <= num_bytes {
                    let mut iterations = 0;

                    // Calculate how many "iterations" can fit into a string of size `num_bytes`
                    loop {
                        let bytes_for_iteration = prefix.len() * (iterations + 1) + markdown.len();
                        if bytes_for_iteration > num_bytes {
                            break;
                        }
                        iterations += 1;
                    }

                    // Place the markdown in `output`
                    for _ in 0..iterations {
                        output.push_str(prefix)
                    }
                    output.push_str(markdown);
                }
                output
            }
        };

        assert!(output.len() <= num_bytes);

        output
    }

    fn should_fuzz_string(s: &str) -> bool {
        if s.is_empty() {
            // Repeating a zero-length string is useless
            return false;
        }

        if s.len() > 128 {
            // Avoid large strings
            return false;
        }

        true
    }

    /// A filter to guiding the fuzzer. The fuzzer will skip any input which fails this predicate
    fn should_fuzz(&self) -> bool {
        match self {
            Markdown::Markdown { markdown } => Markdown::should_fuzz_string(markdown),
            Markdown::Sandwich {
                prefix,
                markdown,
                suffix,
            } => {
                Markdown::should_fuzz_string(prefix)
                    && Markdown::should_fuzz_string(markdown)
                    && Markdown::should_fuzz_string(suffix)
            }
            Markdown::Tree { prefix, markdown } => {
                Markdown::should_fuzz_string(prefix) && Markdown::should_fuzz_string(markdown)
            }
        }
    }
}

#[derive(Arbitrary, Debug)]
struct FuzzOptions {
    extension: FuzzExtensionOptions,
    parse: FuzzParseOptions,
    render: FuzzRenderOptions,
}

impl FuzzOptions {
    fn to_options(&self) -> Options<'_> {
        Options::builder()
            .extension(self.extension.to_options())
            .parse(self.parse.to_options())
            .render(self.render.to_options())
            .build()
    }
}

#[derive(Arbitrary, Debug)]
struct FuzzExtensionOptions {
    strikethrough: bool,
    table: bool,
    grid_table: bool,
    autolink: bool,
    tasklist: bool,
    superscript: bool,
    footnotes: bool,
    description_lists: bool,
    multiline_block_quotes: bool,
    math_dollars: bool,
    math_dollars_block: bool,
    math_code: bool,
    shortcodes: bool,
    wikilinks_title_after_pipe: bool,
    wikilinks_title_before_pipe: bool,
    underline: bool,
    spoiler: bool,
    greentext: bool,
    alerts: bool,
    ofm_callouts: bool,
    inline_footnotes: bool,
}

impl FuzzExtensionOptions {
    fn to_options(&self) -> options::Extension<'_> {
        options::Extension::builder()
            .strikethrough(self.strikethrough)
            .table(self.table)
            .grid_table(self.grid_table)
            .autolink(self.autolink)
            .tasklist(self.tasklist)
            .superscript(self.superscript)
            .footnotes(self.footnotes)
            .inline_footnotes(self.inline_footnotes)
            .description_lists(self.description_lists)
            .multiline_block_quotes(self.multiline_block_quotes)
            .math_dollars(self.math_dollars)
            .math_dollars_block(self.math_dollars_block)
            .math_code(self.math_code)
            .shortcodes(self.shortcodes)
            .wikilinks_title_after_pipe(self.wikilinks_title_after_pipe)
            .wikilinks_title_before_pipe(self.wikilinks_title_before_pipe)
            .underline(self.underline)
            .spoiler(self.spoiler)
            .greentext(self.greentext)
            .alerts(self.alerts)
            .ofm_callouts(self.ofm_callouts)
            .build()
    }
}

#[derive(Arbitrary, Debug)]
struct FuzzParseOptions {
    smart: bool,
    relaxed_tasklist_matching: bool,
    relaxed_autolinks: bool,
}

impl FuzzParseOptions {
    fn to_options(&self) -> options::Parse<'_> {
        options::Parse::builder()
            .smart(self.smart)
            .relaxed_tasklist_matching(self.relaxed_tasklist_matching)
            .relaxed_autolinks(self.relaxed_autolinks)
            .build()
    }
}

#[derive(Arbitrary, Debug)]
struct FuzzRenderOptions {
    hardbreaks: bool,
    github_pre_lang: bool,
    full_info_string: bool,
    width: usize,
    r#unsafe: bool,
    escape: bool,
    list_style: options::ListStyleType,
    alert_style: options::AlertStyleType,
    sourcepos: bool,
    escaped_char_spans: bool,
}

impl FuzzRenderOptions {
    fn to_options(&self) -> options::Render {
        options::Render::builder()
            .hardbreaks(self.hardbreaks)
            .github_pre_lang(self.github_pre_lang)
            .full_info_string(self.full_info_string)
            .width(self.width)
            .r#unsafe(self.r#unsafe)
            .escape(self.escape)
            .list_style(self.list_style)
            .alert_style(self.alert_style)
            .sourcepos(self.sourcepos)
            .escaped_char_spans(self.escaped_char_spans)
            .build()
    }
}

/// The input to the fuzzer, which is a combination of parser options and
/// markdown input. This allows us to fuzz the markdown input with different
/// parsing options.
#[derive(Arbitrary, Debug)]
struct Input {
    options: FuzzOptions,
    markdown: Markdown,
}

type Render = fn(&str, &Options) -> String;

const RENDERS: [Render; 3] = [
    markdown_to_html,
    markdown_to_commonmark,
    markdown_to_commonmark_xml,
];

fuzz_target!(|input: Input| {
    if !input.markdown.should_fuzz() {
        return;
    }

    let options = input.options.to_options();

    let superlinear = work::superlinear(|num_bytes| {
        let markdown = input.markdown.render(num_bytes);

        // `should_fuzz` will guarantee that we generate non-empty inputs
        assert!(markdown.len() > 1);

        Sample {
            bytes: markdown.len(),
            work: RENDERS
                .iter()
                .map(|render| work::measure(|| render(&markdown, &options)))
                .collect(),
        }
    });

    if let Some(samples) = superlinear {
        println!("{:#?}", samples);
        // This is printed by default when the crash is first found but not when
        // reproducing the crash, which is annoying. Explicitly print it
        println!("{:#?}", input);
        panic!()
    }
});
