// SPDX-License-Identifier: GPL-3.0-or-later
//! Joint angles in the ISB convention, and the published ranges of motion
//! they are judged by.
//!
//! The solver and the athlete checks read joints through this module, so
//! both use one convention: Wu et al., "ISB recommendation on definitions
//! of joint coordinate systems of various joints for the reporting of
//! human joint motion. Part II: shoulder, elbow, wrist and hand", *Journal
//! of Biomechanics* 38(5), 2005, 981-992.
//!
//! # Segment frames
//!
//! Each frame is right-handed and built for a right arm: X forward
//! (volar at the hand), Y up the segment (proximally), Z to the right
//! (laterally; radially at the forearm and the hand). A left arm is
//! mirrored across the sagittal plane before its frames are built, as the
//! recommendation directs (Section 1), so flexion, pronation and ulnar
//! deviation are positive in both arms.
//!
//! The recommendation builds its frames from palpated bony landmarks. A
//! rig has none, so the builders here take joint centres and axes fixed in
//! a bone at its rest pose. That is a departure, and each builder says what
//! stands for which landmark:
//!
//! - **Thorax** ([`SegmentFrame::thorax`], Section 2.3.1): Y from a lower
//!   thoracic joint to the base of the neck, for the line from the PX–T8
//!   midpoint to the IJ–C7 midpoint. Z along the line between the two
//!   sternoclavicular joints, for the normal of the plane through IJ, C7
//!   and the PX–T8 midpoint.
//! - **Humerus**, the recommendation's second option
//!   ([`SegmentFrame::humerus`], Section 2.3.5): Y from the elbow centre to
//!   the shoulder centre (GH); Z the normal of the plane of the upper arm
//!   and the forearm ([`hinge`]). The recommendation takes that normal at
//!   one posture of the elbow (its Note 1). A rig's elbow is a hinge, so
//!   every bent posture gives the same normal, and the rest pose's is
//!   used: it is the hinge the solver flexes the elbow about.
//! - **Forearm** ([`SegmentFrame::forearm_under_hand`], Section 2.3.6): Y
//!   from the wrist centre to the elbow centre, for the ulnar styloid to
//!   the epicondyles' midpoint. Z, for the line from the ulnar to the
//!   radial styloid, is the direction across both the forearm's long axis
//!   and the palm's normal. The styloids are on the radius and the ulna,
//!   and the hand turns with the radius, so in a real arm the styloid line
//!   follows the hand. A rig's wrist joint can carry part of that turn,
//!   and its forearm bone the rest; taking Z from the hand gives the whole
//!   turn to the forearm, where the recommendation measures it. The
//!   wrist's third angle is then zero by construction. Past a right angle
//!   of flexion or extension that direction is taken on the hand's radial
//!   side too, so the flexion reads past 90° and the third angle stays
//!   zero.
//! - **Hand**, the third metacarpal ([`SegmentFrame::hand`], Section
//!   4.3.4): Y the hand's long axis, pointing proximally, and Z its radial
//!   axis, both measured on the athlete's hand.
//!
//! # Joint coordinate systems
//!
//! - **Humerus relative to the thorax** ([`humerothoracic`], Section
//!   2.4.7): Y–X–Y. Plane of elevation (0 is abduction, 90° forward
//!   flexion), elevation (negative, by the recommendation's choice of
//!   axes) and axial rotation (internal positive). Near zero elevation, and
//!   near 180°, the first and last angles turn about nearly one axis and
//!   cannot be told apart.
//! - **Elbow**, the forearm relative to the humerus ([`elbow`], Section
//!   3.4.1): Z–X–Y. Flexion positive, the carrying angle, and pronation
//!   positive. The frames align in the anatomical position, with the palm
//!   forward, so pronation is 0 in full supination. The clinical neutral,
//!   the thumb up with the elbow at 90° (Section 4.2.2), is 90° of ISB
//!   pronation.
//! - **Wrist**, the third metacarpal relative to the forearm ([`wrist`],
//!   Section 4.4.1): Z–X–Y. Flexion positive, ulnar deviation positive,
//!   then the hand's rotation about its own long axis, pronation positive.
//!   In a real wrist that last angle is nearly zero, because the forearm
//!   carries the rotation. With the forearm frame built under the hand it
//!   is zero.
//!
//! # The leg
//!
//! The hip and the ankle follow Part I of the recommendation: Wu et al.,
//! "ISB recommendation on definitions of joint coordinate systems of
//! various joints for the reporting of human joint motion. Part I: ankle,
//! hip, and spine", *Journal of Biomechanics* 35(4), 2002, 543-548. Its
//! frames are a right leg's, with the same axes: X forward, Y up the
//! segment, Z to the right (laterally). A left leg is mirrored as a left
//! arm is. A rig has no landmarks here either:
//!
//! - **Pelvis** (Section 3.3.1): Z from the other hip's joint centre to
//!   this one's, for the line between the anterior superior iliac spines;
//!   Y the pelvis's own up axis, fixed in it at the rest pose.
//! - **Femur** (Section 3.3.2): Y from the knee centre to the hip centre;
//!   Z the knee's hinge, fixed in the thigh at the rest pose, for the line
//!   between the femoral epicondyles.
//! - **Tibia** (Section 2.3.2): Y from the ankle centre to the knee
//!   centre; Z the same hinge, fixed in the shank, for the line between
//!   the malleoli.
//! - **Calcaneus** (Section 2.3.3): the tibia's frame at the rest pose,
//!   fixed in the foot, so the ankle reads zero standing at rest.
//!
//! Both joints are Z–X–Y Cardan angles ([`hip`], [`ankle`]): at the hip
//! flexion, adduction and internal rotation; at the ankle dorsiflexion,
//! inversion and internal rotation, each positive.
//!
//! # Ranges of motion
//!
//! Each range is a [`RangeOfMotion`] in the ISB sign convention, with its
//! [`Source`]. The published figures are clinical: measured from the
//! clinical zero, as positive amounts in each direction. Where the ISB
//! zero differs (the forearm), the range is shifted, and its documentation
//! shows the arithmetic.
//!
//! # The swing–twist split
//!
//! [`swing_twist`] and [`swing_components`] are not ISB readings. They
//! split a rotation about one axis, and they are what the solver's wrist
//! budget ([`crate::replay::wrist::constrain_wrist_frame`]) clamps. The
//! budget measures the same rotation of the hand relative to the forearm
//! as [`wrist`] does, but decomposes it another way. Moving the budget to
//! the ISB angles changes poses, so it is left to a later change.

use std::f64::consts::TAU;

use crate::replay::hand_grip::{
    Quat, Vec3, axis_angle, cross, dot, length, quat_inverse, quat_mul,
};

/// An angle in radians.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Radians(pub f64);

impl Radians {
    /// An angle given in degrees.
    #[must_use]
    pub const fn from_degrees(degrees: f64) -> Self {
        Radians(degrees * std::f64::consts::PI / 180.0)
    }

    /// The angle in degrees.
    #[must_use]
    pub fn degrees(self) -> f64 {
        self.0.to_degrees()
    }
}

/// Where a range of motion comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    /// The work the figures are from.
    pub cited: &'static str,
    /// Where they were read, when that is not the cited work itself.
    pub read_in: &'static str,
}

const AAOS_1965_TITLE: &str = "American Academy of Orthopaedic Surgeons, \
     Joint Motion: Method of Measuring and Recording, 1965";

/// The American Academy of Orthopaedic Surgeons' values, as secondary
/// tables give them. The 1965 booklet itself was not available to read.
pub const AAOS_1965: Source = Source {
    cited: AAOS_1965_TITLE,
    read_in: "secondary tables; the 1965 booklet was not read",
};

/// The same AAOS values for the wrist, as Schoenmarklin and Marras
/// tabulate them.
pub const AAOS_1965_WRIST: Source = Source {
    cited: AAOS_1965_TITLE,
    read_in: "Schoenmarklin and Marras, \"Dynamic capabilities of the wrist joint in \
         industrial workers\", International Journal of Industrial Ergonomics 11 \
         (1993) 207-224, Table 8",
};

/// Engstrand et al.'s goniometer values for the wrist and the forearm.
pub const ENGSTRAND_2021: Source = Source {
    cited: "Engstrand F, Tesselaar E, Gestblom R, Farnebo S. Validation of a \
         smartphone application and wearable sensor for measurements of wrist \
         motions. Journal of Hand Surgery (European Volume) 46(10):1057-1063, 2021. \
         doi:10.1177/17531934211004454",
    read_in: "PMC8649412, Table 1, the goniometer on day 1: the right wrists of 33 \
         asymptomatic adults (16 men, 17 women, aged 24 to 75), a small sample; \
         mean (SD)",
};

/// Inui et al.'s passive goniometer values for the shoulder.
pub const INUI_2009: Source = Source {
    cited: "Inui H, Hashimoto T, Nobuhara K. External rotation during elevation of \
         the arm. Acta Orthopaedica 80(4):451-455, 2009. doi:10.3109/17453670903171867",
    read_in: "PMC2823194, Table 1: the right shoulders of 15 healthy men (aged 21 to \
         33), a small sample, passive, with a goniometer; mean (SD)",
};

/// A range of motion for one angle, in the ISB sign convention: the least
/// and the most the angle may be. A hard limit is the population's
/// extreme, not its typical value: where a normative study gives a mean
/// and a standard deviation, each end is the mean plus two standard
/// deviations of that motion. Where none was found, the end is AAOS's
/// typical value, and its source says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeOfMotion {
    /// The angle's lower end.
    pub least: Radians,
    /// The angle's upper end.
    pub most: Radians,
    /// Where the lower end comes from.
    pub least_source: Source,
    /// Where the upper end comes from.
    pub most_source: Source,
}

impl RangeOfMotion {
    /// Whether `angle` is inside the range, ends included. A reading is
    /// an angle on the circle: an end past 180 degrees holds the readings
    /// just past −180 (the forearm's 182 holds a reading of −179, which is
    /// 181 degrees of pronation).
    #[must_use]
    pub fn contains(self, angle: Radians) -> bool {
        self.excess(angle) <= 0.0
    }

    /// How far `angle` is outside the range, in radians along the circle
    /// to the nearer end; 0 inside it, ends included. A reading that is
    /// not a finite number is infinitely far outside, so a check that asks
    /// whether the excess is past its rounding refuses it.
    #[must_use]
    pub fn excess(self, angle: Radians) -> f64 {
        if !angle.0.is_finite() {
            return f64::INFINITY;
        }
        let width = self.most.0 - self.least.0;
        let past_least = (angle.0 - self.least.0).rem_euclid(TAU);
        if past_least <= width {
            0.0
        } else {
            (past_least - width).min(TAU - past_least)
        }
    }
}

/// Elbow flexion: 0 to 150 degrees (the ISB elbow's first angle). The
/// solver never bends the elbow further.
pub const ELBOW_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(0.0),
    most: Radians::from_degrees(150.0),
    least_source: AAOS_1965,
    most_source: AAOS_1965,
};

/// Knee flexion: 0 to 135 degrees. The solver never bends the knee
/// further.
pub const KNEE_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(0.0),
    most: Radians::from_degrees(135.0),
    least_source: AAOS_1965,
    most_source: AAOS_1965,
};

/// Wrist flexion, flexion positive (the ISB wrist's first angle): 92
/// degrees of extension to 79 of flexion. Engstrand et al.: extension
/// 76 (SD 8), so 76 + 2 × 8 = 92; flexion 59 (SD 10), so 59 + 2 × 10 = 79.
/// AAOS's typical values are 70 and 80.
pub const WRIST_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-92.0),
    most: Radians::from_degrees(79.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// Wrist deviation, ulnar positive (the ISB wrist's second angle): 39
/// degrees of radial deviation to 51 of ulnar. Engstrand et al., the
/// forearm pronated: radial 25 (SD 7), so 25 + 2 × 7 = 39; ulnar 37 (SD 7),
/// so 37 + 2 × 7 = 51. AAOS's typical values are 20 and 30.
pub const WRIST_DEVIATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-39.0),
    most: Radians::from_degrees(51.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// Forearm pronation (the ISB elbow's third angle): 2 to 182 degrees.
/// The clinical neutral, the thumb up, is 90 degrees of ISB pronation.
/// Engstrand et al.: supination 74 (SD 7), so 74 + 2 × 7 = 88 and
/// 90 − 88 = 2; pronation 82 (SD 5), so 82 + 2 × 5 = 92 and 90 + 92 = 182.
/// The reading lies in (−180, 180], so the upper end allows any reading
/// down from 180. AAOS's typical values are 80 each way: 10 to 170.
pub const FOREARM_PRONATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(2.0),
    most: Radians::from_degrees(182.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// The elbow's carrying angle in adults, at full extension with the
/// forearm supinated: 5 to 15 degrees of valgus.
///
/// It is the anatomical angle between the upper arm and the forearm, not
/// an ISB reading of the rig. A rig's humerus frame is its elbow's own
/// hinge, so the ISB elbow's second angle reads how far the forearm bends
/// sideways off that hinge, and a hinge reads 0. The arm solver
/// (`arm_ik`) bounds that sideways bend by this range's upper end, either
/// way: a real elbow's sideways angle stays within its carrying angle. The
/// athlete checks do not apply the bound; they hold the drawn elbow to its
/// recorded figures. The figures are a typical range: no normative source
/// with a standard deviation was taken.
pub const ELBOW_CARRYING_ANGLE: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(5.0),
    most: Radians::from_degrees(15.0),
    least_source: ALSUBAEL_2010,
    most_source: ALSUBAEL_2010,
};

/// Alsubael and Hegazy's carrying angle, as Umur and Surucu cite it.
pub const ALSUBAEL_2010: Source = Source {
    cited: "Alsubael and Hegazy, \"Radiographic evaluation of the normal elbow \
             carrying angle in adults\", Journal of Medical Sciences 10 (2010) 40-44",
    read_in: "Umur and Surucu, \"Association between increased elbow carrying angle \
             and lateral epicondylitis\", Cureus 14(3) (2022) e22981, Introduction; \
             the 2010 paper was not read",
};

/// The least elevation at which the shoulder is read, from 0 and from 180
/// degrees. Nearer either one the plane of elevation and the axial rotation
/// of the humerus relative to the thorax turn about nearly one axis (gimbal
/// lock), and how the split between them falls is not a measurement.
/// Chosen, not published: 20 degrees.
pub const SHOULDER_LEAST_ELEVATION: Radians = Radians::from_degrees(20.0);

/// Shoulder axial rotation, internal positive (the third angle of the ISB
/// humerus relative to the thorax): 130 degrees external to 70 internal.
/// Inui et al.: external rotation at 90 degrees of abduction, the
/// position AAOS measures it in, 112 (SD 9), so 112 + 2 × 9 = 130. No
/// normative source with a standard deviation was found for internal
/// rotation, so its end is AAOS's typical 70, for which no primary source
/// was found either. AAOS's external value is 90.
///
/// Rotation at the shoulder was measured at 90 degrees of abduction, and
/// the range is applied at every plane of elevation and at every elevation
/// where the shoulder is read. The rotation a shoulder allows varies with
/// both.
pub const SHOULDER_AXIAL_ROTATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-130.0),
    most: Radians::from_degrees(70.0),
    least_source: INUI_2009,
    most_source: Source {
        cited: AAOS_1965_TITLE,
        read_in: "secondary tables; no primary source was found for the 70 degrees \
             internal, and no normative study with a standard deviation",
    },
};

/// Roaas and Andersson's passive goniometer values for the hip and the
/// ankle.
pub const ROAAS_1982: Source = Source {
    cited: "Roaas A, Andersson GBJ. Normal range of motion of the hip, knee and \
         ankle joints in male subjects, 30-40 years of age. Acta Orthopaedica \
         Scandinavica 53 (1982) 205-208",
    read_in: "Table 1, the right side: 105 hips and 96 ankles of randomly sampled \
         healthy men aged 30 to 40, passive, with a goniometer, by AAOS's \
         techniques; mean (SD)",
};

/// Hip flexion, flexion positive (the ISB hip's first angle): 20 degrees
/// of extension to 136.9 of flexion. Roaas and Andersson: extension 9.4
/// (SD 5.3), so 9.4 + 2 × 5.3 = 20.0; flexion 120.3 (SD 8.3), so
/// 120.3 + 2 × 8.3 = 136.9, measured supine with the other hip held flexed.
pub const HIP_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-20.0),
    most: Radians::from_degrees(136.9),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Hip adduction, adduction positive (the ISB hip's second angle): 52.8
/// degrees of abduction to 45.1 of adduction. Roaas and Andersson:
/// abduction 38.8 (SD 7.0), so 38.8 + 2 × 7.0 = 52.8; adduction 30.5
/// (SD 7.3), so 30.5 + 2 × 7.3 = 45.1, both supine with the knee straight.
pub const HIP_ADDUCTION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-52.8),
    most: Radians::from_degrees(45.1),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Hip rotation, internal positive (the ISB hip's third angle): 47.2
/// degrees of external rotation to 49.0 of internal. Roaas and Andersson:
/// external 33.6 (SD 6.8), so 33.6 + 2 × 6.8 = 47.2; internal 32.6
/// (SD 8.2), so 32.6 + 2 × 8.2 = 49.0. They measured it prone, the hip
/// extended and the knee flexed. The range is applied at every flexion of
/// the hip; the rotation a hip allows varies with it.
pub const HIP_ROTATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-47.2),
    most: Radians::from_degrees(49.0),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Ankle dorsiflexion, dorsiflexion positive (the ISB ankle's first
/// angle): 54.7 degrees of plantar flexion to 26.9 of dorsiflexion. Roaas
/// and Andersson: plantar flexion 39.7 (SD 7.5), so 39.7 + 2 × 7.5 = 54.7;
/// dorsiflexion 15.3 (SD 5.8), so 15.3 + 2 × 5.8 = 26.9, supine with the
/// knee slightly flexed.
pub const ANKLE_DORSIFLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-54.7),
    most: Radians::from_degrees(26.9),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// The foot's inversion, inversion positive (the ISB ankle's second
/// angle): 36.8 degrees of eversion to 41.5 of inversion. Roaas and
/// Andersson measured the foot's valgus (eversion) 27.6 (SD 4.6), so
/// 27.6 + 2 × 4.6 = 36.8, and varus (inversion) 27.7 (SD 6.9), so
/// 27.7 + 2 × 6.9 = 41.5. Their motions include the subtalar joint's; a
/// rig's foot is one rigid segment under the ankle, so its whole roll is
/// held to them.
pub const FOOT_INVERSION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-36.8),
    most: Radians::from_degrees(41.5),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// A segment's frame: three orthonormal axes, right-handed, in the
/// coordinates the joint centres were given in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentFrame {
    /// Forward (volar at the hand).
    pub x: Vec3,
    /// Up the segment, proximally.
    pub y: Vec3,
    /// To the right: lateral; radial at the forearm and the hand.
    pub z: Vec3,
}

impl SegmentFrame {
    /// The frame whose Y is along `y` and whose Z is the part of `toward_z`
    /// across it; X completes it (the recommendation's "common line
    /// perpendicular to" the other two). `None` where either direction
    /// vanishes or the two are parallel.
    #[must_use]
    pub fn from_y_and_z(y: Vec3, toward_z: Vec3) -> Option<Self> {
        let y = unit(y)?;
        let z = unit(sub(toward_z, scale(y, dot(toward_z, y))))?;
        Some(SegmentFrame {
            x: cross(y, z),
            y,
            z,
        })
    }

    /// The thorax: Y from `lower`, a thoracic joint, to `neck`, the base of
    /// the neck; Z from the other side's sternoclavicular joint
    /// (`clavicle_other`) to this side's (`clavicle`), which is to the
    /// right for a right arm.
    #[must_use]
    pub fn thorax(lower: Vec3, neck: Vec3, clavicle: Vec3, clavicle_other: Vec3) -> Option<Self> {
        Self::from_y_and_z(sub(neck, lower), sub(clavicle, clavicle_other))
    }

    /// The humerus (the second option): Y from `elbow` to `shoulder`, Z
    /// along `hinge`, the normal of the plane of the upper arm and the
    /// forearm, to the right ([`hinge`]).
    #[must_use]
    pub fn humerus(shoulder: Vec3, elbow: Vec3, hinge: Vec3) -> Option<Self> {
        Self::from_y_and_z(sub(shoulder, elbow), hinge)
    }

    /// The forearm: Y from `wrist` to `elbow`, Z along `radial`, the
    /// direction from the forearm's ulnar side to its radial side.
    #[must_use]
    pub fn forearm(elbow: Vec3, wrist: Vec3, radial: Vec3) -> Option<Self> {
        Self::from_y_and_z(sub(elbow, wrist), radial)
    }

    /// The forearm under `hand`: Y from `wrist` to `elbow`, Z across the
    /// forearm's long axis and the palm's normal (`hand.x`), so that the
    /// forearm frame turns with the hand about its long axis. Of the two
    /// such directions it takes the one on the hand's radial side, so a
    /// wrist bent past a right angle reads past 90 degrees. `None` when the
    /// palm faces along the forearm, with the wrist bent a right angle.
    #[must_use]
    pub fn forearm_under_hand(elbow: Vec3, wrist: Vec3, hand: &SegmentFrame) -> Option<Self> {
        // X × Y = Z: the palm's normal across the forearm's Y. Past a right
        // angle that product points to the hand's ulnar side.
        let across = cross(hand.x, sub(elbow, wrist));
        let side = if dot(across, hand.z) < 0.0 { -1.0 } else { 1.0 };
        Self::forearm(elbow, wrist, scale(across, side))
    }

    /// The hand (the third metacarpal): Y against `long`, which runs from
    /// the wrist toward the fingers; Z along `radial`, from the hand's
    /// little-finger side to its thumb side.
    #[must_use]
    pub fn hand(long: Vec3, radial: Vec3) -> Option<Self> {
        Self::from_y_and_z(scale(long, -1.0), radial)
    }

    /// `distal`'s axes in this frame: element `[i][j]` is this frame's axis
    /// `i` dotted with `distal`'s axis `j` (X, Y, Z).
    fn relative(&self, distal: &SegmentFrame) -> [[f64; 3]; 3] {
        let [p, d] = [self, distal].map(|frame| [frame.x, frame.y, frame.z]);
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| dot(p[i], d[j])))
    }
}

/// The normal of the plane of the upper arm (`shoulder` to `elbow`) and
/// the forearm (`elbow` to `wrist`), to the right for a right arm bent
/// forward: the humerus frame's Z. `None` for a straight arm.
#[must_use]
pub fn hinge(shoulder: Vec3, elbow: Vec3, wrist: Vec3) -> Option<Vec3> {
    // Up the upper arm across back along the forearm: for a right arm bent
    // forward, Y × (−X) = Z, to the right.
    unit(cross(sub(shoulder, elbow), sub(elbow, wrist)))
}

/// The elbow's angles (ISB Section 3.4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElbowAngles {
    /// Flexion positive, hyperextension negative.
    pub flexion: Radians,
    /// The carrying angle.
    pub carrying: Radians,
    /// The forearm's pronation, from full supination: 90 degrees is the
    /// clinical neutral, the thumb up.
    pub pronation: Radians,
}

/// The wrist's angles (ISB Section 4.4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristAngles {
    /// Flexion positive, extension negative.
    pub flexion: Radians,
    /// Ulnar deviation positive, radial negative.
    pub ulnar_deviation: Radians,
    /// The hand's rotation about its own long axis, pronation positive.
    pub pronation: Radians,
}

/// The humerus's angles relative to the thorax (ISB Section 2.4.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoulderAngles {
    /// 0 is abduction, 90 degrees forward flexion.
    pub plane_of_elevation: Radians,
    /// Negative: the clinical elevation is its magnitude.
    pub elevation: Radians,
    /// Internal rotation positive, external negative.
    pub axial_rotation: Radians,
}

/// Z–X–Y Cardan angles of `distal` relative to `proximal`: about the
/// proximal Z, the floating X, then the distal Y. For R = Rz(a) Rx(b) Ry(c),
/// row Z column Y is sin b, a = atan2(−row X col Y, row Y col Y) and
/// c = atan2(−row Z col X, row Z col Z).
fn zxy(proximal: &SegmentFrame, distal: &SegmentFrame) -> [Radians; 3] {
    let r = proximal.relative(distal);
    [
        Radians((-r[0][1]).atan2(r[1][1])),
        Radians(r[2][1].clamp(-1.0, 1.0).asin()),
        Radians((-r[2][0]).atan2(r[2][2])),
    ]
}

/// The hip's angles (ISB Part I, Section 3.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HipAngles {
    /// Flexion positive, extension negative.
    pub flexion: Radians,
    /// Adduction positive, abduction negative.
    pub adduction: Radians,
    /// Internal rotation positive, external negative.
    pub rotation: Radians,
}

/// The ankle's angles (ISB Part I, Section 2.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnkleAngles {
    /// Dorsiflexion positive, plantar flexion negative.
    pub dorsiflexion: Radians,
    /// Inversion positive, eversion negative.
    pub inversion: Radians,
    /// Internal rotation positive, external negative.
    pub rotation: Radians,
}

/// The hip: the femur relative to the pelvis, Z–X–Y. About the pelvis's
/// lateral Z, a positive turn tilts the femur's Y back, so the knee comes
/// forward: flexion. About the floating X, forward, it tilts Y toward the
/// lateral side, so the knee goes in: adduction. About the femur's Y it
/// turns X toward the medial side: internal rotation.
#[must_use]
pub fn hip(pelvis: &SegmentFrame, femur: &SegmentFrame) -> HipAngles {
    let [flexion, adduction, rotation] = zxy(pelvis, femur);
    HipAngles {
        flexion,
        adduction,
        rotation,
    }
}

/// The ankle: the calcaneus relative to the tibia, Z–X–Y. About the
/// tibia's lateral Z a positive turn takes the foot's X, toward the toes,
/// up: dorsiflexion. About the floating X it takes the foot's lateral side
/// down, the sole turning in: inversion.
#[must_use]
pub fn ankle(tibia: &SegmentFrame, calcaneus: &SegmentFrame) -> AnkleAngles {
    let [dorsiflexion, inversion, rotation] = zxy(tibia, calcaneus);
    AnkleAngles {
        dorsiflexion,
        inversion,
        rotation,
    }
}

/// The elbow: the forearm relative to the humerus, Z–X–Y.
#[must_use]
pub fn elbow(humerus: &SegmentFrame, forearm: &SegmentFrame) -> ElbowAngles {
    let [flexion, carrying, pronation] = zxy(humerus, forearm);
    ElbowAngles {
        flexion,
        carrying,
        pronation,
    }
}

/// The wrist: the hand relative to the forearm, Z–X–Y. A right arm's X
/// points volarly, and turning the hand about it by a positive angle takes
/// the fingers toward the ulna: ulnar deviation is positive.
#[must_use]
pub fn wrist(forearm: &SegmentFrame, hand: &SegmentFrame) -> WristAngles {
    let [flexion, ulnar_deviation, pronation] = zxy(forearm, hand);
    WristAngles {
        flexion,
        ulnar_deviation,
        pronation,
    }
}

/// The humerus relative to the thorax: Y–X–Y Euler angles, elevation
/// negative. `None` while the elevation is within `least_elevation` of 0 or
/// of 180 degrees, where the plane of elevation and the axial rotation turn
/// about nearly one axis and the split between them is not defined (gimbal
/// lock).
///
/// For R = Ry(a) Rx(b) Ry(c), row Y column Y is cos b; with sin b < 0,
/// a = atan2(−row X col Y, −row Z col Y) and c = atan2(−row Y col X,
/// row Y col Z).
#[must_use]
pub fn humerothoracic(
    thorax: &SegmentFrame,
    humerus: &SegmentFrame,
    least_elevation: Radians,
) -> Option<ShoulderAngles> {
    let r = thorax.relative(humerus);
    let elevation = r[1][1].clamp(-1.0, 1.0).acos();
    if elevation < least_elevation.0 || elevation > std::f64::consts::PI - least_elevation.0 {
        return None;
    }
    Some(ShoulderAngles {
        plane_of_elevation: Radians((-r[0][1]).atan2(-r[2][1])),
        elevation: Radians(-elevation),
        axial_rotation: Radians((-r[1][0]).atan2(r[1][2])),
    })
}

/// A rotation split about one axis: the twist about the axis, and the
/// swing that is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingTwist {
    /// The signed twist about the axis, radians, on [−π, π].
    pub twist: f64,
    /// The rotation without its twist: `rotation · twist⁻¹`.
    pub swing: Quat,
}

/// Split `rotation` into a twist about the unit `axis` and a swing. The
/// twist is `2·atan2(v·axis, w)`, exact for the normalised projection of
/// the quaternion onto the axis, wrapped to the shorter turn.
#[must_use]
pub fn swing_twist(rotation: Quat, axis: Vec3) -> SwingTwist {
    let along = rotation[0] * axis[0] + rotation[1] * axis[1] + rotation[2] * axis[2];
    let mut twist = 2.0 * along.atan2(rotation[3]);
    if twist > std::f64::consts::PI {
        twist -= 2.0 * std::f64::consts::PI;
    } else if twist < -std::f64::consts::PI {
        twist += 2.0 * std::f64::consts::PI;
    }
    let swing = quat_mul(rotation, quat_inverse(axis_angle(axis, twist)));
    SwingTwist { twist, swing }
}

/// A swing's rotation vector (its axis times its angle, on the shorter
/// turn) projected on `first` and on `second`: the two components a budget
/// clamps one by one. Both are zero unless the swing's half-angle sine is
/// over 1e-7 (a sine that is not a number included).
#[must_use]
pub fn swing_components(swing: Quat, first: Vec3, second: Vec3) -> (f64, f64) {
    let swing_half = swing[3].abs().clamp(0.0, 1.0).acos();
    let swing_full = 2.0 * swing_half;
    let swing_sin = (1.0 - swing[3] * swing[3]).max(0.0).sqrt();
    let (mut along_first, mut along_second) = (0.0, 0.0);
    if swing_sin > 1e-7 {
        let flip = if swing[3] >= 0.0 { 1.0 } else { -1.0 };
        let scale_factor = swing_full / swing_sin * flip;
        let v = [
            swing[0] * scale_factor,
            swing[1] * scale_factor,
            swing[2] * scale_factor,
        ];
        along_first = v[0] * first[0] + v[1] * first[1] + v[2] * first[2];
        along_second = v[0] * second[0] + v[1] * second[1] + v[2] * second[2];
    }
    (along_first, along_second)
}

fn sub(left: Vec3, right: Vec3) -> Vec3 {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn scale(vector: Vec3, factor: f64) -> Vec3 {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

/// `vector` at unit length; `None` for a vector too short to have a
/// direction, or one that is not finite.
fn unit(vector: Vec3) -> Option<Vec3> {
    let len = length(vector);
    (len.is_finite() && len > 1e-12).then(|| scale(vector, 1.0 / len))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every expected angle below is worked by hand in a right arm's
    /// coordinates: X forward, Y up, Z to the right. 1e-12 rad is rounding.
    const CLOSE: f64 = 1e-12;

    fn degrees(angle: Radians) -> f64 {
        angle.degrees()
    }

    fn near(angle: Radians, expected_degrees: f64) -> bool {
        (angle.0 - expected_degrees.to_radians()).abs() < CLOSE
    }

    const THORAX: SegmentFrame = SegmentFrame {
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    };

    /// A humerus with its elbow at `elbow` below or beside a shoulder at
    /// the origin, and its forearm reaching to `wrist`.
    fn humerus(at_elbow: Vec3, at_wrist: Vec3) -> SegmentFrame {
        let shoulder = [0.0; 3];
        let axis = hinge(shoulder, at_elbow, at_wrist).expect("a bent arm");
        SegmentFrame::humerus(shoulder, at_elbow, axis).expect("a humerus")
    }

    /// A reading that is not a number is outside every range: the checks
    /// ask whether the excess is past their rounding, and a NaN excess
    /// would answer no.
    #[test]
    fn a_reading_that_is_not_finite_is_outside_every_range() {
        for range in [
            ELBOW_FLEXION,
            KNEE_FLEXION,
            WRIST_FLEXION,
            WRIST_DEVIATION,
            FOREARM_PRONATION,
            SHOULDER_AXIAL_ROTATION,
            HIP_FLEXION,
            HIP_ADDUCTION,
            HIP_ROTATION,
            ANKLE_DORSIFLEXION,
            FOOT_INVERSION,
        ] {
            for angle in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert!(range.excess(Radians(angle)) > 1e-9, "{range:?} {angle}");
                assert!(!range.contains(Radians(angle)), "{range:?} {angle}");
            }
        }
    }

    #[test]
    fn the_hinge_of_a_right_arm_bent_forward_points_right() {
        // Upper arm (0, 0.3, 0) up, forearm (−0.25, 0, 0) back:
        // (0, 0.3, 0) × (−0.25, 0, 0) = (0, 0, 0.075).
        let axis = hinge([0.0; 3], [0.0, -0.3, 0.0], [0.25, -0.3, 0.0]).expect("bent");
        assert!(axis[2] > 1.0 - CLOSE && axis[0].abs() < CLOSE && axis[1].abs() < CLOSE);
        assert_eq!(hinge([0.0; 3], [0.0, -0.3, 0.0], [0.0, -0.6, 0.0]), None);
    }

    /// The elbow at 90 degrees with the forearm forward and the thumb up
    /// is the clinical neutral: humerus X (1,0,0), Y (0,1,0), Z (0,0,1);
    /// forearm Y (−1,0,0), Z (0,1,0), X = Y × Z = (0,0,−1). So row X of
    /// column Y is −1, row Y of column Y 0, row Z of column X −1 and row Z
    /// of column Z 0: flexion atan2(1, 0) = 90, pronation atan2(1, 0) = 90.
    #[test]
    fn the_thumb_up_at_a_right_angle_is_ninety_degrees_of_pronation() {
        let (at_elbow, at_wrist) = ([0.0, -0.3, 0.0], [0.25, -0.3, 0.0]);
        let forearm = SegmentFrame::forearm(at_elbow, at_wrist, [0.0, 1.0, 0.0]).expect("forearm");
        let angles = elbow(&humerus(at_elbow, at_wrist), &forearm);
        assert!(near(angles.flexion, 90.0), "{}", degrees(angles.flexion));
        assert!(near(angles.carrying, 0.0), "{}", degrees(angles.carrying));
        assert!(
            near(angles.pronation, 90.0),
            "{}",
            degrees(angles.pronation)
        );
        assert!(FOREARM_PRONATION.contains(angles.pronation));
    }

    /// The forearm turned θ from palm up: its radial side
    /// (0, sin θ, cos θ), so its X = (−1,0,0) × (0, sin θ, cos θ) =
    /// (0, cos θ, −sin θ). Row Z of column X is −sin θ and row Z of column
    /// Z cos θ: pronation atan2(sin θ, cos θ) = θ. Palm up (θ = 0) is no
    /// pronation, under the range's 2; 150 and 175 are inside it (to 182).
    /// The reading wraps at 180, palm straight down.
    #[test]
    fn the_forearm_turned_from_palm_up_reads_its_turn() {
        let (at_elbow, at_wrist) = ([0.0, -0.3, 0.0], [0.25, -0.3, 0.0]);
        let humerus = humerus(at_elbow, at_wrist);
        for (turn, inside) in [(0.0, false), (150.0, true), (175.0, true)] {
            let (s, c) = f64::to_radians(turn).sin_cos();
            let forearm = SegmentFrame::forearm(at_elbow, at_wrist, [0.0, s, c]).expect("forearm");
            let pronation = elbow(&humerus, &forearm).pronation;
            assert!(near(pronation, turn), "{turn}: {}", degrees(pronation));
            assert_eq!(FOREARM_PRONATION.contains(pronation), inside, "{turn}");
        }
    }

    /// A hanging forearm in the anatomical position (the forearm's frame
    /// is the thorax's) with the fingers turned 30 degrees forward: the
    /// hand's Y = (−sin 30, cos 30, 0), Z (0,0,1), X = (cos 30, sin 30, 0).
    /// Row X of column Y is −sin 30 and row Y of column Y cos 30: flexion
    /// atan2(sin 30, cos 30) = 30.
    #[test]
    fn fingers_turned_toward_the_palm_are_flexion() {
        let (s, c) = 30f64.to_radians().sin_cos();
        let hand = SegmentFrame::hand([s, -c, 0.0], [0.0, 0.0, 1.0]).expect("hand");
        let angles = wrist(&THORAX, &hand);
        assert!(near(angles.flexion, 30.0), "{}", degrees(angles.flexion));
        assert!(near(angles.ulnar_deviation, 0.0));
        assert!(near(angles.pronation, 0.0));
        assert!(WRIST_FLEXION.contains(angles.flexion));
    }

    /// The fingers turned 20 degrees toward the midline (−Z, the ulna's
    /// side of a right arm in the anatomical position): Rx(20) takes Y to
    /// (0, cos 20, sin 20) and Z to (0, −sin 20, cos 20). Row Z of column Y
    /// is sin 20: ulnar deviation 20.
    #[test]
    fn fingers_turned_toward_the_ulna_are_ulnar_deviation() {
        let (s, c) = 20f64.to_radians().sin_cos();
        let hand = SegmentFrame::hand([0.0, -c, -s], [0.0, -s, c]).expect("hand");
        let angles = wrist(&THORAX, &hand);
        assert!(
            near(angles.ulnar_deviation, 20.0),
            "{}",
            degrees(angles.ulnar_deviation)
        );
        assert!(near(angles.flexion, 0.0));
        assert!(near(angles.pronation, 0.0));
    }

    /// The arm abducted to the horizontal with the forearm forward: humerus
    /// Y (0,0,−1), hinge (0,1,0), X = (0,0,−1) × (0,1,0) = (1,0,0). Row Y of
    /// column Y is 0: elevation 90 (−90 by sign). Row X and row Z of column
    /// Y are 0 and −1: plane atan2(0, 1) = 0, abduction. Row Y of column X
    /// is 0 and of column Z 1: axial rotation 0, the clinical neutral at
    /// 90 degrees of abduction.
    #[test]
    fn abduction_with_the_forearm_forward_is_neutral_rotation() {
        let humerus = humerus([0.0, 0.0, 0.3], [0.25, 0.0, 0.3]);
        let angles = humerothoracic(&THORAX, &humerus, Radians::from_degrees(5.0)).expect("read");
        assert!(
            near(angles.elevation, -90.0),
            "{}",
            degrees(angles.elevation)
        );
        assert!(
            near(angles.plane_of_elevation, 0.0),
            "{}",
            degrees(angles.plane_of_elevation)
        );
        assert!(
            near(angles.axial_rotation, 0.0),
            "{}",
            degrees(angles.axial_rotation)
        );
    }

    /// The same arm with the forearm down: hinge (1,0,0), X = (0,0,−1) ×
    /// (1,0,0) = (0,−1,0). Row Y of column X is −1 and of column Z 0:
    /// axial rotation atan2(1, 0) = 90, internal. Forearm up is external.
    #[test]
    fn the_forearm_down_from_abduction_is_internal_rotation() {
        let read = |wrist: Vec3| {
            let frame = humerus([0.0, 0.0, 0.3], wrist);
            humerothoracic(&THORAX, &frame, Radians::from_degrees(5.0))
                .expect("read")
                .axial_rotation
        };
        let internal = read([0.0, -0.25, 0.3]);
        assert!(near(internal, 90.0), "{}", degrees(internal));
        assert!(!SHOULDER_AXIAL_ROTATION.contains(internal));
        let external = read([0.0, 0.25, 0.3]);
        assert!(near(external, -90.0), "{}", degrees(external));
        assert!(SHOULDER_AXIAL_ROTATION.contains(external));
    }

    /// Forward flexion: the elbow in front, humerus Y (−1,0,0). Row X of
    /// column Y is −1 and row Z 0: plane atan2(1, 0) = 90.
    #[test]
    fn forward_flexion_is_the_ninety_degree_plane() {
        let humerus = humerus([0.3, 0.0, 0.0], [0.3, 0.25, 0.0]);
        let angles = humerothoracic(&THORAX, &humerus, Radians::from_degrees(5.0)).expect("read");
        assert!(
            near(angles.plane_of_elevation, 90.0),
            "{}",
            degrees(angles.plane_of_elevation)
        );
        assert!(near(angles.elevation, -90.0));
    }

    /// A forearm built under the hand turns with it. A hanging forearm's
    /// hand turned by Rz(30) Rx(20) Ry(40), the last 40 degrees about the
    /// hand's own long axis, reads no rotation of its own at the wrist.
    /// What is left is a swing of the long axis: flexion and deviation
    /// compose to it, cos(swing) = cos(flexion) cos(deviation), the Y–Y
    /// entry of Rz(a) Rx(b).
    #[test]
    fn a_forearm_under_the_hand_takes_the_hands_turn() {
        let (at_elbow, at_wrist) = ([0.0, 0.3, 0.0], [0.0; 3]);
        // The hand: R = Rz(30) Rx(20) Ry(40) applied to the identity frame.
        let rotation = quat_mul(
            quat_mul(
                axis_angle([0.0, 0.0, 1.0], 30f64.to_radians()),
                axis_angle([1.0, 0.0, 0.0], 20f64.to_radians()),
            ),
            axis_angle([0.0, 1.0, 0.0], 40f64.to_radians()),
        );
        let turned = |axis: Vec3| crate::replay::hand_grip::quat_rotate(rotation, axis);
        let hand = SegmentFrame::from_y_and_z(turned([0.0, 1.0, 0.0]), turned([0.0, 0.0, 1.0]))
            .expect("hand");
        let forearm = SegmentFrame::forearm_under_hand(at_elbow, at_wrist, &hand).expect("forearm");
        let angles = wrist(&forearm, &hand);
        assert!(
            angles.pronation.0.abs() < CLOSE,
            "{}",
            degrees(angles.pronation)
        );
        let cos = dot(forearm.y, hand.y);
        let read = angles.flexion.0.cos() * angles.ulnar_deviation.0.cos();
        assert!((cos - read).abs() < CLOSE, "{cos} {read}");
    }

    /// A wrist bent past a right angle reads past 90 degrees, with no
    /// rotation of its own: a hanging forearm's hand turned by Rz(120).
    #[test]
    fn flexion_past_a_right_angle_reads_past_ninety() {
        let rotation = axis_angle([0.0, 0.0, 1.0], 120f64.to_radians());
        let turned = |axis: Vec3| crate::replay::hand_grip::quat_rotate(rotation, axis);
        let hand = SegmentFrame::from_y_and_z(turned([0.0, 1.0, 0.0]), turned([0.0, 0.0, 1.0]))
            .expect("hand");
        let forearm =
            SegmentFrame::forearm_under_hand([0.0, 0.3, 0.0], [0.0; 3], &hand).expect("forearm");
        let angles = wrist(&forearm, &hand);
        assert!(near(angles.flexion, 120.0), "{}", degrees(angles.flexion));
        assert!(near(angles.ulnar_deviation, 0.0));
        assert!(near(angles.pronation, 0.0));
    }

    /// A hanging arm is in gimbal lock, and so is one straight overhead:
    /// no reading.
    #[test]
    fn a_hanging_or_overhead_arm_has_no_shoulder_reading() {
        for height in [-0.3, 0.3] {
            let humerus = humerus([0.0, height, 0.0], [0.25, height, 0.0]);
            assert_eq!(
                humerothoracic(&THORAX, &humerus, Radians::from_degrees(5.0)),
                None
            );
        }
    }

    /// A frame needs two directions that are not parallel.
    #[test]
    fn a_degenerate_frame_is_refused() {
        assert_eq!(
            SegmentFrame::from_y_and_z([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]),
            None
        );
        assert_eq!(SegmentFrame::from_y_and_z([0.0; 3], [0.0, 0.0, 1.0]), None);
        assert_eq!(
            SegmentFrame::from_y_and_z([f64::NAN, 1.0, 0.0], [0.0, 0.0, 1.0]),
            None
        );
    }

    /// A 40-degree turn about the axis is all twist; 25 degrees about the
    /// first swing axis is all swing, and its rotation vector is 25 degrees
    /// along that axis and 0 along the second.
    #[test]
    fn swing_and_twist_separate() {
        let axis = [0.0, 1.0, 0.0];
        let twist = swing_twist(axis_angle(axis, 40f64.to_radians()), axis);
        assert!((twist.twist - 40f64.to_radians()).abs() < CLOSE);
        assert!((twist.swing[3] - 1.0).abs() < CLOSE);
        let swung = swing_twist(axis_angle([1.0, 0.0, 0.0], 25f64.to_radians()), axis);
        assert!(swung.twist.abs() < CLOSE);
        let (first, second) = swing_components(swung.swing, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert!((first - 25f64.to_radians()).abs() < CLOSE && second.abs() < CLOSE);
        assert_eq!(
            swing_components([0.0, 0.0, 0.0, 1.0], axis, axis),
            (0.0, 0.0)
        );
    }

    /// A range is on the circle. By hand, in degrees: the forearm's 2 to
    /// 182 holds 2, 180 and −179 (181) and −178 (182), its ends; −177 is
    /// 183, 1 past 182, and 0 is 2 short of 2. The wrist's −39 to 51 puts
    /// 180 129 past 51 and 141 past −39 (−180 the other way round): 129.
    #[test]
    fn a_range_is_read_on_the_circle() {
        let excess = |range: RangeOfMotion, degrees: f64| {
            range.excess(Radians::from_degrees(degrees)).to_degrees()
        };
        for (degrees, expected) in [
            (2.0, 0.0),
            (180.0, 0.0),
            (-179.0, 0.0),
            (-178.0, 0.0),
            (-177.0, 1.0),
            (0.0, 2.0),
        ] {
            let found = excess(FOREARM_PRONATION, degrees);
            assert!((found - expected).abs() < 1e-9, "{degrees}: {found}");
            assert_eq!(
                FOREARM_PRONATION.contains(Radians::from_degrees(degrees)),
                expected == 0.0,
                "{degrees}"
            );
        }
        assert!((excess(WRIST_DEVIATION, 180.0) - 129.0).abs() < 1e-9);
    }

    /// Each end is its source's mean plus two standard deviations, the
    /// forearm's moved by the neutral's 90 degrees, and each range's ends
    /// are in order. By hand, from the sources' tables (1e-9 degrees):
    /// wrist extension 76 + 2 × 8 = 92 and flexion 59 + 2 × 10 = 79; radial
    /// deviation 25 + 2 × 7 = 39 and ulnar 37 + 2 × 7 = 51; supination
    /// 90 − (74 + 2 × 7) = 2 and pronation 90 + 82 + 2 × 5 = 182; external
    /// rotation 112 + 2 × 9 = 130.
    #[test]
    fn the_ranges_are_in_the_isb_convention() {
        for (range, least, most) in [
            (WRIST_FLEXION, -92.0, 79.0),
            (WRIST_DEVIATION, -39.0, 51.0),
            (FOREARM_PRONATION, 2.0, 182.0),
            (SHOULDER_AXIAL_ROTATION, -130.0, 70.0),
        ] {
            assert!((range.least.degrees() - least).abs() < 1e-9, "{range:?}");
            assert!((range.most.degrees() - most).abs() < 1e-9, "{range:?}");
        }
        for range in [
            ELBOW_FLEXION,
            ELBOW_CARRYING_ANGLE,
            KNEE_FLEXION,
            WRIST_FLEXION,
            WRIST_DEVIATION,
            FOREARM_PRONATION,
            SHOULDER_AXIAL_ROTATION,
        ] {
            assert!(range.least.0 < range.most.0, "{range:?}");
            for source in [range.least_source, range.most_source] {
                assert!(!source.cited.is_empty() && !source.read_in.is_empty());
            }
        }
    }

    /// The pelvis of [`THORAX`]'s axes. A thigh raised forward to the
    /// horizontal: femur Y (knee to hip) points back, (−1, 0, 0); Z stays
    /// (0, 0, 1); X = Y × Z = (0, 1, 0). Row X of column Y is −1 and row Y
    /// of column Y 0: flexion atan2(1, 0) = 90. Row Z of column Y is 0: no
    /// adduction; row Z of column X 0 and of column Z 1: no rotation.
    #[test]
    fn a_thigh_raised_forward_is_hip_flexion() {
        let femur = SegmentFrame::from_y_and_z([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.flexion, 90.0), "{angles:?}");
        assert!(
            near(angles.adduction, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
    }

    /// The knee moved 30 degrees toward the midline, the thigh hanging:
    /// the knee at (0, −cos 30, −sin 30) under the hip, so femur Y (knee to
    /// hip) is (0, cos 30, sin 30), tilted toward the lateral Z. Row Z of
    /// column Y is sin 30: adduction 30.
    #[test]
    fn the_knee_toward_the_midline_is_adduction() {
        let (s, c) = 30f64.to_radians().sin_cos();
        let femur = SegmentFrame::from_y_and_z([0.0, c, s], [0.0, -s, c]).expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.adduction, 30.0), "{angles:?}");
        assert!(
            near(angles.flexion, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
    }

    /// The hanging thigh turned 20 degrees about its own Y so its front
    /// faces the midline: X (cos 20, 0, −sin 20), Z (sin 20, 0, cos 20).
    /// Row Z of column X is −sin 20 and of column Z cos 20: rotation
    /// atan2(sin 20, cos 20) = 20, internal.
    #[test]
    fn the_front_of_the_thigh_turned_in_is_internal_rotation() {
        let (s, c) = 20f64.to_radians().sin_cos();
        let femur = SegmentFrame::from_y_and_z([0.0, 1.0, 0.0], [s, 0.0, c]).expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.rotation, 20.0), "{angles:?}");
        assert!(
            near(angles.flexion, 0.0) && near(angles.adduction, 0.0),
            "{angles:?}"
        );
    }

    /// The foot turned 15 degrees about the lateral axis, toes up: its X
    /// (cos 15, sin 15, 0), its Y (−sin 15, cos 15, 0). Row X of column Y
    /// is −sin 15, row Y of column Y cos 15: dorsiflexion 15. Turned 10
    /// degrees about X instead, the lateral side down: Z (0, −sin 10,
    /// cos 10), Y (0, cos 10, sin 10), row Z of column Y sin 10: inversion
    /// 10.
    #[test]
    fn toes_up_is_dorsiflexion_and_the_sole_turned_in_is_inversion() {
        let (s, c) = 15f64.to_radians().sin_cos();
        let foot = SegmentFrame::from_y_and_z([-s, c, 0.0], [0.0, 0.0, 1.0]).expect("foot");
        let angles = ankle(&THORAX, &foot);
        assert!(near(angles.dorsiflexion, 15.0), "{angles:?}");
        assert!(
            near(angles.inversion, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
        let (s10, c10) = 10f64.to_radians().sin_cos();
        let rolled = SegmentFrame::from_y_and_z([0.0, c10, s10], [0.0, -s10, c10]).expect("foot");
        let inverted = ankle(&THORAX, &rolled);
        assert!(near(inverted.inversion, 10.0), "{inverted:?}");
        assert!(
            near(inverted.dorsiflexion, 0.0) && near(inverted.rotation, 0.0),
            "{inverted:?}"
        );
    }
}
