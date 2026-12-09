// SPDX-License-Identifier: GPL-3.0-or-later
//! Analytic inverse kinematics for one arm: the shoulder, a hinged elbow
//! and the wrist, with the hand's orientation given.
//!
//! The method is Tolani, Goswami and Badler, "Real-time inverse kinematics
//! techniques for anthropomorphic limbs", *Graphical Models* 62(5), 2000,
//! 353-388, with the feasible ranges of the swivel angle inside the joint
//! limits after Kallmann, "Analytical inverse kinematics with body posture
//! control", *Computer Animation and Virtual Worlds* 19(2), 2008, 79-91.
//!
//! # The closed form
//!
//! With the shoulder S, the wrist W at distance D and the segment lengths
//! L1 (upper arm) and L2 (forearm):
//!
//! - The elbow's flexion follows from D alone, by the law of cosines:
//!   cos(π − flexion) = (L1² + L2² − D²) / (2 L1 L2).
//! - The elbow lies on a circle about the line from S to W (unit u): its
//!   centre C = S + u L1 cos α and radius r = L1 sin α, where
//!   cos α = (L1² + D² − L2²) / (2 L1 D) is the angle at the shoulder.
//! - The **swivel angle** φ places the elbow on that circle:
//!   E(φ) = C + r (a cos φ + b sin φ). Swivel 0 is the elbow's lowest
//!   point, a being the thorax's downward direction across u; b = a × u,
//!   so a positive swivel raises the elbow outward when the arm reaches
//!   forward.
//! - The hinge, the humerus frame's Z, is d × u with d = a cos φ + b sin φ:
//!   it is the normal of the plane of the arm, defined even for a straight
//!   arm. The elbow bends on it exactly, so the ISB carrying angle is 0.
//!
//! Every joint angle is then a function of φ alone. The humerus frame's
//! axes are affine in (cos φ, sin φ), Tolani's observation:
//! Y = −(cos α u + sin α d), Z = d × u and X = sin α u − cos α d. The
//! forearm frame is built under the hand
//! ([`SegmentFrame::forearm_under_hand`]), and the ISB readings come from
//! [`crate::replay::joint_angles`].
//!
//! # Feasible swivels
//!
//! A swivel is feasible when every ranged joint angle is inside its
//! published range: shoulder axial rotation (where the shoulder is read),
//! elbow flexion, the elbow's sideways bend (bounded by
//! [`ELBOW_CARRYING_ANGLE`]'s upper end), forearm pronation, wrist flexion
//! and wrist deviation. The ranges are hard; a goal with no feasible swivel
//! is [`Infeasible`], never a pose past a range.
//!
//! The feasible set is a union of intervals of φ, and their ends are found
//! in closed form, as Tolani finds the shoulder's: each ranged angle meets
//! a range's end where a trigonometric polynomial of φ vanishes.
//!
//! - **Constant in φ:** the elbow's flexion, and its sideways bend, which
//!   is 0.
//! - **First order** (k + c cos φ + s sin φ = 0): the shoulder's axial
//!   rotation, the two elevations past which the shoulder is not read, and
//!   the wrist's flexion. With v = E − W, |v| = L2 and the hand's axes xₕ,
//!   yₕ, zₕ, the forearm under the hand reads sin(flexion) = v·xₕ / L2,
//!   with cos(flexion) of the sign of v·yₕ: the one sine's polynomial
//!   covers a wrist bent either side of a right angle.
//! - **Second order** (adding cos 2φ and sin 2φ): forearm pronation,
//!   atan2(−L2 (h·xₕ), (h × xₕ)·v) with the hinge h; and wrist deviation,
//!   sin(deviation) = −(v·zₕ) / √(L2² − (v·xₕ)²), squared.
//!
//! A first-order polynomial is k + R cos(φ − δ), so its roots are closed
//! form: φ = δ ± acos(−k / R). A second-order one is solved without a
//! quartic: the circle is halved until each piece provably holds no root or
//! is monotone, both by a bound on the second derivative, and a monotone
//! piece's root is found by Newton's method kept inside its bracket. No
//! root is lost to ill-conditioning. The roots cut the circle into arcs; on
//! each arc no ranged angle crosses a range's end, so
//! one evaluation at the arc's middle decides it. Roots that end no
//! interval (the second branch of an atan2, a squared sign) only split an
//! arc. Nothing carries from one call to the next: the solve has no state,
//! no warm start and no iteration on the pose.
//!
//! # Choosing a swivel
//!
//! [`SwivelChoice::Nearest`] takes the feasible swivel nearest a preferred
//! one, as Kallmann does. [`SwivelChoice::LeastStrain`] takes the one whose
//! worst joint is furthest inside its range ([`strain`]): each feasible
//! interval is sampled [`STRAIN_SAMPLES`] times a turn, and the minimum is
//! refined by golden-section search between the samples on either side of
//! the best one.
//!
//! # Coordinates
//!
//! Every point and frame is in ISB right-arm coordinates (X forward, Y up,
//! Z to the arm's side). A caller mirrors a left arm across the sagittal
//! plane first, as `joint_angles` describes.

use crate::replay::hand_grip::{Vec3, add_scaled, cross, dot, length, scale};
use crate::replay::joint_angles::{
    ELBOW_CARRYING_ANGLE, ELBOW_FLEXION, ElbowAngles, FOREARM_PRONATION, Radians, RangeOfMotion,
    SHOULDER_AXIAL_ROTATION, SHOULDER_LEAST_ELEVATION, SegmentFrame, ShoulderAngles,
    WRIST_DEVIATION, WRIST_FLEXION, WristAngles, elbow, humerothoracic, wrist,
};
use std::f64::consts::{PI, TAU};

/// A length in metres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Metres(pub f64);

/// The arm's two segments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmLengths {
    /// Shoulder centre to elbow centre.
    pub upper: Metres,
    /// Elbow centre to wrist centre.
    pub forearm: Metres,
}

/// What the arm must reach, in ISB right-arm coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmGoal {
    /// The thorax, which the shoulder is read against.
    pub thorax: SegmentFrame,
    /// The shoulder centre (GH).
    pub shoulder: Vec3,
    /// The wrist centre the hand's contact asks for.
    pub wrist: Vec3,
    /// The hand's orientation the contact asks for.
    pub hand: SegmentFrame,
}

/// A joint angle with a published range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// [`SHOULDER_AXIAL_ROTATION`], where the shoulder is read.
    ShoulderAxialRotation,
    /// [`ELBOW_FLEXION`].
    ElbowFlexion,
    /// The forearm's bend off the elbow's hinge.
    ElbowSideways,
    /// [`FOREARM_PRONATION`].
    ForearmPronation,
    /// [`WRIST_FLEXION`].
    WristFlexion,
    /// [`WRIST_DEVIATION`].
    WristDeviation,
    /// A segment frame is undefined here (the palm faces along the
    /// forearm): no angle can be read, so the swivel is not feasible.
    UndefinedFrame,
}

/// Why a goal has no pose.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Infeasible {
    /// A length or a coordinate of the goal is not a finite number.
    #[error("a length or a coordinate of the goal is not a finite number")]
    NotFinite,
    /// The wrist is further from the shoulder than the arm's length.
    #[error(
        "the wrist is {:.3} m from the shoulder, beyond the arm's {:.3} m",
        distance.0,
        reach.0
    )]
    BeyondReach {
        /// Shoulder to wrist.
        distance: Metres,
        /// The two segments' lengths together.
        reach: Metres,
    },
    /// The wrist is nearer the shoulder than the two segments can fold.
    #[error(
        "the wrist is {:.3} m from the shoulder, nearer than the arm's segments leave it ({:.3} m)",
        distance.0,
        least.0
    )]
    InsideReach {
        /// Shoulder to wrist.
        distance: Metres,
        /// The difference of the two segments' lengths.
        least: Metres,
    },
    /// Reaching the wrist bends the elbow past its range.
    #[error("reaching the wrist bends the elbow {:.2} degrees, past its range", needed.degrees())]
    ElbowFlexion {
        /// The flexion the distance needs.
        needed: Radians,
    },
    /// No swivel keeps every joint inside its range. `binding` is the
    /// limit exceeded at the swivel that comes nearest.
    #[error("no swivel keeps every joint inside its range; {binding:?} binds")]
    NoSwivel {
        /// The limit exceeded where the goal comes nearest.
        binding: Limit,
    },
}

/// An arm's ISB joint angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmAngles {
    /// `None` within [`SHOULDER_LEAST_ELEVATION`] of 0 or of 180 degrees.
    pub shoulder: Option<ShoulderAngles>,
    /// The forearm relative to the humerus.
    pub elbow: ElbowAngles,
    /// The hand relative to the forearm.
    pub wrist: WristAngles,
}

/// The arm posed at one swivel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmPose {
    /// The swivel the pose is at.
    pub swivel: Radians,
    /// The elbow centre.
    pub elbow: Vec3,
    /// The humerus frame: Y up the upper arm, Z the elbow's hinge.
    pub humerus: SegmentFrame,
    /// The forearm frame, built under the hand.
    pub forearm: SegmentFrame,
    /// The ISB joint angles of the pose.
    pub angles: ArmAngles,
}

/// A feasible interval of the swivel, from `from` to `to` clockwise about
/// the shoulder–wrist line (negative by the right-hand rule about shoulder
/// toward wrist, the way the swivel grows). `to` may pass π; `to − from` is at most
/// 2π, which is the whole circle. Each end names the limit met just past it
/// (`None` for the whole circle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwivelInterval {
    /// The first feasible swivel.
    pub from: Radians,
    /// The last feasible swivel.
    pub to: Radians,
    /// The limit met just before `from`.
    pub from_limit: Option<Limit>,
    /// The limit met just after `to`.
    pub to_limit: Option<Limit>,
}

impl SwivelInterval {
    /// Whether `swivel` is inside, ends included, taken on any turn.
    #[must_use]
    pub fn contains(&self, swivel: Radians) -> bool {
        let offset = (swivel.0 - self.from.0).rem_euclid(TAU);
        offset <= self.to.0 - self.from.0
    }
}

/// How to choose among the feasible swivels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwivelChoice {
    /// The feasible swivel nearest this one (Kallmann 2008).
    Nearest(Radians),
    /// The swivel whose worst joint is furthest inside its range.
    LeastStrain,
}

/// Samples a turn of the swivel that [`SwivelChoice::LeastStrain`] starts
/// its golden-section search from: 72, five degrees apart.
pub const STRAIN_SAMPLES: usize = 72;

/// Rounding, not a tolerance: a reach or a range met to within it is met.
const ROUNDING: f64 = 1e-12;

/// The narrowest piece of the circle the root search splits, radians. Only
/// a double root, or two roots closer than this, reach it.
const NARROWEST: f64 = 1e-7;

/// One arm's closed-form solution for one goal: the elbow's circle and its
/// flexion. Every pose of the goal is a swivel on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmIk {
    goal: ArmGoal,
    /// Unit, shoulder toward wrist.
    axis: Vec3,
    /// The swivel basis across `axis`: `down` at swivel 0, `out` at π/2.
    down: Vec3,
    out: Vec3,
    centre: Vec3,
    radius: f64,
    /// The angle at the shoulder between the axis and the upper arm.
    cos_shoulder: f64,
    sin_shoulder: f64,
    forearm: f64,
}

impl ArmIk {
    /// The elbow's circle for `goal`, or why there is none.
    ///
    /// # Errors
    ///
    /// [`Infeasible::NotFinite`] when a length or a coordinate is NaN or
    /// infinite. [`Infeasible::BeyondReach`], [`Infeasible::InsideReach`] or
    /// [`Infeasible::ElbowFlexion`] when no elbow on any swivel reaches the
    /// wrist within the elbow's range.
    pub fn new(lengths: ArmLengths, goal: ArmGoal) -> Result<Self, Infeasible> {
        let (upper, forearm) = (lengths.upper.0, lengths.forearm.0);
        let vectors = [
            goal.thorax.x,
            goal.thorax.y,
            goal.thorax.z,
            goal.hand.x,
            goal.hand.y,
            goal.hand.z,
            goal.shoulder,
            goal.wrist,
        ];
        if !vectors
            .iter()
            .flatten()
            .chain([&upper, &forearm])
            .all(|value| value.is_finite())
        {
            return Err(Infeasible::NotFinite);
        }
        let to_wrist = sub(goal.wrist, goal.shoulder);
        let distance = length(to_wrist);
        let reach = upper + forearm;
        if distance > reach + ROUNDING {
            return Err(Infeasible::BeyondReach {
                distance: Metres(distance),
                reach: Metres(reach),
            });
        }
        let least = (upper - forearm).abs();
        if distance < least - ROUNDING || distance <= ROUNDING {
            return Err(Infeasible::InsideReach {
                distance: Metres(distance),
                least: Metres(least),
            });
        }
        let needed = Radians(
            PI - ((upper * upper + forearm * forearm - distance * distance)
                / (2.0 * upper * forearm))
                .clamp(-1.0, 1.0)
                .acos(),
        );
        if needed.0 > ELBOW_FLEXION.most.0 + ROUNDING {
            return Err(Infeasible::ElbowFlexion { needed });
        }
        let axis = scale(to_wrist, 1.0 / distance);
        let cos_shoulder = ((upper * upper + distance * distance - forearm * forearm)
            / (2.0 * upper * distance))
            .clamp(-1.0, 1.0);
        let sin_shoulder = (1.0 - cos_shoulder * cos_shoulder).sqrt();
        // Swivel 0 is the elbow's lowest point: the thorax's down across
        // the axis, or its back where the arm points straight down or up.
        let thorax = goal.thorax;
        let down = across(scale(thorax.y, -1.0), axis)
            .or_else(|| across(scale(thorax.x, -1.0), axis))
            .expect("the thorax's down and back are not both along one line");
        let out = cross(down, axis);
        Ok(ArmIk {
            goal,
            axis,
            down,
            out,
            centre: add_scaled(goal.shoulder, axis, upper * cos_shoulder),
            radius: upper * sin_shoulder,
            cos_shoulder,
            sin_shoulder,
            forearm,
        })
    }

    /// The arm posed at `swivel`, in closed form. `None` where the forearm
    /// frame is undefined (the palm faces along the forearm).
    #[must_use]
    pub fn pose(&self, swivel: Radians) -> Option<ArmPose> {
        let (sin, cos) = swivel.0.sin_cos();
        let toward = add_scaled(scale(self.down, cos), self.out, sin);
        let elbow_at = add_scaled(self.centre, toward, self.radius);
        let humerus =
            SegmentFrame::humerus(self.goal.shoulder, elbow_at, cross(toward, self.axis))?;
        let forearm = SegmentFrame::forearm_under_hand(elbow_at, self.goal.wrist, &self.goal.hand)?;
        Some(ArmPose {
            swivel,
            elbow: elbow_at,
            humerus,
            forearm,
            angles: ArmAngles {
                shoulder: humerothoracic(&self.goal.thorax, &humerus, SHOULDER_LEAST_ELEVATION),
                elbow: elbow(&humerus, &forearm),
                wrist: wrist(&forearm, &self.goal.hand),
            },
        })
    }

    /// The swivel that places the elbow nearest `elbow`: its direction from
    /// the circle's centre, measured from the circle's lowest point toward
    /// its outer side.
    #[must_use]
    pub fn swivel_of(&self, elbow: Vec3) -> Radians {
        let toward = sub(elbow, self.centre);
        Radians(dot(toward, self.out).atan2(dot(toward, self.down)))
    }

    /// The limit `swivel` exceeds most, and by how much (radians), or
    /// `None` when every joint is inside its range.
    #[must_use]
    pub fn exceeded(&self, swivel: Radians) -> Option<(Limit, f64)> {
        match self.pose(swivel) {
            None => Some((Limit::UndefinedFrame, f64::INFINITY)),
            Some(pose) => worst_excess(&pose.angles),
        }
    }

    fn feasible_at(&self, swivel: f64) -> bool {
        self.exceeded(Radians(swivel)).is_none()
    }

    /// The swivels where some ranged angle may meet a range's end: the
    /// roots of each angle's trigonometric polynomial, in [−π, π), sorted.
    #[must_use]
    pub fn crossings(&self) -> Vec<f64> {
        let (u, a, b) = (self.axis, self.down, self.out);
        let hand = self.goal.hand;
        let lower = self.forearm;
        // d = a cos φ + b sin φ; v = E − W; the hinge h = d × u.
        let toward = Affine {
            k: [0.0; 3],
            c: a,
            s: b,
        };
        let v = Affine {
            k: sub(self.centre, self.goal.wrist),
            c: scale(a, self.radius),
            s: scale(b, self.radius),
        };
        let hinge = toward.cross(u);
        // The humerus's X and Y (its Z is the hinge).
        let humerus_x = Affine {
            k: scale(u, self.sin_shoulder),
            c: scale(a, -self.cos_shoulder),
            s: scale(b, -self.cos_shoulder),
        };
        let humerus_y = Affine {
            k: scale(u, -self.cos_shoulder),
            c: scale(a, -self.sin_shoulder),
            s: scale(b, -self.sin_shoulder),
        };
        let up = self.goal.thorax.y;
        let mut first_order: Vec<Harmonic1> = Vec::with_capacity(7);
        let mut second_order: Vec<Harmonic2> = Vec::with_capacity(4);
        // Shoulder: atan2(−Yt·Xh, Yt·Zh) = L.
        let (across_x, across_z) = (humerus_x.dot_const(up), hinge.dot_const(up));
        for limit in [
            SHOULDER_AXIAL_ROTATION.least.0,
            SHOULDER_AXIAL_ROTATION.most.0,
        ] {
            let (sin, cos) = limit.sin_cos();
            first_order.push(across_x.scale(-cos).add(across_z.scale(-sin)));
        }
        // The shoulder is read between its least elevation and 180 degrees
        // less it: acos(Yt·Yh), so Yt·Yh = ±cos of that elevation.
        let gate = SHOULDER_LEAST_ELEVATION.0.cos();
        for cos in [gate, -gate] {
            first_order.push(humerus_y.dot_const(up).add(Harmonic1::constant(-cos)));
        }
        // Pronation: atan2(−L2 (h·xₕ), (h × xₕ)·v) = P.
        let sine_part = hinge.dot_const(hand.x).scale(lower);
        let cosine_part = hinge.cross(hand.x).dot(&v);
        for limit in [FOREARM_PRONATION.least.0, FOREARM_PRONATION.most.0] {
            let (sin, cos) = limit.sin_cos();
            second_order.push(Harmonic2::from(sine_part.scale(-cos)).add(&cosine_part.scale(-sin)));
        }
        // Wrist flexion: sin F = v·xₕ / L2, with cos F of the sign of v·yₕ.
        let volar = v.dot_const(hand.x);
        for limit in [WRIST_FLEXION.least.0, WRIST_FLEXION.most.0] {
            first_order.push(volar.add(Harmonic1::constant(-lower * limit.sin())));
        }
        first_order.push(v.dot_const(hand.y));
        // Wrist deviation: (v·zₕ)² = sin² D (L2² − (v·xₕ)²).
        let radial = v.dot_const(hand.z);
        for limit in [WRIST_DEVIATION.least.0, WRIST_DEVIATION.most.0] {
            let share = limit.sin().powi(2);
            second_order.push(
                radial
                    .product(radial)
                    .add(&volar.product(volar).scale(share))
                    .add(&Harmonic2::from(Harmonic1::constant(
                        -share * lower * lower,
                    ))),
            );
        }
        let mut roots: Vec<f64> = first_order
            .into_iter()
            .flat_map(Harmonic1::roots)
            .chain(second_order.iter().flat_map(Harmonic2::roots))
            .collect();
        roots.sort_by(f64::total_cmp);
        roots.dedup_by(|later, earlier| *later - *earlier <= ROUNDING);
        roots
    }

    /// The feasible intervals of the swivel, in ascending order of `from`
    /// from the first infeasible arc. Empty when no swivel is feasible.
    #[must_use]
    pub fn feasible(&self) -> Vec<SwivelInterval> {
        let roots = self.crossings();
        if roots.is_empty() {
            return if self.feasible_at(0.0) {
                vec![SwivelInterval {
                    from: Radians(-PI),
                    to: Radians(PI),
                    from_limit: None,
                    to_limit: None,
                }]
            } else {
                Vec::new()
            };
        }
        let count = roots.len();
        // Arc i runs from roots[i] to roots[i + 1], the last one round to
        // the first root plus a turn.
        let end = |index: usize| roots[index % count] + TAU * (index / count) as f64;
        let inside: Vec<bool> = (0..count)
            .map(|index| self.feasible_at(0.5 * (end(index) + end(index + 1))))
            .collect();
        let Some(start) = inside.iter().position(|ok| !ok) else {
            return vec![SwivelInterval {
                from: Radians(-PI),
                to: Radians(PI),
                from_limit: None,
                to_limit: None,
            }];
        };
        // The limit met just past `at`, a step into the neighbouring arc.
        let named = |at: f64, toward: f64| {
            let step = (0.25 * (toward - at).abs()).min(1e-7) * (toward - at).signum();
            self.exceeded(Radians(at + step)).map(|(limit, _)| limit)
        };
        let middle = |arc: usize| 0.5 * (end(arc) + end(arc + 1));
        let mut intervals = Vec::new();
        let mut opened: Option<usize> = None;
        for offset in 1..=count {
            let index = start + offset;
            let (was, is) = (inside[(index - 1) % count], inside[index % count]);
            if !was && is {
                opened = Some(index);
            } else if was && !is {
                let first = opened.take().expect("an interval opens before it closes");
                let (from, to) = (end(first), end(index));
                intervals.push(SwivelInterval {
                    from: Radians(self.passing(from, middle(first))),
                    to: Radians(self.passing(to, middle(index - 1))),
                    from_limit: named(from, end(first - 1)),
                    to_limit: named(to, end(index + 1)),
                });
            }
        }
        intervals
    }

    /// `end`, or where the pose there is past a range, the nearest swivel
    /// toward `middle` that is not. An end is a root of a polynomial, where
    /// rounding can leave the angle past its range, and at the elevation the
    /// shoulder is read from, a reading that starts there can be far past it.
    /// The arc's `middle` passes, and no range's end lies between the two.
    fn passing(&self, end: f64, middle: f64) -> f64 {
        if self.feasible_at(end) {
            return end;
        }
        let (mut fails, mut passes) = (end, middle);
        loop {
            let half = 0.5 * (fails + passes);
            if half == fails || half == passes {
                return passes;
            }
            if self.feasible_at(half) {
                passes = half;
            } else {
                fails = half;
            }
        }
    }

    /// The pose at the chosen feasible swivel.
    ///
    /// # Errors
    ///
    /// [`Infeasible::NoSwivel`] when no swivel keeps every joint inside its
    /// range, naming the limit exceeded where it comes nearest.
    pub fn solve(&self, choice: SwivelChoice) -> Result<ArmPose, Infeasible> {
        let intervals = self.feasible();
        if intervals.is_empty() {
            return Err(Infeasible::NoSwivel {
                binding: self.nearest_miss(),
            });
        }
        let swivel = match choice {
            SwivelChoice::Nearest(preferred) => self.nearest(&intervals, preferred),
            SwivelChoice::LeastStrain => self.least_strain(&intervals),
        };
        Ok(self.pose(swivel).expect("a feasible swivel has a pose"))
    }

    /// The feasible swivel nearest `preferred`, on the circle.
    fn nearest(&self, intervals: &[SwivelInterval], preferred: Radians) -> Radians {
        // An interval can run across a swivel that fails alone, where two of
        // its arcs meet: a step to either side of it then passes.
        if intervals
            .iter()
            .any(|interval| interval.contains(preferred))
        {
            if let Some(swivel) = [0.0, 1e-9, -1e-9]
                .map(|step| preferred.0 + step)
                .into_iter()
                .find(|swivel| self.feasible_at(*swivel))
            {
                return Radians(swivel);
            }
        }
        let apart = |swivel: f64| {
            let turn = (swivel - preferred.0).rem_euclid(TAU);
            turn.min(TAU - turn)
        };
        let end = intervals
            .iter()
            .flat_map(|interval| [interval.from.0, interval.to.0])
            .min_by(|left, right| apart(*left).total_cmp(&apart(*right)))
            .expect("at least one interval");
        Radians(end)
    }

    /// The limit exceeded where the worst limit is exceeded least: at the
    /// crossings and the middles of the arcs between them.
    fn nearest_miss(&self) -> Limit {
        let roots = self.crossings();
        let wrapped = roots.first().map(|first| first + TAU);
        let middles = roots
            .iter()
            .zip(roots.iter().skip(1).chain(wrapped.iter()))
            .map(|(from, to)| 0.5 * (from + to));
        roots
            .iter()
            .copied()
            .chain(middles)
            .chain(std::iter::once(0.0))
            .filter_map(|swivel| self.exceeded(Radians(swivel)))
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map_or(Limit::UndefinedFrame, |(limit, _)| limit)
    }

    fn least_strain(&self, intervals: &[SwivelInterval]) -> Radians {
        // A swivel past a range is no candidate, whatever its strain.
        let strain_at = |swivel: f64| match self.pose(Radians(swivel)) {
            Some(pose) if worst_excess(&pose.angles).is_none() => strain(&pose.angles),
            _ => f64::INFINITY,
        };
        let step = TAU / STRAIN_SAMPLES as f64;
        let mut best = (f64::INFINITY, 0.0, 0.0, 0.0);
        for interval in intervals {
            let (from, to) = (interval.from.0, interval.to.0);
            let count = ((to - from) / step).floor() as usize;
            let candidates = (0..=count)
                .map(|index| from + step * index as f64)
                .chain(std::iter::once(to));
            for swivel in candidates {
                let value = strain_at(swivel);
                if value < best.0 {
                    best = (value, swivel, from, to);
                }
            }
        }
        let (_, swivel, from, to) = best;
        // Golden-section search on the neighbouring samples' span.
        let (low, high) = ((swivel - step).max(from), (swivel + step).min(to));
        let refined = golden_minimum(strain_at, low, high);
        Radians(if strain_at(refined) <= strain_at(swivel) {
            refined
        } else {
            swivel
        })
    }
}

/// The minimum of `value` on [`low`, `high`] by golden-section search,
/// one evaluation a step, to 1e-9 of the argument. It assumes one minimum
/// in the bracket; the caller brackets it from a grid. Where the floats
/// are too coarse to narrow the bracket that far, it stops there and
/// returns the best point it evaluated.
#[must_use]
pub fn golden_minimum(value: impl Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    const TOLERANCE: f64 = 1e-9;
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    let mut left = high - ratio * (high - low);
    let mut right = low + ratio * (high - low);
    let (mut at_left, mut at_right) = (value(left), value(right));
    let mut best = if at_left <= at_right {
        (at_left, left)
    } else {
        (at_right, right)
    };
    while high - low > TOLERANCE {
        let width = high - low;
        let evaluated = if at_left <= at_right {
            high = right;
            right = left;
            at_right = at_left;
            left = high - ratio * (high - low);
            at_left = value(left);
            (at_left, left)
        } else {
            low = left;
            left = right;
            at_left = at_right;
            right = low + ratio * (high - low);
            at_right = value(right);
            (at_right, right)
        };
        if evaluated.0 < best.0 {
            best = evaluated;
        }
        if high - low >= width {
            return best.1;
        }
    }
    0.5 * (low + high)
}

/// The ranged angles of `angles`, each with its range: the published
/// ranges, and the elbow's sideways bend against ±[`ELBOW_CARRYING_ANGLE`]'s
/// upper end.
fn ranged(angles: &ArmAngles) -> impl Iterator<Item = (Limit, Radians, RangeOfMotion)> {
    let sideways = RangeOfMotion {
        least: Radians(-ELBOW_CARRYING_ANGLE.most.0),
        most: ELBOW_CARRYING_ANGLE.most,
        least_source: ELBOW_CARRYING_ANGLE.most_source,
        most_source: ELBOW_CARRYING_ANGLE.most_source,
    };
    angles
        .shoulder
        .map(|shoulder| {
            (
                Limit::ShoulderAxialRotation,
                shoulder.axial_rotation,
                SHOULDER_AXIAL_ROTATION,
            )
        })
        .into_iter()
        .chain([
            (Limit::ElbowFlexion, angles.elbow.flexion, ELBOW_FLEXION),
            (Limit::ElbowSideways, angles.elbow.carrying, sideways),
            (
                Limit::ForearmPronation,
                angles.elbow.pronation,
                FOREARM_PRONATION,
            ),
            (Limit::WristFlexion, angles.wrist.flexion, WRIST_FLEXION),
            (
                Limit::WristDeviation,
                angles.wrist.ulnar_deviation,
                WRIST_DEVIATION,
            ),
        ])
}

/// The limit exceeded most, by how much, or `None` inside every range.
fn worst_excess(angles: &ArmAngles) -> Option<(Limit, f64)> {
    ranged(angles)
        .filter_map(|(limit, angle, range)| {
            let excess = range.excess(angle);
            (excess > ROUNDING).then_some((limit, excess))
        })
        .max_by(|left, right| left.1.total_cmp(&right.1))
}

/// How near its range's ends the worst joint is: for each ranged angle,
/// its distance from the range's middle over half the range's width (0 at
/// the middle, 1 at an end), and the largest of them.
#[must_use]
pub fn strain(angles: &ArmAngles) -> f64 {
    ranged(angles)
        .map(|(_, angle, range)| {
            let middle = 0.5 * (range.least.0 + range.most.0);
            let half = 0.5 * (range.most.0 - range.least.0);
            // On the circle, as the range reads it (`RangeOfMotion::excess`).
            let off = (angle.0 - middle + PI).rem_euclid(TAU) - PI;
            off.abs() / half
        })
        .fold(0.0, f64::max)
}

/// A vector affine in (cos φ, sin φ): k + c cos φ + s sin φ.
#[derive(Debug, Clone, Copy)]
struct Affine {
    k: Vec3,
    c: Vec3,
    s: Vec3,
}

impl Affine {
    fn dot_const(&self, other: Vec3) -> Harmonic1 {
        Harmonic1 {
            k: dot(self.k, other),
            c: dot(self.c, other),
            s: dot(self.s, other),
        }
    }

    /// `self × other`, for a constant `other`.
    fn cross(&self, other: Vec3) -> Affine {
        Affine {
            k: cross(self.k, other),
            c: cross(self.c, other),
            s: cross(self.s, other),
        }
    }

    fn dot(&self, other: &Affine) -> Harmonic2 {
        let (k, c, s) = (self.k, self.c, self.s);
        let (ok, oc, os) = (other.k, other.c, other.s);
        // cos² = (1 + cos 2φ)/2, sin² = (1 − cos 2φ)/2, cos sin = sin 2φ / 2.
        let (cc, ss, cs) = (dot(c, oc), dot(s, os), dot(c, os) + dot(s, oc));
        Harmonic2([
            dot(k, ok) + 0.5 * (cc + ss),
            dot(k, oc) + dot(c, ok),
            dot(k, os) + dot(s, ok),
            0.5 * (cc - ss),
            0.5 * cs,
        ])
    }
}

/// k + c cos φ + s sin φ.
#[derive(Debug, Clone, Copy)]
struct Harmonic1 {
    k: f64,
    c: f64,
    s: f64,
}

impl Harmonic1 {
    const fn constant(k: f64) -> Self {
        Self { k, c: 0.0, s: 0.0 }
    }

    fn add(self, other: Self) -> Self {
        Self {
            k: self.k + other.k,
            c: self.c + other.c,
            s: self.s + other.s,
        }
    }

    fn scale(self, by: f64) -> Self {
        Self {
            k: self.k * by,
            c: self.c * by,
            s: self.s * by,
        }
    }

    /// The roots in [−π, π). The polynomial is k + R cos(φ − δ), with
    /// R = √(c² + s²) and δ = atan2(s, c), so φ = δ ± acos(−k / R).
    fn roots(self) -> impl Iterator<Item = f64> {
        let amplitude = self.c.hypot(self.s);
        let cosine = -self.k / amplitude;
        let met = amplitude > 0.0 && cosine.abs() <= 1.0 + ROUNDING;
        let centre = self.s.atan2(self.c);
        let spread = cosine.clamp(-1.0, 1.0).acos();
        met.then(|| [centre - spread, centre + spread].map(wrapped))
            .into_iter()
            .flatten()
    }

    fn product(self, other: Self) -> Harmonic2 {
        let (cc, ss, cs) = (
            self.c * other.c,
            self.s * other.s,
            self.c * other.s + self.s * other.c,
        );
        Harmonic2([
            self.k * other.k + 0.5 * (cc + ss),
            self.k * other.c + self.c * other.k,
            self.k * other.s + self.s * other.k,
            0.5 * (cc - ss),
            0.5 * cs,
        ])
    }
}

/// a0 + a1 cos φ + b1 sin φ + a2 cos 2φ + b2 sin 2φ, as `[a0, a1, b1, a2,
/// b2]`.
#[derive(Debug, Clone, Copy)]
struct Harmonic2([f64; 5]);

impl From<Harmonic1> for Harmonic2 {
    fn from(first: Harmonic1) -> Self {
        Harmonic2([first.k, first.c, first.s, 0.0, 0.0])
    }
}

impl Harmonic2 {
    fn add(&self, other: &Self) -> Self {
        Harmonic2([0, 1, 2, 3, 4].map(|i| self.0[i] + other.0[i]))
    }

    fn scale(&self, by: f64) -> Self {
        Harmonic2(self.0.map(|value| value * by))
    }

    fn at(&self, angle: f64) -> f64 {
        let [a0, a1, b1, a2, b2] = self.0;
        let (sin, cos) = angle.sin_cos();
        let (sin2, cos2) = (2.0 * sin * cos, (cos - sin) * (cos + sin));
        a0 + a1 * cos + b1 * sin + a2 * cos2 + b2 * sin2
    }

    fn slope(&self, angle: f64) -> f64 {
        let [_, a1, b1, a2, b2] = self.0;
        let (sin, cos) = angle.sin_cos();
        let (sin2, cos2) = (2.0 * sin * cos, (cos - sin) * (cos + sin));
        -a1 * sin + b1 * cos - 2.0 * a2 * sin2 + 2.0 * b2 * cos2
    }

    /// The roots in [−π, π), none of them lost. With M ≥ |f″| everywhere, a
    /// piece of half-width h about m holds no root where
    /// |f(m)| > |f′(m)| h + M h² / 2, and is monotone where |f′(m)| > M h,
    /// so that a change of sign brackets its one root. Any other piece is
    /// halved. A piece [`NARROWEST`] wide that is neither gives its middle:
    /// there a root is double, or two are that close. A root more than there
    /// is only splits an arc.
    fn roots(&self) -> Vec<f64> {
        let [a0, a1, b1, a2, b2] = self.0;
        let bend = a1.hypot(b1) + 4.0 * a2.hypot(b2);
        let mut found = Vec::new();
        // A constant has no roots, or is zero everywhere and cuts nothing.
        if bend == 0.0 {
            return found;
        }
        let rounding = 1e-14 * (a0.abs() + bend);
        // φ = ±π is one point, whose two readings round apart.
        if self.at(PI).abs() <= rounding {
            found.push(-PI);
        }
        let mut pieces = vec![(-PI, PI)];
        while let Some((low, high)) = pieces.pop() {
            let (middle, half) = (0.5 * (low + high), 0.5 * (high - low));
            let (value, slope) = (self.at(middle), self.slope(middle));
            if value.abs() > slope.abs() * half + 0.5 * bend * half * half + rounding {
                continue;
            }
            if slope.abs() > bend * half {
                found.extend(self.bracketed(low, high).map(wrapped));
            } else if high - low <= NARROWEST {
                found.push(wrapped(middle));
            } else {
                pieces.extend([(low, middle), (middle, high)]);
            }
        }
        found
    }

    /// The root between `low` and `high`, where the polynomial is monotone,
    /// by Newton's method, halving the bracket where a step leaves it.
    /// `None` where it does not change sign.
    fn bracketed(&self, mut low: f64, mut high: f64) -> Option<f64> {
        let (at_low, at_high) = (self.at(low), self.at(high));
        if at_low == 0.0 {
            return Some(low);
        }
        if at_high == 0.0 {
            return Some(high);
        }
        if (at_low > 0.0) == (at_high > 0.0) {
            return None;
        }
        let mut root = 0.5 * (low + high);
        for _ in 0..64 {
            let value = self.at(root);
            if value == 0.0 {
                break;
            }
            if (value > 0.0) == (at_low > 0.0) {
                low = root;
            } else {
                high = root;
            }
            let newton = root - value / self.slope(root);
            let next = if newton > low && newton < high {
                newton
            } else {
                0.5 * (low + high)
            };
            let moved = (next - root).abs();
            root = next;
            if moved <= 1e-15 {
                break;
            }
        }
        Some(root)
    }
}

/// `angle` taken into [−π, π).
fn wrapped(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

fn sub(left: Vec3, right: Vec3) -> Vec3 {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

/// The unit part of `vector` across the unit `axis`, if it has one.
fn across(vector: Vec3, axis: Vec3) -> Option<Vec3> {
    let rest = add_scaled(vector, axis, -dot(vector, axis));
    let len = length(rest);
    (len > 1e-9).then(|| scale(rest, 1.0 / len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::joint_angles::hinge;

    /// Coordinates are ISB right-arm: X forward, Y up, Z to the right.
    const THORAX: SegmentFrame = SegmentFrame {
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    };

    const LENGTHS: ArmLengths = ArmLengths {
        upper: Metres(0.30),
        forearm: Metres(0.26),
    };

    /// The thumb up, the fingers forward and the palm toward the midline:
    /// Y (proximal) back, Z (radial) up, so X (volar) = Y × Z = −Z.
    fn thumb_up() -> SegmentFrame {
        SegmentFrame::from_y_and_z([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).expect("hand")
    }

    fn goal(wrist_at: Vec3, hand: SegmentFrame) -> ArmGoal {
        ArmGoal {
            thorax: THORAX,
            shoulder: [0.0; 3],
            wrist: wrist_at,
            hand,
        }
    }

    /// Forward, down and out: D² = 0.35² + 0.20² + 0.05² = 0.165.
    fn reaching() -> ArmIk {
        ArmIk::new(LENGTHS, goal([0.35, -0.20, 0.05], thumb_up())).expect("in reach")
    }

    /// The ISB angles read again from the posed points alone, by another
    /// route than the solver's: the hinge from the three joint centres
    /// (`joint_angles::hinge`), not from the swivel basis.
    fn reread(goal: &ArmGoal, elbow_at: Vec3) -> ArmAngles {
        let axis = hinge(goal.shoulder, elbow_at, goal.wrist).expect("a bent arm");
        let humerus = SegmentFrame::humerus(goal.shoulder, elbow_at, axis).expect("humerus");
        let forearm =
            SegmentFrame::forearm_under_hand(elbow_at, goal.wrist, &goal.hand).expect("forearm");
        ArmAngles {
            shoulder: humerothoracic(&goal.thorax, &humerus, SHOULDER_LEAST_ELEVATION),
            elbow: elbow(&humerus, &forearm),
            wrist: wrist(&forearm, &goal.hand),
        }
    }

    /// Every ranged joint inside its range, judged directly against the
    /// typed ranges. An interval's end is on a range's end, so 1e-9 rad is
    /// allowed there: the re-read takes another route and rounds apart.
    fn inside(angles: &ArmAngles) -> bool {
        const ROUND: f64 = 1e-9;
        let within = |range: RangeOfMotion, angle: Radians| range.excess(angle) <= ROUND;
        let sideways = angles.elbow.carrying.0.abs() <= ELBOW_CARRYING_ANGLE.most.0 + ROUND;
        angles
            .shoulder
            .is_none_or(|shoulder| within(SHOULDER_AXIAL_ROTATION, shoulder.axial_rotation))
            && within(ELBOW_FLEXION, angles.elbow.flexion)
            && sideways
            && within(FOREARM_PRONATION, angles.elbow.pronation)
            && within(WRIST_FLEXION, angles.wrist.flexion)
            && within(WRIST_DEVIATION, angles.wrist.ulnar_deviation)
    }

    /// The grid the tests check the closed form against: 7,200 swivels,
    /// three arc-minutes apart.
    const FINE: usize = 7200;

    fn fine(index: usize) -> Radians {
        Radians(-PI + TAU * index as f64 / FINE as f64)
    }

    /// Hands in several attitudes, and wrists forward, down, out and up,
    /// so that every limit meets a range's end on some goal.
    fn goals() -> Vec<ArmGoal> {
        let hands = [
            thumb_up(),
            SegmentFrame::from_y_and_z([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]).expect("palm down"),
            SegmentFrame::from_y_and_z([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]).expect("palm in, up"),
            SegmentFrame::from_y_and_z([-0.6, 0.8, 0.0], [0.0, 0.0, 1.0]).expect("oblique"),
        ];
        let wrists = [
            [0.35, -0.20, 0.05],
            [0.40, 0.0, 0.15],
            [0.20, -0.35, 0.10],
            [0.30, 0.25, 0.15],
            [0.0, 0.30, 0.35],
            [0.10, -0.20, 0.40],
        ];
        hands
            .iter()
            .flat_map(|hand| wrists.map(|wrist_at| goal(wrist_at, *hand)))
            .collect()
    }

    /// Each ranged angle, re-read from the posed points, with its range.
    fn reread_ranged(goal: &ArmGoal, swivel: Radians, ik: &ArmIk) -> Vec<(Limit, f64, [f64; 2])> {
        let Some(pose) = ik.pose(swivel) else {
            return Vec::new();
        };
        let angles = reread(goal, pose.elbow);
        let mut ranged = vec![
            (
                Limit::ForearmPronation,
                angles.elbow.pronation.0,
                [FOREARM_PRONATION.least.0, FOREARM_PRONATION.most.0],
            ),
            (
                Limit::WristFlexion,
                angles.wrist.flexion.0,
                [WRIST_FLEXION.least.0, WRIST_FLEXION.most.0],
            ),
            (
                Limit::WristDeviation,
                angles.wrist.ulnar_deviation.0,
                [WRIST_DEVIATION.least.0, WRIST_DEVIATION.most.0],
            ),
        ];
        if let Some(shoulder) = angles.shoulder {
            ranged.push((
                Limit::ShoulderAxialRotation,
                shoulder.axial_rotation.0,
                [
                    SHOULDER_AXIAL_ROTATION.least.0,
                    SHOULDER_AXIAL_ROTATION.most.0,
                ],
            ));
        }
        ranged
    }

    fn sub3(left: Vec3, right: Vec3) -> Vec3 {
        [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
    }

    /// Lengths .30 and .26 reach 0.56 and fold to 0.04. At D = 0.10 the
    /// elbow's inside angle is acos((0.09 + 0.0676 − 0.01) / 0.156) =
    /// acos(0.94615) = 18.89 degrees, a flexion of 161.11, past 150.
    #[test]
    fn a_goal_out_of_reach_or_past_the_elbow_is_infeasible() {
        let at = |distance: f64| ArmIk::new(LENGTHS, goal([distance, 0.0, 0.0], thumb_up()));
        assert!(matches!(at(0.60), Err(Infeasible::BeyondReach { .. })));
        assert!(matches!(at(0.02), Err(Infeasible::InsideReach { .. })));
        let Err(Infeasible::ElbowFlexion { needed }) = at(0.10) else {
            panic!("{:?}", at(0.10));
        };
        assert!(
            (needed.degrees() - 161.11).abs() < 0.01,
            "{}",
            needed.degrees()
        );
        assert!(at(0.56).is_ok() && at(0.30).is_ok());
    }

    /// At every swivel the segments keep their lengths, the elbow is on
    /// its hinge (no carrying angle, so inside the sourced bound), and the
    /// ISB flexion is the bend between the segments. By hand:
    /// cos(π − flexion) = (0.09 + 0.0676 − 0.165) / 0.156 = −0.04744, a
    /// flexion of 87.28 degrees.
    #[test]
    fn every_swivel_keeps_the_segments_and_the_hinge() {
        let ik = reaching();
        let shoulder = [0.0; 3];
        let wrist_at = [0.35, -0.20, 0.05];
        for step in 0..72 {
            let swivel = Radians::from_degrees(-180.0 + 5.0 * f64::from(step));
            let pose = ik.pose(swivel).expect("a pose");
            let upper = sub3(pose.elbow, shoulder);
            let lower = sub3(wrist_at, pose.elbow);
            assert!((length(upper) - 0.30).abs() < 1e-12, "{swivel:?}");
            assert!((length(lower) - 0.26).abs() < 1e-12, "{swivel:?}");
            let carrying = pose.angles.elbow.carrying.0;
            assert!(carrying.abs() < 1e-9, "{swivel:?}: {carrying}");
            assert!(carrying.abs() <= ELBOW_CARRYING_ANGLE.most.0);
            let bend = (dot(upper, lower) / (0.30 * 0.26)).acos();
            assert!(
                (pose.angles.elbow.flexion.0 - bend).abs() < 1e-9,
                "{swivel:?}"
            );
            assert!((bend.to_degrees() - 87.28).abs() < 0.01);
        }
    }

    /// Swivel 0 is the elbow's lowest point, and a quarter turn raises it
    /// outward (+Z, the arm's side) for an arm reaching forward.
    #[test]
    fn swivel_zero_is_the_elbow_lowest_and_positive_turns_it_out() {
        let ik = ArmIk::new(LENGTHS, goal([0.45, 0.0, 0.0], thumb_up())).expect("in reach");
        let low = ik.pose(Radians(0.0)).expect("pose").elbow;
        for step in 1..36 {
            let other = ik
                .pose(Radians::from_degrees(10.0 * f64::from(step)))
                .expect("pose")
                .elbow;
            assert!(other[1] > low[1], "{step}");
        }
        let out = ik.pose(Radians::from_degrees(90.0)).expect("pose").elbow;
        assert!(out[2] > 0.0 && out[1].abs() < 1e-12, "{out:?}");
    }

    /// Inside every feasible interval each joint, read again from the
    /// posed points, is inside its range; just past each end some joint is
    /// not, and it is the limit the end names.
    #[test]
    fn feasible_intervals_hold_every_joint_inside_its_range() {
        for wrist_at in [[0.35, -0.20, 0.05], [0.40, 0.0, 0.15], [0.20, -0.35, 0.10]] {
            let goal = goal(wrist_at, thumb_up());
            let ik = ArmIk::new(LENGTHS, goal).expect("in reach");
            let intervals = ik.feasible();
            assert!(!intervals.is_empty(), "{wrist_at:?}");
            for interval in &intervals {
                let (from, to) = (interval.from.0, interval.to.0);
                for step in 0..=50 {
                    let swivel = from + (to - from) * f64::from(step) / 50.0;
                    let pose = ik.pose(Radians(swivel)).expect("pose");
                    assert!(inside(&reread(&goal, pose.elbow)), "{wrist_at:?} {swivel}");
                }
                if to - from < TAU {
                    for (beyond, limit) in [
                        (from - 1e-6, interval.from_limit),
                        (to + 1e-6, interval.to_limit),
                    ] {
                        let exceeded = ik.exceeded(Radians(beyond));
                        assert_eq!(exceeded.map(|(found, _)| found), limit, "{wrist_at:?}");
                        let pose = ik.pose(Radians(beyond)).expect("pose");
                        assert!(!inside(&reread(&goal, pose.elbow)), "{wrist_at:?} {beyond}");
                    }
                }
            }
        }
    }

    /// Tolani's closed form, as an independent route to the shoulder's
    /// limit swivels. The humerus axes are affine in (cos φ, sin φ):
    /// Xh = sin α u − cos α d and Zh = d × u, with d = a cos φ + b sin φ.
    /// Axial rotation atan2(−Yt·Xh, Yt·Zh) equals a limit L where
    /// −(Yt·Xh) cos L − (Yt·Zh) sin L = 0, which is P cos φ + Q sin φ + R
    /// = 0, solved as φ = atan2(Q, P) ± acos(−R / √(P² + Q²)) (`cos_term`,
    /// `sin_term` and `constant` below; a is `down`, b is `out`, u is
    /// `along`). At every
    /// root where the arm reads that limit, the solver's pose reads it too,
    /// and each interval end named by the shoulder is one of the roots.
    #[test]
    fn the_shoulder_limits_match_tolanis_closed_form() {
        let palm_down =
            SegmentFrame::from_y_and_z([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]).expect("hand");
        for (wrist_at, hand) in [
            ([0.35, -0.20, 0.05], thumb_up()),
            ([0.40, 0.0, 0.15], palm_down),
        ] {
            shoulder_limits_match_tolani(wrist_at, hand);
        }
    }

    fn shoulder_limits_match_tolani(wrist_at: Vec3, hand: SegmentFrame) {
        let ik = ArmIk::new(LENGTHS, goal(wrist_at, hand)).expect("in reach");
        let distance = length(wrist_at);
        let along = scale(wrist_at, 1.0 / distance);
        let cos_alpha = (0.09 + distance * distance - 0.0676) / (2.0 * 0.30 * distance);
        let sin_alpha = (1.0 - cos_alpha * cos_alpha).sqrt();
        let down = ik.down;
        let out = cross(down, along);
        let yt = THORAX.y;
        let mut roots = Vec::new();
        for limit in [
            SHOULDER_AXIAL_ROTATION.least.0,
            SHOULDER_AXIAL_ROTATION.most.0,
        ] {
            let (sin_l, cos_l) = limit.sin_cos();
            // −(Yt·Xh) cos L − (Yt·Zh) sin L, term by term.
            let cos_term = cos_alpha * dot(yt, down) * cos_l - dot(yt, cross(down, along)) * sin_l;
            let sin_term = cos_alpha * dot(yt, out) * cos_l - dot(yt, cross(out, along)) * sin_l;
            let constant = -sin_alpha * dot(yt, along) * cos_l;
            let size = cos_term.hypot(sin_term);
            if constant.abs() > size {
                continue;
            }
            for sign in [1.0, -1.0] {
                let root = sin_term.atan2(cos_term) + sign * (-constant / size).acos();
                let pose = ik.pose(Radians(root)).expect("pose");
                let Some(shoulder) = pose.angles.shoulder else {
                    continue;
                };
                // The equation also holds at L + π; keep the true roots.
                if (shoulder.axial_rotation.0 - limit).abs() < 1e-6 {
                    assert!((shoulder.axial_rotation.0 - limit).abs() < 1e-9, "{root}");
                    roots.push(root);
                }
            }
        }
        assert!(
            !roots.is_empty(),
            "the shoulder reaches a limit on this goal"
        );
        let named: Vec<f64> = ik
            .feasible()
            .iter()
            .flat_map(|i| [(i.from.0, i.from_limit), (i.to.0, i.to_limit)])
            .filter(|(_, limit)| *limit == Some(Limit::ShoulderAxialRotation))
            .map(|(end, _)| end)
            .collect();
        assert!(!named.is_empty(), "an interval ends on the shoulder here");
        for end in named {
            let apart = roots
                .iter()
                .map(|root| {
                    let turn = (end - root).rem_euclid(TAU);
                    turn.min(TAU - turn)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(
                apart < 1e-9,
                "end {end} is {apart} rad from a closed-form root"
            );
        }
    }

    /// Tolani's method for every limit, checked by another route: where a
    /// re-read angle crosses one of its range's ends between neighbours of
    /// the fine grid, bisection on the re-read angle finds the crossing,
    /// and it is within 1e-9 rad of a closed-form root. Jumps of more than a
    /// radian between neighbours are an atan2's branch, not a crossing.
    #[test]
    fn every_limit_crossing_is_a_closed_form_root() {
        let mut checked = std::collections::BTreeMap::new();
        for goal in goals() {
            let Ok(ik) = ArmIk::new(LENGTHS, goal) else {
                continue;
            };
            let roots = ik.crossings();
            let read = |swivel: f64, limit: Limit| {
                reread_ranged(&goal, Radians(swivel), &ik)
                    .into_iter()
                    .find(|(found, _, _)| *found == limit)
                    .map(|(_, angle, range)| (angle, range))
            };
            for index in 0..FINE {
                let (low, high) = (fine(index).0, fine(index + 1).0);
                for (limit, angle, range) in reread_ranged(&goal, Radians(low), &ik) {
                    let Some((next, _)) = read(high, limit) else {
                        continue;
                    };
                    if (next - angle).abs() > 1.0 {
                        continue;
                    }
                    for bound in range {
                        if (angle - bound) * (next - bound) > 0.0 || angle == bound {
                            continue;
                        }
                        let (mut below, mut above) = (low, high);
                        for _ in 0..60 {
                            let middle = 0.5 * (below + above);
                            let Some((there, _)) = read(middle, limit) else {
                                break;
                            };
                            if (there - bound) * (angle - bound) > 0.0 {
                                below = middle;
                            } else {
                                above = middle;
                            }
                        }
                        let crossing = 0.5 * (below + above);
                        let apart = roots
                            .iter()
                            .map(|root| {
                                let turn = (crossing - root).rem_euclid(TAU);
                                turn.min(TAU - turn)
                            })
                            .fold(f64::INFINITY, f64::min);
                        assert!(
                            apart < 1e-9,
                            "{limit:?} meets {bound} at {crossing}, {apart} rad from a root"
                        );
                        *checked.entry(format!("{limit:?}")).or_insert(0) += 1;
                    }
                }
            }
        }
        for limit in [
            Limit::ShoulderAxialRotation,
            Limit::ForearmPronation,
            Limit::WristFlexion,
            Limit::WristDeviation,
        ] {
            assert!(
                checked
                    .get(&format!("{limit:?}"))
                    .is_some_and(|count| *count > 0),
                "no goal crosses {limit:?}: {checked:?}"
            );
        }
    }

    /// The closed-form intervals are the feasible set: on the fine grid a
    /// swivel is feasible exactly when an interval holds it, apart from
    /// swivels within 1e-6 rad of an end.
    #[test]
    fn the_intervals_are_the_feasible_set_on_a_fine_grid() {
        let mut both = [0, 0];
        for goal in goals() {
            let Ok(ik) = ArmIk::new(LENGTHS, goal) else {
                continue;
            };
            let intervals = ik.feasible();
            both[usize::from(intervals.is_empty())] += 1;
            for index in 0..FINE {
                let swivel = fine(index);
                let near_end = intervals.iter().any(|interval| {
                    [interval.from.0, interval.to.0].iter().any(|end| {
                        let turn = (swivel.0 - end).rem_euclid(TAU);
                        turn.min(TAU - turn) < 1e-6
                    })
                });
                if near_end {
                    continue;
                }
                let held = intervals.iter().any(|interval| interval.contains(swivel));
                let feasible = ik
                    .pose(swivel)
                    .is_some_and(|pose| inside(&reread(&goal, pose.elbow)));
                assert_eq!(held, feasible, "{:?} at {swivel:?}", goal.wrist);
            }
        }
        assert!(
            both[0] > 0 && both[1] > 0,
            "feasible and infeasible goals: {both:?}"
        );
    }

    /// A wrist 91 degrees extended, past a right angle and inside the 92
    /// the range allows: the hand turned from the forearm at swivel 0, so
    /// that swivel is feasible and reads it.
    #[test]
    fn a_wrist_extended_past_a_right_angle_is_feasible() {
        let wrist_at = [0.45, 0.0, 0.0];
        let thumb = ArmIk::new(LENGTHS, goal(wrist_at, thumb_up())).expect("in reach");
        let rest = thumb.pose(Radians(0.0)).expect("pose");
        let fy = scale(sub3(rest.elbow, wrist_at), 1.0 / 0.26);
        let fx = scale(rest.humerus.z, -1.0);
        let fz = cross(fx, fy);
        let (sin, cos) = (-91f64).to_radians().sin_cos();
        let hand = SegmentFrame {
            x: add_scaled(scale(fx, cos), fy, sin),
            y: add_scaled(scale(fx, -sin), fy, cos),
            z: fz,
        };
        let ik = ArmIk::new(LENGTHS, goal(wrist_at, hand)).expect("in reach");
        let pose = ik.pose(Radians(0.0)).expect("pose");
        assert!((pose.angles.wrist.flexion.degrees() + 91.0).abs() < 1e-9);
        assert_eq!(ik.exceeded(Radians(0.0)), None);
        let intervals = ik.feasible();
        assert!(
            intervals.iter().any(|i| i.contains(Radians(0.0))),
            "{intervals:?}"
        );
        let chosen = ik.solve(SwivelChoice::Nearest(Radians(0.0))).expect("pose");
        assert_eq!(chosen.swivel, Radians(0.0));
    }

    /// Past the elevation the shoulder is read from, its reading can start
    /// far past the axial range, so the root there is not itself a pose. The
    /// solver's answers beside it are.
    #[test]
    fn a_swivel_at_the_reading_gate_passes_every_range() {
        let mut gates = 0;
        for goal in gate_goals() {
            let Ok(ik) = ArmIk::new(LENGTHS, goal) else {
                continue;
            };
            let failing: Vec<f64> = ik
                .crossings()
                .into_iter()
                .filter(|root| {
                    ik.pose(Radians(*root)).is_some_and(|pose| {
                        let read = pose.angles.shoulder.is_some();
                        let height = dot(pose.humerus.y, goal.thorax.y).clamp(-1.0, 1.0);
                        let at_gate = (height.abs() - SHOULDER_LEAST_ELEVATION.0.cos()).abs();
                        read && at_gate < 1e-9 && ik.exceeded(Radians(*root)).is_some()
                    })
                })
                .collect();
            for root in failing {
                if ik.feasible().is_empty() {
                    continue;
                }
                for choice in [
                    SwivelChoice::Nearest(Radians(root)),
                    SwivelChoice::LeastStrain,
                ] {
                    let pose = ik.solve(choice).expect("feasible");
                    assert_eq!(
                        ik.exceeded(pose.swivel),
                        None,
                        "{:?} {choice:?}",
                        goal.wrist
                    );
                }
                gates += 1;
            }
        }
        assert!(gates > 0, "no goal fails at the gate");
    }

    /// Wrists near the shoulder's down and up, where the elbow's circle
    /// crosses the elevations the shoulder is read between.
    fn gate_goals() -> Vec<ArmGoal> {
        let hands: Vec<SegmentFrame> = goals().iter().step_by(6).map(|goal| goal.hand).collect();
        let mut found = Vec::new();
        for forward in 0..=8 {
            for side in -4..=4 {
                for height in [-0.50, -0.45, -0.40, 0.40, 0.45, 0.50] {
                    let wrist_at = [0.05 * f64::from(forward), height, 0.05 * f64::from(side)];
                    found.extend(hands.iter().map(|hand| goal(wrist_at, *hand)));
                }
            }
        }
        found
    }

    /// A fixed-seed generator (splitmix64), so every run meets the same
    /// goals.
    struct Random(u64);

    impl Random {
        /// Uniform in [0, 1).
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
        }

        /// A unit vector, uniform on the sphere.
        fn direction(&mut self) -> Vec3 {
            let height = 2.0 * self.next() - 1.0;
            let (sin, cos) = (TAU * self.next()).sin_cos();
            let across = (1.0 - height * height).sqrt();
            [across * cos, height, across * sin]
        }

        /// A wrist inside the arm's reach with a hand in any attitude.
        fn goal(&mut self) -> ArmGoal {
            let hand = loop {
                let (y, other) = (self.direction(), self.direction());
                if let Some(hand) = SegmentFrame::from_y_and_z(y, other) {
                    break hand;
                }
            };
            let distance = 0.15 + 0.41 * self.next();
            goal(scale(self.direction(), distance), hand)
        }
    }

    /// Hands whose axes lie along the thorax's, or halfway between two of
    /// them, and wrists on a lattice, each on the lattice or just off it:
    /// the goals whose polynomials have terms that vanish or nearly do,
    /// which random goals almost never meet.
    fn near_degenerate_goals(random: &mut Random, count: usize) -> Vec<ArmGoal> {
        let mut axes: Vec<Vec3> = Vec::new();
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                for z in [-1.0, 0.0, 1.0] {
                    axes.push([x, y, z]);
                }
            }
        }
        // The origin is the thirteenth, and is no axis.
        axes.remove(13);
        let mut found = Vec::new();
        while found.len() < count {
            let mut pick = || axes[(random.next() * axes.len() as f64) as usize];
            let (y, z) = (pick(), pick());
            if SegmentFrame::from_y_and_z(y, z).is_none() {
                continue;
            }
            let wrist_at = [0; 3].map(|_| ((random.next() * 21.0).floor() - 10.0) * 0.05);
            let off = [0.0, 1e-12, 1e-8, 1e-6, 1e-4][(random.next() * 5.0) as usize];
            let mut nudged = |at: Vec3| add_scaled(at, random.direction(), off);
            let wrist_at = nudged(wrist_at);
            let hand = SegmentFrame::from_y_and_z(nudged(y), nudged(z)).expect("still a hand");
            found.push(goal(wrist_at, hand));
        }
        found
    }

    /// The reported intervals against a sweep of `exceeded()`: every
    /// feasible sample is inside one, every sample inside one is feasible,
    /// but for a sample within `END` of an interval's end. The first
    /// disagreement, if any.
    fn disagreement(ik: &ArmIk) -> Option<String> {
        /// Samples a turn, half a degree apart.
        const SWEEP: usize = 720;
        /// Rounding at an interval's end, radians.
        const END: f64 = 1e-6;
        let intervals = ik.feasible();
        for index in 0..SWEEP {
            let swivel = -PI + TAU * (index as f64 + 0.5) / SWEEP as f64;
            let feasible = ik.exceeded(Radians(swivel)).is_none();
            let reported = intervals
                .iter()
                .any(|interval| interval.contains(Radians(swivel)));
            let at_end = intervals.iter().any(|interval| {
                [interval.from.0, interval.to.0].iter().any(|end| {
                    let turn = (swivel - end).rem_euclid(TAU);
                    turn.min(TAU - turn) <= END
                })
            });
            if feasible != reported && !at_end {
                let what = if feasible {
                    "a feasible swivel is not reported".to_owned()
                } else {
                    format!(
                        "a reported swivel is infeasible ({:?})",
                        ik.exceeded(Radians(swivel))
                    )
                };
                return Some(format!("{what}: {swivel} of {intervals:?}"));
            }
        }
        None
    }

    /// The intervals are the feasible set over 20,000 random goals in reach
    /// and 3,000 near-degenerate ones. The quartic this replaced fails on
    /// about one random goal in 10,000, and on none of this seed's first
    /// 10,000.
    #[test]
    fn the_intervals_match_a_sweep_on_many_goals() {
        let mut random = Random(0x524F_5750_4C41_5921);
        let mut solved = Vec::new();
        while solved.len() < 20_000 {
            let goal = random.goal();
            if let Ok(ik) = ArmIk::new(LENGTHS, goal) {
                solved.push((goal, ik));
            }
        }
        solved.extend(
            near_degenerate_goals(&mut random, 6000)
                .into_iter()
                .filter_map(|goal| ArmIk::new(LENGTHS, goal).ok().map(|ik| (goal, ik)))
                .take(3000),
        );
        assert_eq!(solved.len(), 23_000);
        // Each goal stands alone, so the sweep is split between threads.
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let wrong: Vec<String> = std::thread::scope(|scope| {
            let workers: Vec<_> = solved
                .chunks(solved.len().div_ceil(threads))
                .map(|chunk| {
                    scope.spawn(|| {
                        chunk
                            .iter()
                            .filter_map(|(goal, ik)| {
                                disagreement(ik).map(|found| format!("{goal:?}: {found}"))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("a sweep"))
                .collect()
        });
        assert!(
            wrong.is_empty(),
            "{} of {} goals disagree, the first: {}",
            wrong.len(),
            solved.len(),
            wrong[0]
        );
    }

    /// The reported intervals are the feasible set for a hand given by its
    /// Y and Z.
    fn matches_the_sweep(wrist_at: Vec3, y: Vec3, z: Vec3) {
        let hand = SegmentFrame::from_y_and_z(y, z).expect("hand");
        let ik = ArmIk::new(LENGTHS, goal(wrist_at, hand)).expect("in reach");
        assert_eq!(disagreement(&ik), None);
    }

    /// Goals the quartic in tan(φ/2) got wrong, a hair off the axes: roots
    /// near ±π, where t is large and the monic quartic ill-conditioned. It
    /// reported no interval at all.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn a_feasible_goal_is_not_reported_empty() {
        matches_the_sweep(
            [
                -0.29999999999993754,
                0.1499999999999891,
                7.731995799996845e-14,
            ],
            [1.0, 7.53522044201317e-14, -1.262721988937131e-14],
            [-7.53522044201323e-14, 1.0, -4.6733120616409544e-14],
        );
    }

    /// Here it reported one interval of the feasible set and lost another.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn no_feasible_interval_is_lost() {
        matches_the_sweep(
            [
                9.891980759903684e-14,
                -0.29999999999998567,
                -0.29999999999999694,
            ],
            [1.0, 3.289302811493045e-14, -8.149758799087024e-14],
            [-3.289302811493099e-14, 1.0, -6.6279021848854454e-15],
        );
    }

    /// Here it reported swivels with the wrist past its deviation range.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn no_infeasible_swivel_is_reported() {
        matches_the_sweep(
            [
                -0.4999999968670228,
                -0.15000000803923685,
                5.055207685192739e-9,
            ],
            [0.7071067808388151, 0.7071067815342799, -9.54371806408916e-9],
            [
                -0.7071067815342801,
                0.7071067808388153,
                4.866182734232726e-9,
            ],
        );
    }

    /// The three ways the Ferrari path failed on goals in general position.
    /// Here it reported one stretch and lost another that runs through ±π.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn a_stretch_across_the_half_turn_is_not_lost() {
        matches_the_sweep(
            [0.22350133045565407, 0.2090151629226067, 0.2684385133410365],
            [-0.2872038387104658, 0.7443986838257799, -0.6028138639318271],
            [
                -0.6870095753932949,
                -0.5986239715749994,
                -0.41190676611789095,
            ],
        );
    }

    /// Here it reported swivels with the shoulder past its axial range.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn no_swivel_past_the_shoulders_axial_range_is_reported() {
        matches_the_sweep(
            [0.0364947336594334, 0.3632984160571699, 0.34750456744875097],
            [-0.550774172769488, -0.545909844730015, -0.6313717225509369],
            [
                -0.7513240684724444,
                -0.005203183434038936,
                0.6599129268442662,
            ],
        );
    }

    /// Here, with the arm raised, it lost half a radian.
    #[test]
    #[allow(clippy::unreadable_literal, reason = "the goal as the search found it")]
    fn a_raised_arm_does_not_lose_a_stretch() {
        matches_the_sweep(
            [
                0.23024915080127004,
                0.2066789365309668,
                -0.07665803359731924,
            ],
            [-0.611192395724169, -0.5467145587123325, -0.5723172605303203],
            [-0.7914698218128873, 0.42619487058099415, 0.4381021039094951],
        );
    }

    /// A first-order polynomial against its roots by hand: 1 − 2 cos φ is 0
    /// at ±60 degrees, and the second-order search finds the same two.
    /// cos 2φ is 0 at ±45 and ±135 degrees. (1 − cos φ) is 0 only at 0,
    /// where it touches and does not cross.
    #[test]
    fn the_roots_are_the_hand_computed_ones() {
        let degrees = |mut roots: Vec<f64>| {
            roots.sort_by(f64::total_cmp);
            roots.dedup_by(|later, earlier| *later - *earlier < 1e-6);
            roots.into_iter().map(f64::to_degrees).collect::<Vec<_>>()
        };
        let close = |found: Vec<f64>, wanted: &[f64]| {
            assert_eq!(found.len(), wanted.len(), "{found:?}");
            for (root, by_hand) in found.iter().zip(wanted) {
                assert!((root - by_hand).abs() < 1e-4, "{root} {by_hand}");
            }
        };
        let first = Harmonic1 {
            k: 1.0,
            c: -2.0,
            s: 0.0,
        };
        close(degrees(first.roots().collect()), &[-60.0, 60.0]);
        close(degrees(Harmonic2::from(first).roots()), &[-60.0, 60.0]);
        close(
            degrees(Harmonic2([0.0, 0.0, 0.0, 1.0, 0.0]).roots()),
            &[-135.0, -45.0, 45.0, 135.0],
        );
        close(
            degrees(Harmonic2([1.0, -1.0, 0.0, 0.0, 0.0]).roots()),
            &[0.0],
        );
    }

    /// A NaN or an infinity anywhere in the goal or the lengths is refused.
    #[test]
    fn a_goal_that_is_not_finite_is_refused() {
        let good = goal([0.35, -0.20, 0.05], thumb_up());
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut goals = vec![good; 5];
            goals[0].wrist[1] = bad;
            goals[1].shoulder[0] = bad;
            goals[2].hand.y[2] = bad;
            goals[3].thorax.x[0] = bad;
            goals[4].thorax.y[1] = bad;
            for broken in goals {
                assert_eq!(
                    ArmIk::new(LENGTHS, broken),
                    Err(Infeasible::NotFinite),
                    "{broken:?}"
                );
            }
            let long = ArmLengths {
                upper: Metres(bad),
                ..LENGTHS
            };
            assert_eq!(ArmIk::new(long, good), Err(Infeasible::NotFinite), "{bad}");
        }
    }

    /// Floats 2 apart cannot narrow a bracket to 1e-9: the search stops and
    /// returns the best point it saw, the middle of the three.
    #[test]
    fn golden_section_stops_where_floats_cannot_narrow_the_bracket() {
        let target = 1e16 + 2.0;
        let found = golden_minimum(|x| (x - target) * (x - target), 1e16, 1e16 + 4.0);
        assert_eq!(found, target);
    }

    /// Kallmann's choice: a preferred swivel inside the feasible set is
    /// kept as it is; one outside moves to the nearest end.
    #[test]
    fn nearest_keeps_a_feasible_swivel_and_moves_to_the_nearest_end() {
        let ik = reaching();
        let intervals = ik.feasible();
        let first = intervals[0];
        let middle = Radians(0.5 * (first.from.0 + first.to.0));
        let kept = ik.solve(SwivelChoice::Nearest(middle)).expect("feasible");
        assert_eq!(kept.swivel, middle);
        let infeasible = (0..FINE)
            .map(|i| Radians(-PI + TAU * i as f64 / (FINE) as f64))
            .find(|swivel| !intervals.iter().any(|interval| interval.contains(*swivel)));
        if let Some(preferred) = infeasible {
            let moved = ik
                .solve(SwivelChoice::Nearest(preferred))
                .expect("feasible");
            let apart = |swivel: f64| {
                let turn = (swivel - preferred.0).rem_euclid(TAU);
                turn.min(TAU - turn)
            };
            let ends = intervals.iter().flat_map(|i| [i.from.0, i.to.0]);
            let nearest_end = ends.map(apart).fold(f64::INFINITY, f64::min);
            assert!((apart(moved.swivel.0) - nearest_end).abs() < 1e-12);
            assert!(inside(&reread(&ik.goal, moved.elbow)));
        }
    }

    /// No feasible swivel on a grid ten times finer than the samples has
    /// less strain than the least-strain pose.
    #[test]
    fn least_strain_is_the_least_on_a_finer_grid() {
        for wrist_at in [[0.35, -0.20, 0.05], [0.40, 0.0, 0.15]] {
            let ik = ArmIk::new(LENGTHS, goal(wrist_at, thumb_up())).expect("in reach");
            let chosen = ik.solve(SwivelChoice::LeastStrain).expect("feasible");
            let best = strain(&chosen.angles);
            assert!(inside(&reread(&ik.goal, chosen.elbow)));
            for i in 0..FINE {
                let swivel = Radians(-PI + TAU * i as f64 / (FINE) as f64);
                let Some(pose) = ik.pose(swivel) else {
                    continue;
                };
                if inside(&pose.angles) {
                    assert!(
                        strain(&pose.angles) >= best - 1e-9,
                        "{wrist_at:?} {swivel:?}"
                    );
                }
            }
        }
    }

    /// The fingers pointing back at the shoulder ask the wrist for about
    /// 180 degrees: no swivel is feasible, and the solve says so rather
    /// than return a pose past a range.
    #[test]
    fn an_impossible_hand_is_infeasible() {
        let back = SegmentFrame::from_y_and_z([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).expect("hand");
        let ik = ArmIk::new(LENGTHS, goal([0.40, -0.10, 0.10], back)).expect("in reach");
        assert!(ik.feasible().is_empty());
        let Err(Infeasible::NoSwivel { binding }) = ik.solve(SwivelChoice::LeastStrain) else {
            panic!("a pose was returned");
        };
        assert_ne!(
            binding,
            Limit::UndefinedFrame,
            "the frames are defined here"
        );
        for i in 0..FINE {
            let swivel = Radians(-PI + TAU * i as f64 / (FINE) as f64);
            if let Some(pose) = ik.pose(swivel) {
                assert!(!inside(&reread(&ik.goal, pose.elbow)), "{swivel:?}");
            }
        }
    }

    /// The solve has no state: the same goal gives the same pose, bit for
    /// bit, whatever was solved before it.
    #[test]
    fn the_solve_is_a_function_of_its_goal() {
        let first = reaching()
            .solve(SwivelChoice::LeastStrain)
            .expect("feasible");
        let _ = ArmIk::new(LENGTHS, goal([0.20, -0.35, 0.10], thumb_up()))
            .expect("in reach")
            .solve(SwivelChoice::LeastStrain);
        let again = reaching()
            .solve(SwivelChoice::LeastStrain)
            .expect("feasible");
        assert_eq!(first, again);
    }
}
