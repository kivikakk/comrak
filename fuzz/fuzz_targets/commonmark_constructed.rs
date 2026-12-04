#![no_main]

use comrak::{parse_document, Arena};
use comrak_fuzz::roundtrip;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    poisons: Vec<(u8, &'a str)>,
    markdown: &'a str,
}

fuzz_target!(|input: Input| {
    let options = roundtrip::options();
    let arena = Arena::new();
    let root = parse_document(&arena, input.markdown, &options);
    roundtrip::poison(root, &input.poisons);

    let reading = roundtrip::read_back(&arena, root, &options);

    assert_eq!(reading.escalation(), None, "{:?}", reading.commonmark);
});
