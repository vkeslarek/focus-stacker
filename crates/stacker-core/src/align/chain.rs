//! Turns the pairwise links of a stack into one transform per frame and picks
//! the reference frame (A9).

use super::model::{Point, Transform};
use crate::image::Size;
use crate::{Error, Result};

/// `transform` maps pixel coordinates of frame `from` to those of frame `to`.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub transform: Transform,
}

#[derive(Clone, Debug)]
pub struct ChainSolution {
    /// The frame with the narrowest field of view.
    pub reference: usize,
    /// Per frame, the transform from reference pixel coordinates to the
    /// frame's own; `None` for a frame no link connects to the reference's
    /// group of frames.
    pub transforms: Vec<Option<Transform>>,
}

/// Turns the links of a stack into one transform per frame.
pub struct ChainSolver;

impl ChainSolver {
    // SPEC_DEVIATION: `solve` takes the frame sizes instead of a frame count.
    // Reason: the field of view of a frame depends on its pixel size, and frames of
    // one stack may differ in size; the count is `sizes.len()`.
    /// The transform of every frame to the coordinates of the reference frame, the one with the
    /// narrowest field of view, from the pairwise `links`.
    pub fn solve(links: &[Link], sizes: &[Size]) -> Result<ChainSolution> {
        let n = sizes.len();
        if n == 0 {
            return Err(Error::Invalid("no frames to chain".into()));
        }
        if links
            .iter()
            .any(|l| l.from >= n || l.to >= n || l.from == l.to)
        {
            return Err(Error::Invalid("link between invalid frames".into()));
        }
        let members = Self::largest_component(links, n);
        let origin = members[0];
        let similar = links
            .iter()
            .filter(|l| members.contains(&l.from))
            .all(|l| Self::is_similarity(&l.transform));
        // Transforms taking the coordinates of `origin` to those of each frame.
        let absolute = if similar {
            Self::adjust_similarities(links, n, &members, origin)?
        } else {
            Self::compose_along_tree(links, n, origin)
        };
        let reference = members
            .iter()
            .copied()
            .min_by(|&i, &j| {
                Self::footprint(&absolute[i], sizes[i])
                    .total_cmp(&Self::footprint(&absolute[j], sizes[j]))
            })
            .unwrap_or(origin);
        let to_reference = absolute[reference]
            .as_ref()
            .and_then(|t| t.try_inverse())
            .ok_or_else(|| Error::Invalid("singular reference transform".into()))?;
        let transforms = absolute
            .iter()
            .map(|t| t.as_ref().map(|t| t.compose(&to_reference)))
            .collect();
        Ok(ChainSolution {
            reference,
            transforms,
        })
    }

    /// Frames of the biggest connected group, in index order.
    fn largest_component(links: &[Link], n: usize) -> Vec<usize> {
        let mut sets = DisjointSets::new(n);
        for l in links {
            let (a, b) = (sets.find(l.from), sets.find(l.to));
            sets.label[a.max(b)] = a.min(b);
        }
        let roots: Vec<usize> = (0..n).map(|i| sets.find(i)).collect();
        let size_of = |r: usize| roots.iter().filter(|&&x| x == r).count();
        let best = (0..n)
            .max_by_key(|&i| (size_of(roots[i]), std::cmp::Reverse(roots[i])))
            .unwrap_or(0);
        (0..n).filter(|&i| roots[i] == roots[best]).collect()
    }

    /// Whether `t` is a similarity: no perspective terms, equal scales, opposite shears.
    fn is_similarity(t: &Transform) -> bool {
        let m = &t.0;
        let s = m[0][0].hypot(m[1][0]).max(1e-12);
        m[2][0].abs() < 1e-9
            && m[2][1].abs() < 1e-9
            && (m[2][2] - 1.0).abs() < 1e-9
            && (m[0][0] - m[1][1]).abs() < 1e-6 * s
            && (m[0][1] + m[1][0]).abs() < 1e-6 * s
    }

    /// Area of the frame's rectangle seen in the coordinates of the origin frame.
    fn footprint(t: &Option<Transform>, size: Size) -> f64 {
        let Some(inv) = t.as_ref().and_then(|t| t.try_inverse()) else {
            return f64::INFINITY;
        };
        let (w, h) = (size.width as f64, size.height as f64);
        let q: Vec<Point> = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .iter()
            .map(|&(x, y)| inv.apply(Point::new(x, y)))
            .collect();
        (0..4)
            .map(|i| q[i].x * q[(i + 1) % 4].y - q[(i + 1) % 4].x * q[i].y)
            .sum::<f64>()
            .abs()
            / 2.0
    }

    /// Least squares over all links in (log scale, angle, translation).
    ///
    /// A similarity is `z -> c z + t` with `c = exp(u)` for the complex `u =
    /// log scale + i angle`. Frame `k` has `A_k = (c_k, t_k)` with the origin
    /// frame fixed at the identity; a link `i -> j` says `u_j - u_i = u_ij` and
    /// `t_j - c_ij t_i = t_ij`. The first set is linear in the `u`; with the `c_ij`
    /// it implies, the second is linear in the `t`.
    fn adjust_similarities(
        links: &[Link],
        n: usize,
        members: &[usize],
        origin: usize,
    ) -> Result<Vec<Option<Transform>>> {
        let unknowns: Vec<usize> = members.iter().copied().filter(|&k| k != origin).collect();
        let scales_and_angles = Self::solve_scales_and_angles(links, n, members, &unknowns)?;
        let t = Self::solve_translations(links, members, &unknowns, &scales_and_angles)?;
        let mut out = vec![None; n];
        out[origin] = Some(Transform::identity());
        for (idx, &k) in unknowns.iter().enumerate() {
            out[k] = Some(Transform::similarity(
                scales_and_angles[k].0.exp(),
                scales_and_angles[k].1,
                t[2 * idx],
                t[2 * idx + 1],
            ));
        }
        Ok(out)
    }

    /// The position of frame `k` among the unknowns, if it is one.
    fn slot(unknowns: &[usize], k: usize) -> Option<usize> {
        unknowns.iter().position(|&u| u == k)
    }

    /// The (log scale, angle) of every frame: the unknowns solved from the links, zero for the
    /// origin and for frames outside the component.
    fn solve_scales_and_angles(
        links: &[Link],
        frame_count: usize,
        members: &[usize],
        unknowns: &[usize],
    ) -> Result<Vec<(f64, f64)>> {
        let m = unknowns.len();
        let mut u = vec![(0.0, 0.0); frame_count];
        if m > 0 {
            let measured: Vec<_> = links
                .iter()
                .filter(|l| members.contains(&l.from))
                .map(|l| {
                    let (s, r, _, _) = l.transform.decompose();
                    (l, s.ln(), r)
                })
                .collect();
            let mut ata = vec![vec![0.0; m]; m];
            let (mut bs, mut br) = (vec![0.0; m], vec![0.0; m]);
            // One matrix, two right-hand sides.
            for &(l, ls, rot) in &measured {
                let mut terms = Vec::new();
                if let Some(j) = Self::slot(unknowns, l.to) {
                    terms.push((j, 1.0));
                }
                if let Some(i) = Self::slot(unknowns, l.from) {
                    terms.push((i, -1.0));
                }
                let mut dummy = vec![0.0; m];
                LinearSystem::add_equation(&mut ata, &mut dummy, &terms, 0.0);
                for &(i, v) in &terms {
                    bs[i] += v * ls;
                    br[i] += v * rot;
                }
            }
            let ls = LinearSystem::solve_dense(ata.clone(), bs)?;
            let rot = LinearSystem::solve_dense(ata, br)?;
            for (idx, &k) in unknowns.iter().enumerate() {
                u[k] = (ls[idx], rot[idx]);
            }
        }
        Ok(u)
    }

    /// The translations of the unknown frames, two per frame, given the scales and angles `u`.
    fn solve_translations(
        links: &[Link],
        members: &[usize],
        unknowns: &[usize],
        scales_and_angles: &[(f64, f64)],
    ) -> Result<Vec<f64>> {
        let unknown_count = unknowns.len();
        // Linear part of the adjusted link i -> j: exp(u_j - u_i).
        let linear = |i: usize, j: usize| {
            let (ls, rot) = (
                scales_and_angles[j].0 - scales_and_angles[i].0,
                scales_and_angles[j].1 - scales_and_angles[i].1,
            );
            let s = ls.exp();
            (s * rot.cos(), s * rot.sin())
        };
        let mut ata = vec![vec![0.0; 2 * unknown_count]; 2 * unknown_count];
        let mut atb = vec![0.0; 2 * unknown_count];
        for l in links.iter().filter(|l| members.contains(&l.from)) {
            let (a, b) = linear(l.from, l.to);
            let (tx, ty) = (l.transform.0[0][2], l.transform.0[1][2]);
            let (j, i) = (Self::slot(unknowns, l.to), Self::slot(unknowns, l.from));
            // x row: t_j.x - (a t_i.x - b t_i.y) = tx; y row: t_j.y - (b t_i.x + a t_i.y) = ty.
            let mut rx = Vec::new();
            let mut ry = Vec::new();
            if let Some(j) = j {
                rx.push((2 * j, 1.0));
                ry.push((2 * j + 1, 1.0));
            }
            if let Some(i) = i {
                rx.push((2 * i, -a));
                rx.push((2 * i + 1, b));
                ry.push((2 * i, -b));
                ry.push((2 * i + 1, -a));
            }
            LinearSystem::add_equation(&mut ata, &mut atb, &rx, tx);
            LinearSystem::add_equation(&mut ata, &mut atb, &ry, ty);
        }
        if unknown_count > 0 {
            LinearSystem::solve_dense(ata, atb)
        } else {
            Ok(Vec::new())
        }
    }

    /// Composes links along a breadth-first tree from `origin`, preferring links
    /// between neighbouring frames; no adjustment.
    fn compose_along_tree(links: &[Link], n: usize, origin: usize) -> Vec<Option<Transform>> {
        let mut out: Vec<Option<Transform>> = vec![None; n];
        out[origin] = Some(Transform::identity());
        let mut order: Vec<&Link> = links.iter().collect();
        order.sort_by_key(|l| l.from.abs_diff(l.to));
        let mut queue = std::collections::VecDeque::from([(origin, Transform::identity())]);
        while let Some((i, a_i)) = queue.pop_front() {
            for l in &order {
                let (next, step) = if l.from == i {
                    (l.to, Some(l.transform))
                } else if l.to == i {
                    (l.from, l.transform.try_inverse())
                } else {
                    continue;
                };
                if out[next].is_none()
                    && let Some(step) = step
                {
                    let composed = step.compose(&a_i);
                    out[next] = Some(composed);
                    queue.push_back((next, composed));
                }
            }
        }
        out
    }
}

/// Union-find over the frames: the label of each frame points toward its group's root.
struct DisjointSets {
    label: Vec<usize>,
}

impl DisjointSets {
    /// `count` frames, each in a group of its own.
    fn new(count: usize) -> Self {
        Self {
            label: (0..count).collect(),
        }
    }

    /// The root of the group of `x`, flattening the path on the way.
    fn find(&mut self, mut x: usize) -> usize {
        while self.label[x] != x {
            self.label[x] = self.label[self.label[x]];
            x = self.label[x];
        }
        x
    }
}

/// Dense linear systems: building normal equations and solving them.
struct LinearSystem;

impl LinearSystem {
    /// Solves `a x = b` by Gaussian elimination with partial pivoting.
    fn solve_dense(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>> {
        let n = b.len();
        for col in 0..n {
            let pivot = (col..n)
                .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
                .unwrap_or(col);
            if a[pivot][col].abs() < 1e-12 {
                return Err(Error::Invalid(
                    "the links do not determine the frames".into(),
                ));
            }
            a.swap(col, pivot);
            b.swap(col, pivot);
            for row in col + 1..n {
                let f = a[row][col] / a[col][col];
                if f != 0.0 {
                    for k in col..n {
                        a[row][k] -= f * a[col][k];
                    }
                    b[row] -= f * b[col];
                }
            }
        }
        let mut x = vec![0.0; n];
        for row in (0..n).rev() {
            let tail: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
            x[row] = (b[row] - tail) / a[row][row];
        }
        Ok(x)
    }

    /// Accumulates `rowᵀ row` and `rowᵀ rhs` into the normal equations.
    fn add_equation(ata: &mut [Vec<f64>], atb: &mut [f64], terms: &[(usize, f64)], rhs: f64) {
        for &(i, vi) in terms {
            atb[i] += vi * rhs;
            for &(j, vj) in terms {
                ata[i][j] += vi * vj;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::synth::{ImageMetrics, RandomTransforms};

    /// Size of the test frames.
    const SIZE: Size = Size {
        width: 2000,
        height: 1333,
    };

    /// Links and truths the chain tests build.
    struct ChainScenes;

    impl ChainScenes {
        /// Reference-to-frame transforms of frames seen through `truth`; the link
        /// `i -> j` is exact.
        fn exact_link(truth: &[Transform], i: usize, j: usize) -> Link {
            Link {
                from: i,
                to: j,
                transform: truth[j].compose(&truth[i].inverse()),
            }
        }

        /// The index of the frame with the largest scale.
        fn narrowest(truth: &[Transform]) -> usize {
            (0..truth.len())
                .max_by(|&a, &b| truth[a].decompose().0.total_cmp(&truth[b].decompose().0))
                .unwrap()
        }

        /// Asserts that each transform of `sol` matches `truth` within `tol` at the frame corners.
        fn assert_matches(sol: &ChainSolution, truth: &[Transform], tol: f64) {
            let r = &truth[sol.reference];
            for (k, t) in sol.transforms.iter().enumerate() {
                let want = truth[k].compose(&r.inverse());
                let err = ImageMetrics::corner_error(t.as_ref().unwrap(), &want, SIZE);
                assert!(err < tol, "frame {k}: corner error {err}");
            }
        }

        /// The link `i -> j` of `truth` with a little deterministic noise.
        fn noisy_link(truth: &[Transform], i: usize, j: usize, noise: &mut Noise) -> Link {
            let exact = ChainScenes::exact_link(truth, i, j);
            let err = Transform::translation(0.4 * noise.next(), 0.4 * noise.next()).compose(
                &Transform::similarity(
                    1.0 + 0.0004 * noise.next(),
                    0.0003 * noise.next(),
                    0.0,
                    0.0,
                ),
            );
            Link {
                transform: err.compose(&exact.transform),
                ..exact
            }
        }
    }

    #[test]
    fn chain_composes_links_to_reference() {
        let truth = RandomTransforms::similarities(6, 5, 1.0..=1.05, 1.0, 50.0, SIZE);
        // Neighbour links only, in mixed directions.
        let links: Vec<Link> = (0..5)
            .map(|i| {
                if i % 2 == 0 {
                    ChainScenes::exact_link(&truth, i, i + 1)
                } else {
                    ChainScenes::exact_link(&truth, i + 1, i)
                }
            })
            .collect();
        let sol = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        assert_eq!(sol.reference, ChainScenes::narrowest(&truth));
        ChainScenes::assert_matches(&sol, &truth, 1e-6);
        assert_eq!(
            sol.transforms[sol.reference].unwrap().0,
            Transform::identity().0
        );
        // Perspective links compose without adjustment.
        let persp: Vec<Transform> = truth
            .iter()
            .enumerate()
            .map(|(k, t)| {
                Transform([
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [1e-5 * k as f64, 0.0, 1.0],
                ])
                .compose(t)
            })
            .collect();
        let links: Vec<Link> = (0..5)
            .map(|i| ChainScenes::exact_link(&persp, i, i + 1))
            .collect();
        let sol = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        let r = sol.reference;
        for (k, t) in sol.transforms.iter().enumerate() {
            let want = persp[k].compose(&persp[r].inverse());
            let err = ImageMetrics::corner_error(t.as_ref().unwrap(), &want, SIZE);
            assert!(err < 1e-6, "frame {k}: {err}");
        }
    }

    #[test]
    fn reference_is_narrowest_field_of_view() {
        let scale = |s: f64| Transform::similarity(s, 0.0, 0.0, 0.0);
        let truth = [scale(1.0), scale(1.03), scale(1.01)];
        let links: Vec<Link> = (0..2)
            .map(|i| ChainScenes::exact_link(&truth, i, i + 1))
            .collect();
        let sol = ChainSolver::solve(&links, &[SIZE; 3]).unwrap();
        assert_eq!(sol.reference, 1);
        // Every other frame maps into the reference with scale >= 1.
        for t in sol.transforms.iter().flatten() {
            assert!(t.inverse().decompose().0 >= 1.0 - 1e-12);
        }
        // A frame with fewer pixels at the same scale sees less of the scene.
        let small = Size {
            width: 1000,
            height: 667,
        };
        let sol = ChainSolver::solve(&links, &[SIZE, SIZE, small]).unwrap();
        assert_eq!(sol.reference, 2);
        // A frame with half the pixels chains with its own relative scale.
        let truth = [scale(1.0), scale(0.5)];
        let half = Size {
            width: 1000,
            height: 666,
        };
        let sol =
            ChainSolver::solve(&[ChainScenes::exact_link(&truth, 0, 1)], &[SIZE, half]).unwrap();
        let ratio =
            sol.transforms[0].unwrap().decompose().0 / sol.transforms[1].unwrap().decompose().0;
        assert!((ratio - 2.0).abs() < 1e-9);
    }

    /// Deterministic noise in [-1, 1).
    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
        }
    }

    #[test]
    fn skip_links_reduce_accumulated_drift() {
        let n = 30;
        let truth = RandomTransforms::similarities(n, 77, 1.0..=1.05, 1.0, 50.0, SIZE);
        let mut noise = Noise(12345);
        let neighbours: Vec<Link> = (0..n - 1)
            .map(|i| ChainScenes::noisy_link(&truth, i, i + 1, &mut noise))
            .collect();
        let skips: Vec<Link> = (0..n - 2)
            .map(|i| ChainScenes::noisy_link(&truth, i, i + 2, &mut noise))
            .collect();
        let mean_error = |links: &[Link]| {
            let sol = ChainSolver::solve(links, &[SIZE; 30]).unwrap();
            // Compare in the frame of the reference the solver chose.
            let r = &truth[sol.reference];
            let total: f64 = sol
                .transforms
                .iter()
                .enumerate()
                .map(|(k, t)| {
                    let want = truth[k].compose(&r.inverse());
                    ImageMetrics::corner_error(t.as_ref().unwrap(), &want, SIZE)
                })
                .sum();
            total / n as f64
        };
        let chained = mean_error(&neighbours);
        let both: Vec<Link> = neighbours.iter().chain(&skips).copied().collect();
        let adjusted = mean_error(&both);
        assert!(
            adjusted < 0.8 * chained,
            "neighbour-only error {chained}, with skip links {adjusted}"
        );
    }

    #[test]
    fn chain_relinks_across_missing_frame() {
        let truth = RandomTransforms::similarities(6, 3, 1.0..=1.05, 1.0, 50.0, SIZE);
        // Frame 2 has no links at all: its neighbours are joined by a skip link.
        let links = vec![
            ChainScenes::exact_link(&truth, 0, 1),
            ChainScenes::exact_link(&truth, 1, 3),
            ChainScenes::exact_link(&truth, 3, 4),
            ChainScenes::exact_link(&truth, 4, 5),
            ChainScenes::exact_link(&truth, 3, 5),
        ];
        let sol = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        assert!(sol.transforms[2].is_none());
        assert_ne!(sol.reference, 2);
        let r = &truth[sol.reference];
        for k in [0usize, 1, 3, 4, 5] {
            let want = truth[k].compose(&r.inverse());
            let err = ImageMetrics::corner_error(sol.transforms[k].as_ref().unwrap(), &want, SIZE);
            assert!(err < 1e-6, "frame {k}: {err}");
        }
        // Two separate groups: the larger one is solved.
        let split = vec![
            ChainScenes::exact_link(&truth, 0, 1),
            ChainScenes::exact_link(&truth, 3, 4),
            ChainScenes::exact_link(&truth, 4, 5),
        ];
        let sol = ChainSolver::solve(&split, &[SIZE; 6]).unwrap();
        assert!(sol.transforms[0].is_none() && sol.transforms[1].is_none());
        assert!(sol.transforms[3..].iter().all(|t| t.is_some()));
    }
}
