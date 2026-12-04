#![no_main]
use comrak::Options;
use comrak_fuzz::scaling;
use comrak_fuzz::shape::Markdown;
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
// 1. Generate an input of N bytes, parse it with Comrak and format the result
//    as HTML, CommonMark and XML, and count the steps and allocated bytes
//    each of those four took per byte of input.
// 2. Double the input size to 2*N bytes and count again.
// 3. Compare the two sets of counts to determine if any of them grew per
//    byte, which means that work scales superlinearly.
// 4. Repeat up to 16*N to confirm that the same count keeps growing at every
//    doubling, and that its growth isn't levelling off, as it would when a
//    limit (such as the maximum nesting depth) starts to apply.

/// The input to the fuzzer, which is a combination of parser options and
/// markdown input. This allows us to fuzz the markdown input with different
/// parsing options.
#[derive(Arbitrary, Debug)]
struct Input<'a> {
    options: Options<'a>,
    markdown: Markdown,
}

fuzz_target!(|input: Input| {
    if !input.markdown.should_fuzz() {
        return;
    }

    let mut options = input.options.clone();
    options.render.experimental_minimize_commonmark = false;

    if let Some(samples) = scaling::superlinear(&input.markdown, &options) {
        println!("{:#?}", samples);
        // This is printed by default when the crash is first found but not when
        // reproducing the crash, which is annoying. Explicitly print it
        println!("{:#?}", input);
        panic!()
    }
});
