use comrak::{markdown_to_html, Options};
use comrak_fuzz::work::{self, Sample, Work};
use std::hint::black_box;

#[cfg(not(instrumented))]
compile_error!("these tests count work: run them with `make fuzz-test`");

fn rescanning(len: usize, scan: impl Fn(&str) -> bool) -> Work {
    let haystack = "a".repeat(len);
    work::measure(|| {
        (0..haystack.len())
            .filter(|&start| scan(black_box(&haystack[start..])))
            .count()
    })
}

fn scan(haystack: &str) -> bool {
    haystack.bytes().any(|byte| byte == b'x')
}

fn quadruples(scan: impl Fn(&str) -> bool) -> bool {
    let (smaller, larger) = (rescanning(4096, &scan), rescanning(8192, &scan));
    larger.steps > smaller.steps * 3
}

fn counts_next_to_nothing_for_nothing() {
    assert!(work::measure(|| ()).steps < 100);
}

fn counts_allocated_bytes() {
    let work = work::measure(|| {
        let mut bytes = Vec::<u8>::with_capacity(1000);
        bytes.reserve_exact(3000);
        bytes
    });

    assert_eq!(work.allocated, 3000);
}

fn counts_steps_of_loops_in_this_crate() {
    assert!(quadruples(scan));
}

fn counts_steps_in_comrak() {
    let render = |repeats| {
        let markdown = "Lorem *ipsum* [dolor](sit) `amet`.\n".repeat(repeats);
        work::measure(|| markdown_to_html(&markdown, &Options::default()))
    };

    render(1);

    assert!(render(128).steps > render(64).steps * 3 / 2);
}

fn counts_the_same_work_the_same() {
    assert_eq!(rescanning(4096, scan), rescanning(4096, scan));
}

fn sampling(work: impl Fn(usize) -> Work) -> impl FnMut(usize) -> Sample {
    move |bytes| Sample {
        bytes,
        work: vec![work(bytes)],
    }
}

fn finds_linear_work_linear() {
    let linear = sampling(|bytes| work::measure(|| scan(&"a".repeat(bytes))));

    assert!(work::superlinear(linear).is_none());
}

fn finds_quadratic_steps_superlinear() {
    let quadratic = sampling(|bytes| rescanning(bytes, scan));

    assert!(work::superlinear(quadratic).is_some());
}

fn finds_quadratic_allocation_superlinear() {
    let quadratic = sampling(|bytes| work::measure(|| vec!["a".repeat(bytes); bytes / 64]));

    assert!(work::superlinear(quadratic).is_some());
}

fn finds_linear_work_among_quadratic_work_superlinear() {
    let mixed = |bytes| Sample {
        bytes,
        work: vec![
            work::measure(|| scan(&"a".repeat(bytes))),
            rescanning(bytes, scan),
        ],
    };

    assert!(work::superlinear(mixed).is_some());
}

fn main() {
    counts_next_to_nothing_for_nothing();
    counts_allocated_bytes();
    counts_steps_of_loops_in_this_crate();
    counts_steps_in_comrak();
    counts_the_same_work_the_same();
    finds_linear_work_linear();
    finds_quadratic_steps_superlinear();
    finds_quadratic_allocation_superlinear();
    finds_linear_work_among_quadratic_work_superlinear();
}
