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

pub fn measure<T>(f: impl FnOnce() -> T) -> Work {
    let before = Work::so_far();
    black_box(f());
    let after = Work::so_far();

    Work {
        steps: after.steps - before.steps,
        allocated: after.allocated - before.allocated,
    }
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
    let mut samples = vec![sample(BASE_BYTES)];
    let mut growing = vec![true; samples[0].costs_per_byte().count()];

    for doubling in 1..=DOUBLINGS {
        let next = sample(BASE_BYTES << doubling);
        let costs = samples[doubling - 1]
            .costs_per_byte()
            .zip(next.costs_per_byte());

        for (growing, (last, next)) in growing.iter_mut().zip(costs) {
            *growing &= next >= last * MIN_GROWTH;
        }
        if !growing.contains(&true) {
            return None;
        }

        samples.push(next);
    }

    Some(samples)
}

const BASE_BYTES: usize = 1024;
const DOUBLINGS: usize = 4;
const MIN_GROWTH: f64 = 1.05;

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
