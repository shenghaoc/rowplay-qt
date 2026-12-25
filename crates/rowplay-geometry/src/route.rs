// SPDX-License-Identifier: GPL-3.0-or-later
//! The route interface: a line on the ground that the athletes follow, read
//! by arc length.
//!
//! A venue supplies the line as points with an up direction. [`Route::new`]
//! puts a smooth curve through the points and prepares a table of the
//! cumulative length. [`Route::at`] then gives the position and the frame
//! (tangent, normal, up) at each arc length, and an offset across the course
//! is measured along the normal. The normal is in the surface, thus the
//! offset follows a banking.
//!
//! This module knows no sport and no scale. [`super::course`] gives each
//! sport its route and its scale.
//!
//! The curve is a cubic Hermite for each segment. `glam` gives the vectors.
//! The code is in the project because no established crate puts an
//! arc-length table, an up direction and the two continuations on a curve
//! (ADR 0007). `ndarray-interp` fits a closed cubic spline, but it gives no
//! derivative of the curve, which is the direction of travel.

use glam::DVec3;

/// What a route does after its last point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Continuation {
    /// The last point joins the first point and the route goes round: a
    /// velodrome or a ski loop.
    Closed,
    /// The route stops at its last point and turns back: a rowing course.
    /// The direction of travel reverses at each end. An offset keeps its
    /// side of the water, thus the position has no jump.
    Open,
    /// The last point joins the point `join`, and the route goes round
    /// from there: a rowing course with a return lane. The points before
    /// `join` are the way into the circuit, and the route covers them one
    /// time. Behind its first point the route is straight. With `join` 0
    /// the route is a closed one.
    Circuit {
        /// The index of the point that the last point joins.
        join: usize,
    },
}

/// One point of the line and the up direction of the surface there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteNode {
    /// The position in metres.
    pub position: DVec3,
    /// The up direction of the surface. It does not have to be a unit
    /// vector or at a right angle to the line.
    pub up: DVec3,
}

/// The position and the frame of a route at one arc length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteFrame {
    /// The position in metres.
    pub position: DVec3,
    /// The unit direction of travel.
    pub tangent: DVec3,
    /// The unit direction across the course, in the surface: the right of
    /// the direction in which the line was drawn. It does not change its
    /// side when an open route turns back.
    pub normal: DVec3,
    /// The unit up direction of the surface.
    pub up: DVec3,
}

impl RouteFrame {
    /// Returns the point `offset` metres across the course.
    #[must_use]
    pub fn across(&self, offset: f64) -> DVec3 {
        self.position + self.normal * offset
    }
}

/// The error for a line that cannot be a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RouteError {
    /// A closed route has fewer than three points, or an open route has
    /// fewer than two.
    #[error("a route needs more points than {0}")]
    TooFewPoints(usize),
    /// A value of this point is not finite.
    #[error("point {0} is not finite")]
    NotFinite(usize),
    /// This point and the next one are at the same position. A closed route
    /// must not repeat its first point at its end.
    #[error("point {0} is at the position of the next point")]
    Repeated(usize),
    /// The up direction of this point is zero or along the line.
    #[error("point {0} has no up direction across the line")]
    NoUp(usize),
    /// Between this point and the next one the surface has no frame: the
    /// two up directions are opposite, or their blend is along the line.
    #[error("the surface turns over after point {0}")]
    Twisted(usize),
    /// The radius of a circle is not a positive number.
    #[error("the radius of a circle must be a positive number")]
    Radius,
}

/// The smallest distance between two points of a line (m).
const MINIMUM_SPACING: f64 = 1e-6;

/// The relative error of a length (the rule on an interval against the rule
/// on its two halves).
const LENGTH_TOLERANCE: f64 = 1e-13;

/// The largest number of times that an interval of a length is divided: a
/// backstop, which a curve between two points of a line does not reach.
const LENGTH_DEPTH: u32 = 16;

/// The largest number of steps to find a parameter. Newton's method needs
/// three or four; 60 halvings find each parameter without it.
const PARAMETER_STEPS: usize = 60;

/// The sweeps that solve a spline: each makes the error at least two times
/// smaller, and 2⁻⁶⁰ is less than the resolution of a number.
const SPLINE_SWEEPS: usize = 60;

/// The smallest sine of the angle between the line and the up direction at
/// which the surface has a frame.
const MINIMUM_FRAME: f64 = 1e-3;

/// The parameters at which `Route::new` examines the frame of each curve.
const FRAME_CHECKS: u32 = 16;

/// The nodes and the weights of the five-point Gauss-Legendre rule on
/// 0 to 1 (Abramowitz and Stegun, table 25.4). Five pairs of constants need
/// no crate.
const GAUSS: [(f64, f64); 5] = [
    (0.046_910_077_030_668, 0.118_463_442_528_095),
    (0.230_765_344_947_158_5, 0.239_314_335_249_683),
    (0.5, 0.284_444_444_444_444_4),
    (0.769_234_655_052_841_5, 0.239_314_335_249_683),
    (0.953_089_922_969_332, 0.118_463_442_528_095),
];

/// The curve between two points of the line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Segment {
    from: DVec3,
    to: DVec3,
    /// The derivatives at the two ends for a parameter from 0 to 1.
    leave: DVec3,
    arrive: DVec3,
    up_from: DVec3,
    up_to: DVec3,
    /// The derivatives of the up direction at the two ends for a parameter
    /// from 0 to 1.
    up_leave: DVec3,
    up_arrive: DVec3,
}

impl Segment {
    fn position(&self, u: f64) -> DVec3 {
        let (u2, u3) = (u * u, u * u * u);
        self.from * (2.0 * u3 - 3.0 * u2 + 1.0)
            + self.leave * (u3 - 2.0 * u2 + u)
            + self.to * (3.0 * u2 - 2.0 * u3)
            + self.arrive * (u3 - u2)
    }

    fn derivative(&self, u: f64) -> DVec3 {
        let u2 = u * u;
        (self.to - self.from) * (6.0 * (u - u2))
            + self.leave * (3.0 * u2 - 4.0 * u + 1.0)
            + self.arrive * (3.0 * u2 - 2.0 * u)
    }

    /// The five-point rule on the parameters `from` to `to`.
    fn rule(&self, from: f64, to: f64) -> f64 {
        GAUSS
            .iter()
            .map(|(node, weight)| weight * self.derivative(from + node * (to - from)).length())
            .sum::<f64>()
            * (to - from)
    }

    /// The length between two parameters. The rule on the interval is
    /// compared with the rule on its two halves, and an interval on which
    /// they disagree is divided again: the speed of a sharp bend is not a
    /// polynomial, and one rule is then as much as 25 % short.
    fn span(&self, from: f64, to: f64, whole: f64, depth: u32) -> f64 {
        let middle = 0.5 * (from + to);
        let (first, second) = (self.rule(from, middle), self.rule(middle, to));
        let halves = first + second;
        if depth == 0 || (halves - whole).abs() <= LENGTH_TOLERANCE * halves.max(MINIMUM_SPACING) {
            return halves;
        }
        self.span(from, middle, first, depth - 1) + self.span(middle, to, second, depth - 1)
    }

    /// Returns the length from the start to the parameter `u`.
    fn length(&self, u: f64) -> f64 {
        if u <= 0.0 {
            return 0.0;
        }
        self.span(0.0, u, self.rule(0.0, u), LENGTH_DEPTH)
    }

    /// Returns the parameter at `along` metres from the start. Newton's
    /// method is kept between two limits that close on the answer: on a
    /// sharp bend the parameter is not near the arc length, and a step of
    /// Newton that leaves the limits is replaced by their middle.
    fn parameter(&self, along: f64, total: f64) -> f64 {
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        let mut u = (along / total).clamp(0.0, 1.0);
        for _ in 0..PARAMETER_STEPS {
            let error = self.length(u) - along;
            if error.abs() <= LENGTH_TOLERANCE * total {
                break;
            }
            if error > 0.0 {
                high = u;
            } else {
                low = u;
            }
            let speed = self.derivative(u).length();
            let newton = u - error / speed;
            u = if speed > 0.0 && newton > low && newton < high {
                newton
            } else {
                0.5 * (low + high)
            };
        }
        u
    }

    /// The up direction before its length is made 1: the curve of
    /// [`Self::position`] through the up directions of the two ends. Its
    /// derivative has no step from one curve to the next, thus a lane at an
    /// offset on a surface whose slope changes, as the banking of the
    /// velodrome does, has no corner at a point of the line. On level
    /// ground it is the up direction of the ends.
    fn up(&self, u: f64) -> DVec3 {
        let (u2, u3) = (u * u, u * u * u);
        self.up_from * (2.0 * u3 - 3.0 * u2 + 1.0)
            + self.up_leave * (u3 - 2.0 * u2 + u)
            + self.up_to * (3.0 * u2 - 2.0 * u3)
            + self.up_arrive * (u3 - u2)
    }

    /// Returns the tangent, the normal and the up direction of the surface
    /// at the parameter `u`, or `None` where the surface has no frame.
    fn frame(&self, u: f64) -> Option<(DVec3, DVec3, DVec3)> {
        let drawn = self.derivative(u).try_normalize()?;
        let blend = self.up(u).try_normalize()?;
        let across = drawn.cross(blend);
        (across.length() >= MINIMUM_FRAME).then(|| {
            let normal = across.normalize();
            (drawn, normal, normal.cross(drawn))
        })
    }
}

/// The derivatives at the points of a closed cubic spline: for the spans
/// `h` of the parameter and the steps of the value from each point to the
/// next, the slopes `m` at which the second derivative has no jump at a point
/// (C. de Boor, *A Practical Guide to Splines*, 1978, chapter IV):
///
/// `h[i] m[i-1] + 2 (h[i-1] + h[i]) m[i] + h[i-1] m[i+1]
///  = 3 (h[i] d[i-1] + h[i-1] d[i])`, with `d = step / h`.
///
/// The diagonal is twice the sum of the other two coefficients, thus each
/// sweep of the Gauss-Seidel method makes the error at least two times
/// smaller, and [`SPLINE_SWEEPS`] sweeps give it to the last digit.
fn spline_slopes(h: &[f64], steps: &[DVec3]) -> Vec<DVec3> {
    let count = h.len();
    let mut slopes: Vec<DVec3> = (0..count).map(|at| steps[at] / h[at]).collect();
    for _ in 0..SPLINE_SWEEPS {
        for at in 0..count {
            let before = (at + count - 1) % count;
            let after = (at + 1) % count;
            let (h0, h1) = (h[before], h[at]);
            let value = 3.0 * (steps[before] * (h1 / h0) + steps[at] * (h0 / h1));
            slopes[at] = (value - slopes[before] * h1 - slopes[after] * h0) / (2.0 * (h0 + h1));
        }
    }
    slopes
}

/// A line on the ground with a table of its cumulative length.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    segments: Vec<Segment>,
    /// The arc length at the start of each segment, and the total length.
    lengths: Vec<f64>,
    continuation: Continuation,
}

impl Route {
    /// Makes a route through `nodes`.
    ///
    /// The tangent at a point is the weighted mean of the two adjacent
    /// chords (Bessel's three-point rule). Equal steps on a circle thus give
    /// the exact tangent of the circle.
    ///
    /// # Errors
    ///
    /// Returns a [`RouteError`] for a line that has no direction or no
    /// surface at a point.
    pub fn new(nodes: &[RouteNode], continuation: Continuation) -> Result<Self, RouteError> {
        Self::fit(nodes, continuation, false)
    }

    /// Makes a closed route through `nodes` whose curvature has no jump at a
    /// point: the closed cubic spline through the points, and through their
    /// up directions, with the chord as the parameter. A lane at an offset
    /// has then no jump of its curvature either.
    ///
    /// Use it for a line whose own curvature has no jump, as that of a track
    /// with transition curves. Where a straight meets an arc, the spline
    /// waves on the two sides, and [`Route::new`] is the better curve.
    ///
    /// # Errors
    ///
    /// Returns a [`RouteError`] for a line that has no direction or no
    /// surface at a point.
    pub fn spline(nodes: &[RouteNode]) -> Result<Self, RouteError> {
        Self::fit(nodes, Continuation::Closed, true)
    }

    fn fit(
        nodes: &[RouteNode],
        continuation: Continuation,
        spline: bool,
    ) -> Result<Self, RouteError> {
        let count = nodes.len();
        // The point that the last point joins, if the route goes round.
        let join = match continuation {
            Continuation::Closed => Some(0),
            Continuation::Open => None,
            Continuation::Circuit { join } => Some(join),
        };
        let closed = join.is_some();
        if count < if closed { 3 } else { 2 } || join.is_some_and(|join| join + 3 > count) {
            return Err(RouteError::TooFewPoints(count));
        }
        let following = |at: usize| match join {
            Some(join) if at + 1 == count => join,
            _ => at + 1,
        };
        if let Some(bad) = nodes
            .iter()
            .position(|node| !node.position.is_finite() || !node.up.is_finite())
        {
            return Err(RouteError::NotFinite(bad));
        }
        let spans = if closed { count } else { count - 1 };
        let chords: Vec<DVec3> = (0..spans)
            .map(|at| nodes[following(at)].position - nodes[at].position)
            .collect();
        if let Some(bad) = chords.iter().position(|c| c.length() < MINIMUM_SPACING) {
            return Err(RouteError::Repeated(bad));
        }
        let tangent = |at: usize| {
            // The first point of a way into a circuit has no chord before
            // it. The point `join` has the chord of that way before it,
            // which the last curve must then meet.
            let before = match at.checked_sub(1) {
                Some(at) => Some(chords[at]),
                None if join == Some(0) => Some(chords[spans - 1]),
                None => None,
            };
            match (before, chords.get(at).copied()) {
                (Some(before), Some(after)) => {
                    let (h0, h1) = (before.length(), after.length());
                    // A line that turns straight back has no mean direction.
                    (before * (h1 / h0) + after * (h0 / h1))
                        .try_normalize()
                        .unwrap_or(after / h1)
                }
                (Some(only), None) | (None, Some(only)) => only.normalize(),
                (None, None) => DVec3::ZERO,
            }
        };
        let spacing: Vec<f64> = chords.iter().map(|chord| chord.length()).collect();
        // The derivative at each point for each metre of the parameter.
        let tangents: Vec<DVec3> = if spline {
            spline_slopes(&spacing, &chords)
        } else {
            (0..count).map(tangent).collect()
        };
        let mut ups = Vec::with_capacity(count);
        for (at, node) in nodes.iter().enumerate() {
            let up = node.up.normalize_or_zero();
            if up.cross(tangents[at]).length() < MINIMUM_FRAME {
                return Err(RouteError::NoUp(at));
            }
            ups.push(up);
        }

        // The change of the up direction for each metre at each point: the
        // same mean of the two adjacent steps as the tangent.
        let turn = |at: usize| {
            let step = |span: usize| {
                let (from, to) = (span, following(span));
                (ups[to] - ups[from]) / chords[span].length()
            };
            // As for the tangent: the first point of a way into a circuit
            // has no step before it.
            let before = match at.checked_sub(1) {
                Some(span) => Some(span),
                None if join == Some(0) => Some(spans - 1),
                None => None,
            };
            let after = (at < spans).then_some(at);
            match (before, after) {
                (Some(before), Some(after)) => {
                    let (h0, h1) = (chords[before].length(), chords[after].length());
                    (step(before) * h1 + step(after) * h0) / (h0 + h1)
                }
                (Some(only), None) | (None, Some(only)) => step(only),
                (None, None) => DVec3::ZERO,
            }
        };
        let turns: Vec<DVec3> = if spline {
            let steps: Vec<DVec3> = (0..spans).map(|at| ups[following(at)] - ups[at]).collect();
            spline_slopes(&spacing, &steps)
        } else {
            (0..count).map(turn).collect()
        };

        let mut lengths = Vec::with_capacity(spans + 1);
        let mut total = 0.0;
        let segments: Vec<Segment> = chords
            .iter()
            .enumerate()
            .map(|(at, chord)| {
                let next = following(at);
                let mut segment = Segment {
                    from: nodes[at].position,
                    to: nodes[next].position,
                    leave: tangents[at] * chord.length(),
                    arrive: tangents[next] * chord.length(),
                    up_from: ups[at],
                    up_to: ups[next],
                    up_leave: DVec3::ZERO,
                    up_arrive: DVec3::ZERO,
                };
                // The derivative is the arc length and not the chord, thus
                // the parameter runs at an almost constant speed. The spline
                // has the chord as its parameter.
                let arc = if spline {
                    chord.length()
                } else {
                    segment.length(1.0)
                };
                segment.leave = tangents[at] * arc;
                segment.arrive = tangents[next] * arc;
                segment.up_leave = turns[at] * arc;
                segment.up_arrive = turns[next] * arc;
                lengths.push(total);
                total += segment.length(1.0);
                segment
            })
            .collect();
        lengths.push(total);
        // The up direction is blended along each curve. Two directions more
        // than a right angle apart blend through zero or through the line,
        // and a lane would change sides there.
        if let Some(bad) = segments.iter().position(|segment| {
            segment.up_from.dot(segment.up_to) <= 0.0
                || (0..=FRAME_CHECKS).any(|at| {
                    segment
                        .frame(f64::from(at) / f64::from(FRAME_CHECKS))
                        .is_none()
                })
        }) {
            return Err(RouteError::Twisted(bad));
        }
        Ok(Route {
            segments,
            lengths,
            continuation,
        })
    }

    /// Makes a closed circle of `radius` metres on level ground, about the
    /// origin. Arc length 0 is at (0, 0, `radius`) and the direction there
    /// is +x. The normal points to the outside.
    ///
    /// # Errors
    ///
    /// Returns a [`RouteError`] if `radius` is not a positive number.
    pub fn circle(radius: f64) -> Result<Self, RouteError> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(RouteError::Radius);
        }
        // One point for each degree: the curve is then less than a
        // micrometre from a circle of 30 m.
        let nodes: Vec<RouteNode> = (0..360)
            .map(|degree| {
                let (sin, cos) = f64::from(degree).to_radians().sin_cos();
                RouteNode {
                    position: DVec3::new(radius * sin, 0.0, radius * cos),
                    up: DVec3::Y,
                }
            })
            .collect();
        Self::new(&nodes, Continuation::Closed)
    }

    /// Returns the length of the line in metres: one lap of a closed route,
    /// one way along an open route, or the way into a circuit and one lap
    /// of it.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    /// Returns the arc length at which the laps start and the length of
    /// one lap, for a route that goes round.
    #[must_use]
    pub fn lap(&self) -> Option<(f64, f64)> {
        let from = match self.continuation {
            Continuation::Closed => 0.0,
            Continuation::Open => return None,
            Continuation::Circuit { join } => self.lengths[join],
        };
        Some((from, self.length() - from))
    }

    /// Returns the arc length on the line for an arc length `s` of zero or
    /// more on a route that goes round: the same place, on the first lap.
    fn on_circuit(&self, s: f64) -> f64 {
        match self.lap() {
            Some((from, lap)) if s > from => from + (s - from).rem_euclid(lap),
            _ => s,
        }
    }

    /// Returns the arc length on `other` at the place of `s` on this
    /// route: the same segment and the same share of it, on the same lap.
    /// The two routes are two lanes of one circuit, made of as many points
    /// in the same order; behind the first point the arc length is kept.
    /// `None` if the routes have not as many segments or do not go round
    /// alike.
    #[must_use]
    pub fn on_other_lane(&self, s: f64, other: &Route) -> Option<f64> {
        if self.segments.len() != other.segments.len() || self.continuation != other.continuation {
            return None;
        }
        if !s.is_finite() || s <= 0.0 {
            return Some(s);
        }
        let (laps, s) = match (self.lap(), other.lap()) {
            (Some((from, lap)), Some((_, other_lap))) if s > from => {
                ((s - from).div_euclid(lap) * other_lap, self.on_circuit(s))
            }
            _ => (0.0, s.min(self.length())),
        };
        let at = self
            .lengths
            .partition_point(|start| *start <= s)
            .saturating_sub(1)
            .min(self.segments.len() - 1);
        let span = self.lengths[at + 1] - self.lengths[at];
        let share = if span > 0.0 {
            (s - self.lengths[at]) / span
        } else {
            0.0
        };
        let other_span = other.lengths[at + 1] - other.lengths[at];
        Some(laps + other.lengths[at] + share * other_span)
    }

    /// Returns what the route does after its last point.
    #[must_use]
    pub fn continuation(&self) -> Continuation {
        self.continuation
    }

    /// Returns the position and the frame at the arc length `s`.
    ///
    /// Each finite `s` is permitted, also a negative one: a closed route
    /// goes round and an open route turns back at its ends. A circuit goes
    /// round after its way in, and it is straight behind its first point.
    /// A value that is not finite gives the start.
    #[must_use]
    pub fn at(&self, s: f64) -> RouteFrame {
        let s = if s.is_finite() { s } else { 0.0 };
        let length = self.length();
        let (s, returning) = match self.continuation {
            Continuation::Closed | Continuation::Circuit { join: 0 } => {
                (s.rem_euclid(length), false)
            }
            Continuation::Circuit { .. } if s < 0.0 => {
                let start = self.at(0.0);
                return RouteFrame {
                    position: start.position + start.tangent * s,
                    ..start
                };
            }
            Continuation::Circuit { .. } => (self.on_circuit(s), false),
            Continuation::Open => {
                let there_and_back = s.rem_euclid(2.0 * length);
                if there_and_back > length {
                    (2.0 * length - there_and_back, true)
                } else {
                    (there_and_back, false)
                }
            }
        };
        // `lengths` starts at 0 and increases, thus the segment is the one
        // before the first start that is greater than `s`.
        let at = self
            .lengths
            .partition_point(|start| *start <= s)
            .saturating_sub(1)
            .min(self.segments.len() - 1);
        let segment = &self.segments[at];
        let span = self.lengths[at + 1] - self.lengths[at];
        let u = segment.parameter(s - self.lengths[at], span);
        // `Route::new` refused each curve without a frame; between two of
        // its checks the frame of the nearer end is the fallback.
        let (drawn, normal, up) = segment
            .frame(u)
            .or_else(|| segment.frame(u.round()))
            .unwrap_or((DVec3::X, DVec3::Z, DVec3::Y));
        RouteFrame {
            position: segment.position(u),
            tangent: if returning { -drawn } else { drawn },
            normal,
            up,
        }
    }

    /// Returns the metres that a lane at `offset` covers for one metre of
    /// the line at `s`. It is 1 on a straight and on the line, more on the
    /// outside of a bend and less on the inside.
    #[must_use]
    pub fn lane_rate(&self, s: f64, offset: f64) -> f64 {
        if offset == 0.0 {
            return 1.0;
        }
        // The step is short against each bend and long against the rounding
        // error of a position.
        const STEP: f64 = 0.01;
        let (behind, ahead) = match self.continuation {
            Continuation::Closed | Continuation::Circuit { .. } => (s - STEP, s + STEP),
            // An open route turns back at its ends, where a step across the
            // end would come back to the same point: the steps stay on the
            // route, on its way out.
            Continuation::Open => {
                let length = self.length();
                let out = s.rem_euclid(2.0 * length);
                let out = if out > length {
                    2.0 * length - out
                } else {
                    out
                };
                ((out - STEP).max(0.0), (out + STEP).min(length))
            }
        };
        let span = ahead - behind;
        if span <= 0.0 {
            return 1.0;
        }
        self.at(ahead)
            .across(offset)
            .distance(self.at(behind).across(offset))
            / span
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::f64::consts::TAU;

    fn level(points: &[[f64; 2]]) -> Vec<RouteNode> {
        points
            .iter()
            .map(|[x, z]| RouteNode {
                position: DVec3::new(*x, 0.0, *z),
                up: DVec3::Y,
            })
            .collect()
    }

    /// A circle banked to the inside by `bank` radians.
    fn banked(radius: f64, bank: f64) -> Route {
        let nodes: Vec<RouteNode> = (0..360)
            .map(|degree| {
                let (sin, cos) = f64::from(degree).to_radians().sin_cos();
                let out = DVec3::new(sin, 0.0, cos);
                RouteNode {
                    position: out * radius,
                    up: DVec3::Y * bank.cos() - out * bank.sin(),
                }
            })
            .collect();
        Route::new(&nodes, Continuation::Closed).expect("a banked circle")
    }

    /// A closed line with points at different distances on a surface whose
    /// banking changes: an oval of 40 m by 25 m.
    fn oval() -> Vec<RouteNode> {
        (0..60)
            .map(|at| {
                let turn = f64::from(at) / 60.0 * TAU;
                let angle = turn + 0.05 * (3.0 * turn).sin();
                let (sin, cos) = angle.sin_cos();
                let bank = 0.5 + 0.2 * (2.0 * angle).cos();
                let out = DVec3::new(25.0 * sin, 0.0, 40.0 * cos).normalize();
                RouteNode {
                    position: DVec3::new(40.0 * sin, 0.0, 25.0 * cos),
                    up: DVec3::Y * bank.cos() - out * bank.sin(),
                }
            })
            .collect()
    }

    /// The curvature of a spline has no jump at a point, on the line and in
    /// a lane across the banking. That of the other curve has one.
    #[test]
    fn the_curvature_of_a_spline_has_no_jump() {
        // The largest change of the curvature across a point of the line, of
        // the circle through three points 1 mm apart on each side of it.
        let jump = |route: &Route, offset: f64| {
            let curvature = |s: f64| {
                let [a, b, c] = [s - 1e-3, s, s + 1e-3].map(|s| route.at(s).across(offset));
                ((c - b).normalize() - (b - a).normalize()).length() / (0.5 * (c - a).length())
            };
            route
                .lengths
                .iter()
                .map(|s| (curvature(s + 1.1e-3) - curvature(s - 1.1e-3)).abs())
                .fold(0.0, f64::max)
        };
        let nodes = oval();
        let spline = Route::spline(&nodes).expect("a spline");
        let other = Route::new(&nodes, Continuation::Closed).expect("a route");
        for offset in [0.0, 2.3] {
            let (smooth, steps) = (jump(&spline, offset), jump(&other, offset));
            assert!(smooth < 2e-4, "{offset}: {smooth}");
            assert!(steps > 1e-3, "{offset}: {steps}");
        }
        // It goes through each point.
        for (node, s) in nodes.iter().zip(&spline.lengths) {
            assert!(spline.at(*s).position.distance(node.position) < 1e-9);
        }
        // The slopes are the solution of the equations, not near it: on a
        // circle with equal steps they have one length, sin(a) / a of a
        // circle times 3 / (2 + cos(a)) for the angle a of one step.
        let step = TAU / 12.0;
        let points: Vec<DVec3> = (0..12)
            .map(|at| {
                DVec3::new(
                    (f64::from(at) * step).sin(),
                    0.0,
                    (f64::from(at) * step).cos(),
                )
            })
            .collect();
        let steps: Vec<DVec3> = (0..12)
            .map(|at| points[(at + 1) % 12] - points[at])
            .collect();
        for slope in spline_slopes(&[step; 12], &steps) {
            let exact = 3.0 * step.sin() / (step * (2.0 + step.cos()));
            assert!((slope.length() - exact).abs() < 1e-14, "{}", slope.length());
        }
    }

    #[test]
    fn a_spline_refuses_the_lines_that_a_route_refuses() {
        let nodes = oval();
        assert_eq!(Route::spline(&nodes[..2]), Err(RouteError::TooFewPoints(2)));
        let mut twice = nodes.clone();
        twice[8] = twice[7];
        assert_eq!(Route::spline(&twice), Err(RouteError::Repeated(7)));
        let mut flat = nodes;
        flat[5].up = DVec3::ZERO;
        assert_eq!(Route::spline(&flat), Err(RouteError::NoUp(5)));
    }

    /// A course with a bend: the first part is straight.
    fn course() -> Route {
        let mut points: Vec<[f64; 2]> = (0..20).map(|at| [f64::from(at) * 10.0, 0.0]).collect();
        points.extend((1..40).map(|at| {
            let (sin, cos) = (f64::from(at) * 0.02).sin_cos();
            [190.0 + 400.0 * sin, 400.0 * (1.0 - cos)]
        }));
        Route::new(&level(&points), Continuation::Open).expect("a course")
    }

    #[test]
    fn a_circle_has_its_length_and_its_frame() {
        let route = Route::circle(30.0).expect("a circle");
        assert!((route.length() - TAU * 30.0).abs() < 1e-6);
        for step in 0..1000 {
            let s = f64::from(step) * 0.37;
            let (sin, cos) = (s / 30.0).sin_cos();
            let here = route.at(s);
            assert!(
                here.position
                    .distance(DVec3::new(30.0 * sin, 0.0, 30.0 * cos))
                    < 1e-6
            );
            assert!(here.tangent.distance(DVec3::new(cos, 0.0, -sin)) < 1e-6);
            assert!(here.normal.distance(DVec3::new(sin, 0.0, cos)) < 1e-6);
            assert!(here.up.distance(DVec3::Y) < 1e-12);
        }
        assert_eq!(route.at(f64::NAN), route.at(0.0));
        for radius in [0.0, -30.0, f64::NAN, f64::INFINITY] {
            assert_eq!(Route::circle(radius), Err(RouteError::Radius), "{radius}");
        }
    }

    #[test]
    fn an_offset_changes_the_length_of_a_lane_in_a_bend() {
        let route = Route::circle(30.0).expect("a circle");
        assert!((route.lane_rate(12.0, -4.0) - 26.0 / 30.0).abs() < 1e-5);
        assert!((route.lane_rate(12.0, 3.0) - 33.0 / 30.0).abs() < 1e-5);
        assert_eq!(route.lane_rate(12.0, 0.0), 1.0);
        assert!((course().lane_rate(50.0, 5.0) - 1.0).abs() < 1e-9);
        // At the ends of an open route, where it turns back, the lane keeps
        // its rate: the start of the straight, and its turn back behind
        // the start.
        for s in [0.0, 0.004, -3.0] {
            assert!((course().lane_rate(s, 5.0) - 1.0).abs() < 1e-9, "{s}");
        }
        let straight = Route::new(&level(&[[0.0, 0.0], [100.0, 0.0]]), Continuation::Open)
            .expect("a straight");
        for s in [0.0, 100.0, 99.999, 100.003, 200.0] {
            assert!((straight.lane_rate(s, -12.5) - 1.0).abs() < 1e-9, "{s}");
        }
    }

    /// The outside of a banking is high, and the lane goes up with it. The
    /// tolerance is for the blend of the up direction in one degree.
    #[test]
    fn an_offset_follows_the_banking() {
        let bank = 0.7_f64;
        let here = banked(25.0, bank).at(40.0);
        let lane = here.across(2.0);
        assert!((lane.y - 2.0 * bank.sin()).abs() < 1e-4, "{lane}");
        assert!((lane.x.hypot(lane.z) - (25.0 + 2.0 * bank.cos())).abs() < 1e-4);
    }

    /// A lane up a banking whose slope changes has no corner at a point of
    /// the line. The line is straight along +x with a point at each metre,
    /// and its banking is `0.6 · sin(s / 4)` rad. The lane is 1.65 m up the
    /// banking. Its direction just before a point and just after it differ
    /// by the curvature of the lane over the 3 mm between the two
    /// measurements only. With a linear blend of the up directions the
    /// direction turned by as much as 62 mrad at a point.
    #[test]
    fn a_lane_on_a_banking_has_no_corner_at_a_point() {
        let bank = |s: f64| 0.6 * (s / 4.0).sin();
        let nodes: Vec<RouteNode> = (0..=40)
            .map(|at| {
                let s = f64::from(at);
                let (sin, cos) = bank(s).sin_cos();
                RouteNode {
                    position: DVec3::new(s, 0.0, 0.0),
                    // The right of +x is +z, and it goes up.
                    up: DVec3::new(0.0, cos, -sin),
                }
            })
            .collect();
        let route = Route::new(&nodes, Continuation::Open).expect("a route");
        let lane = |s: f64| route.at(s).across(1.65);
        // The banking at a point is that of the venue.
        for at in [3.0, 11.0, 26.0] {
            let up = lane(at) - route.at(at).position;
            assert!((up.y.atan2(up.z) - bank(at)).abs() < 1e-9, "{at}");
        }
        let step = 1e-3;
        let mut most = 0.0_f64;
        for at in 2..39 {
            let s = f64::from(at);
            let before = (lane(s - step) - lane(s - 2.0 * step)) / step;
            let after = (lane(s + 2.0 * step) - lane(s + step)) / step;
            most = most.max((after - before).length());
        }
        assert!(most < 2e-4, "{most}");
    }

    #[test]
    fn an_open_route_turns_back_on_the_same_water() {
        let route = course();
        let length = route.length();
        for s in [1.0, 77.7, 190.0, length - 2.0] {
            let (out, back) = (route.at(s), route.at(2.0 * length - s));
            assert!(out.position.distance(back.position) < 1e-9);
            assert!(out.tangent.distance(-back.tangent) < 1e-9);
            assert!(out.across(5.0).distance(back.across(5.0)) < 1e-9);
            assert!(route.at(s + 2.0 * length).position.distance(out.position) < 1e-9);
        }
        assert_eq!(route.continuation(), Continuation::Open);
    }

    #[test]
    fn a_line_without_a_direction_is_refused() {
        let new = |points: &[[f64; 2]], continuation| Route::new(&level(points), continuation);
        assert_eq!(
            new(&[[0.0, 0.0]], Continuation::Open),
            Err(RouteError::TooFewPoints(1))
        );
        assert_eq!(
            new(&[[0.0, 0.0], [1.0, 0.0]], Continuation::Closed),
            Err(RouteError::TooFewPoints(2))
        );
        assert_eq!(
            new(
                &[[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [2.0, 0.0]],
                Continuation::Open
            ),
            Err(RouteError::Repeated(1))
        );
        // A closed line that repeats its first point.
        assert_eq!(
            new(
                &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]],
                Continuation::Closed
            ),
            Err(RouteError::Repeated(3))
        );
        assert_eq!(
            new(&[[0.0, 0.0], [f64::NAN, 0.0]], Continuation::Open),
            Err(RouteError::NotFinite(1))
        );
        let mut along = level(&[[0.0, 0.0], [1.0, 0.0]]);
        along[1].up = DVec3::X;
        assert_eq!(
            Route::new(&along, Continuation::Open),
            Err(RouteError::NoUp(1))
        );
    }

    /// A circuit has a way in and a lap: the route covers the way in one
    /// time and then goes round from the point `join`, with no jump. Behind
    /// its first point it is straight.
    #[test]
    fn a_circuit_goes_round_after_its_way_in() {
        // The way in is 10 m along +x. The lap is a square of 40 m with
        // round corners, through eight points.
        let nodes = level(&[
            [-10.0, 0.0],
            [0.0, 0.0],
            [30.0, 0.0],
            [40.0, 10.0],
            [40.0, 30.0],
            [30.0, 40.0],
            [10.0, 40.0],
            [0.0, 30.0],
            [-5.0, 12.0],
        ]);
        let route = Route::new(&nodes, Continuation::Circuit { join: 1 }).expect("a circuit");
        let (from, lap) = route.lap().expect("it goes round");
        assert!((from - 10.0).abs() < 1e-9);
        assert!((route.length() - from - lap).abs() < 1e-12);
        // The lap starts where the last curve arrives, along the way in.
        let join = route.at(from);
        assert!(join.position.distance(DVec3::ZERO) < 1e-9);
        assert!(join.tangent.distance(DVec3::X) < 1e-9);
        assert!(route.at(route.length()).position.distance(DVec3::ZERO) < 1e-6);
        for s in [0.3, 17.0, 55.5, lap - 0.25] {
            for laps in [1.0, 2.0, 7.0] {
                let (first, later) = (route.at(from + s), route.at(from + s + laps * lap));
                assert!(first.position.distance(later.position) < 1e-6, "{s} {laps}");
                assert!(first.tangent.distance(later.tangent) < 1e-6, "{s} {laps}");
            }
        }
        // No jump over the way in and two laps and a half: a step of 1 cm
        // is 1 cm, and the direction turns little.
        let mut before = route.at(-3.0);
        let mut s = -3.0;
        while s < from + 2.5 * lap {
            s += 0.01;
            let here = route.at(s);
            let step = here.position.distance(before.position);
            assert!((step - 0.01).abs() < 1e-5, "{s}: {step}");
            assert!(here.tangent.distance(before.tangent) < 0.01, "{s}");
            before = here;
        }
        // Behind the first point: straight on, with the frame of the start.
        let behind = route.at(-25.0);
        assert!(behind.position.distance(DVec3::new(-35.0, 0.0, 0.0)) < 1e-9);
        assert!(behind.tangent.distance(DVec3::X) < 1e-9);
        // A lane with an offset is longer on the outside of the lap.
        assert!((route.lane_rate(5.0, 2.0) - 1.0).abs() < 1e-9);
        assert!(route.lane_rate(from + 45.0, -2.0) > 1.0);
        // A circuit that joins its first point is a closed route.
        let closed = Route::new(&nodes[1..], Continuation::Circuit { join: 0 }).expect("closed");
        let same = Route::new(&nodes[1..], Continuation::Closed).expect("closed");
        assert_eq!(closed.lap(), Some((0.0, same.length())));
        assert_eq!(closed.at(-7.0).position, same.at(-7.0).position);
        // The point `join` must leave three points for the lap.
        assert_eq!(
            Route::new(&nodes[..4], Continuation::Circuit { join: 2 }),
            Err(RouteError::TooFewPoints(4))
        );
        assert_eq!(
            Route::new(&nodes, Continuation::Open).expect("open").lap(),
            None
        );
    }

    /// A line with a sharp bend: the speed of the parameter changes much in
    /// one curve, and one five-point rule gave a step of 7.5 µm for 10 µm
    /// of arc length at 1.1038 m.
    fn hairpin() -> Route {
        Route::new(
            &level(&[[0.0, 0.0], [1.0, 0.0], [0.9, 0.05], [0.1, 0.05]]),
            Continuation::Open,
        )
        .expect("a hairpin")
    }

    #[test]
    fn a_sharp_bend_keeps_the_arc_length() {
        let route = hairpin();
        // The bend has a radius of 2 mm, thus the step is a micrometre: the
        // chord of a longer step is shorter than its arc.
        let step = 1e-6;
        let moved = |s: f64| route.at(s).position.distance(route.at(s + step).position) / step;
        assert!((moved(1.103_783_736_7) - 1.0).abs() < 1e-6);
        let mut worst = 0.0_f64;
        let count = (route.length() / 1e-3) as u32 - 1;
        for at in 0..count {
            worst = worst.max((moved(f64::from(at) * 1e-3) - 1.0).abs());
        }
        assert!(worst < 1e-6, "{worst}");
        // The table agrees with a sum of 200,000 chords of each curve.
        let chords: f64 = route
            .segments
            .iter()
            .map(|segment| {
                (0..200_000)
                    .map(|at| {
                        let u = f64::from(at) / 200_000.0;
                        segment.position(u).distance(segment.position(u + 5e-6))
                    })
                    .sum::<f64>()
            })
            .sum();
        assert!((route.length() - chords).abs() < 1e-7, "{chords}");
    }

    #[test]
    fn a_surface_that_turns_over_is_refused() {
        // The two up directions are opposite: their blend is zero at the
        // middle, and a lane would change sides there.
        let mut over = level(&[[0.0, 0.0], [10.0, 0.0]]);
        over[1].up = -DVec3::Y;
        assert_eq!(
            Route::new(&over, Continuation::Open),
            Err(RouteError::Twisted(0))
        );
        // A right angle between two points is the limit.
        let mut square = level(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]);
        square[2].up = DVec3::Z;
        assert_eq!(
            Route::new(&square, Continuation::Open),
            Err(RouteError::Twisted(1))
        );
        // A banking that changes by 44° in one curve is a surface.
        let mut banked = level(&[[0.0, 0.0], [10.0, 0.0]]);
        banked[1].up = DVec3::new(
            0.0,
            44.0_f64.to_radians().cos(),
            44.0_f64.to_radians().sin(),
        );
        let route = Route::new(&banked, Continuation::Open).expect("a banked straight");
        for at in 0..=100 {
            let here = route.at(f64::from(at) * 0.1);
            assert!(here.up.y > 0.7 && (here.normal.length() - 1.0).abs() < 1e-12);
            assert!(here.across(5.0).z > 0.0 || here.across(5.0).z < 0.0);
        }
    }

    proptest! {
        /// The table is by arc length: a small step of `s` is the same step
        /// on the ground, on each route and across each joint of segments.
        #[test]
        fn one_metre_of_arc_is_one_metre_of_ground(
            s in -5_000.0..5_000.0_f64,
            step in 0.001..0.05_f64,
        ) {
            for route in [Route::circle(30.0).unwrap(), banked(25.0, 0.7), course()] {
                let length = route.length();
                // The two steps to an end of an open route fold over it.
                let to_end = (s.rem_euclid(length)).min(length - s.rem_euclid(length));
                prop_assume!(route.continuation() == Continuation::Closed || to_end > step);
                let moved = route.at(s).position.distance(route.at(s + step).position);
                prop_assert!((moved / step - 1.0).abs() < 1e-4, "{moved} for {step}");
            }
        }

        /// The frame is a right-handed set of unit vectors, and it does not
        /// jump.
        #[test]
        fn the_frame_is_square_and_smooth(s in -5_000.0..5_000.0_f64) {
            for route in [Route::circle(30.0).unwrap(), banked(25.0, 0.7), course()] {
                let here = route.at(s);
                for unit in [here.tangent, here.normal, here.up] {
                    prop_assert!((unit.length() - 1.0).abs() < 1e-9);
                }
                prop_assert!(here.tangent.dot(here.normal).abs() < 1e-9);
                prop_assert!(here.tangent.dot(here.up).abs() < 1e-9);
                prop_assert!(here.up.y > 0.0);
                if route.continuation() == Continuation::Closed {
                    prop_assert!(here.tangent.cross(here.up).distance(here.normal) < 1e-9);
                }
                let next = route.at(s + 1e-5);
                prop_assert!(here.across(4.0).distance(next.across(4.0)) < 1e-4);
            }
        }
    }
}
