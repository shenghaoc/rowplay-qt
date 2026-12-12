// SPDX-License-Identifier: GPL-3.0-or-later
//! Joint angles in the ISB convention, and the published ranges of motion
//! that limit them. The solver and the athlete checks read joints through
//! this module.
//!
//! The arm follows Wu et al., "ISB recommendation on definitions of joint
//! coordinate systems of various joints for the reporting of human joint
//! motion. Part II: shoulder, elbow, wrist and hand", *Journal of
//! Biomechanics* 38(5), 2005, 981-992. The hip and the ankle follow "Part I:
//! ankle, hip, and spine", *Journal of Biomechanics* 35(4), 2002, 543-548.
//!
//! # Segment frames
//!
//! Each frame is right-handed, for a right limb: X forward (volar at the
//! hand), Y up the segment, Z to the right (lateral; radial at the forearm
//! and the hand). A left limb is mirrored across the sagittal plane first
//! (Part II, Section 1). Thus the signs are the same on the two sides.
//!
//! The recommendation uses bony landmarks. A rig has none, thus each frame
//! uses joint centres and axes that are fixed in a bone at its rest pose.
//! The table gives the rig axis that replaces each landmark axis.
//!
//! | Segment | Section | Axis | Rig axis | Landmark axis that it replaces |
//! | --- | --- | --- | --- | --- |
//! | Thorax, [`SegmentFrame::thorax`] | II 2.3.1 | Y | Lower thoracic joint to the base of the neck | PX–T8 midpoint to IJ–C7 midpoint |
//! | | | Z | Line between the two sternoclavicular joints | Normal of the plane through IJ, C7 and the PX–T8 midpoint |
//! | Humerus, second option, [`SegmentFrame::humerus`] | II 2.3.5 | Y | Elbow centre to shoulder centre | Elbow centre to GH |
//! | | | Z | Elbow hinge at the rest pose ([`hinge`]) | Normal of the plane of the upper arm and the forearm (Note 1) |
//! | Forearm, [`SegmentFrame::forearm_under_hand`] | II 2.3.6 | Y | Wrist centre to elbow centre | Ulnar styloid to the midpoint of the epicondyles |
//! | | | Z | Across the long axis of the forearm and the palm normal | Ulnar styloid to radial styloid |
//! | Hand, third metacarpal, [`SegmentFrame::hand`] | II 4.3.4 | Y, Z | Long axis and radial axis of the athlete's hand | The same axes |
//! | Pelvis | I 3.3.1 | Z | Other hip centre to this hip centre | Line between the anterior superior iliac spines |
//! | | | Y | Up axis of the pelvis at the rest pose | — |
//! | Femur | I 3.3.2 | Y | Knee centre to hip centre | The same line |
//! | | | Z | Knee hinge, fixed in the thigh at the rest pose | Line between the femoral epicondyles |
//! | Tibia | I 2.3.2 | Y | Ankle centre to knee centre | The same line |
//! | | | Z | Knee hinge, fixed in the shank | Line between the malleoli |
//! | Calcaneus | I 2.3.3 | All | Tibia frame at the rest pose, fixed in the foot | — |
//!
//! Notes:
//!
//! - The elbow of a rig is a hinge. Thus each bent posture gives the same
//!   plane normal, and the humerus Z is the hinge of the rest pose.
//! - The hand turns with the radius, thus the styloid line follows the hand.
//!   The forearm Z comes from the hand. This gives the full axial turn to
//!   the forearm, where the recommendation measures it, and makes the third
//!   wrist angle zero. Past 90° of flexion or extension, the forearm Z is
//!   also on the radial side of the hand.
//! - The calcaneus frame makes the ankle read zero at the rest pose.
//!
//! # Joint coordinate systems
//!
//! - [`humerothoracic`] (Section 2.4.7), Y–X–Y: plane of elevation (0 is
//!   abduction, 90° is forward flexion), elevation (negative), axial
//!   rotation (internal positive).
//! - [`elbow`] (Section 3.4.1), Z–X–Y: flexion, carrying angle, pronation.
//!   Pronation is 0 in full supination. The clinical neutral, thumb up
//!   (Section 4.2.2), is 90° of ISB pronation.
//! - [`wrist`] (Section 4.4.1), Z–X–Y: flexion, ulnar deviation, rotation
//!   about the long axis of the hand.
//! - [`hip`] and [`ankle`] (Part I), Z–X–Y: flexion, adduction and internal
//!   rotation; dorsiflexion, inversion and internal rotation.
//!
//! # Ranges of motion
//!
//! Each [`RangeOfMotion`] is in the ISB sign convention and has a
//! [`Source`]. The published values are clinical. Where the ISB zero is
//! different (the forearm), the range is shifted.
//!
//! # The swing–twist split
//!
//! [`swing_twist`] and `swing_components` are not ISB angles. The wrist
//! budget of the solver ([`crate::replay::wrist::constrain_wrist_frame`])
//! clamps them. They measure the same rotation as [`wrist`], with a
//! different decomposition.

use std::f64::consts::TAU;

use glam::{DQuat, DVec3};

use crate::replay::vector::{quat_inverse, unit_above};

/// A direction at most this long has no length: it is rounding residue.
const UNIT_LEAST: f64 = 1e-12;

/// An angle in radians.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Radians(pub f64);

impl Radians {
    /// Makes an angle from degrees.
    #[must_use]
    pub const fn from_degrees(degrees: f64) -> Self {
        Radians(degrees * std::f64::consts::PI / 180.0)
    }

    /// Returns the angle in degrees.
    #[must_use]
    pub fn degrees(self) -> f64 {
        self.0.to_degrees()
    }
}

/// The source of a range of motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    /// The work that gives the values.
    pub cited: &'static str,
    /// Where the values were read, if not in the cited work.
    pub read_in: &'static str,
}

const AAOS_1965_TITLE: &str = "American Academy of Orthopaedic Surgeons, \
     Joint Motion: Method of Measuring and Recording, 1965";

/// The AAOS values, from secondary tables.
pub(crate) const AAOS_1965: Source = Source {
    cited: AAOS_1965_TITLE,
    read_in: "secondary tables; the 1965 booklet was not read",
};

/// The goniometer values of Engstrand et al. for the wrist and the forearm.
pub(crate) const ENGSTRAND_2021: Source = Source {
    cited: "Engstrand F, Tesselaar E, Gestblom R, Farnebo S. Validation of a \
         smartphone application and wearable sensor for measurements of wrist \
         motions. Journal of Hand Surgery (European Volume) 46(10):1057-1063, 2021. \
         doi:10.1177/17531934211004454",
    read_in: "PMC8649412, Table 1, the goniometer on day 1: the right wrists of 33 \
         asymptomatic adults (16 men, 17 women, aged 24 to 75), a small sample; \
         mean (SD)",
};

/// The passive goniometer values of Inui et al. for the shoulder.
pub(crate) const INUI_2009: Source = Source {
    cited: "Inui H, Hashimoto T, Nobuhara K. External rotation during elevation of \
         the arm. Acta Orthopaedica 80(4):451-455, 2009. doi:10.3109/17453670903171867",
    read_in: "PMC2823194, Table 1: the right shoulders of 15 healthy men (aged 21 to \
         33), a small sample, passive, with a goniometer; mean (SD)",
};

/// The range of one angle, in the ISB sign convention.
///
/// A limit is the extreme of the population. Where a study gives a mean and
/// a standard deviation (SD), each end is the mean plus two SD. Where there
/// is no such study, the end is the typical AAOS value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeOfMotion {
    /// The lower end.
    pub least: Radians,
    /// The upper end.
    pub most: Radians,
    /// The source of the lower end.
    pub least_source: Source,
    /// The source of the upper end.
    pub most_source: Source,
}

impl RangeOfMotion {
    /// Returns true if `angle` is in the range, ends included. The range is
    /// on the circle: an upper end of 182 degrees includes −179.
    #[must_use]
    pub fn contains(self, angle: Radians) -> bool {
        self.excess(angle) <= 0.0
    }

    /// Returns the distance of `angle` outside the range, in radians along
    /// the circle to the nearer end, or 0 in the range. Returns infinity for
    /// an angle that is not finite.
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

/// Elbow flexion (first ISB elbow angle): 0 to 150 degrees. The solver uses
/// this limit.
pub const ELBOW_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(0.0),
    most: Radians::from_degrees(150.0),
    least_source: AAOS_1965,
    most_source: AAOS_1965,
};

/// Knee flexion: 0 to 135 degrees. The solver uses this limit.
pub const KNEE_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(0.0),
    most: Radians::from_degrees(135.0),
    least_source: AAOS_1965,
    most_source: AAOS_1965,
};

/// Wrist flexion (first ISB wrist angle), flexion positive: −92 to 79
/// degrees. Engstrand et al.: extension 76 + 2 × 8 = 92, flexion
/// 59 + 2 × 10 = 79. Typical AAOS: 70 and 80.
pub const WRIST_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-92.0),
    most: Radians::from_degrees(79.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// Wrist deviation (second ISB wrist angle), ulnar positive: −39 to 51
/// degrees. Engstrand et al., forearm pronated: radial 25 + 2 × 7 = 39,
/// ulnar 37 + 2 × 7 = 51. Typical AAOS: 20 and 30.
pub const WRIST_DEVIATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-39.0),
    most: Radians::from_degrees(51.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// Forearm pronation (third ISB elbow angle): 2 to 182 degrees. The
/// clinical neutral is 90. Engstrand et al.: supination 74 + 2 × 7 = 88,
/// 90 − 88 = 2; pronation 82 + 2 × 5 = 92, 90 + 92 = 182. Typical AAOS: 80
/// in each direction.
pub const FOREARM_PRONATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(2.0),
    most: Radians::from_degrees(182.0),
    least_source: ENGSTRAND_2021,
    most_source: ENGSTRAND_2021,
};

/// The carrying angle of the adult elbow, at full extension with the forearm
/// supinated: 5 to 15 degrees of valgus. A typical range, with no SD.
///
/// It is an anatomical angle, not an ISB angle of the rig: the humerus frame
/// uses the elbow hinge, thus a hinge reads 0. The arm solver (`arm_ik`)
/// limits the sideways bend of the forearm to the upper end, in each
/// direction. The athlete checks do not apply it.
pub const ELBOW_CARRYING_ANGLE: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(5.0),
    most: Radians::from_degrees(15.0),
    least_source: ALSUBAEL_2010,
    most_source: ALSUBAEL_2010,
};

/// The carrying angle of Alsubael and Hegazy, as Umur and Surucu cite it.
pub(crate) const ALSUBAEL_2010: Source = Source {
    cited: "Alsubael and Hegazy, \"Radiographic evaluation of the normal elbow \
             carrying angle in adults\", Journal of Medical Sciences 10 (2010) 40-44",
    read_in: "Umur and Surucu, \"Association between increased elbow carrying angle \
             and lateral epicondylitis\", Cureus 14(3) (2022) e22981, Introduction; \
             the 2010 paper was not read",
};

/// The smallest distance of the elevation from 0 and from 180 degrees at
/// which the shoulder is read: 20 degrees, a project value. Nearer, gimbal
/// lock makes the plane of elevation and the axial rotation indeterminate.
pub const SHOULDER_LEAST_ELEVATION: Radians = Radians::from_degrees(20.0);

/// Shoulder axial rotation (third ISB humerothoracic angle), internal
/// positive: −130 to 70 degrees. Inui et al., external at 90 degrees of
/// abduction: 112 + 2 × 9 = 130. The internal end is the typical AAOS 70,
/// which has no primary source. Typical AAOS external: 90.
///
/// The range applies at each plane of elevation and each elevation, although
/// the rotation of a real shoulder changes with them.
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

/// The passive goniometer values of Roaas and Andersson for the hip and the
/// ankle.
pub(crate) const ROAAS_1982: Source = Source {
    cited: "Roaas A, Andersson GBJ. Normal range of motion of the hip, knee and \
         ankle joints in male subjects, 30-40 years of age. Acta Orthopaedica \
         Scandinavica 53 (1982) 205-208",
    read_in: "Table 1, the right side: 105 hips and 96 ankles of randomly sampled \
         healthy men aged 30 to 40, passive, with a goniometer, by AAOS's \
         techniques; mean (SD)",
};

/// Hip flexion (first ISB hip angle), flexion positive: −20 to 136.9
/// degrees. Roaas and Andersson: extension 9.4 + 2 × 5.3 = 20.0, flexion
/// 120.3 + 2 × 8.3 = 136.9 (supine, the other hip flexed).
pub const HIP_FLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-20.0),
    most: Radians::from_degrees(136.9),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Hip adduction (second ISB hip angle), adduction positive: −52.8 to 45.1
/// degrees. Roaas and Andersson: abduction 38.8 + 2 × 7.0 = 52.8, adduction
/// 30.5 + 2 × 7.3 = 45.1 (supine, knee straight).
pub const HIP_ADDUCTION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-52.8),
    most: Radians::from_degrees(45.1),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Hip rotation (third ISB hip angle), internal positive: −47.2 to 49.0
/// degrees. Roaas and Andersson: external 33.6 + 2 × 6.8 = 47.2, internal
/// 32.6 + 2 × 8.2 = 49.0 (prone, hip extended, knee flexed). The range
/// applies at each hip flexion.
pub const HIP_ROTATION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-47.2),
    most: Radians::from_degrees(49.0),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Ankle dorsiflexion (first ISB ankle angle), dorsiflexion positive: −54.7
/// to 26.9 degrees. Roaas and Andersson: plantar flexion
/// 39.7 + 2 × 7.5 = 54.7, dorsiflexion 15.3 + 2 × 5.8 = 26.9 (supine, knee
/// slightly flexed).
pub const ANKLE_DORSIFLEXION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-54.7),
    most: Radians::from_degrees(26.9),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// Foot inversion (second ISB ankle angle), inversion positive: −36.8 to
/// 41.5 degrees. Roaas and Andersson: eversion 27.6 + 2 × 4.6 = 36.8,
/// inversion 27.7 + 2 × 6.9 = 41.5. Their values include the subtalar
/// joint. The rig foot is one rigid segment, thus the range limits its full
/// roll.
pub const FOOT_INVERSION: RangeOfMotion = RangeOfMotion {
    least: Radians::from_degrees(-36.8),
    most: Radians::from_degrees(41.5),
    least_source: ROAAS_1982,
    most_source: ROAAS_1982,
};

/// The frame of a segment: three orthonormal right-handed axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentFrame {
    /// Forward (volar at the hand).
    pub x: DVec3,
    /// Up the segment (proximal).
    pub y: DVec3,
    /// To the right: lateral, or radial at the forearm and the hand.
    pub z: DVec3,
}

impl SegmentFrame {
    /// Makes the frame with Y along `y` and Z along the part of `toward_z`
    /// that is perpendicular to Y. Returns `None` if a direction has no
    /// length or the two are parallel.
    #[must_use]
    pub fn from_y_and_z(y: DVec3, toward_z: DVec3) -> Option<Self> {
        let y = unit_above(y, UNIT_LEAST)?;
        let z = unit_above(toward_z.reject_from_normalized(y), UNIT_LEAST)?;
        Some(SegmentFrame {
            x: y.cross(z),
            y,
            z,
        })
    }

    /// Makes the thorax frame. Y goes from `lower`, a thoracic joint, to
    /// `neck`. Z goes from the sternoclavicular joint of the other side to
    /// that of this side.
    #[must_use]
    pub fn thorax(
        lower: DVec3,
        neck: DVec3,
        clavicle: DVec3,
        clavicle_other: DVec3,
    ) -> Option<Self> {
        Self::from_y_and_z(neck - lower, clavicle - clavicle_other)
    }

    /// Makes the humerus frame. Y goes from `elbow` to `shoulder`. Z is
    /// along `hinge` ([`hinge`]).
    #[must_use]
    pub fn humerus(shoulder: DVec3, elbow: DVec3, hinge: DVec3) -> Option<Self> {
        Self::from_y_and_z(shoulder - elbow, hinge)
    }

    /// Makes the forearm frame. Y goes from `wrist` to `elbow`. Z is along
    /// `radial`, from the ulnar side to the radial side.
    #[must_use]
    pub fn forearm(elbow: DVec3, wrist: DVec3, radial: DVec3) -> Option<Self> {
        Self::from_y_and_z(elbow - wrist, radial)
    }

    /// Makes the forearm frame below `hand`. Y goes from `wrist` to `elbow`.
    /// Z is perpendicular to Y and to the palm normal (`hand.x`), on the
    /// radial side of the hand. Thus a wrist bent more than 90 degrees reads
    /// correctly. Returns `None` if the palm normal is along the forearm.
    #[must_use]
    pub fn forearm_under_hand(elbow: DVec3, wrist: DVec3, hand: &SegmentFrame) -> Option<Self> {
        // Above 90 degrees of flexion, X × Y points to the ulnar side.
        let across = hand.x.cross(elbow - wrist);
        let side = if across.dot(hand.z) < 0.0 { -1.0 } else { 1.0 };
        Self::forearm(elbow, wrist, across * side)
    }

    /// Makes the hand frame. Y is opposite to `long`, which goes from the
    /// wrist to the fingers. Z is along `radial`, from the little-finger
    /// side to the thumb side.
    #[must_use]
    pub fn hand(long: DVec3, radial: DVec3) -> Option<Self> {
        Self::from_y_and_z(long * -1.0, radial)
    }

    /// Returns the rotation matrix of `distal` in this frame: element
    /// `[i][j]` is axis `i` of this frame · axis `j` of `distal`.
    fn relative(&self, distal: &SegmentFrame) -> [[f64; 3]; 3] {
        let [p, d] = [self, distal].map(|frame| [frame.x, frame.y, frame.z]);
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| p[i].dot(d[j])))
    }
}

/// Returns the normal of the plane of the upper arm and the forearm: the Z
/// of the humerus frame. It points to the right for a right arm bent
/// forward. Returns `None` for a straight arm.
#[must_use]
pub fn hinge(shoulder: DVec3, elbow: DVec3, wrist: DVec3) -> Option<DVec3> {
    unit_above((shoulder - elbow).cross(elbow - wrist), UNIT_LEAST)
}

/// The elbow angles (ISB Section 3.4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElbowAngles {
    /// Flexion is positive.
    pub flexion: Radians,
    /// The carrying angle.
    pub carrying: Radians,
    /// Pronation from full supination. The clinical neutral is 90 degrees.
    pub pronation: Radians,
}

/// The wrist angles (ISB Section 4.4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristAngles {
    /// Flexion is positive.
    pub flexion: Radians,
    /// Ulnar deviation is positive.
    pub ulnar_deviation: Radians,
    /// Rotation about the long axis of the hand. Pronation is positive.
    pub pronation: Radians,
}

/// The angles of the humerus relative to the thorax (ISB Section 2.4.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoulderAngles {
    /// 0 is abduction, 90 degrees is forward flexion.
    pub plane_of_elevation: Radians,
    /// Negative. The clinical elevation is its magnitude.
    pub elevation: Radians,
    /// Internal rotation is positive.
    pub axial_rotation: Radians,
}

/// Returns the Z–X–Y Cardan angles of `distal` relative to `proximal`. For
/// `R = Rz(a) Rx(b) Ry(c)`: `sin b = R[Z][Y]`,
/// `a = atan2(−R[X][Y], R[Y][Y])` and `c = atan2(−R[Z][X], R[Z][Z])`.
fn zxy(proximal: &SegmentFrame, distal: &SegmentFrame) -> [Radians; 3] {
    let r = proximal.relative(distal);
    [
        Radians((-r[0][1]).atan2(r[1][1])),
        Radians(r[2][1].clamp(-1.0, 1.0).asin()),
        Radians((-r[2][0]).atan2(r[2][2])),
    ]
}

/// The hip angles (ISB Part I, Section 3.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HipAngles {
    /// Flexion is positive.
    pub flexion: Radians,
    /// Adduction is positive.
    pub adduction: Radians,
    /// Internal rotation is positive.
    pub rotation: Radians,
}

/// The ankle angles (ISB Part I, Section 2.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnkleAngles {
    /// Dorsiflexion is positive.
    pub dorsiflexion: Radians,
    /// Inversion is positive.
    pub inversion: Radians,
    /// Internal rotation is positive.
    pub rotation: Radians,
}

/// Returns the hip angles: the femur relative to the pelvis, Z–X–Y.
#[must_use]
pub fn hip(pelvis: &SegmentFrame, femur: &SegmentFrame) -> HipAngles {
    let [flexion, adduction, rotation] = zxy(pelvis, femur);
    HipAngles {
        flexion,
        adduction,
        rotation,
    }
}

/// Returns the ankle angles: the calcaneus relative to the tibia, Z–X–Y.
#[must_use]
pub fn ankle(tibia: &SegmentFrame, calcaneus: &SegmentFrame) -> AnkleAngles {
    let [dorsiflexion, inversion, rotation] = zxy(tibia, calcaneus);
    AnkleAngles {
        dorsiflexion,
        inversion,
        rotation,
    }
}

/// Returns the elbow angles: the forearm relative to the humerus, Z–X–Y.
#[must_use]
pub fn elbow(humerus: &SegmentFrame, forearm: &SegmentFrame) -> ElbowAngles {
    let [flexion, carrying, pronation] = zxy(humerus, forearm);
    ElbowAngles {
        flexion,
        carrying,
        pronation,
    }
}

/// Returns the wrist angles: the hand relative to the forearm, Z–X–Y.
#[must_use]
pub fn wrist(forearm: &SegmentFrame, hand: &SegmentFrame) -> WristAngles {
    let [flexion, ulnar_deviation, pronation] = zxy(forearm, hand);
    WristAngles {
        flexion,
        ulnar_deviation,
        pronation,
    }
}

/// Returns the Y–X–Y Euler angles of the humerus relative to the thorax.
/// Returns `None` if the elevation is nearer than `least_elevation` to 0 or
/// to 180 degrees (gimbal lock).
///
/// For `R = Ry(a) Rx(b) Ry(c)`: `cos b = R[Y][Y]`. With `sin b < 0`,
/// `a = atan2(−R[X][Y], −R[Z][Y])` and `c = atan2(−R[Y][X], R[Y][Z])`.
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

/// A rotation split about one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingTwist {
    /// The signed twist about the axis, in radians, in [−π, π].
    pub twist: f64,
    /// The rotation with no twist: `rotation · twist⁻¹`.
    pub swing: DQuat,
}

/// Splits `rotation` into a twist about the unit `axis` and a swing. The
/// twist is `2·atan2(v·axis, w)`, on the shorter turn.
#[must_use]
pub fn swing_twist(rotation: DQuat, axis: DVec3) -> SwingTwist {
    let along = rotation.x * axis[0] + rotation.y * axis[1] + rotation.z * axis[2];
    let mut twist = 2.0 * along.atan2(rotation.w);
    if twist > std::f64::consts::PI {
        twist -= 2.0 * std::f64::consts::PI;
    } else if twist < -std::f64::consts::PI {
        twist += 2.0 * std::f64::consts::PI;
    }
    let swing = rotation * (quat_inverse(DQuat::from_axis_angle(axis.normalize_or_zero(), twist)));
    SwingTwist { twist, swing }
}

/// Returns the components along `first` and `second` of the rotation vector
/// of a swing. The two are 0 if the sine of the half-angle is not more than
/// 1e-7.
#[must_use]
pub(crate) fn swing_components(swing: DQuat, first: DVec3, second: DVec3) -> (f64, f64) {
    let swing_half = swing.w.abs().clamp(0.0, 1.0).acos();
    let swing_full = 2.0 * swing_half;
    let swing_sin = (1.0 - swing.w * swing.w).max(0.0).sqrt();
    let (mut along_first, mut along_second) = (0.0, 0.0);
    if swing_sin > 1e-7 {
        let flip = if swing.w >= 0.0 { 1.0 } else { -1.0 };
        let scale_factor = swing_full / swing_sin * flip;
        let v = [
            swing.x * scale_factor,
            swing.y * scale_factor,
            swing.z * scale_factor,
        ];
        along_first = v[0] * first[0] + v[1] * first[1] + v[2] * first[2];
        along_second = v[0] * second[0] + v[1] * second[1] + v[2] * second[2];
    }
    (along_first, along_second)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rounding tolerance, in radians. The tests use right-arm
    /// coordinates: X forward, Y up, Z to the right.
    const CLOSE: f64 = 1e-12;

    fn degrees(angle: Radians) -> f64 {
        angle.degrees()
    }

    fn near(angle: Radians, expected_degrees: f64) -> bool {
        (angle.0 - expected_degrees.to_radians()).abs() < CLOSE
    }

    const THORAX: SegmentFrame = SegmentFrame {
        x: DVec3::X,
        y: DVec3::Y,
        z: DVec3::Z,
    };

    /// A humerus with the shoulder at the origin.
    fn humerus(at_elbow: DVec3, at_wrist: DVec3) -> SegmentFrame {
        let shoulder = DVec3::ZERO;
        let axis = hinge(shoulder, at_elbow, at_wrist).expect("a bent arm");
        SegmentFrame::humerus(shoulder, at_elbow, axis).expect("a humerus")
    }

    /// A NaN excess passes a comparison with a tolerance.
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
        let axis = hinge(
            DVec3::ZERO,
            DVec3::new(0.0, -0.3, 0.0),
            DVec3::new(0.25, -0.3, 0.0),
        )
        .expect("bent");
        assert!(axis[2] > 1.0 - CLOSE && axis[0].abs() < CLOSE && axis[1].abs() < CLOSE);
        assert_eq!(
            hinge(
                DVec3::ZERO,
                DVec3::new(0.0, -0.3, 0.0),
                DVec3::new(0.0, -0.6, 0.0)
            ),
            None
        );
    }

    /// The clinical neutral: elbow at 90 degrees, forearm forward, thumb up.
    /// Forearm Y (−1,0,0), Z (0,1,0), X (0,0,−1). Flexion and pronation are
    /// atan2(1, 0) = 90.
    #[test]
    fn the_thumb_up_at_a_right_angle_is_ninety_degrees_of_pronation() {
        let (at_elbow, at_wrist) = (DVec3::new(0.0, -0.3, 0.0), DVec3::new(0.25, -0.3, 0.0));
        let forearm = SegmentFrame::forearm(at_elbow, at_wrist, DVec3::Y).expect("forearm");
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

    /// The forearm turned θ from palm up has its radial side at
    /// (0, sin θ, cos θ) and reads a pronation of θ. Palm up is outside the
    /// range.
    #[test]
    fn the_forearm_turned_from_palm_up_reads_its_turn() {
        let (at_elbow, at_wrist) = (DVec3::new(0.0, -0.3, 0.0), DVec3::new(0.25, -0.3, 0.0));
        let humerus = humerus(at_elbow, at_wrist);
        for (turn, inside) in [(0.0, false), (150.0, true), (175.0, true)] {
            let (s, c) = f64::to_radians(turn).sin_cos();
            let forearm =
                SegmentFrame::forearm(at_elbow, at_wrist, DVec3::new(0.0, s, c)).expect("forearm");
            let pronation = elbow(&humerus, &forearm).pronation;
            assert!(near(pronation, turn), "{turn}: {}", degrees(pronation));
            assert_eq!(FOREARM_PRONATION.contains(pronation), inside, "{turn}");
        }
    }

    /// The forearm frame is the thorax frame. The fingers turn 30 degrees
    /// forward: hand Y (−sin 30, cos 30, 0).
    #[test]
    fn fingers_turned_toward_the_palm_are_flexion() {
        let (s, c) = 30f64.to_radians().sin_cos();
        let hand = SegmentFrame::hand(DVec3::new(s, -c, 0.0), DVec3::Z).expect("hand");
        let angles = wrist(&THORAX, &hand);
        assert!(near(angles.flexion, 30.0), "{}", degrees(angles.flexion));
        assert!(near(angles.ulnar_deviation, 0.0));
        assert!(near(angles.pronation, 0.0));
        assert!(WRIST_FLEXION.contains(angles.flexion));
    }

    /// The fingers turn 20 degrees to −Z, the ulnar side: Rx(20).
    #[test]
    fn fingers_turned_toward_the_ulna_are_ulnar_deviation() {
        let (s, c) = 20f64.to_radians().sin_cos();
        let hand =
            SegmentFrame::hand(DVec3::new(0.0, -c, -s), DVec3::new(0.0, -s, c)).expect("hand");
        let angles = wrist(&THORAX, &hand);
        assert!(
            near(angles.ulnar_deviation, 20.0),
            "{}",
            degrees(angles.ulnar_deviation)
        );
        assert!(near(angles.flexion, 0.0));
        assert!(near(angles.pronation, 0.0));
    }

    /// The arm abducted to the horizontal, forearm forward: humerus
    /// Y (0,0,−1), hinge (0,1,0), X (1,0,0). This is the clinical neutral
    /// rotation at 90 degrees of abduction.
    #[test]
    fn abduction_with_the_forearm_forward_is_neutral_rotation() {
        let humerus = humerus(DVec3::new(0.0, 0.0, 0.3), DVec3::new(0.25, 0.0, 0.3));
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

    /// The same arm with the forearm down: hinge (1,0,0), X (0,−1,0).
    #[test]
    fn the_forearm_down_from_abduction_is_internal_rotation() {
        let read = |wrist: DVec3| {
            let frame = humerus(DVec3::new(0.0, 0.0, 0.3), wrist);
            humerothoracic(&THORAX, &frame, Radians::from_degrees(5.0))
                .expect("read")
                .axial_rotation
        };
        let internal = read(DVec3::new(0.0, -0.25, 0.3));
        assert!(near(internal, 90.0), "{}", degrees(internal));
        assert!(!SHOULDER_AXIAL_ROTATION.contains(internal));
        let external = read(DVec3::new(0.0, 0.25, 0.3));
        assert!(near(external, -90.0), "{}", degrees(external));
        assert!(SHOULDER_AXIAL_ROTATION.contains(external));
    }

    /// The elbow in front: humerus Y (−1,0,0).
    #[test]
    fn forward_flexion_is_the_ninety_degree_plane() {
        let humerus = humerus(DVec3::new(0.3, 0.0, 0.0), DVec3::new(0.3, 0.25, 0.0));
        let angles = humerothoracic(&THORAX, &humerus, Radians::from_degrees(5.0)).expect("read");
        assert!(
            near(angles.plane_of_elevation, 90.0),
            "{}",
            degrees(angles.plane_of_elevation)
        );
        assert!(near(angles.elevation, -90.0));
    }

    /// The hand turns by Rz(30) Rx(20) Ry(40). The forearm frame takes the
    /// 40 degrees about the long axis, thus the wrist reads no pronation and
    /// cos(swing) = cos(flexion) cos(deviation).
    #[test]
    fn a_forearm_under_the_hand_takes_the_hands_turn() {
        let (at_elbow, at_wrist) = (DVec3::new(0.0, 0.3, 0.0), DVec3::ZERO);
        let rotation = (DQuat::from_axis_angle(DVec3::Z, 30f64.to_radians())
            * DQuat::from_axis_angle(DVec3::X, 20f64.to_radians()))
            * DQuat::from_axis_angle(DVec3::Y, 40f64.to_radians());
        let turned = |axis: DVec3| rotation * axis;
        let hand = SegmentFrame::from_y_and_z(turned(DVec3::Y), turned(DVec3::Z)).expect("hand");
        let forearm = SegmentFrame::forearm_under_hand(at_elbow, at_wrist, &hand).expect("forearm");
        let angles = wrist(&forearm, &hand);
        assert!(
            angles.pronation.0.abs() < CLOSE,
            "{}",
            degrees(angles.pronation)
        );
        let cos = forearm.y.dot(hand.y);
        let read = angles.flexion.0.cos() * angles.ulnar_deviation.0.cos();
        assert!((cos - read).abs() < CLOSE, "{cos} {read}");
    }

    /// The hand turns by Rz(120).
    #[test]
    fn flexion_past_a_right_angle_reads_past_ninety() {
        let rotation = DQuat::from_axis_angle(DVec3::Z, 120f64.to_radians());
        let turned = |axis: DVec3| rotation * axis;
        let hand = SegmentFrame::from_y_and_z(turned(DVec3::Y), turned(DVec3::Z)).expect("hand");
        let forearm =
            SegmentFrame::forearm_under_hand(DVec3::new(0.0, 0.3, 0.0), DVec3::ZERO, &hand)
                .expect("forearm");
        let angles = wrist(&forearm, &hand);
        assert!(near(angles.flexion, 120.0), "{}", degrees(angles.flexion));
        assert!(near(angles.ulnar_deviation, 0.0));
        assert!(near(angles.pronation, 0.0));
    }

    /// The two arms are in gimbal lock.
    #[test]
    fn a_hanging_or_overhead_arm_has_no_shoulder_reading() {
        for height in [-0.3, 0.3] {
            let humerus = humerus(DVec3::new(0.0, height, 0.0), DVec3::new(0.25, height, 0.0));
            assert_eq!(
                humerothoracic(&THORAX, &humerus, Radians::from_degrees(5.0)),
                None
            );
        }
    }

    #[test]
    fn a_degenerate_frame_is_refused() {
        assert_eq!(
            SegmentFrame::from_y_and_z(DVec3::Y, DVec3::new(0.0, 2.0, 0.0)),
            None
        );
        assert_eq!(SegmentFrame::from_y_and_z(DVec3::ZERO, DVec3::Z), None);
        assert_eq!(
            SegmentFrame::from_y_and_z(DVec3::new(f64::NAN, 1.0, 0.0), DVec3::Z),
            None
        );
    }

    /// 40 degrees about the axis is all twist. 25 degrees about the first
    /// swing axis is all swing.
    #[test]
    fn swing_and_twist_separate() {
        let axis = DVec3::Y;
        let twist = swing_twist(
            DQuat::from_axis_angle(axis.normalize_or_zero(), 40f64.to_radians()),
            axis,
        );
        assert!((twist.twist - 40f64.to_radians()).abs() < CLOSE);
        assert!((twist.swing.w - 1.0).abs() < CLOSE);
        let swung = swing_twist(DQuat::from_axis_angle(DVec3::X, 25f64.to_radians()), axis);
        assert!(swung.twist.abs() < CLOSE);
        let (first, second) = swing_components(swung.swing, DVec3::X, DVec3::Z);
        assert!((first - 25f64.to_radians()).abs() < CLOSE && second.abs() < CLOSE);
        assert_eq!(swing_components(DQuat::IDENTITY, axis, axis), (0.0, 0.0));
    }

    /// Forearm range 2 to 182: −179 is 181 and −178 is 182, in the range.
    /// −177 is 183, 1 outside. 0 is 2 outside. Wrist range −39 to 51: 180 is
    /// 129 from 51 and 141 from −39.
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

    /// The expected ends are the values in the documentation of each range.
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

    /// The pelvis has the axes of [`THORAX`]. The thigh is horizontal and
    /// forward: femur Y (−1, 0, 0), Z (0, 0, 1).
    #[test]
    fn a_thigh_raised_forward_is_hip_flexion() {
        let femur = SegmentFrame::from_y_and_z(DVec3::NEG_X, DVec3::Z).expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.flexion, 90.0), "{angles:?}");
        assert!(
            near(angles.adduction, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
    }

    /// The knee is 30 degrees to the midline: femur Y (0, cos 30, sin 30).
    #[test]
    fn the_knee_toward_the_midline_is_adduction() {
        let (s, c) = 30f64.to_radians().sin_cos();
        let femur = SegmentFrame::from_y_and_z(DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c))
            .expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.adduction, 30.0), "{angles:?}");
        assert!(
            near(angles.flexion, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
    }

    /// The thigh turns 20 degrees about its Y, front to the midline:
    /// Z (sin 20, 0, cos 20).
    #[test]
    fn the_front_of_the_thigh_turned_in_is_internal_rotation() {
        let (s, c) = 20f64.to_radians().sin_cos();
        let femur = SegmentFrame::from_y_and_z(DVec3::Y, DVec3::new(s, 0.0, c)).expect("femur");
        let angles = hip(&THORAX, &femur);
        assert!(near(angles.rotation, 20.0), "{angles:?}");
        assert!(
            near(angles.flexion, 0.0) && near(angles.adduction, 0.0),
            "{angles:?}"
        );
    }

    /// Toes up 15 degrees: foot Y (−sin 15, cos 15, 0). Lateral side down
    /// 10 degrees: Y (0, cos 10, sin 10), Z (0, −sin 10, cos 10).
    #[test]
    fn toes_up_is_dorsiflexion_and_the_sole_turned_in_is_inversion() {
        let (s, c) = 15f64.to_radians().sin_cos();
        let foot = SegmentFrame::from_y_and_z(DVec3::new(-s, c, 0.0), DVec3::Z).expect("foot");
        let angles = ankle(&THORAX, &foot);
        assert!(near(angles.dorsiflexion, 15.0), "{angles:?}");
        assert!(
            near(angles.inversion, 0.0) && near(angles.rotation, 0.0),
            "{angles:?}"
        );
        let (s10, c10) = 10f64.to_radians().sin_cos();
        let rolled =
            SegmentFrame::from_y_and_z(DVec3::new(0.0, c10, s10), DVec3::new(0.0, -s10, c10))
                .expect("foot");
        let inverted = ankle(&THORAX, &rolled);
        assert!(near(inverted.inversion, 10.0), "{inverted:?}");
        assert!(
            near(inverted.dorsiflexion, 0.0) && near(inverted.rotation, 0.0),
            "{inverted:?}"
        );
    }

    /// Rounding leaves a residue when `toward_z` is along `y`. The frame
    /// refuses it and does not give a Z from the residue.
    #[test]
    fn parallel_directions_give_no_frame() {
        assert_eq!(SegmentFrame::from_y_and_z(DVec3::ONE, DVec3::ONE), None);
        assert!(SegmentFrame::from_y_and_z(DVec3::ONE, DVec3::new(1.0, -1.0, 0.0)).is_some());
    }
}
