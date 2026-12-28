#![cfg(feature = "grid_table")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt;

use comrak::{Arena, Options, format_commonmark, parse_document};

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

struct Counting;

impl Counting {
    fn record(change: isize) {
        let live = LIVE.get() + change;
        LIVE.set(live);
        PEAK.set(PEAK.get().max(live));
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::record(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        Self::record(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn peak_during(f: impl FnOnce()) -> usize {
    let before = LIVE.get();
    PEAK.set(before);
    f();
    (PEAK.get() - before) as usize
}

struct Length(usize);

impl fmt::Write for Length {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0 += s.len();
        Ok(())
    }
}

#[test]
fn grid_table_commonmark_is_not_held_in_memory() {
    let n = 600;
    let input = format!(
        "{}\n\n+---+\n|[r]|\n{}\n[r]: {}\n",
        "b".repeat(50_000),
        "+---+\n".repeat(n),
        "u".repeat(n)
    );
    let mut options = Options::default();
    options.extension.grid_table = true;
    let arena = Arena::new();
    let root = parse_document(&arena, &input, &options);

    let mut output = Length(0);
    let peak = peak_during(|| format_commonmark(root, &options, &mut output).unwrap());

    assert!(output.0 > 10 * input.len());
    assert!(
        peak < output.0,
        "peak of {peak} bytes writing {} bytes",
        output.0
    );
}
