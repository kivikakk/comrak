use arbitrary::Arbitrary;

/// Markdown input to the fuzzer. Based on previous quadratic parsing bugs, the
/// inputs which trigger quadratic parsing issues have common structures which is
/// represented by this enum.
#[derive(Arbitrary, Clone, Debug)]
pub enum Markdown {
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

    Triple {
        prefix: String,
        middle: String,
        suffix: String,
    },
}

impl Markdown {
    /// Expand the markdown input into a string of up to size `num_bytes`
    pub fn render(&self, num_bytes: usize) -> String {
        let output = match self {
            Markdown::Markdown { markdown } => {
                // Repeat `markdown` but avoiding truncating the output
                let iterations = num_bytes / markdown.len();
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
            Markdown::Triple {
                prefix,
                middle,
                suffix,
            } => {
                let iterations = num_bytes / (prefix.len() + middle.len() + suffix.len());
                [prefix, middle, suffix]
                    .iter()
                    .map(|part| part.repeat(iterations))
                    .collect()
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
    pub fn should_fuzz(&self) -> bool {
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
            Markdown::Triple {
                prefix,
                middle,
                suffix,
            } => {
                Markdown::should_fuzz_string(prefix)
                    && Markdown::should_fuzz_string(middle)
                    && Markdown::should_fuzz_string(suffix)
            }
        }
    }
}
