#![no_main]

use comrak::{parse_document, Arena};
use comrak_fuzz::roundtrip;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|markdown: &str| {
    let options = roundtrip::options();
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    let reading = roundtrip::read_back(&arena, root, &options);

    if let Some([written, read]) = reading.strict_html(&options) {
        assert_eq!(read, written, "{:?}", reading.commonmark);
    }
});
