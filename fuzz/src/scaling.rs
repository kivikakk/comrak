use crate::shape::Markdown;
use crate::work::{self, Sample};
use comrak::{format_commonmark, format_html, format_xml, parse_document, Arena, Node, Options};
use std::fmt::{self, Write};

type Format = fn(Node<'_>, &Options, &mut dyn Write) -> fmt::Result;

const FORMATS: [Format; 3] = [format_html, format_commonmark, format_xml];

pub fn superlinear(markdown: &Markdown, options: &Options) -> Option<Vec<Sample>> {
    work::superlinear(|num_bytes| {
        let markdown = markdown.render(num_bytes);

        // `should_fuzz` will guarantee that we generate non-empty inputs
        assert!(markdown.len() > 1);

        let arena = Arena::new();
        let (root, parse) = work::measure(|| parse_document(&arena, &markdown, options));
        let formats = FORMATS.iter().map(|format| {
            let (_, work) = work::measure(|| {
                let mut output = String::new();
                format(root, options, &mut output).unwrap();
                output
            });
            work
        });

        Sample {
            bytes: markdown.len(),
            work: std::iter::once(parse).chain(formats).collect(),
        }
    })
}
