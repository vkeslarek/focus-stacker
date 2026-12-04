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

fn better(a: &Reach, b: &Reach) -> bool {
    (a.len, std::cmp::Reverse(a.weak)) > (b.len, std::cmp::Reverse(b.weak))
}

/// Classifies `n` frames from the links measured between them. Frames that
/// no link of the chain reaches are excluded, so a frame with no links at all
/// (it could not be decoded) is excluded when `n > 1`.
pub fn classify(links: &[LinkMetrics], n: usize) -> Vec<FrameVerdict> {
    let link_of = |i: usize, j: usize| links.iter().filter(move |l| l.from == i && l.to == j);
    let usable = |i: usize, j: usize| {
        let mut found = link_of(i, j).peekable();
        found.peek().is_some() && found.all(|l| !l.is_bad())
    };
    let weak = |i: usize, j: usize| link_of(i, j).any(LinkMetrics::is_weak);

    let mut reach: Vec<Reach> = Vec::with_capacity(n);
    for j in 0..n {
        let mut best = Reach {
            len: 1,
            weak: 0,
            prev: None,
        };
        for (i, r) in reach.iter().enumerate().skip(j.saturating_sub(MAX_SPAN)) {
            if !usable(i, j) {
                continue;
            }
            let via = Reach {
                len: r.len + 1,
                weak: r.weak + usize::from(weak(i, j)),
                prev: Some(i),
            };
            if better(&via, &best) {
                best = via;
            }
        }
        reach.push(best);
    }
    let mut chain = Vec::new();
    if let Some(end) = (0..n).reduce(|a, b| if better(&reach[b], &reach[a]) { b } else { a }) {
        let mut at = Some(end);
        while let Some(k) = at {
            chain.push(k);
            at = reach[k].prev;
        }
    }
    chain.reverse();

    let mut verdicts: Vec<FrameVerdict> = (0..n)
        .map(|_| FrameVerdict {
            class: FrameClass::Excluded,
            deciding: Vec::new(),
        })
        .collect();
    for pair in chain.windows(2) {
        for l in link_of(pair[0], pair[1]).filter(|l| l.is_weak()) {
            for k in [pair[0], pair[1]] {
                verdicts[k].deciding.extend(l.failing());
            }
        }
    }
    for &k in &chain {
        let v = &mut verdicts[k];
        v.class = if v.deciding.is_empty() {
            FrameClass::Included
        } else {
            FrameClass::Suspect
        };
    }
    for (k, v) in verdicts.iter_mut().enumerate() {
        if v.class != FrameClass::Excluded {
            continue;
        }
        // The least bad of the bad links that touch the frame.
        let best = links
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
    verdicts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outlier::Metric;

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
                    metrics: f(i, j).into_iter().map(metric).collect(),
                });
            }
        }
        out
    }

    fn classes(v: &[FrameVerdict]) -> Vec<FrameClass> {
        v.iter().map(|x| x.class).collect()
    }

    use FrameClass::{Excluded as X, Included as I, Suspect as S};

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

    #[test]
    fn all_good_links_make_all_included() {
        let v = classify(&links(6, |_, _| vec![Level::Ok, Level::Ok]), 6);
        assert_eq!(classes(&v), vec![I; 6]);
        assert!(v.iter().all(|x| x.deciding.is_empty()));
        // One frame has no neighbour to compare with.
        assert_eq!(classes(&classify(&[], 1)), vec![I]);
    }

    #[test]
    fn single_bad_frame_mid_stack_is_excluded_and_neighbours_kept() {
        let v = classify(&links(7, with_bad(&[3])), 7);
        assert_eq!(classes(&v), vec![I, I, I, X, I, I, I]);
        // The deciding values are the failing metrics of a link of the bad frame.
        assert_eq!(v[3].deciding.len(), 1);
        assert_eq!(v[3].deciding[0].level, Level::Exclude);
    }

    #[test]
    fn bad_first_or_last_frame_is_attributed_correctly() {
        let v = classify(&links(5, with_bad(&[0])), 5);
        assert_eq!(classes(&v), vec![X, I, I, I, I]);
        let v = classify(&links(5, with_bad(&[4])), 5);
        assert_eq!(classes(&v), vec![I, I, I, I, X]);
        // Both ends at once.
        let v = classify(&links(6, with_bad(&[0, 5])), 6);
        assert_eq!(classes(&v), vec![X, I, I, I, I, X]);
    }

    #[test]
    fn two_consecutive_bad_frames_are_both_excluded() {
        let v = classify(&links(8, with_bad(&[3, 4])), 8);
        assert_eq!(classes(&v), vec![I, I, I, X, X, I, I, I]);
        // Two separate bad frames too.
        let v = classify(&links(8, with_bad(&[2, 5])), 8);
        assert_eq!(classes(&v), vec![I, I, X, I, I, X, I, I]);
    }

    #[test]
    fn weak_links_make_frames_suspect() {
        // Frames 2 and 3 are joined by a weak link (two Suspect metrics); the
        // single Suspect metric elsewhere does not make a link weak.
        let v = classify(
            &links(6, |i, j| match (i, j) {
                (2, 3) => vec![Level::Suspect, Level::Suspect],
                (0, 1) => vec![Level::Suspect, Level::Ok],
                _ => vec![Level::Ok],
            }),
            6,
        );
        assert_eq!(classes(&v), vec![I, I, S, S, I, I]);
        assert_eq!(v[2].deciding.len(), 2);
        assert!(v[2].deciding.iter().all(|m| m.level == Level::Suspect));
        // A weak link is not bad: nothing is excluded however weak.
        let v = classify(&links(4, |_, _| vec![Level::Suspect; 4]), 4);
        assert_eq!(classes(&v), vec![S; 4]);
    }
}
