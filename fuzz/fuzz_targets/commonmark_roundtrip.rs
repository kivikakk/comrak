#![no_main]

use comrak::{parse_document, Arena};
use comrak_fuzz::roundtrip;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (u16, &str)| {
    let (selector, markdown) = input;
    let options = roundtrip::variant(selector);
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    let reading = roundtrip::read_back(&arena, root, &options);

    if let Some([written, read]) = reading.strict_html(&options) {
        assert_eq!(read, written, "{selector:#x} {:?}", reading.commonmark);
    }
});
