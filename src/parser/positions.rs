#![expect(clippy::disallowed_types)]

use rustc_hash::FxHashMap;
#[cfg(feature = "attributes")]
use rustc_hash::FxHashSet;

#[derive(Default)]
pub(crate) struct PositionMap<V>(FxHashMap<usize, V>);

impl<V> PositionMap<V> {
    pub(crate) fn insert(&mut self, position: usize, value: V) {
        self.0.insert(position, value);
    }

    pub(crate) fn get(&self, position: usize) -> Option<&V> {
        self.0.get(&position)
    }
}

#[cfg(feature = "attributes")]
#[derive(Default)]
pub(crate) struct PositionSet(FxHashSet<usize>);

#[cfg(feature = "attributes")]
impl PositionSet {
    pub(crate) fn contains(&self, position: usize) -> bool {
        self.0.contains(&position)
    }
}

#[cfg(feature = "attributes")]
impl Extend<usize> for PositionSet {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, positions: I) {
        self.0.extend(positions);
    }
}
