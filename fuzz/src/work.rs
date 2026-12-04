#![coverage(off)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::slice;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub steps: u64,
    pub allocated: u64,
}

impl Work {
    fn so_far() -> Work {
        Work {
            steps: steps(),
            allocated: ALLOCATED.load(Ordering::Relaxed),
        }
    }
}

pub fn measure<T>(f: impl FnOnce() -> T) -> (T, Work) {
    let before = Work::so_far();
    let result = black_box(f());
    let after = Work::so_far();

    (
        result,
        Work {
            steps: after.steps - before.steps,
            allocated: after.allocated - before.allocated,
        },
    )
}

#[derive(Debug)]
pub struct Sample {
    pub bytes: usize,
    pub work: Vec<Work>,
}

impl Sample {
    fn costs_per_byte(&self) -> impl Iterator<Item = f64> + '_ {
        self.work
            .iter()
            .flat_map(|work| [work.steps, work.allocated])
            .map(move |count| count as f64 / self.bytes as f64)
    }
}

pub fn superlinear(mut sample: impl FnMut(usize) -> Sample) -> Option<Vec<Sample>> {
    let mut samples = vec![];
    let mut costs: Vec<Vec<f64>> = vec![];

    for doubling in 0..=DOUBLINGS {
        let sample = sample(BASE_BYTES << doubling);

        costs.resize(sample.costs_per_byte().count(), vec![]);
        for (costs, cost) in costs.iter_mut().zip(sample.costs_per_byte()) {
            costs.push(cost);
        }
        if !costs.iter().any(|costs| grows(costs)) {
            return None;
        }

        samples.push(sample);
    }

    costs
        .iter()
        .any(|costs| grows(costs) && keeps_growing(costs))
        .then_some(samples)
}

fn grows(costs: &[f64]) -> bool {
    costs
        .windows(2)
        .all(|costs| costs[1] > costs[0] * MIN_GROWTH)
}

fn keeps_growing(costs: &[f64]) -> bool {
    match costs {
        [.., before, middle, last] => last - middle >= (middle - before) * MIN_SUSTAINED,
        _ => unreachable!(),
    }
}

const BASE_BYTES: usize = 1024;
const DOUBLINGS: usize = 4;
const MIN_GROWTH: f64 = 1.05;
const MIN_SUSTAINED: f64 = 0.75;

static ALLOCATED: AtomicU64 = AtomicU64::new(0);

extern "C" {
    fn __llvm_profile_begin_counters() -> *const u64;
    fn __llvm_profile_end_counters() -> *const u64;
}

fn steps() -> u64 {
    let counters = unsafe {
        let begin = __llvm_profile_begin_counters();
        let end = __llvm_profile_end_counters();
        slice::from_raw_parts(begin, end.offset_from(begin) as usize)
    };
    let len = counters.len();

    let mut steps = 0u64;
    let mut index = 0;
    while index < len {
        steps += counters[index];
        index += 1;
    }
    steps
}

struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.fetch_add(
            new_size.saturating_sub(layout.size()) as u64,
            Ordering::Relaxed,
        );
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
