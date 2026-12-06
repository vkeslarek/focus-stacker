//! Classification of frames from the metrics of the links between them.
//!
//! A link is bad when any of its metrics reaches Exclude and weak when two or
//! more reach Suspect. Frames are nodes and the links that are not bad, of
//! span up to 3, are edges. The longest path through the frames in order is
//! the consistent chain, so a bad frame is told from its bad neighbour: the
//! pair around it still matches. Frames off the chain are excluded.

use super::{Level, MetricValue};

/// The longest gap between two frames a link may span.
pub const MAXIMUM_SPAN: usize = 3;

/// The metrics of the link from frame `from` to frame `to` (`from < to`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkMetrics {
    /// The earlier frame of the link.
    pub from: usize,
    /// The later frame of the link.
    pub to: usize,
    /// The measured values of the link, with their levels.
    pub metrics: Vec<MetricValue>,
}

impl LinkMetrics {
    /// How many metrics of the link have `level`.
    fn count(&self, level: Level) -> usize {
        self.metrics
            .iter()
            .filter(|metric| metric.level == level)
            .count()
    }

    /// Whether any metric of the link reached Exclude.
    fn is_bad(&self) -> bool {
        self.count(Level::Exclude) > 0
    }

    /// Whether the link is not bad but has two or more Suspect metrics.
    fn is_weak(&self) -> bool {
        !self.is_bad() && self.count(Level::Suspect) >= 2
    }

    /// The metrics that are not Ok, worst first.
    fn failing(&self) -> Vec<MetricValue> {
        let mut failures: Vec<MetricValue> = self
            .metrics
            .iter()
            .filter(|metric| metric.level != Level::Ok)
            .copied()
            .collect();
        failures.sort_by_key(|metric| std::cmp::Reverse(metric.level));
        failures
    }
}

/// The verdict on one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameClass {
    /// The frame is used.
    Included,
    /// The frame is used, but flagged for the user to check.
    Suspect,
    /// The frame is left out of the blend.
    Excluded,
}

/// A frame's class and the metric values that decided it.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameVerdict {
    /// The class of the frame.
    pub class: FrameClass,
    /// The metric values that decided the class.
    pub deciding: Vec<MetricValue>,
}

/// Best chain ending at a frame: its length, weak links, and predecessor.
#[derive(Clone, Copy)]
struct Reach {
    length: usize,
    weak: usize,
    previous: Option<usize>,
}

impl Reach {
    /// Whether this chain beats `other`: longer, and with fewer weak links when equally long.
    fn beats(&self, other: &Reach) -> bool {
        (self.length, std::cmp::Reverse(self.weak)) > (other.length, std::cmp::Reverse(other.weak))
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
    /// Classifies `frame_total` frames from the links measured between them. Frames that
    /// no link of the chain reaches are excluded, so a frame with no links at all
    /// (it could not be decoded) is excluded when `n > 1`.
    pub fn classify(links: &'a [LinkMetrics], frame_total: usize) -> Vec<FrameVerdict> {
        let classifier = FrameClassifier {
            links,
            frame_count: frame_total,
        };
        let reach = classifier.reach_table();
        let chain = Self::chain(&reach);
        let mut verdicts = classifier.chain_verdicts(&chain);
        classifier.attribute_excluded(&mut verdicts);
        verdicts
    }

    /// The links from frame `from` to frame `to`.
    fn link_of(&self, from: usize, to: usize) -> impl Iterator<Item = &'a LinkMetrics> {
        self.links
            .iter()
            .filter(move |link| link.from == from && link.to == to)
    }

    /// Whether the link from `from` to `to` exists and none of its measurements is bad.
    fn usable(&self, from: usize, to: usize) -> bool {
        let mut found = self.link_of(from, to).peekable();
        found.peek().is_some() && found.all(|link| !link.is_bad())
    }

    /// Whether a link from `from` to `to` is weak.
    fn weak(&self, from: usize, to: usize) -> bool {
        self.link_of(from, to).any(LinkMetrics::is_weak)
    }

    /// For every frame, the best chain that ends at it.
    fn reach_table(&self) -> Vec<Reach> {
        let frame_count = self.frame_count;
        let mut reach: Vec<Reach> = Vec::with_capacity(frame_count);
        for to in 0..frame_count {
            let mut best = Reach {
                length: 1,
                weak: 0,
                previous: None,
            };
            for (from, reached) in reach
                .iter()
                .enumerate()
                .skip(to.saturating_sub(MAXIMUM_SPAN))
            {
                if !self.usable(from, to) {
                    continue;
                }
                let via = Reach {
                    length: reached.length + 1,
                    weak: reached.weak + usize::from(self.weak(from, to)),
                    previous: Some(from),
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
        if let Some(end) = (0..reach.len()).reduce(|first, second| {
            if reach[second].beats(&reach[first]) {
                second
            } else {
                first
            }
        }) {
            let mut at = Some(end);
            while let Some(frame) = at {
                chain.push(frame);
                at = reach[frame].previous;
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
            for link in self.link_of(pair[0], pair[1]).filter(|link| link.is_weak()) {
                for frame in [pair[0], pair[1]] {
                    verdicts[frame].deciding.extend(link.failing());
                }
            }
        }
        for &frame in chain {
            let verdict = &mut verdicts[frame];
            verdict.class = if verdict.deciding.is_empty() {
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
        for (frame, verdict) in verdicts.iter_mut().enumerate() {
            if verdict.class != FrameClass::Excluded {
                continue;
            }
            let best = self
                .links
                .iter()
                .filter(|link| (link.from == frame || link.to == frame) && link.is_bad())
                .min_by_key(|link| {
                    (
                        link.count(Level::Exclude),
                        link.count(Level::Suspect),
                        link.to - link.from,
                    )
                });
            if let Some(link) = best {
                verdict.deciding = link.failing();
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

        /// Every link of span up to 3 among `frame_total` frames, with the level `levels` gives it.
        fn links(
            frame_total: usize,
            levels: impl Fn(usize, usize) -> Vec<Level>,
        ) -> Vec<LinkMetrics> {
            let mut out = Vec::new();
            for from in 0..frame_total {
                for to in from + 1..(from + 1 + MAXIMUM_SPAN).min(frame_total) {
                    out.push(LinkMetrics {
                        from,
                        to,
                        metrics: levels(from, to).into_iter().map(Self::metric).collect(),
                    });
                }
            }
            out
        }

        /// The classes of `verdicts`, in order.
        fn classes(verdicts: &[FrameVerdict]) -> Vec<FrameClass> {
            verdicts.iter().map(|x| x.class).collect()
        }

        /// Links touching any of `bad` are bad, the others are good.
        fn with_bad(bad: &'static [usize]) -> impl Fn(usize, usize) -> Vec<Level> {
            move |from, to| {
                if bad.contains(&from) || bad.contains(&to) {
                    vec![Level::Exclude]
                } else {
                    vec![Level::Ok]
                }
            }
        }
    }

    /// Frames joined by good links are all included, and a single frame is included.
    #[test]
    fn all_good_links_make_all_included() {
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(6, |_, _| vec![Level::Ok, Level::Ok]), 6);
        assert_eq!(Scenarios::classes(&verdicts), vec![I; 6]);
        assert!(verdicts.iter().all(|x| x.deciding.is_empty()));
        // One frame has no neighbour to compare with.
        assert_eq!(
            Scenarios::classes(&FrameClassifier::classify(&[], 1)),
            vec![I]
        );
    }

    /// A single bad frame in the middle of the stack is excluded and its neighbours are kept.
    #[test]
    fn single_bad_frame_in_the_middle_of_the_stack_is_excluded_and_neighbours_kept() {
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(7, Scenarios::with_bad(&[3])), 7);
        assert_eq!(Scenarios::classes(&verdicts), vec![I, I, I, X, I, I, I]);
        // The deciding values are the failing metrics of a link of the bad frame.
        assert_eq!(verdicts[3].deciding.len(), 1);
        assert_eq!(verdicts[3].deciding[0].level, Level::Exclude);
    }

    /// A bad first or last frame is the one excluded, not its neighbour.
    #[test]
    fn bad_first_or_last_frame_is_attributed_correctly() {
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(5, Scenarios::with_bad(&[0])), 5);
        assert_eq!(Scenarios::classes(&verdicts), vec![X, I, I, I, I]);
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(5, Scenarios::with_bad(&[4])), 5);
        assert_eq!(Scenarios::classes(&verdicts), vec![I, I, I, I, X]);
        // Both ends at once.
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(6, Scenarios::with_bad(&[0, 5])), 6);
        assert_eq!(Scenarios::classes(&verdicts), vec![X, I, I, I, I, X]);
    }

    /// Two bad frames next to each other are both excluded, and so are two separate ones.
    #[test]
    fn two_consecutive_bad_frames_are_both_excluded() {
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(8, Scenarios::with_bad(&[3, 4])), 8);
        assert_eq!(Scenarios::classes(&verdicts), vec![I, I, I, X, X, I, I, I]);
        // Two separate bad frames too.
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(8, Scenarios::with_bad(&[2, 5])), 8);
        assert_eq!(Scenarios::classes(&verdicts), vec![I, I, X, I, I, X, I, I]);
    }

    /// The two frames of a weak link are suspect, and a single Suspect metric does not make a link
    /// weak.
    #[test]
    fn weak_links_make_frames_suspect() {
        // Frames 2 and 3 are joined by a weak link (two Suspect metrics); the
        // single Suspect metric elsewhere does not make a link weak.
        let verdicts = FrameClassifier::classify(
            &Scenarios::links(6, |from, to| match (from, to) {
                (2, 3) => vec![Level::Suspect, Level::Suspect],
                (0, 1) => vec![Level::Suspect, Level::Ok],
                _ => vec![Level::Ok],
            }),
            6,
        );
        assert_eq!(Scenarios::classes(&verdicts), vec![I, I, S, S, I, I]);
        assert_eq!(verdicts[2].deciding.len(), 2);
        assert!(
            verdicts[2]
                .deciding
                .iter()
                .all(|metric| metric.level == Level::Suspect)
        );
        // A weak link is not bad: nothing is excluded however weak.
        let verdicts =
            FrameClassifier::classify(&Scenarios::links(4, |_, _| vec![Level::Suspect; 4]), 4);
        assert_eq!(Scenarios::classes(&verdicts), vec![S; 4]);
    }
}
