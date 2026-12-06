//! Classification of frames from the metrics of the links between them.
//!
//! A link is bad when any of its metrics reaches Exclude and weak when two or
//! more reach Suspect. Frames are nodes and the links that are not bad, of
//! span up to 3, are edges. The longest path through the frames in order is
//! the consistent chain, so a bad frame is told from its bad neighbour: the
//! pair around it still matches. Frames off the chain are excluded.

use super::{Level, MetricValue};

/// The longest gap between two frames a link may span.
pub const MAX_SPAN: usize = 3;

/// The metrics of the link from frame `from` to frame `to` (`from < to`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkMetrics {
    pub from: usize,
    pub to: usize,
    pub metrics: Vec<MetricValue>,
}

impl LinkMetrics {
    fn count(&self, level: Level) -> usize {
        self.metrics.iter().filter(|m| m.level == level).count()
    }

    fn is_bad(&self) -> bool {
        self.count(Level::Exclude) > 0
    }

    fn is_weak(&self) -> bool {
        !self.is_bad() && self.count(Level::Suspect) >= 2
    }

    /// The metrics that are not Ok, worst first.
    fn failing(&self) -> Vec<MetricValue> {
        let mut v: Vec<MetricValue> = self
            .metrics
            .iter()
            .filter(|m| m.level != Level::Ok)
            .copied()
            .collect();
        v.sort_by_key(|m| std::cmp::Reverse(m.level));
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameClass {
    Included,
    Suspect,
    Excluded,
}

/// A frame's class and the metric values that decided it.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameVerdict {
    pub class: FrameClass,
    pub deciding: Vec<MetricValue>,
}

/// Best chain ending at a frame: its length, weak links, and predecessor.
#[derive(Clone, Copy)]
struct Reach {
    len: usize,
    weak: usize,
    prev: Option<usize>,
}

impl Reach {
    /// Whether this chain beats `other`: longer, and with fewer weak links when equally long.
    fn beats(&self, other: &Reach) -> bool {
        (self.len, std::cmp::Reverse(self.weak)) > (other.len, std::cmp::Reverse(other.weak))
    }
}

/// The links measured between `frame_count` frames, and the classification they decide.
pub struct FrameClassifier<'a> {
    /// Every measured link, in the indices of the frames.
    links: &'a [LinkMetrics],
    /// How many frames there are.
    frame_count: usize,
}

impl<'a> FrameClassifier<'a> {
    /// Classifies `n` frames from the links measured between them. Frames that
    /// no link of the chain reaches are excluded, so a frame with no links at all
    /// (it could not be decoded) is excluded when `n > 1`.
    pub fn classify(links: &'a [LinkMetrics], n: usize) -> Vec<FrameVerdict> {
        let classifier = FrameClassifier {
            links,
            frame_count: n,
        };
        let reach = classifier.reach_table();
        let chain = Self::chain(&reach);
        let mut verdicts = classifier.chain_verdicts(&chain);
        classifier.attribute_excluded(&mut verdicts);
        verdicts
    }

    /// The links from frame `i` to frame `j`.
    fn link_of(&self, i: usize, j: usize) -> impl Iterator<Item = &'a LinkMetrics> {
        self.links.iter().filter(move |l| l.from == i && l.to == j)
    }

    /// Whether the link from `i` to `j` exists and none of its measurements is bad.
    fn usable(&self, i: usize, j: usize) -> bool {
        let mut found = self.link_of(i, j).peekable();
        found.peek().is_some() && found.all(|l| !l.is_bad())
    }

    /// Whether a link from `i` to `j` is weak.
    fn weak(&self, i: usize, j: usize) -> bool {
        self.link_of(i, j).any(LinkMetrics::is_weak)
    }

    /// For every frame, the best chain that ends at it.
    fn reach_table(&self) -> Vec<Reach> {
        let frame_count = self.frame_count;
        let mut reach: Vec<Reach> = Vec::with_capacity(frame_count);
        for j in 0..frame_count {
            let mut best = Reach {
                len: 1,
                weak: 0,
                prev: None,
            };
            for (i, r) in reach.iter().enumerate().skip(j.saturating_sub(MAX_SPAN)) {
                if !self.usable(i, j) {
                    continue;
                }
                let via = Reach {
                    len: r.len + 1,
                    weak: r.weak + usize::from(self.weak(i, j)),
                    prev: Some(i),
                };
                if via.beats(&best) {
                    best = via;
                }
            }
            reach.push(best);
        }
        reach
    }

    /// The frames of the best chain, in order, followed back from its end.
    fn chain(reach: &[Reach]) -> Vec<usize> {
        let mut chain = Vec::new();
        if let Some(end) =
            (0..reach.len()).reduce(|a, b| if reach[b].beats(&reach[a]) { b } else { a })
        {
            let mut at = Some(end);
            while let Some(k) = at {
                chain.push(k);
                at = reach[k].prev;
            }
        }
        chain.reverse();
        chain
    }

    /// The verdicts of the frames on `chain`: included, or suspect when a weak
    /// link touches them. Frames off the chain start as excluded.
    fn chain_verdicts(&self, chain: &[usize]) -> Vec<FrameVerdict> {
        let mut verdicts: Vec<FrameVerdict> = (0..self.frame_count)
            .map(|_| FrameVerdict {
                class: FrameClass::Excluded,
                deciding: Vec::new(),
            })
            .collect();
        for pair in chain.windows(2) {
            for l in self.link_of(pair[0], pair[1]).filter(|l| l.is_weak()) {
                for k in [pair[0], pair[1]] {
                    verdicts[k].deciding.extend(l.failing());
                }
            }
        }
        for &k in chain {
            let v = &mut verdicts[k];
            v.class = if v.deciding.is_empty() {
                FrameClass::Included
            } else {
                FrameClass::Suspect
            };
        }
        verdicts
    }

    /// Gives every excluded frame the failing metrics of the least bad of the
    /// bad links that touch it.
    fn attribute_excluded(&self, verdicts: &mut [FrameVerdict]) {
        for (k, v) in verdicts.iter_mut().enumerate() {
            if v.class != FrameClass::Excluded {
                continue;
            }
            let best = self
                .links
                .iter()
                .filter(|l| (l.from == k || l.to == k) && l.is_bad())
                .min_by_key(|l| {
                    (
                        l.count(Level::Exclude),
                        l.count(Level::Suspect),
                        l.to - l.from,
                    )
                });
            if let Some(l) = best {
                v.deciding = l.failing();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outlier::Metric;

    use FrameClass::{Excluded as X, Included as I, Suspect as S};

    /// Builders of the link sets the classification tests classify.
    struct Scenarios;

    impl Scenarios {
        /// A measurement of `level`.
        fn metric(level: Level) -> MetricValue {
            MetricValue {
                metric: Metric::Inliers,
                value: 0.0,
                level,
            }
        }

        /// Every link of span up to 3 among `n` frames, with the level `f` gives it.
        fn links(n: usize, f: impl Fn(usize, usize) -> Vec<Level>) -> Vec<LinkMetrics> {
            let mut out = Vec::new();
            for i in 0..n {
                for j in i + 1..(i + 1 + MAX_SPAN).min(n) {
                    out.push(LinkMetrics {
                        from: i,
                        to: j,
                        metrics: f(i, j).into_iter().map(Self::metric).collect(),
                    });
                }
            }
            out
        }

        /// The classes of `v`, in order.
        fn classes(v: &[FrameVerdict]) -> Vec<FrameClass> {
            v.iter().map(|x| x.class).collect()
        }

        /// Links touching any of `bad` are bad, the others are good.
        fn with_bad(bad: &'static [usize]) -> impl Fn(usize, usize) -> Vec<Level> {
            move |i, j| {
                if bad.contains(&i) || bad.contains(&j) {
                    vec![Level::Exclude]
                } else {
                    vec![Level::Ok]
                }
            }
        }
    }

    #[test]
    fn all_good_links_make_all_included() {
        let v =
            FrameClassifier::classify(&Scenarios::links(6, |_, _| vec![Level::Ok, Level::Ok]), 6);
        assert_eq!(Scenarios::classes(&v), vec![I; 6]);
        assert!(v.iter().all(|x| x.deciding.is_empty()));
        // One frame has no neighbour to compare with.
        assert_eq!(
            Scenarios::classes(&FrameClassifier::classify(&[], 1)),
            vec![I]
        );
    }

    #[test]
    fn single_bad_frame_mid_stack_is_excluded_and_neighbours_kept() {
        let v = FrameClassifier::classify(&Scenarios::links(7, Scenarios::with_bad(&[3])), 7);
        assert_eq!(Scenarios::classes(&v), vec![I, I, I, X, I, I, I]);
        // The deciding values are the failing metrics of a link of the bad frame.
        assert_eq!(v[3].deciding.len(), 1);
        assert_eq!(v[3].deciding[0].level, Level::Exclude);
    }

    #[test]
    fn bad_first_or_last_frame_is_attributed_correctly() {
        let v = FrameClassifier::classify(&Scenarios::links(5, Scenarios::with_bad(&[0])), 5);
        assert_eq!(Scenarios::classes(&v), vec![X, I, I, I, I]);
        let v = FrameClassifier::classify(&Scenarios::links(5, Scenarios::with_bad(&[4])), 5);
        assert_eq!(Scenarios::classes(&v), vec![I, I, I, I, X]);
        // Both ends at once.
        let v = FrameClassifier::classify(&Scenarios::links(6, Scenarios::with_bad(&[0, 5])), 6);
        assert_eq!(Scenarios::classes(&v), vec![X, I, I, I, I, X]);
    }

    #[test]
    fn two_consecutive_bad_frames_are_both_excluded() {
        let v = FrameClassifier::classify(&Scenarios::links(8, Scenarios::with_bad(&[3, 4])), 8);
        assert_eq!(Scenarios::classes(&v), vec![I, I, I, X, X, I, I, I]);
        // Two separate bad frames too.
        let v = FrameClassifier::classify(&Scenarios::links(8, Scenarios::with_bad(&[2, 5])), 8);
        assert_eq!(Scenarios::classes(&v), vec![I, I, X, I, I, X, I, I]);
    }

    #[test]
    fn weak_links_make_frames_suspect() {
        // Frames 2 and 3 are joined by a weak link (two Suspect metrics); the
        // single Suspect metric elsewhere does not make a link weak.
        let v = FrameClassifier::classify(
            &Scenarios::links(6, |i, j| match (i, j) {
                (2, 3) => vec![Level::Suspect, Level::Suspect],
                (0, 1) => vec![Level::Suspect, Level::Ok],
                _ => vec![Level::Ok],
            }),
            6,
        );
        assert_eq!(Scenarios::classes(&v), vec![I, I, S, S, I, I]);
        assert_eq!(v[2].deciding.len(), 2);
        assert!(v[2].deciding.iter().all(|m| m.level == Level::Suspect));
        // A weak link is not bad: nothing is excluded however weak.
        let v = FrameClassifier::classify(&Scenarios::links(4, |_, _| vec![Level::Suspect; 4]), 4);
        assert_eq!(Scenarios::classes(&v), vec![S; 4]);
    }
}
