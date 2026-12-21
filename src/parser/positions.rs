#![expect(clippy::disallowed_types)]

use rustc_hash::FxHashSet;

#[derive(Default)]
pub(crate) struct PositionSet(FxHashSet<usize>);

impl PositionSet {
    pub(crate) fn contains(&self, position: usize) -> bool {
        self.0.contains(&position)
    }
}

impl Extend<usize> for PositionSet {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, positions: I) {
        self.0.extend(positions);
    }
}
