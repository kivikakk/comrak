pub(crate) enum Scan<T> {
    Closed(T),
    Unclosed,
    Unopened,
}

impl<T> From<Option<T>> for Scan<T> {
    fn from(closer: Option<T>) -> Self {
        closer.map_or(Scan::Unclosed, Scan::Closed)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Unclosed(usize);

impl Default for Unclosed {
    fn default() -> Self {
        Unclosed(usize::MAX)
    }
}

impl Unclosed {
    pub(crate) fn from(self, opener: usize) -> bool {
        opener >= self.0
    }

    pub(crate) fn closer<T>(&mut self, opener: usize, scan: impl FnOnce() -> Scan<T>) -> Option<T> {
        if self.from(opener) {
            return None;
        }
        match scan() {
            Scan::Closed(closer) => Some(closer),
            Scan::Unclosed => {
                self.0 = opener;
                None
            }
            Scan::Unopened => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_again_after_closing() {
        let mut unclosed = Unclosed::default();
        let mut scans = 0;
        for opener in [0, 4] {
            let closer = unclosed.closer(opener, || {
                scans += 1;
                Scan::Closed(opener + 2)
            });
            assert_eq!(closer, Some(opener + 2));
        }
        assert_eq!(scans, 2);
    }

    #[test]
    fn scans_no_later_opener_once_unclosed() {
        let mut unclosed = Unclosed::default();
        let mut scans = 0;
        for opener in [3, 3, 7] {
            let closer = unclosed.closer(opener, || {
                scans += 1;
                Scan::<usize>::Unclosed
            });
            assert_eq!(closer, None);
        }
        assert_eq!(scans, 1);
        assert!(unclosed.from(3));
        assert!(!unclosed.from(2));
    }

    #[test]
    fn scans_earlier_opener_after_later_one_unclosed() {
        let mut unclosed = Unclosed::default();
        assert_eq!(unclosed.closer(5, || Scan::<usize>::Unclosed), None);
        assert_eq!(unclosed.closer(1, || Scan::Closed(3)), Some(3));
    }

    #[test]
    fn scans_again_after_no_opener() {
        let mut unclosed = Unclosed::default();
        assert_eq!(unclosed.closer(2, || Scan::<usize>::Unopened), None);
        assert_eq!(unclosed.closer(4, || Scan::Closed(6)), Some(6));
    }

    #[test]
    fn missing_closer_reads_as_unclosed() {
        let mut unclosed = Unclosed::default();
        assert_eq!(unclosed.closer(2, || None::<usize>.into()), None);
        assert!(unclosed.from(2));
    }
}
