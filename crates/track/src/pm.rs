//! The pattern tracker (OpenFX's PM set): a box of pixels about a point is
//! matched in the next frame — by the least of its squares, the least of
//! its differences, or the most of its correlation with the pattern (that
//! last the steadiest under a light that changes) — the best candidate
//! refined to part of a pixel by the curve of the scores about it.

use crate::{Gray, Point};

/// How a candidate box is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    /// The least of the squared differences.
    LeastSquares,
    /// The least of the absolute differences.
    LeastDifference,
    /// The most of the zero-mean correlation.
    Correlation,
}

impl Metric {
    /// By its place in the effect's list.
    pub fn of_index(i: usize) -> Metric {
        match i {
            1 => Metric::LeastDifference,
            2 => Metric::Correlation,
            _ => Metric::LeastSquares,
        }
    }
}

/// How a point is followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Half the pattern's width, in pixels.
    pub pattern: i32,
    /// Half the search's width, in pixels.
    pub search: i32,
    pub metric: Metric,
    /// The pattern taken again from each frame it finds (it follows
    /// slowly changing things, but may drift) instead of kept as it was
    /// at the start.
    pub recenter: bool,
}

/// A correlation under this never counts as found.
const FLOOR: f32 = 0.25;

/// The box of pixels about `at` (its middle), rows from the top.
/// `None` when the box would not sit whole inside the picture.
fn extract(img: &Gray, at: Point, half: i32) -> Option<Gray> {
    let half = half.max(1);
    let (cx, cy) = (at[0].round() as i64, at[1].round() as i64);
    if cx - i64::from(half) < 0
        || cy - i64::from(half) < 0
        || cx + i64::from(half) >= img.width as i64
        || cy + i64::from(half) >= img.height as i64
    {
        return None;
    }
    let side = (half * 2 + 1) as usize;
    let mut data = Vec::with_capacity(side * side);
    for y in cy - half as i64..=cy + half as i64 {
        for x in cx - half as i64..=cx + half as i64 {
            data.push(img.data[y as usize * img.width + x as usize]);
        }
    }
    Some(Gray {
        width: side,
        height: side,
        data,
    })
}

/// The sum of the squares of the differences, the sum of the absolute
/// differences, or the negative of the zero-mean correlation, of the
/// pattern against the box of `next` whose middle is `at`.
fn score(pattern: &Gray, next: &Gray, at: Point, metric: Metric) -> f32 {
    let side = pattern.width;
    let half = (side / 2) as isize;
    let (x0, y0) = (at[0].round() as isize, at[1].round() as isize);
    let at = |x: isize, y: isize| {
        let px = (x0 + x - half) as usize;
        let py = (y0 + y - half) as usize;
        next.data[py * next.width + px]
    };
    let (mut sum, mut sq_p, mut sq_q, mut cross) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut mean_p = 0.0f64;
    if metric == Metric::Correlation {
        for p in &pattern.data {
            mean_p += f64::from(*p);
        }
        mean_p /= (side * side) as f64;
    }
    for j in 0..side as isize {
        for i in 0..side as isize {
            let p = f64::from(pattern.data[j as usize * side + i as usize]);
            let q = f64::from(at(i, j));
            match metric {
                Metric::LeastSquares => sum += (p - q) * (p - q),
                Metric::LeastDifference => sum += (p - q).abs(),
                Metric::Correlation => {
                    sq_p += (p - mean_p) * (p - mean_p);
                    sq_q += q * q;
                    cross += p * q;
                }
            }
        }
    }
    match metric {
        Metric::LeastSquares => sum as f32,
        Metric::LeastDifference => sum as f32,
        Metric::Correlation => {
            // The correlation about the means: the pattern's own spread is
            // counted once here, the candidate's from its sums.
            let n = (side * side) as f64;
            let mut mean_q = 0.0;
            for j in 0..side as isize {
                for i in 0..side as isize {
                    mean_q += f64::from(at(i, j));
                }
            }
            mean_q /= n;
            let var_q = sq_q / n - mean_q * mean_q;
            let var_p = sq_p / n;
            let room = (var_p * var_q).sqrt();
            if room < 1e-9 {
                0.0
            } else {
                -(((cross / n) - mean_p * mean_q) / room) as f32
            }
        }
    }
}

/// The best place of the pattern's middle in `next`, looking `search`
/// pixels about `at`, refined to part of a pixel by the scores' curve
/// about the best one, with how well it matched.
pub fn follow(pattern: &Gray, next: &Gray, at: Point, options: &Options) -> Option<(Point, f32)> {
    let search = options.search.max(1);
    let (x0, y0) = (at[0].round() as isize, at[1].round() as isize);
    let side = pattern.width as isize;
    let fits = |x: i64, y: i64| {
        x - side as i64 / 2 >= 0
            && y - side as i64 / 2 >= 0
            && x + (side + 1) as i64 / 2 <= next.width as i64
            && y + (side + 1) as i64 / 2 <= next.height as i64
    };
    let mut best = f32::INFINITY;
    let mut found = (0i64, 0i64);
    let mut any = false;
    for dy in -search..=search {
        for dx in -search..=search {
            let (x, y) = (x0 + dx as isize, y0 + dy as isize);
            if !fits(x as i64, y as i64) {
                continue;
            }
            let s = score(pattern, next, [x as f32, y as f32], options.metric);
            any = true;
            if s < best {
                best = s;
                found = (x as i64, y as i64);
            }
        }
    }
    if !any || !best.is_finite() {
        return None;
    }
    if options.metric == Metric::Correlation && -best < FLOOR {
        return None;
    }
    // The scores about the best one bend to the true place: the parabola
    // through the three says where its low (or high) lies.
    let near = |dx: i64, dy: i64| -> f32 {
        let (x, y) = (found.0 + dx, found.1 + dy);
        if fits(x, y) {
            score(pattern, next, [x as f32, y as f32], options.metric)
        } else {
            best
        }
    };
    let bend = |a: f32, b: f32, c: f32| -> f32 {
        let d = a - 2.0 * b + c;
        if d.abs() < 1e-9 {
            0.0
        } else {
            (0.5 * (a - c) / d).clamp(-0.5, 0.5)
        }
    };
    let sx = bend(near(-1, 0), best, near(1, 0));
    let sy = bend(near(0, -1), best, near(0, 1));
    let point = [found.0 as f32 + sx, found.1 as f32 + sy];
    Some((point, -best))
}

/// A point being followed: its pattern, kept from where it started or
/// taken again each frame.
#[derive(Debug)]
pub struct Tracker {
    pattern: Gray,
    options: Options,
}

impl Tracker {
    /// Takes up the pattern about `at` in `first`.
    pub fn new(first: &Gray, at: Point, options: Options) -> Option<Tracker> {
        extract(first, at, options.pattern).map(|pattern| Tracker { pattern, options })
    }

    /// Where the point went in `next`, from where it was in `prev`.
    /// `None` when the pattern is gone (the caller keeps the last place).
    pub fn step(&mut self, next: &Gray, at: Point) -> Option<(Point, f32)> {
        let found = follow(&self.pattern, next, at, &self.options)?;
        if self.options.recenter
            && let Some(fresh) = extract(next, found.0, self.options.pattern)
        {
            self.pattern = fresh;
        }
        Some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with a dark square on light ground.
    fn picture(shift: f32) -> Gray {
        let (w, h) = (96usize, 64usize);
        let mut g = Gray {
            width: w,
            height: h,
            data: vec![0.8; w * h],
        };
        let (cx, cy) = (30.0 + shift, 24.0);
        for y in 0..h {
            for x in 0..w {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                if d < 8.0 {
                    g.data[y * w + x] = 0.2;
                } else if d < 12.0 {
                    g.data[y * w + x] = 0.5;
                }
            }
        }
        g
    }

    fn moved(shift: f32) -> Gray {
        // The same rings, their middle `shift` across.
        let (w, h) = (96usize, 64usize);
        let mut g = Gray {
            width: w,
            height: h,
            data: vec![0.8; w * h],
        };
        for y in 0..h {
            for x in 0..w {
                let d = ((x as f32 - (30.0 + shift)).powi(2) + (y as f32 - 24.0).powi(2)).sqrt();
                if d < 8.0 {
                    g.data[y * w + x] = 0.2;
                } else if d < 12.0 {
                    g.data[y * w + x] = 0.5;
                }
            }
        }
        g
    }

    fn options(metric: Metric) -> Options {
        Options {
            pattern: 6,
            search: 10,
            metric,
            recenter: false,
        }
    }

    #[test]
    fn the_pattern_is_followed_to_where_it_went() {
        let a = picture(0.0);
        let b = moved(5.0);
        for metric in [
            Metric::LeastSquares,
            Metric::LeastDifference,
            Metric::Correlation,
        ] {
            let mut t = Tracker::new(&a, [30.0, 24.0], options(metric)).expect("a pattern");
            let (at, well) = t.step(&b, [30.0, 24.0]).expect("found");
            assert!(
                (at[0] - 35.0).abs() < 0.6 && (at[1] - 24.0).abs() < 0.6,
                "{at:?}"
            );
            assert!(well.is_finite());
        }
    }

    #[test]
    fn a_part_of_a_pixel_is_found() {
        let a = picture(0.0);
        let b = moved(2.4);
        let mut t =
            Tracker::new(&a, [30.0, 24.0], options(Metric::Correlation)).expect("a pattern");
        let (at, _) = t.step(&b, [30.0, 24.0]).expect("found");
        assert!((at[0] - 32.4).abs() < 0.35, "{at:?}");
    }

    #[test]
    fn nothing_to_match_is_lost() {
        let a = picture(0.0);
        let flat = Gray {
            width: 96,
            height: 64,
            data: vec![0.5; 96 * 64],
        };
        let mut t =
            Tracker::new(&a, [30.0, 24.0], options(Metric::Correlation)).expect("a pattern");
        assert!(t.step(&flat, [30.0, 24.0]).is_none());
        // Off the picture's edge there is nothing to take up.
        assert!(Tracker::new(&a, [2.0, 2.0], options(Metric::Correlation)).is_none());
    }

    #[test]
    fn a_refreshed_pattern_drifts_with_its_thing() {
        let a = picture(0.0);
        let mut t = Tracker::new(
            &a,
            [30.0, 24.0],
            Options {
                recenter: true,
                ..options(Metric::Correlation)
            },
        )
        .expect("a pattern");
        let mut at = [30.0, 24.0];
        for step in 1..=4 {
            let next = moved(step as f32 * 4.0);
            let (found, _) = t.step(&next, at).expect("found");
            at = found;
        }
        assert!((at[0] - 46.0).abs() < 1.0, "{at:?}");
    }
}
