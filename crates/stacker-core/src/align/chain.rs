//! Turns the pairwise links of a stack into one transform per frame and picks
//! the reference frame (A9).

use super::model::{Point, Transform};
use crate::image::Size;
use crate::{Error, Result};

/// `transform` maps pixel coordinates of frame `from` to those of frame `to`.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    /// The index of the frame the transform starts from.
    pub from: usize,
    /// The index of the frame the transform arrives at.
    pub to: usize,
    /// Maps pixel coordinates of frame `from` to those of frame `to`.
    pub transform: Transform,
}

/// The result of chaining the links: the reference frame and one transform per frame.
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
        let frame_count = sizes.len();
        if frame_count == 0 {
            return Err(Error::Invalid("no frames to chain".into()));
        }
        if links
            .iter()
            .any(|link| link.from >= frame_count || link.to >= frame_count || link.from == link.to)
        {
            return Err(Error::Invalid("link between invalid frames".into()));
        }
        let members = Self::largest_component(links, frame_count);
        let origin = members[0];
        let similar = links
            .iter()
            .filter(|link| members.contains(&link.from))
            .all(|link| Self::is_similarity(&link.transform));
        // Transforms taking the coordinates of `origin` to those of each frame.
        let absolute = if similar {
            Self::adjust_similarities(links, frame_count, &members, origin)?
        } else {
            Self::compose_along_tree(links, frame_count, origin)
        };
        let reference = members
            .iter()
            .copied()
            .min_by(|&first, &second| {
                Self::footprint(&absolute[first], sizes[first])
                    .total_cmp(&Self::footprint(&absolute[second], sizes[second]))
            })
            .unwrap_or(origin);
        let to_reference = absolute[reference]
            .as_ref()
            .and_then(|transform| transform.try_inverse())
            .ok_or_else(|| Error::Invalid("singular reference transform".into()))?;
        let transforms = absolute
            .iter()
            .map(|transform| {
                transform
                    .as_ref()
                    .map(|transform| transform.compose(&to_reference))
            })
            .collect();
        Ok(ChainSolution {
            reference,
            transforms,
        })
    }

    /// Frames of the biggest connected group, in index order.
    fn largest_component(links: &[Link], frame_count: usize) -> Vec<usize> {
        let mut sets = DisjointSets::new(frame_count);
        for link in links {
            let (first_root, second_root) = (sets.find(link.from), sets.find(link.to));
            sets.label[first_root.max(second_root)] = first_root.min(second_root);
        }
        let roots: Vec<usize> = (0..frame_count).map(|index| sets.find(index)).collect();
        let size_of = |root: usize| roots.iter().filter(|&&x| x == root).count();
        let best = (0..frame_count)
            .max_by_key(|&index| (size_of(roots[index]), std::cmp::Reverse(roots[index])))
            .unwrap_or(0);
        (0..frame_count)
            .filter(|&index| roots[index] == roots[best])
            .collect()
    }

    /// Whether `transform` is a similarity: no perspective terms, equal scales, opposite shears.
    fn is_similarity(transform: &Transform) -> bool {
        let matrix = &transform.0;
        let scale = matrix[0][0].hypot(matrix[1][0]).max(1e-12);
        matrix[2][0].abs() < 1e-9
            && matrix[2][1].abs() < 1e-9
            && (matrix[2][2] - 1.0).abs() < 1e-9
            && (matrix[0][0] - matrix[1][1]).abs() < 1e-6 * scale
            && (matrix[0][1] + matrix[1][0]).abs() < 1e-6 * scale
    }

    /// Area of the frame's rectangle seen in the coordinates of the origin frame.
    fn footprint(transform: &Option<Transform>, size: Size) -> f64 {
        let Some(inverse) = transform
            .as_ref()
            .and_then(|transform| transform.try_inverse())
        else {
            return f64::INFINITY;
        };
        let (width, height) = (size.width as f64, size.height as f64);
        let corners: Vec<Point> = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .iter()
            .map(|&(x, y)| inverse.apply(Point::new(x, y)))
            .collect();
        (0..4)
            .map(|index| {
                corners[index].x * corners[(index + 1) % 4].y
                    - corners[(index + 1) % 4].x * corners[index].y
            })
            .sum::<f64>()
            .abs()
            / 2.0
    }

    /// Least squares over all links in (log scale, angle, translation).
    ///
    /// A similarity is `z -> c z + t` with `c = exp(u)` for the complex `u =
    /// log scale + i angle`. Frame `frame` has `A_k = (c_k, t_k)` with the origin
    /// frame fixed at the identity; a link `i -> j` says `u_j - u_i = u_ij` and
    /// `t_j - c_ij t_i = t_ij`. The first set is linear in the logarithms of the scales and the
    /// angles; with the `c_ij`
    /// it implies, the second is linear in the `translations`.
    fn adjust_similarities(
        links: &[Link],
        frame_count: usize,
        members: &[usize],
        origin: usize,
    ) -> Result<Vec<Option<Transform>>> {
        let unknowns: Vec<usize> = members
            .iter()
            .copied()
            .filter(|&frame| frame != origin)
            .collect();
        let scales_and_angles =
            Self::solve_scales_and_angles(links, frame_count, members, &unknowns)?;
        let translations = Self::solve_translations(links, members, &unknowns, &scales_and_angles)?;
        let mut out = vec![None; frame_count];
        out[origin] = Some(Transform::identity());
        for (position, &frame) in unknowns.iter().enumerate() {
            out[frame] = Some(Transform::similarity(
                scales_and_angles[frame].0.exp(),
                scales_and_angles[frame].1,
                translations[2 * position],
                translations[2 * position + 1],
            ));
        }
        Ok(out)
    }

    /// The position of frame `frame` among the unknowns, if it is one.
    fn slot(unknowns: &[usize], frame: usize) -> Option<usize> {
        unknowns.iter().position(|&unknown| unknown == frame)
    }

    /// The (log scale, angle) of every frame: the unknowns solved from the links, zero for the
    /// origin and for frames outside the component.
    fn solve_scales_and_angles(
        links: &[Link],
        frame_count: usize,
        members: &[usize],
        unknowns: &[usize],
    ) -> Result<Vec<(f64, f64)>> {
        let unknown_count = unknowns.len();
        let mut solution = vec![(0.0, 0.0); frame_count];
        if unknown_count > 0 {
            let measured: Vec<_> = links
                .iter()
                .filter(|link| members.contains(&link.from))
                .map(|link| {
                    let (scale, angle, _, _) = link.transform.decompose();
                    (link, scale.ln(), angle)
                })
                .collect();
            let mut normal_matrix = vec![vec![0.0; unknown_count]; unknown_count];
            let (mut scale_right_side, mut rotation_right_side) =
                (vec![0.0; unknown_count], vec![0.0; unknown_count]);
            // One matrix, two right-hand sides.
            for &(link, log_scale, rotation) in &measured {
                let mut terms = Vec::new();
                if let Some(other_row) = Self::slot(unknowns, link.to) {
                    terms.push((other_row, 1.0));
                }
                if let Some(row) = Self::slot(unknowns, link.from) {
                    terms.push((row, -1.0));
                }
                let mut dummy = vec![0.0; unknown_count];
                LinearSystem::add_equation(&mut normal_matrix, &mut dummy, &terms, 0.0);
                for &(row, coefficient) in &terms {
                    scale_right_side[row] += coefficient * log_scale;
                    rotation_right_side[row] += coefficient * rotation;
                }
            }
            let log_scale = LinearSystem::solve_dense(normal_matrix.clone(), scale_right_side)?;
            let rotation = LinearSystem::solve_dense(normal_matrix, rotation_right_side)?;
            for (position, &frame) in unknowns.iter().enumerate() {
                solution[frame] = (log_scale[position], rotation[position]);
            }
        }
        Ok(solution)
    }

    /// The translations of the unknown frames, two per frame, given the `scales_and_angles`.
    fn solve_translations(
        links: &[Link],
        members: &[usize],
        unknowns: &[usize],
        scales_and_angles: &[(f64, f64)],
    ) -> Result<Vec<f64>> {
        let unknown_count = unknowns.len();
        // Linear part of the adjusted link i -> j: exp(u_j - u_i).
        let linear = |source: usize, target: usize| {
            let (log_scale, rotation) = (
                scales_and_angles[target].0 - scales_and_angles[source].0,
                scales_and_angles[target].1 - scales_and_angles[source].1,
            );
            let scale = log_scale.exp();
            (scale * rotation.cos(), scale * rotation.sin())
        };
        let mut normal_matrix = vec![vec![0.0; 2 * unknown_count]; 2 * unknown_count];
        let mut normal_vector = vec![0.0; 2 * unknown_count];
        for link in links.iter().filter(|link| members.contains(&link.from)) {
            let (cosine_part, sine_part) = linear(link.from, link.to);
            let (translation_x, translation_y) = (link.transform.0[0][2], link.transform.0[1][2]);
            let (target, source) = (
                Self::slot(unknowns, link.to),
                Self::slot(unknowns, link.from),
            );
            // x row: t_j.x - (a t_i.x - b t_i.y) = tx; y row: t_j.y - (b t_i.x + a t_i.y) = ty.
            let mut x_terms = Vec::new();
            let mut y_terms = Vec::new();
            if let Some(target) = target {
                x_terms.push((2 * target, 1.0));
                y_terms.push((2 * target + 1, 1.0));
            }
            if let Some(source) = source {
                x_terms.push((2 * source, -cosine_part));
                x_terms.push((2 * source + 1, sine_part));
                y_terms.push((2 * source, -sine_part));
                y_terms.push((2 * source + 1, -cosine_part));
            }
            LinearSystem::add_equation(
                &mut normal_matrix,
                &mut normal_vector,
                &x_terms,
                translation_x,
            );
            LinearSystem::add_equation(
                &mut normal_matrix,
                &mut normal_vector,
                &y_terms,
                translation_y,
            );
        }
        if unknown_count > 0 {
            LinearSystem::solve_dense(normal_matrix, normal_vector)
        } else {
            Ok(Vec::new())
        }
    }

    /// Composes links along a breadth-first tree from `origin`, preferring links
    /// between neighbouring frames; no adjustment.
    fn compose_along_tree(
        links: &[Link],
        frame_count: usize,
        origin: usize,
    ) -> Vec<Option<Transform>> {
        let mut out: Vec<Option<Transform>> = vec![None; frame_count];
        out[origin] = Some(Transform::identity());
        let mut order: Vec<&Link> = links.iter().collect();
        order.sort_by_key(|link| link.from.abs_diff(link.to));
        let mut queue = std::collections::VecDeque::from([(origin, Transform::identity())]);
        while let Some((current, absolute)) = queue.pop_front() {
            for link in &order {
                let (next, step) = if link.from == current {
                    (link.to, Some(link.transform))
                } else if link.to == current {
                    (link.from, link.transform.try_inverse())
                } else {
                    continue;
                };
                if out[next].is_none()
                    && let Some(step) = step
                {
                    let composed = step.compose(&absolute);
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
    fn solve_dense(mut matrix: Vec<Vec<f64>>, mut right_side: Vec<f64>) -> Result<Vec<f64>> {
        let size = right_side.len();
        for column in 0..size {
            let pivot = (column..size)
                .max_by(|&first, &second| {
                    matrix[first][column]
                        .abs()
                        .total_cmp(&matrix[second][column].abs())
                })
                .unwrap_or(column);
            if matrix[pivot][column].abs() < 1e-12 {
                return Err(Error::Invalid(
                    "the links do not determine the frames".into(),
                ));
            }
            matrix.swap(column, pivot);
            right_side.swap(column, pivot);
            for row in column + 1..size {
                let factor = matrix[row][column] / matrix[column][column];
                if factor != 0.0 {
                    for index in column..size {
                        matrix[row][index] -= factor * matrix[column][index];
                    }
                    right_side[row] -= factor * right_side[column];
                }
            }
        }
        let mut x = vec![0.0; size];
        for row in (0..size).rev() {
            let tail: f64 = (row + 1..size)
                .map(|index| matrix[row][index] * x[index])
                .sum();
            x[row] = (right_side[row] - tail) / matrix[row][row];
        }
        Ok(x)
    }

    /// Accumulates `rowᵀ row` and `rowᵀ rhs` into the normal equations.
    fn add_equation(
        normal_matrix: &mut [Vec<f64>],
        normal_vector: &mut [f64],
        terms: &[(usize, f64)],
        right_side: f64,
    ) {
        for &(row, row_weight) in terms {
            normal_vector[row] += row_weight * right_side;
            for &(column, column_weight) in terms {
                normal_matrix[row][column] += row_weight * column_weight;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::synthetic::{ImageMetrics, RandomTransforms};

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
        fn exact_link(truth: &[Transform], from: usize, to: usize) -> Link {
            Link {
                from,
                to,
                transform: truth[to].compose(&truth[from].inverse()),
            }
        }

        /// The index of the frame with the largest scale.
        fn narrowest(truth: &[Transform]) -> usize {
            (0..truth.len())
                .max_by(|&first, &second| {
                    truth[first]
                        .decompose()
                        .0
                        .total_cmp(&truth[second].decompose().0)
                })
                .unwrap()
        }

        /// Asserts that each transform of `solution` matches `truth` within `tolerance` at the
        /// frame corners.
        fn assert_matches(solution: &ChainSolution, truth: &[Transform], tolerance: f64) {
            let reference = &truth[solution.reference];
            for (frame, transform) in solution.transforms.iter().enumerate() {
                let want = truth[frame].compose(&reference.inverse());
                let error = ImageMetrics::corner_error(transform.as_ref().unwrap(), &want, SIZE);
                assert!(
                    error < tolerance,
                    "frame {k}: corner error {err}",
                    err = error,
                    k = frame
                );
            }
        }

        /// The link `i -> j` of `truth` with a little deterministic noise.
        fn noisy_link(truth: &[Transform], from: usize, to: usize, noise: &mut Noise) -> Link {
            let exact = ChainScenes::exact_link(truth, from, to);
            let error = Transform::translation(0.4 * noise.next(), 0.4 * noise.next()).compose(
                &Transform::similarity(
                    1.0 + 0.0004 * noise.next(),
                    0.0003 * noise.next(),
                    0.0,
                    0.0,
                ),
            );
            Link {
                transform: error.compose(&exact.transform),
                ..exact
            }
        }
    }

    /// The chain composes the links into the transform of each frame to the reference.
    #[test]
    fn chain_composes_links_to_reference() {
        let truth = RandomTransforms::similarities(6, 5, 1.0..=1.05, 1.0, 50.0, SIZE);
        // Neighbour links only, in mixed directions.
        let links: Vec<Link> = (0..5)
            .map(|index| {
                if index % 2 == 0 {
                    ChainScenes::exact_link(&truth, index, index + 1)
                } else {
                    ChainScenes::exact_link(&truth, index + 1, index)
                }
            })
            .collect();
        let solution = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        assert_eq!(solution.reference, ChainScenes::narrowest(&truth));
        ChainScenes::assert_matches(&solution, &truth, 1e-6);
        assert_eq!(
            solution.transforms[solution.reference].unwrap().0,
            Transform::identity().0
        );
        // Perspective links compose without adjustment.
        let perspective: Vec<Transform> = truth
            .iter()
            .enumerate()
            .map(|(frame, transform)| {
                Transform([
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [1e-5 * frame as f64, 0.0, 1.0],
                ])
                .compose(transform)
            })
            .collect();
        let links: Vec<Link> = (0..5)
            .map(|index| ChainScenes::exact_link(&perspective, index, index + 1))
            .collect();
        let solution = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        let reference = solution.reference;
        for (frame, transform) in solution.transforms.iter().enumerate() {
            let want = perspective[frame].compose(&perspective[reference].inverse());
            let error = ImageMetrics::corner_error(transform.as_ref().unwrap(), &want, SIZE);
            assert!(error < 1e-6, "frame {k}: {err}", err = error, k = frame);
        }
    }

    /// The reference is the frame with the narrowest field of view.
    #[test]
    fn reference_is_narrowest_field_of_view() {
        let scale = |scale_factor: f64| Transform::similarity(scale_factor, 0.0, 0.0, 0.0);
        let truth = [scale(1.0), scale(1.03), scale(1.01)];
        let links: Vec<Link> = (0..2)
            .map(|index| ChainScenes::exact_link(&truth, index, index + 1))
            .collect();
        let solution = ChainSolver::solve(&links, &[SIZE; 3]).unwrap();
        assert_eq!(solution.reference, 1);
        // Every other frame maps into the reference with scale >= 1.
        for transform in solution.transforms.iter().flatten() {
            assert!(transform.inverse().decompose().0 >= 1.0 - 1e-12);
        }
        // A frame with fewer pixels at the same scale sees less of the scene.
        let small = Size {
            width: 1000,
            height: 667,
        };
        let solution = ChainSolver::solve(&links, &[SIZE, SIZE, small]).unwrap();
        assert_eq!(solution.reference, 2);
        // A frame with half the pixels chains with its own relative scale.
        let truth = [scale(1.0), scale(0.5)];
        let half = Size {
            width: 1000,
            height: 666,
        };
        let solution =
            ChainSolver::solve(&[ChainScenes::exact_link(&truth, 0, 1)], &[SIZE, half]).unwrap();
        let ratio = solution.transforms[0].unwrap().decompose().0
            / solution.transforms[1].unwrap().decompose().0;
        assert!((ratio - 2.0).abs() < 1e-9);
    }

    /// Deterministic noise in [-1, 1).
    struct Noise(u64);

    impl Noise {
        /// The next pseudo-random value of the sequence, in [-1, 1).
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
        }
    }

    /// Skip links reduce the drift that neighbour links accumulate along the chain.
    #[test]
    fn skip_links_reduce_accumulated_drift() {
        let frame_count = 30;
        let truth = RandomTransforms::similarities(frame_count, 77, 1.0..=1.05, 1.0, 50.0, SIZE);
        let mut noise = Noise(12345);
        let neighbours: Vec<Link> = (0..frame_count - 1)
            .map(|index| ChainScenes::noisy_link(&truth, index, index + 1, &mut noise))
            .collect();
        let skips: Vec<Link> = (0..frame_count - 2)
            .map(|index| ChainScenes::noisy_link(&truth, index, index + 2, &mut noise))
            .collect();
        let mean_error = |links: &[Link]| {
            let solution = ChainSolver::solve(links, &[SIZE; 30]).unwrap();
            // Compare in the frame of the reference the solver chose.
            let reference = &truth[solution.reference];
            let total: f64 = solution
                .transforms
                .iter()
                .enumerate()
                .map(|(frame, transform)| {
                    let want = truth[frame].compose(&reference.inverse());
                    ImageMetrics::corner_error(transform.as_ref().unwrap(), &want, SIZE)
                })
                .sum();
            total / frame_count as f64
        };
        let chained = mean_error(&neighbours);
        let both: Vec<Link> = neighbours.iter().chain(&skips).copied().collect();
        let adjusted = mean_error(&both);
        assert!(
            adjusted < 0.8 * chained,
            "neighbour-only error {chained}, with skip links {adjusted}"
        );
    }

    /// A frame with no link is skipped and its neighbours are joined by a skip link.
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
        let solution = ChainSolver::solve(&links, &[SIZE; 6]).unwrap();
        assert!(solution.transforms[2].is_none());
        assert_ne!(solution.reference, 2);
        let reference = &truth[solution.reference];
        for frame in [0usize, 1, 3, 4, 5] {
            let want = truth[frame].compose(&reference.inverse());
            let error = ImageMetrics::corner_error(
                solution.transforms[frame].as_ref().unwrap(),
                &want,
                SIZE,
            );
            assert!(error < 1e-6, "frame {k}: {err}", err = error, k = frame);
        }
        // Two separate groups: the larger one is solved.
        let split = vec![
            ChainScenes::exact_link(&truth, 0, 1),
            ChainScenes::exact_link(&truth, 3, 4),
            ChainScenes::exact_link(&truth, 4, 5),
        ];
        let solution = ChainSolver::solve(&split, &[SIZE; 6]).unwrap();
        assert!(solution.transforms[0].is_none() && solution.transforms[1].is_none());
        assert!(
            solution.transforms[3..]
                .iter()
                .all(|transform| transform.is_some())
        );
    }
}
