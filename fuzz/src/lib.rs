#![cfg_attr(instrumented, feature(coverage_attribute))]

pub mod sourcepos;
#[cfg(instrumented)]
pub mod work;
