// SPDX-License-Identifier: GPL-3.0-or-later
//! The modelled athlete (Blender Phase 5.4, ADR 0021), read out of
//! `rowplay-athlete.glb`.
//!
//! The GLB is the only source: joint names, the hierarchy, rest transforms
//! and inverse binds, the material parameters, and the hand and sole
//! constants measured on the saved source, which the exporter writes as the
//! glTF `extras` of each hand and foot joint. A joint's role is its name:
//! each of the 19 semantic roles the frame packs ([`BoneRole`]) is
//! played by the joint named for it (`athleteLeftHand`), and each of the 32
//! hand helpers ([`Helper`]) by the joint named for its hand, digit and
//! segment (`athleteLeftIndexDistal`), as `tools/blender/export_athlete.py`
//! names them.
//!
//! Two things serve the skin's deformation and have no role in the pose
//! (ADR 0025). Both are optional as a whole, and the committed athlete has
//! neither yet:
//!
//! - the shoulder half-angle helpers, `athleteLeftShoulderHalf` and
//!   `athleteRightShoulderHalf`, each under its clavicle and resting on its
//!   upper arm ([`Athlete::shoulder_halves`]);
//! - the corrective shapes, the mesh's morph targets, named and ordered as
//!   [`frame::CORRECTIVE_NAMES`] ([`Athlete::corrective_shapes`]). A target
//!   moves positions only and may be a sparse accessor.
//!
//! The GLB's animations are the SkiErg's reference strokes, one a distance
//! a stroke, which [`StrokeClips`] reads; Rust samples them and poses the
//! body (ADR 0022).
//! Reading is a gate, like the other asset readers: every disagreement is a
//! named [`AthleteError`], never a silent default.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use gltf::Semantic;
use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::Mode;

use rowplay_core::replay::vector::mat4_mul;

use super::frame;
use super::glb::{
    AssetError, DenseError, Glb, Node, dense, is_identity, read, validate_accessors, vec3s,
};
use super::materials::MaterialRole;
use super::outfit::{OUTFIT_REGIONS, OutfitRegion};
use super::stroke_clip::StrokeClips;

/// The word every joint name starts with, before its part in camel case.
const JOINT_PREFIX: &str = "athlete";

/// The athlete's eight surface roles, one GLB material and primitive each.
/// The outfit regions ([`OUTFIT_REGIONS`]) are eight more of both.
pub const MATERIAL_ROLES: [MaterialRole; 8] = [
    MaterialRole::AthleteSkin,
    MaterialRole::AthleteFabric,
    MaterialRole::AthleteShorts,
    MaterialRole::AthleteFootwear,
    MaterialRole::AthleteHair,
    MaterialRole::AthleteTrim,
    MaterialRole::AthleteEye,
    MaterialRole::AthleteFaceDetail,
];

/// How far a corrective shape may move a vertex, metres (ADR 0025, and the
/// exporter's `MORPH_LIMIT`, whose `float32` arithmetic the reader repeats).
const CORRECTIVE_LIMIT: f32 = 0.03;

/// ADR 0021's hard ceiling for the whole athlete, in exported triangles.
pub const TRIANGLE_CEILING: u64 = 75_000;

/// Number of hand helpers: per hand, a finger carrier and three segments for
/// each of the five digits.
pub const HELPER_COUNT: usize = 32;

/// The digits in the order the skin lists their helpers, after each hand's
/// finger carrier (the exporter's `DIGITS`).
const HELPER_DIGITS: [Digit; 5] = [
    Digit::Index,
    Digit::Middle,
    Digit::Pinky,
    Digit::Ring,
    Digit::Thumb,
];

/// Tolerance for the inverse binds against the rest transforms. Both are
/// stored as `float32`; composing five levels of the hierarchy in `f64` from
/// those values leaves errors near 1e-6, and the exporter's own check allows
/// 2e-5.
const INVERSE_BIND_TOLERANCE: f64 = 1e-4;

/// Tolerance for a unit vector or quaternion read from either file.
const UNIT_TOLERANCE: f64 = 1e-5;

/// The longest plausible fingertip beyond its last joint, metres.
const MAX_TIP_LENGTH: f64 = 0.1;

/// The flesh between a digit's bone and its palm-side skin that a
/// measurement may report, metres: the exporter's own bounds
/// (`FLESH_RANGE` in `tools/blender/export_athlete.py`).
const DIGIT_FLESH_RANGE: (f64, f64) = (0.002, 0.03);

/// Why an athlete pack was refused.
#[derive(Debug, Error, PartialEq)]
pub enum AthleteError {
    /// The GLB container or its JSON chunk is unreadable.
    #[error(transparent)]
    Glb(#[from] AssetError),
    /// The GLB's skin, mesh or materials break the athlete's shape.
    #[error("athlete GLB {0}")]
    Skin(String),
    /// A semantic bone's role or place in the hierarchy is wrong.
    #[error("athlete bone {role:?}: {reason}")]
    Bone {
        /// The role that failed.
        role: BoneRole,
        /// What failed.
        reason: String,
    },
    /// A hand helper's role or place in the hierarchy is wrong.
    #[error("athlete helper {joint}: {reason}")]
    Helper {
        /// The helper's joint name.
        joint: String,
        /// What failed.
        reason: String,
    },
    /// The SkiErg's reference strokes are missing or malformed.
    #[error("athlete stroke {0}")]
    Stroke(String),
    /// A measured hand or sole constant is missing or out of range.
    #[error("athlete {side:?} {what}: {reason}")]
    Measurement {
        /// The side whose constant failed.
        side: Side,
        /// Which constant.
        what: &'static str,
        /// What failed.
        reason: String,
    },
}

/// The athlete's left or right side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The athlete's left (negative x in rig space).
    Left,
    /// The athlete's right (positive x in rig space).
    Right,
}

impl Side {
    /// Both sides, left first.
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];

    /// The side's sign as the replay code writes it: `-1` left, `+1` right.
    #[must_use]
    pub const fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    /// The side a signed value names; zero and NaN read as right, as the
    /// existing `side < 0.0` tests in the solver do.
    #[must_use]
    pub fn from_sign(sign: f64) -> Self {
        if sign < 0.0 { Self::Left } else { Self::Right }
    }
}

/// A pair of values, one per side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerSide<T> {
    /// The left side's value.
    pub left: T,
    /// The right side's value.
    pub right: T,
}

impl<T> PerSide<T> {
    /// The value for `side`.
    #[must_use]
    pub const fn get(&self, side: Side) -> &T {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }
}

/// The 19 semantic bones, in the order the frame packs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum BoneRole {
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    LeftClavicle,
    LeftUpperArm,
    LeftForearm,
    LeftHand,
    RightClavicle,
    RightUpperArm,
    RightForearm,
    RightHand,
    LeftUpperLeg,
    LeftLowerLeg,
    LeftFoot,
    RightUpperLeg,
    RightLowerLeg,
    RightFoot,
}

impl BoneRole {
    /// Every role, in frame order.
    pub const ALL: [BoneRole; 19] = [
        Self::Hips,
        Self::Spine,
        Self::Chest,
        Self::Neck,
        Self::Head,
        Self::LeftClavicle,
        Self::LeftUpperArm,
        Self::LeftForearm,
        Self::LeftHand,
        Self::RightClavicle,
        Self::RightUpperArm,
        Self::RightForearm,
        Self::RightHand,
        Self::LeftUpperLeg,
        Self::LeftLowerLeg,
        Self::LeftFoot,
        Self::RightUpperLeg,
        Self::RightLowerLeg,
        Self::RightFoot,
    ];

    /// The role's place in the frame.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The name of the joint that plays this role: `athleteLeftHand` for
    /// [`Self::LeftHand`].
    #[must_use]
    pub fn joint_name(self) -> String {
        format!("{JOINT_PREFIX}{self:?}")
    }

    /// The role of this bone's parent; `None` for the hips, the root.
    #[must_use]
    pub const fn parent(self) -> Option<BoneRole> {
        Some(match self {
            Self::Hips => return None,
            Self::Spine | Self::LeftUpperLeg | Self::RightUpperLeg => Self::Hips,
            Self::Chest => Self::Spine,
            Self::Neck | Self::LeftClavicle | Self::RightClavicle => Self::Chest,
            Self::Head => Self::Neck,
            Self::LeftUpperArm => Self::LeftClavicle,
            Self::LeftForearm => Self::LeftUpperArm,
            Self::LeftHand => Self::LeftForearm,
            Self::RightUpperArm => Self::RightClavicle,
            Self::RightForearm => Self::RightUpperArm,
            Self::RightHand => Self::RightForearm,
            Self::LeftLowerLeg => Self::LeftUpperLeg,
            Self::LeftFoot => Self::LeftLowerLeg,
            Self::RightLowerLeg => Self::RightUpperLeg,
            Self::RightFoot => Self::RightLowerLeg,
        })
    }

    /// A limb role for `side`: the hand, forearm or upper arm of that side,
    /// for instance.
    #[must_use]
    pub const fn sided(side: Side, limb: Limb) -> BoneRole {
        match (side, limb) {
            (Side::Left, Limb::Clavicle) => Self::LeftClavicle,
            (Side::Left, Limb::UpperArm) => Self::LeftUpperArm,
            (Side::Left, Limb::Forearm) => Self::LeftForearm,
            (Side::Left, Limb::Hand) => Self::LeftHand,
            (Side::Left, Limb::UpperLeg) => Self::LeftUpperLeg,
            (Side::Left, Limb::LowerLeg) => Self::LeftLowerLeg,
            (Side::Left, Limb::Foot) => Self::LeftFoot,
            (Side::Right, Limb::Clavicle) => Self::RightClavicle,
            (Side::Right, Limb::UpperArm) => Self::RightUpperArm,
            (Side::Right, Limb::Forearm) => Self::RightForearm,
            (Side::Right, Limb::Hand) => Self::RightHand,
            (Side::Right, Limb::UpperLeg) => Self::RightUpperLeg,
            (Side::Right, Limb::LowerLeg) => Self::RightLowerLeg,
            (Side::Right, Limb::Foot) => Self::RightFoot,
        }
    }
}

/// A sided limb segment, for [`BoneRole::sided`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Limb {
    Clavicle,
    UpperArm,
    Forearm,
    Hand,
    UpperLeg,
    LowerLeg,
    Foot,
}

/// A digit of the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Digit {
    Thumb,
    Index,
    Middle,
    Ring,
    Pinky,
}

impl Digit {
    /// The five digits, thumb first.
    pub const ALL: [Digit; 5] = [
        Self::Thumb,
        Self::Index,
        Self::Middle,
        Self::Ring,
        Self::Pinky,
    ];
}

/// A hand helper's segment: the carrier the four fingers hang from, or one of
/// a digit's three bones (the thumb's proximal bone is its metacarpal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Segment {
    Carrier,
    Proximal,
    Intermediate,
    Distal,
}

/// One value per digit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(missing_docs)]
pub struct PerDigit<T> {
    pub thumb: T,
    pub index: T,
    pub middle: T,
    pub ring: T,
    pub pinky: T,
}

impl<T> PerDigit<T> {
    /// The value for `digit`.
    #[must_use]
    pub const fn get(&self, digit: Digit) -> &T {
        match digit {
            Digit::Thumb => &self.thumb,
            Digit::Index => &self.index,
            Digit::Middle => &self.middle,
            Digit::Ring => &self.ring,
            Digit::Pinky => &self.pinky,
        }
    }
}

/// One joint of the skin, read from the GLB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    /// The glTF node name (the balsam `Joint.objectName`).
    pub name: String,
    /// Parent joint, skin order; `None` for the root.
    pub parent: Option<usize>,
    /// Rest translation in the parent's space, metres.
    pub translation: [f64; 3],
    /// Rest rotation in the parent's space, quaternion `x, y, z, w`.
    pub rotation: [f64; 4],
    /// Inverse bind matrix, column-major as glTF stores it.
    pub inverse_bind: [f64; 16],
}

/// The name of a hand helper's joint: `athleteLeftFingers` for the left
/// finger carrier, `athleteLeftIndexDistal` for a segment.
#[must_use]
pub fn helper_joint_name(hand: Side, digit: Option<Digit>, segment: Segment) -> String {
    match digit {
        None => format!("{JOINT_PREFIX}{hand:?}Fingers"),
        Some(digit) => format!("{JOINT_PREFIX}{hand:?}{digit:?}{segment:?}"),
    }
}

/// Every helper slot in skin order: per hand, the finger carrier, then each
/// digit's three segments.
fn helper_slots() -> impl Iterator<Item = (Side, Option<Digit>, Segment)> {
    Side::BOTH.into_iter().flat_map(|hand| {
        std::iter::once((hand, None, Segment::Carrier)).chain(HELPER_DIGITS.into_iter().flat_map(
            move |digit| {
                [Segment::Proximal, Segment::Intermediate, Segment::Distal]
                    .map(|segment| (hand, Some(digit), segment))
            },
        ))
    })
}

/// A hand helper and its meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Helper {
    /// The helper's joint, skin order.
    pub joint: usize,
    /// Its hand.
    pub hand: Side,
    /// Its digit; `None` for the finger carrier.
    pub digit: Option<Digit>,
    /// Its segment.
    pub segment: Segment,
}

/// A hand's constants, measured on the saved source in the hand bone's own
/// space (Blender's convention: +Y along the bone), and read from the hand
/// joint's glTF `extras`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandConstants {
    /// The palm surface landmark that closes on the held equipment.
    pub palm_contact: [f64; 3],
    /// The palm surface's outward normal, unit.
    pub palm_normal: [f64; 3],
    /// Wrist toward the middle knuckle, unit.
    pub long_axis: [f64; 3],
    /// The axis the fingers curl about, unit and unsigned.
    pub curl_axis: [f64; 3],
    /// How far each fingertip reaches past its last joint, metres.
    pub tip_lengths: PerDigit<f64>,
    /// Each digit's flesh at the stations the grip closure holds it by.
    pub digit_flesh: PerDigit<DigitFlesh>,
}

/// A digit's flesh, measured on the saved source in the rest pose: metres
/// from the bone's axis to the skin on the palm side (the bone's local −Z,
/// toward which the grip closure flexes it), at each station the closure
/// holds off the held surface.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DigitFlesh {
    /// At the joint at the head of the intermediate bone: a finger's middle
    /// joint, the thumb's first knuckle.
    pub intermediate: f64,
    /// At the joint at the head of the distal bone: a finger's end joint,
    /// the thumb's last knuckle.
    pub distal: f64,
    /// Under the pad, at the fullest point of the distal bone's palm side;
    /// the closure holds the fingertip there.
    pub pad: f64,
}

/// A foot's constants, measured on the saved source in the foot bone's space,
/// and read from the foot joint's glTF `extras`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FootConstants {
    /// The sole landmark that rests on the footplate or pedal.
    pub sole_contact: [f64; 3],
}

/// One surface's authored PBR parameters, read from its GLB material.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceMaterial {
    /// The surface role (the material's name).
    pub role: MaterialRole,
    /// Dielectric/metallic blend, 0..1.
    pub metalness: f64,
    /// Microfacet roughness, 0..1.
    pub roughness: f64,
}

/// The loaded and cross-checked athlete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Athlete {
    /// Every skin joint, in the GLB skin's order (the order balsam's `Skin`
    /// lists them in).
    pub joints: Vec<Joint>,
    /// The joint of each semantic role, indexed by [`BoneRole::index`].
    pub bones: [usize; 19],
    /// The 32 hand helpers, skin order.
    pub helpers: Vec<Helper>,
    /// The shoulder half-angle helpers' joints, if the athlete has them.
    pub shoulder_halves: Option<PerSide<usize>>,
    /// How many corrective shapes the mesh carries: none, or every one of
    /// [`frame::CORRECTIVE_NAMES`], in that order.
    pub corrective_shapes: usize,
    /// Each corrective shape's key, in [`frame::CORRECTIVE_NAMES`] order, if
    /// the mesh has the shapes: the rotation, relative to its parent, of
    /// the joint the shape corrects (the forearm for an elbow, the lower
    /// leg for a knee, the hand for a wrist, the upper arm for a shoulder)
    /// at the pose the shape is whole at, quaternion `x, y, z, w`.
    pub corrective_keys: Option<[[f64; 4]; frame::CORRECTIVE_COUNT]>,
    /// Each hand's measured constants.
    pub hands: PerSide<HandConstants>,
    /// Each foot's measured constants.
    pub feet: PerSide<FootConstants>,
    /// The eight surfaces, GLB material order.
    pub materials: Vec<SurfaceMaterial>,
    /// The SkiErg's reference strokes.
    pub skierg_stroke: StrokeClips,
}

impl Athlete {
    /// The joint that plays `role`.
    #[must_use]
    pub const fn joint(&self, role: BoneRole) -> usize {
        self.bones[role.index()]
    }

    /// The joint of a hand helper, if the athlete has it.
    #[must_use]
    pub fn helper(&self, hand: Side, digit: Option<Digit>, segment: Segment) -> Option<usize> {
        self.helpers
            .iter()
            .find(|h| h.hand == hand && h.digit == digit && h.segment == segment)
            .map(|h| h.joint)
    }

    /// A joint by its GLB name.
    #[must_use]
    pub fn joint_index(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|joint| joint.name == name)
    }

    /// The material parameters of `role`.
    #[must_use]
    pub fn material(&self, role: MaterialRole) -> Option<&SurfaceMaterial> {
        self.materials.iter().find(|m| m.role == role)
    }
}

/// Read the athlete from its GLB: the skeleton, the materials, the joints
/// that play each role and the measured constants, each checked against the
/// others.
///
/// # Errors
/// Any decode failure or disagreement, naming the bone, helper, constant or
/// GLB part involved.
pub fn read_athlete(glb: &[u8]) -> Result<Athlete, AthleteError> {
    let glb = read(glb)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    check_mesh_node(&nodes)?;
    let joints = read_skin(&glb, &nodes)?;
    let (materials, corrective_shapes, corrective_keys) = read_surfaces(&glb, joints.len())?;
    let bones = read_bones(&joints)?;
    let helpers = read_helpers(&joints, &bones)?;
    let shoulder_halves = read_shoulder_halves(&joints, &bones)?;
    let skierg_stroke = StrokeClips::read(&glb).map_err(AthleteError::Stroke)?;
    let halves = if shoulder_halves.is_some() { 2 } else { 0 };
    if bones.len() + helpers.len() + halves != joints.len() {
        return Err(AthleteError::Skin(format!(
            "has {} joints, but {} bones, {} hand helpers and {halves} shoulder helpers play roles",
            joints.len(),
            bones.len(),
            helpers.len()
        )));
    }
    let hands = PerSide {
        left: measured(&nodes, BoneRole::LeftHand, Side::Left, "hand constants")?,
        right: measured(&nodes, BoneRole::RightHand, Side::Right, "hand constants")?,
    };
    let feet: PerSide<FootConstants> = PerSide {
        left: measured(&nodes, BoneRole::LeftFoot, Side::Left, "foot constants")?,
        right: measured(&nodes, BoneRole::RightFoot, Side::Right, "foot constants")?,
    };
    for side in Side::BOTH {
        check_hand(side, hands.get(side))?;
        check_finite(side, "sole contact", feet.get(side).sole_contact)?;
    }
    Ok(Athlete {
        joints,
        bones,
        helpers,
        shoulder_halves,
        corrective_shapes,
        corrective_keys,
        hands,
        feet,
        materials,
        skierg_stroke,
    })
}

/// The constants measured on the joint that plays `role`, read from its
/// glTF `extras`.
fn measured<T: serde::de::DeserializeOwned>(
    nodes: &[Node],
    role: BoneRole,
    side: Side,
    what: &'static str,
) -> Result<T, AthleteError> {
    let name = role.joint_name();
    let extras = nodes
        .iter()
        .find(|node| node.name == name)
        .map_or_default(|node| node.extras.clone());
    serde_json::from_value(Value::Object(extras)).map_err(|error| AthleteError::Measurement {
        side,
        what,
        reason: format!("{name}'s extras: {error}"),
    })
}

/// The bone roles: each joint exists/// The bone roles: each role's joint exists and has the parent its role's
/// parent plays.
fn read_bones(joints: &[Joint]) -> Result<[usize; 19], AthleteError> {
    let mut bones = [0; 19];
    for role in BoneRole::ALL {
        let name = role.joint_name();
        bones[role.index()] = joint_named(joints, &name).ok_or_else(|| AthleteError::Bone {
            role,
            reason: format!("joint {name} is not in the skin"),
        })?;
    }
    for role in BoneRole::ALL {
        let parent = joints[bones[role.index()]].parent;
        let expected = role.parent().map(|p| bones[p.index()]);
        if parent != expected {
            return Err(AthleteError::Bone {
                role,
                reason: format!(
                    "parent is {}, expected {}",
                    joint_label(joints, parent),
                    joint_label(joints, expected)
                ),
            });
        }
    }
    Ok(bones)
}

/// The helpers: one carrier and five three-segment digits per hand, each
/// under the joint its segment hangs from.
fn read_helpers(joints: &[Joint], bones: &[usize; 19]) -> Result<Vec<Helper>, AthleteError> {
    let mut helpers = Vec::with_capacity(HELPER_COUNT);
    for (hand, digit, segment) in helper_slots() {
        let name = helper_joint_name(hand, digit, segment);
        let joint = joint_named(joints, &name).ok_or_else(|| AthleteError::Helper {
            joint: name.clone(),
            reason: "not in the skin".to_owned(),
        })?;
        helpers.push(Helper {
            joint,
            hand,
            digit,
            segment,
        });
    }
    let find = |hand: Side, digit: Option<Digit>, segment: Segment| {
        helpers
            .iter()
            .find(|h| h.hand == hand && h.digit == digit && h.segment == segment)
            .map(|h| h.joint)
    };
    for helper in &helpers {
        let hand = bones[BoneRole::sided(helper.hand, Limb::Hand).index()];
        let expected = match (helper.digit, helper.segment) {
            (None, _) | (Some(Digit::Thumb), Segment::Proximal) => Some(hand),
            (Some(_), Segment::Proximal) => find(helper.hand, None, Segment::Carrier),
            (digit, Segment::Intermediate) => find(helper.hand, digit, Segment::Proximal),
            (digit, Segment::Distal) => find(helper.hand, digit, Segment::Intermediate),
            (Some(_), Segment::Carrier) => None,
        };
        let parent = joints[helper.joint].parent;
        if expected.is_none() || parent != expected {
            return Err(AthleteError::Helper {
                joint: joints[helper.joint].name.clone(),
                reason: format!(
                    "parent is {}, expected {}",
                    joint_label(joints, parent),
                    joint_label(joints, expected)
                ),
            });
        }
    }
    Ok(helpers)
}

/// The name of a shoulder half-angle helper's joint,
/// `athleteLeftShoulderHalf`.
#[must_use]
pub fn shoulder_half_joint_name(side: Side) -> String {
    format!("{JOINT_PREFIX}{side:?}ShoulderHalf")
}

/// How far a shoulder helper's rest transform may differ from its upper
/// arm's, per component: metres of translation and quaternion components.
const SHOULDER_HALF_REST_TOLERANCE: f64 = 1e-5;

/// The shoulder half-angle helpers: both or neither. Each hangs from its
/// side's clavicle and rests where its upper arm does, turned as it is, so
/// that half the upper arm's rotation from rest is a rotation from the
/// helper's own rest.
fn read_shoulder_halves(
    joints: &[Joint],
    bones: &[usize; 19],
) -> Result<Option<PerSide<usize>>, AthleteError> {
    let found = Side::BOTH.map(|side| joint_named(joints, &shoulder_half_joint_name(side)));
    let [Some(left), Some(right)] = found else {
        return if found.iter().all(Option::is_none) {
            Ok(None)
        } else {
            Err(skin_error("has one shoulder helper without the other"))
        };
    };
    for (side, joint) in Side::BOTH.into_iter().zip([left, right]) {
        let fail = |reason: String| AthleteError::Helper {
            joint: joints[joint].name.clone(),
            reason,
        };
        let clavicle = bones[BoneRole::sided(side, Limb::Clavicle).index()];
        if joints[joint].parent != Some(clavicle) {
            return Err(fail(format!(
                "parent is {}, expected {}",
                joint_label(joints, joints[joint].parent),
                joint_label(joints, Some(clavicle))
            )));
        }
        let arm = &joints[bones[BoneRole::sided(side, Limb::UpperArm).index()]];
        let rest = joints[joint]
            .translation
            .iter()
            .chain(&joints[joint].rotation);
        if rest
            .zip(arm.translation.iter().chain(&arm.rotation))
            .any(|(a, b)| (a - b).abs() > SHOULDER_HALF_REST_TOLERANCE)
        {
            return Err(fail("does not rest on its upper arm".to_owned()));
        }
    }
    Ok(Some(PerSide { left, right }))
}

fn joint_named(joints: &[Joint], name: &str) -> Option<usize> {
    joints.iter().position(|joint| joint.name == name)
}

fn joint_label(joints: &[Joint], joint: Option<usize>) -> String {
    joint.map_or_else(|| "none".to_owned(), |j| joints[j].name.clone())
}

fn check_hand(side: Side, hand: &HandConstants) -> Result<(), AthleteError> {
    check_finite(side, "palm contact", hand.palm_contact)?;
    for (what, axis) in [
        ("palm normal", hand.palm_normal),
        ("long axis", hand.long_axis),
        ("curl axis", hand.curl_axis),
    ] {
        check_finite(side, what, axis)?;
        let length = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
        if (length - 1.0).abs() > UNIT_TOLERANCE {
            return Err(AthleteError::Measurement {
                side,
                what,
                reason: format!("length {length}, expected 1"),
            });
        }
    }
    for digit in Digit::ALL {
        let tip = *hand.tip_lengths.get(digit);
        if !tip.is_finite() || tip <= 0.0 || tip > MAX_TIP_LENGTH {
            return Err(AthleteError::Measurement {
                side,
                what: "tip length",
                reason: format!("{digit:?} tip is {tip} m, outside (0, {MAX_TIP_LENGTH}]"),
            });
        }
        let flesh = hand.digit_flesh.get(digit);
        let (low, high) = DIGIT_FLESH_RANGE;
        for (station, value) in [
            ("intermediate", flesh.intermediate),
            ("distal", flesh.distal),
            ("pad", flesh.pad),
        ] {
            if !(low..=high).contains(&value) {
                return Err(AthleteError::Measurement {
                    side,
                    what: "digit flesh",
                    reason: format!(
                        "{digit:?} {station} flesh is {value} m, outside [{low}, {high}]"
                    ),
                });
            }
        }
    }
    Ok(())
}

fn check_finite(side: Side, what: &'static str, v: [f64; 3]) -> Result<(), AthleteError> {
    if v.iter().all(|c| c.is_finite()) {
        return Ok(());
    }
    Err(AthleteError::Measurement {
        side,
        what,
        reason: format!("{v:?} is not finite"),
    })
}

fn skin_error(message: impl Into<String>) -> AthleteError {
    AthleteError::Skin(message.into())
}

/// The one mesh sits on one node, which skin 0 deforms: the skin and
/// surfaces read below are those of a skinned mesh, never an unskinned one.
fn check_mesh_node(nodes: &[Node]) -> Result<(), AthleteError> {
    let mut meshed = nodes.iter().filter(|node| node.mesh.is_some());
    match (meshed.next(), meshed.next()) {
        (Some(node), None) if node.mesh == Some(0) && node.skin == Some(0) => Ok(()),
        (Some(node), None) => Err(skin_error(format!(
            "mesh node {} is not mesh 0 skinned by skin 0",
            node.description()
        ))),
        _ => Err(skin_error("must place its mesh on exactly one node")),
    }
}

/// Skin 0's joints in order, with parents remapped into joint indices, rigid
/// rest transforms, and inverse binds that invert the rest world transforms.
fn read_skin(glb: &Glb, nodes: &[Node]) -> Result<Vec<Joint>, AthleteError> {
    let skins: Vec<gltf::Skin<'_>> = glb.document.skins().collect();
    let [skin] = skins.as_slice() else {
        return Err(skin_error("must hold exactly one skin"));
    };
    let joint_nodes: Vec<usize> = skin.joints().map(|node| node.index()).collect();
    if joint_nodes.is_empty() {
        return Err(skin_error("skin has no joints"));
    }
    let mut node_to_joint = vec![None; nodes.len()];
    for (joint, &node) in joint_nodes.iter().enumerate() {
        let slot = node_to_joint
            .get_mut(node)
            .ok_or_else(|| skin_error(format!("skin joint {node} out of range")))?;
        if slot.replace(joint).is_some() {
            return Err(skin_error(format!(
                "skin lists {} twice",
                nodes[node].description()
            )));
        }
    }
    let inverse_binds = skin
        .inverse_bind_matrices()
        .ok_or_else(|| skin_error("skin has no inverse bind matrices"))?;
    let (inverse, width) = read_floats(glb, &inverse_binds, "inverse binds")?;
    if width != 16 || inverse.len() != joint_nodes.len() * 16 {
        return Err(skin_error("needs one MAT4 inverse bind per joint"));
    }
    let mut joints: Vec<Joint> = Vec::with_capacity(joint_nodes.len());
    for (joint, &node_index) in joint_nodes.iter().enumerate() {
        let node = &nodes[node_index];
        let rotation = node.rotation.unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let scale = node.scale.unwrap_or([1.0; 3]);
        let norm = rotation.iter().map(|v| v * v).sum::<f64>().sqrt();
        if (norm - 1.0).abs() > UNIT_TOLERANCE
            || scale.iter().any(|s| (s - 1.0).abs() > UNIT_TOLERANCE)
        {
            return Err(skin_error(format!(
                "joint {} has a non-rigid rest transform",
                node.description()
            )));
        }
        let mut inverse_bind = [0.0; 16];
        for (slot, value) in inverse_bind
            .iter_mut()
            .zip(&inverse[joint * 16..joint * 16 + 16])
        {
            *slot = f64::from(*value);
        }
        if inverse_bind.iter().any(|value| !value.is_finite()) {
            return Err(skin_error(format!(
                "inverse bind of {} is not finite",
                node.description()
            )));
        }
        joints.push(Joint {
            name: node.name.clone(),
            // A parent outside the skin (the armature root) makes a root joint.
            parent: node.parent.and_then(|parent| node_to_joint[parent]),
            translation: node.translation.unwrap_or([0.0; 3]),
            rotation,
            inverse_bind,
        });
    }
    let roots = joints.iter().filter(|joint| joint.parent.is_none()).count();
    if roots != 1 {
        return Err(skin_error(format!(
            "skin has {roots} root joints, expected 1"
        )));
    }
    // The nodes above the root joint (the armature root) are dropped from
    // the hierarchy, so they must move nothing: an offset there would move
    // every rest transform the inverse binds are checked against.
    for (joint, &node) in joint_nodes.iter().enumerate() {
        if joints[joint].parent.is_some() {
            continue;
        }
        let mut above = nodes[node].parent;
        while let Some(parent) = above {
            if !is_identity(&nodes[parent]) {
                return Err(skin_error(format!(
                    "{} above the root joint is not an identity transform",
                    nodes[parent].description()
                )));
            }
            above = nodes[parent].parent;
        }
    }
    let mut names: Vec<&str> = joints.iter().map(|joint| joint.name.as_str()).collect();
    names.sort_unstable();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(skin_error("has duplicate joint names"));
    }
    check_inverse_binds(&joints)?;
    Ok(joints)
}

/// Each inverse bind times its joint's rest world matrix must be the identity:
/// the skin was bound in the rest pose the GLB stores.
fn check_inverse_binds(joints: &[Joint]) -> Result<(), AthleteError> {
    // Compose parent before child: each pass settles every joint whose
    // parent is settled, so a tree takes at most its depth in passes.
    let mut world: Vec<Option<[f64; 16]>> = vec![None; joints.len()];
    loop {
        let mut progressed = false;
        for (joint, rest) in joints.iter().enumerate() {
            if world[joint].is_some() {
                continue;
            }
            let local = trs(rest.translation, rest.rotation);
            let composed = match rest.parent {
                Some(parent) => world[parent].map(|p| mat4_mul(&p, &local)),
                None => Some(local),
            };
            if composed.is_some() {
                world[joint] = composed;
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    for (joint, matrix) in joints.iter().zip(&world) {
        let matrix = matrix.ok_or_else(|| skin_error("skin hierarchy has a cycle"))?;
        let product = mat4_mul(&matrix, &joint.inverse_bind);
        // A NaN entry must fail, so the worst entry is found without
        // `f64::max`, which drops NaN.
        let error = (0..16)
            .map(|i| (product[i] - if i % 5 == 0 { 1.0 } else { 0.0 }).abs())
            .fold(
                0.0,
                |worst: f64, e| if e > worst || e.is_nan() { e } else { worst },
            );
        if error.is_nan() || error > INVERSE_BIND_TOLERANCE {
            return Err(skin_error(format!(
                "inverse bind of {} differs from its rest transform by {error:.2e}",
                joint.name
            )));
        }
    }
    Ok(())
}

/// A column-major 4×4 matrix from a translation and a unit quaternion.
fn trs(translation: [f64; 3], rotation: [f64; 4]) -> [f64; 16] {
    let [qx, qy, qz, qw] = rotation;
    [
        1.0 - 2.0 * (qy * qy + qz * qz),
        2.0 * (qx * qy + qz * qw),
        2.0 * (qx * qz - qy * qw),
        0.0,
        2.0 * (qx * qy - qz * qw),
        1.0 - 2.0 * (qx * qx + qz * qz),
        2.0 * (qy * qz + qx * qw),
        0.0,
        2.0 * (qx * qz + qy * qw),
        2.0 * (qy * qz - qx * qw),
        1.0 - 2.0 * (qx * qx + qy * qy),
        0.0,
        translation[0],
        translation[1],
        translation[2],
        1.0,
    ]
}

/// The surfaces: one mesh of one primitive per athlete material role and
/// one per outfit region ([`OUTFIT_REGIONS`], ADR 0026), which has no PBR
/// values of its own to return: ordinary skinned triangles under the ceiling whose indices name its
/// vertices, and per vertex four normalised weights on joints of the skin's
/// `joint_count`. Its animations are the strokes' ([`StrokeClips`]).
///
/// Also returned: how many corrective shapes the mesh carries. The mesh
/// names its morph targets (`extras.targetNames`, which Blender writes):
/// none, or [`frame::CORRECTIVE_NAMES`] in order. Every primitive then
/// carries every shape, each a `float32` position delta per vertex and
/// nothing else, dense or sparse, inside its data, finite and at most
/// [`CORRECTIVE_LIMIT`] long, and the shapes rest at weight 0.
fn read_surfaces(
    glb: &Glb,
    joint_count: usize,
) -> Result<(Vec<SurfaceMaterial>, usize, Option<CorrectiveKeys>), AthleteError> {
    let document = &glb.document;
    for (key, used) in [
        (
            "extensionsUsed",
            document.extensions_used().next().is_some(),
        ),
        (
            "extensionsRequired",
            document.extensions_required().next().is_some(),
        ),
        ("images", document.images().next().is_some()),
        ("textures", document.textures().next().is_some()),
    ] {
        if used {
            return Err(skin_error(format!("may not use {key}")));
        }
    }
    let meshes: Vec<gltf::Mesh<'_>> = document.meshes().collect();
    let [mesh] = meshes.as_slice() else {
        return Err(skin_error("must hold exactly one mesh"));
    };
    let mut surfaces = Vec::with_capacity(document.materials().len());
    let mut regions: Vec<OutfitRegion> = Vec::with_capacity(OUTFIT_REGIONS.len());
    for material in document.materials() {
        let name = material.name().unwrap_or("");
        if let Some(region) = OutfitRegion::from_id(name) {
            if regions.contains(&region) {
                return Err(skin_error(format!("material {name} appears twice")));
            }
            regions.push(region);
            continue;
        }
        let role = MaterialRole::from_id(name)
            .filter(|role| MATERIAL_ROLES.contains(role))
            .ok_or_else(|| {
                skin_error(format!(
                    "material {name:?} is not an athlete role or outfit region"
                ))
            })?;
        if surfaces.iter().any(|s: &SurfaceMaterial| s.role == role) {
            return Err(skin_error(format!("material {name} appears twice")));
        }
        let pbr = material.pbr_metallic_roughness();
        // glTF's default for an absent factor, 1.0, is the crate's.
        let factor = |key: &str, value: f32| {
            Some(f64::from(value))
                .filter(|v| (0.0..=1.0).contains(v))
                .ok_or_else(|| skin_error(format!("material {name} has an invalid {key}")))
        };
        surfaces.push(SurfaceMaterial {
            role,
            metalness: factor("metallicFactor", pbr.metallic_factor())?,
            roughness: factor("roughnessFactor", pbr.roughness_factor())?,
        });
    }
    if surfaces.len() != MATERIAL_ROLES.len() || regions.len() != OUTFIT_REGIONS.len() {
        return Err(skin_error(format!(
            "has {} role and {} region materials, expected the {} athlete roles and the {} outfit regions",
            surfaces.len(),
            regions.len(),
            MATERIAL_ROLES.len(),
            OUTFIT_REGIONS.len()
        )));
    }
    let materials = surfaces.len() + regions.len();
    let primitives: Vec<gltf::Primitive<'_>> = mesh.primitives().collect();
    let mut used: Vec<usize> = primitives
        .iter()
        .filter_map(|p| p.material().index())
        .collect();
    used.sort_unstable();
    if primitives.len() != materials || used != (0..materials).collect::<Vec<_>>() {
        return Err(skin_error(
            "needs one primitive per material role and outfit region",
        ));
    }
    let (shapes, keys) = corrective_shapes(mesh)?;
    let mut triangles: u64 = 0;
    for primitive in &primitives {
        if primitive.mode() != Mode::Triangles || primitive.morph_targets().len() != shapes {
            return Err(skin_error(
                "may hold only ordinary skinned triangles, each primitive with every corrective shape",
            ));
        }
        let attribute = |semantic: Semantic, name: &str| {
            primitive
                .get(&semantic)
                .ok_or_else(|| skin_error(format!("primitive has no {name}")))
        };
        let positions = accessor(
            glb,
            &attribute(Semantic::Positions, "POSITION")?,
            "positions",
        )?;
        if positions.data_type != DataType::F32 || positions.width() != 3 {
            return Err(skin_error("positions are not float32 VEC3"));
        }
        let vertices = positions.count;
        for target in primitive.morph_targets() {
            let moved = target.positions().filter(|moved| {
                target.normals().is_none()
                    && target.tangents().is_none()
                    && moved.data_type() == DataType::F32
                    && moved.dimensions() == Dimensions::Vec3
                    && moved.count() == vertices
            });
            let Some(moved) = moved else {
                return Err(skin_error(
                    "a corrective shape is not one float32 position delta per vertex",
                ));
            };
            check_deltas(glb, &moved)?;
        }
        let indices = primitive
            .indices()
            .ok_or_else(|| skin_error("primitive has no indices"))?;
        let (indices, width) = read_uints(glb, &indices, "indices")?;
        if width != 1 || indices.is_empty() || !indices.len().is_multiple_of(3) {
            return Err(skin_error("primitive's indices are not whole triangles"));
        }
        if let Some(past) = indices.iter().find(|&&i| i as usize >= vertices) {
            return Err(skin_error(format!(
                "primitive's index {past} is past its {vertices} vertices"
            )));
        }
        // Counted as each primitive is read, so the sum stays bounded.
        triangles += indices.len() as u64 / 3;
        if triangles > TRIANGLE_CEILING {
            return Err(skin_error(format!(
                "has over {TRIANGLE_CEILING} triangles, the ceiling"
            )));
        }
        let (weights, weight_width) = read_floats(
            glb,
            &attribute(Semantic::Weights(0), "WEIGHTS_0")?,
            "weights",
        )?;
        if weight_width != 4
            || weights.len() != vertices * 4
            || weights.as_chunks::<4>().0.iter().any(|w| {
                w.iter().any(|v| !v.is_finite() || *v < 0.0)
                    || (w.iter().sum::<f32>() - 1.0).abs() > 1e-5
            })
        {
            return Err(skin_error(
                "weights are not four normalised non-negative influences per vertex",
            ));
        }
        let joints = attribute(Semantic::Joints(0), "JOINTS_0")?;
        if !matches!(
            accessor(glb, &joints, "joints")?.data_type,
            DataType::U8 | DataType::U16
        ) {
            return Err(skin_error("joints are not unsigned bytes or shorts"));
        }
        let (joints, joint_width) = read_uints(glb, &joints, "joints")?;
        if joint_width != 4 || joints.len() != weights.len() {
            return Err(skin_error("joints are not four indices per weight vector"));
        }
        if let Some(past) = joints.iter().find(|&&j| j as usize >= joint_count) {
            return Err(skin_error(format!(
                "joint index {past} is past the skin's {joint_count} joints"
            )));
        }
    }
    Ok((surfaces, shapes, keys))
}

/// Read one corrective shape's position deltas, whose count the caller has
/// matched to the primitive's vertices: every one inside the shape's data,
/// finite and within [`CORRECTIVE_LIMIT`].
fn check_deltas(glb: &Glb, moved: &gltf::Accessor<'_>) -> Result<(), AthleteError> {
    let fail = |reason: String| {
        skin_error(format!(
            "a corrective shape (accessor {}) {reason}",
            moved.index()
        ))
    };
    let deltas = vec3s(glb, moved)
        .ok_or_else(|| fail("reaches past its data or has sparse indices out of order".into()))?;
    for [x, y, z] in deltas {
        let length = (x * x + y * y + z * z).sqrt();
        if ![x, y, z].iter().all(|v| v.is_finite()) {
            return Err(fail("has a delta that is not finite".into()));
        }
        if length > CORRECTIVE_LIMIT {
            return Err(fail(format!(
                "moves a vertex {:.1} mm, over 30 mm",
                length * 1000.0
            )));
        }
    }
    Ok(())
}

type CorrectiveKeys = [[f64; 4]; frame::CORRECTIVE_COUNT];

/// One vertex that some corrective shapes move: where it rests, how far they
/// move it together at weight 1, and the skin's joints that carry it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeVertex {
    /// Its rest position in the mesh.
    pub position: [f64; 3],
    /// The shapes' summed move at weight 1.
    pub delta: [f64; 3],
    /// The skin's joints that carry it.
    pub joints: [u32; 4],
    /// Their weights, which sum to 1.
    pub weights: [f64; 4],
}

/// The vertices that the corrective shapes `shapes` move, in an athlete GLB.
/// The capture gate projects them to say where forcing those shapes may
/// change the picture.
///
/// # Errors
/// As [`read_athlete`] refuses the GLB, or if `shapes` reaches past the
/// athlete's corrective shapes.
pub fn shape_vertices(
    glb: &[u8],
    shapes: std::ops::Range<usize>,
) -> Result<Vec<ShapeVertex>, AthleteError> {
    let count = read_athlete(glb)?.corrective_shapes;
    if shapes.end > count {
        return Err(skin_error(format!(
            "has {count} corrective shapes, not shapes {shapes:?}"
        )));
    }
    let glb = read(glb)?;
    let mesh = glb.mesh(0).ok_or_else(|| skin_error("has no mesh"))?;
    let mut vertices = Vec::new();
    // `read_athlete` has checked every accessor read here.
    for primitive in mesh.primitives() {
        let floats = |semantic: Semantic| {
            let at = primitive
                .get(&semantic)
                .ok_or_else(|| skin_error("primitive lacks an attribute"))?;
            read_floats(&glb, &at, "vertices").map(|(values, _)| values)
        };
        let positions = floats(Semantic::Positions)?;
        let weights = floats(Semantic::Weights(0))?;
        let joints = primitive
            .get(&Semantic::Joints(0))
            .ok_or_else(|| skin_error("primitive lacks an attribute"))?;
        let (joints, _) = read_uints(&glb, &joints, "joints")?;
        let mut deltas = vec![0.0; positions.len()];
        for target in primitive
            .morph_targets()
            .skip(shapes.start)
            .take(shapes.len())
        {
            let moved = target
                .positions()
                .ok_or_else(|| skin_error("a corrective shape has no position delta"))?;
            let moved = vec3s(&glb, &moved).ok_or_else(|| {
                skin_error(format!(
                    "a corrective shape (accessor {}) reaches past its data",
                    moved.index()
                ))
            })?;
            for (sum, value) in deltas.iter_mut().zip(moved.iter().flatten()) {
                *sum += f64::from(*value);
            }
        }
        for (i, delta) in deltas.as_chunks::<3>().0.iter().enumerate() {
            if delta.iter().all(|v| *v == 0.0) {
                continue;
            }
            vertices.push(ShapeVertex {
                position: std::array::from_fn(|k| f64::from(positions[3 * i + k])),
                delta: *delta,
                joints: std::array::from_fn(|k| joints[4 * i + k]),
                weights: std::array::from_fn(|k| f64::from(weights[4 * i + k])),
            });
        }
    }
    Ok(vertices)
}

/// How far a key's quaternion may be from unit length: it is written as
/// decimal text from `float64`.
const KEY_UNIT_TOLERANCE: f64 = 1e-9;

/// The number of corrective shapes `mesh` names: none, or all of
/// [`frame::CORRECTIVE_NAMES`] in order, resting at weight 0. With the
/// shapes come their keys (`extras.correctiveKeys`), one unit quaternion a
/// shape; without them there are none.
fn corrective_shapes(
    mesh: &gltf::Mesh<'_>,
) -> Result<(usize, Option<CorrectiveKeys>), AthleteError> {
    let extras: Value = match mesh.extras() {
        Some(raw) => serde_json::from_str(raw.get())
            .map_err(|error| skin_error(format!("mesh extras: {error}")))?,
        None => Value::Null,
    };
    let names = serde_json::from_value::<Option<Vec<String>>>(extras["targetNames"].clone())
        .map_err(|_| skin_error("morph target names are not a list of strings"))?
        .unwrap_or_default();
    if !names.is_empty() && names != frame::CORRECTIVE_NAMES {
        return Err(skin_error(format!(
            "names morph targets {names:?}, expected the corrective shapes {:?}",
            frame::CORRECTIVE_NAMES
        )));
    }
    if mesh.weights().is_some_and(|weights| {
        weights.len() != names.len() || weights.iter().any(|weight| *weight != 0.0)
    }) {
        return Err(skin_error("corrective shapes do not rest at weight 0"));
    }
    let keys = match &extras["correctiveKeys"] {
        Value::Null => None,
        raw => Some(
            serde_json::from_value::<CorrectiveKeys>(raw.clone())
                .ok()
                .filter(|keys| {
                    keys.iter().all(|key| {
                        let norm = key.iter().map(|v| v * v).sum::<f64>().sqrt();
                        (norm - 1.0).abs() <= KEY_UNIT_TOLERANCE
                    })
                })
                .ok_or_else(|| skin_error("corrective keys are not one unit quaternion a shape"))?,
        ),
    };
    if keys.is_some() == names.is_empty() {
        return Err(skin_error(
            "corrective shapes and their keys come together or not at all",
        ));
    }
    Ok((names.len(), keys))
}

/// Read accessor `accessor`: dense, tightly packed, inside its buffer view,
/// the view inside the binary chunk, of a type the athlete uses.
fn accessor<'a>(
    glb: &'a Glb,
    accessor: &gltf::Accessor<'_>,
    what: &str,
) -> Result<super::glb::Dense<'a>, AthleteError> {
    let at = accessor.index();
    let fail = |reason: &str| skin_error(format!("{what} (accessor {at}): {reason}"));
    if matches!(accessor.data_type(), DataType::I8 | DataType::I16) {
        return Err(fail("unsupported component type"));
    }
    if !matches!(
        accessor.dimensions(),
        Dimensions::Scalar | Dimensions::Vec3 | Dimensions::Vec4 | Dimensions::Mat4
    ) {
        return Err(fail("unsupported type"));
    }
    dense(glb, accessor).map_err(|error| {
        fail(match error {
            DenseError::Sparse(_) => "only dense accessors are read",
            DenseError::NoView(_) => "no buffer view",
            DenseError::External(_) => "reads a buffer other than the embedded binary chunk",
            DenseError::Strided(_) => "only tightly packed views are read",
            DenseError::ViewOverrun(_) => "its buffer view overruns the binary chunk",
            DenseError::Overrun(_) => "overruns its buffer view",
        })
    })
}

/// A dense `float32` accessor: its values and components per element.
fn read_floats(
    glb: &Glb,
    at: &gltf::Accessor<'_>,
    what: &str,
) -> Result<(Vec<f32>, usize), AthleteError> {
    let read = accessor(glb, at, what)?;
    let values = read.floats().ok_or_else(|| {
        skin_error(format!(
            "{what} (accessor {}): only float32 is read",
            at.index()
        ))
    })?;
    Ok((values, read.width()))
}

/// A dense unsigned integer accessor (indices, joints): its values and
/// components per element.
fn read_uints(
    glb: &Glb,
    at: &gltf::Accessor<'_>,
    what: &str,
) -> Result<(Vec<u32>, usize), AthleteError> {
    let read = accessor(glb, at, what)?;
    let values = read.unsigned().ok_or_else(|| {
        skin_error(format!(
            "{what} (accessor {}): only unsigned integers are read",
            at.index()
        ))
    })?;
    Ok((values, read.width()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn committed() -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/replay/authored/rowplay-athlete.glb"),
        )
        .expect("the athlete GLB")
    }

    /// The vertices the gate's probe projects: the shoulder shapes (the
    /// seventh and eighth) move the upper sleeves beside both shoulders, above the
    /// chest's height on an athlete standing over 1.8 m at rest.
    #[test]
    fn the_shoulder_shapes_move_vertices_beside_both_shoulders() {
        let glb = committed();
        let vertices = shape_vertices(&glb, 6..8).expect("the shoulder shapes");
        assert!(vertices.iter().any(|v| v.position[0] > 0.1));
        assert!(vertices.iter().any(|v| v.position[0] < -0.1));
        for vertex in &vertices {
            assert!(vertex.delta.iter().any(|d| *d != 0.0));
            assert!(vertex.position[1] > 1.2, "{:?}", vertex.position);
            assert!((vertex.weights.iter().sum::<f64>() - 1.0).abs() < 1e-5);
        }
        assert!(shape_vertices(&glb, 7..9).is_err(), "a ninth shape");
    }

    /// The shapes are sparse accessors. One that claims more substitutions
    /// than its views hold, or an index past the mesh, is an error: the
    /// reader checks both before it reads.
    #[test]
    fn a_shape_that_reaches_past_its_data_is_refused() {
        let refused = |glb: Vec<u8>| {
            let error = shape_vertices(&glb, 6..8).expect_err("refused");
            assert!(
                error.to_string().contains("reaches past its data"),
                "{error}"
            );
        };
        // The upper sleeves' primitive: the shoulder shapes move no other.
        let shoulder = |json: &Value| {
            let at = &json["meshes"][0]["primitives"][8]["targets"][6]["POSITION"];
            usize::try_from(at.as_u64().expect("an accessor")).expect("small")
        };
        refused(with_json(|json| {
            let at = shoulder(json);
            json["accessors"][at]["sparse"]["count"] = serde_json::json!(1_000_000_000);
        }));
        // The first index's bytes, taken from the positions: far past the
        // mesh.
        refused(with_json(|json| {
            let at = shoulder(json);
            let positions = &json["meshes"][0]["primitives"][0]["attributes"]["POSITION"];
            let positions =
                usize::try_from(positions.as_u64().expect("an accessor")).expect("small");
            let view = json["accessors"][positions]["bufferView"].clone();
            json["accessors"][at]["sparse"]["indices"]["bufferView"] = view;
        }));
    }

    #[test]
    fn the_committed_athlete_reads() {
        let athlete = read_athlete(&committed()).expect("the committed athlete");
        assert_eq!(athlete.joints.len(), 53);
        assert_eq!(athlete.helpers.len(), HELPER_COUNT);
        assert_eq!(
            athlete.joints[athlete.joint(BoneRole::Hips)].name,
            "athleteHips"
        );
        assert_eq!(
            athlete.joints[athlete.joint(BoneRole::RightForearm)].name,
            "athleteRightForearm"
        );
        for (segment, name) in [
            (Segment::Proximal, "athleteLeftThumbProximal"),
            (Segment::Distal, "athleteLeftThumbDistal"),
        ] {
            let helper = athlete
                .helper(Side::Left, Some(Digit::Thumb), segment)
                .expect("left thumb segment");
            assert_eq!(athlete.joints[helper].name, name);
        }
        assert_eq!(athlete.materials.len(), 8);
        for role in MATERIAL_ROLES {
            assert!(athlete.material(role).is_some(), "{role:?}");
        }
        // The measured right hand: +Y along the bone, palm facing -Z.
        let hand = athlete.hands.get(Side::Right);
        assert_eq!(hand.long_axis, [0.0, 1.0, 0.0]);
        assert_eq!(hand.palm_normal, [0.0, 0.0, -1.0]);
        assert!(hand.palm_contact[1] > 0.05 && hand.palm_contact[1] < 0.1);
    }

    /// The committed GLB with its JSON chunk edited.
    fn with_json(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
        with_chunks(|json, _| edit(json))
    }

    /// The committed GLB with its JSON and binary chunks edited. The one
    /// buffer's length follows the binary chunk's.
    fn with_chunks(edit: impl FnOnce(&mut Value, &mut Vec<u8>)) -> Vec<u8> {
        let glb = committed();
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("chunk length")) as usize;
        let mut json: Value = serde_json::from_slice(&glb[20..20 + length]).expect("JSON chunk");
        // After the JSON chunk: the binary chunk's length, type and bytes.
        let mut bin = glb[28 + length..].to_vec();
        edit(&mut json, &mut bin);
        bin.resize(bin.len().next_multiple_of(4), 0);
        json["buffers"][0]["byteLength"] = bin.len().into();
        let mut text = serde_json::to_vec(&json).expect("JSON");
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 28 + text.len() + bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&glb[..8]);
        out.extend_from_slice(&u32::try_from(total).expect("size").to_le_bytes());
        out.extend_from_slice(&u32::try_from(text.len()).expect("size").to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&u32::try_from(bin.len()).expect("size").to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }

    /// The committed GLB with the node called `name` edited.
    fn with_node(name: &str, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
        with_json(|json| {
            let node = json["nodes"]
                .as_array_mut()
                .expect("nodes")
                .iter_mut()
                .find(|n| n["name"] == name)
                .unwrap_or_else(|| panic!("node {name}"));
            edit(node);
        })
    }

    /// The committed GLB with the nodes called `a` and `b` swapping names.
    fn swapped(a: &str, b: &str) -> Vec<u8> {
        with_json(|json| {
            for node in json["nodes"].as_array_mut().expect("nodes") {
                if node["name"] == a {
                    node["name"] = b.into();
                } else if node["name"] == b {
                    node["name"] = a.into();
                }
            }
        })
    }

    /// The committed GLB with element `element` of accessor `at` overwritten.
    fn with_element(at: usize, element: usize, bytes: &[u8]) -> Vec<u8> {
        let mut glb = committed();
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("chunk length")) as usize;
        let json: Value = serde_json::from_slice(&glb[20..20 + length]).expect("JSON chunk");
        let a = &json["accessors"][at];
        let view = &json["bufferViews"][a["bufferView"].as_u64().expect("view") as usize];
        let start = 20
            + length
            + 8
            + view["byteOffset"].as_u64().unwrap_or(0) as usize
            + a["byteOffset"].as_u64().unwrap_or(0) as usize
            + element * bytes.len();
        glb[start..start + bytes.len()].copy_from_slice(bytes);
        glb
    }

    fn json_of(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("chunk length")) as usize;
        serde_json::from_slice(&glb[20..20 + length]).expect("JSON chunk")
    }

    fn refused_with(glb: &[u8], needle: &str) {
        match read_athlete(glb) {
            Err(error) => assert!(
                error.to_string().contains(needle),
                "refused, but not for {needle:?}: {error}"
            ),
            Ok(_) => panic!("accepted an athlete that should fail with {needle:?}"),
        }
    }

    /// A hand that takes the hips as its child gives them two parents, and
    /// one that takes the armature root closes a cycle.
    #[test]
    fn a_node_graph_that_is_not_a_forest_is_refused() {
        let json = json_of(&committed());
        let nodes = json["nodes"].as_array().expect("nodes");
        let index = |name: &str| {
            nodes
                .iter()
                .position(|node| node["name"] == name)
                .unwrap_or_else(|| panic!("node {name}"))
        };
        let hips = index("athleteHips");
        let root = nodes
            .iter()
            .position(|node| {
                node["children"]
                    .as_array()
                    .is_some_and(|children| children.contains(&hips.into()))
            })
            .expect("the armature root");
        let adopt = |child: usize| {
            with_node("athleteLeftHand", |node| {
                node["children"]
                    .as_array_mut()
                    .expect("the hand's helpers")
                    .push(child.into());
            })
        };
        refused_with(&adopt(hips), "two parents");
        refused_with(&adopt(root), "cycles");
    }

    #[test]
    fn a_role_is_its_joints_name() {
        assert_eq!(BoneRole::LeftUpperArm.joint_name(), "athleteLeftUpperArm");
        assert_eq!(
            helper_joint_name(Side::Left, None, Segment::Carrier),
            "athleteLeftFingers"
        );
        assert_eq!(
            helper_joint_name(Side::Right, Some(Digit::Index), Segment::Distal),
            "athleteRightIndexDistal"
        );
        let slots: Vec<_> = helper_slots().collect();
        assert_eq!(slots.len(), HELPER_COUNT);
        assert_eq!(slots[0], (Side::Left, None, Segment::Carrier));
        assert_eq!(
            slots[1],
            (Side::Left, Some(Digit::Index), Segment::Proximal)
        );
        assert_eq!(slots[16], (Side::Right, None, Segment::Carrier));
        let names: std::collections::HashSet<_> = slots
            .iter()
            .map(|&(hand, digit, segment)| helper_joint_name(hand, digit, segment))
            .collect();
        assert_eq!(
            names.len(),
            HELPER_COUNT,
            "every helper has a name of its own"
        );
    }

    #[test]
    fn a_role_is_refused_when_its_joint_drifts() {
        // Two roles swapped: each joint's parent is then the wrong role's.
        assert!(matches!(
            read_athlete(&swapped("athleteSpine", "athleteChest")),
            Err(AthleteError::Bone { .. })
        ));
        assert!(matches!(
            read_athlete(&with_node("athleteNeck", |n| n["name"] = "athleteNose".into())),
            Err(AthleteError::Bone { .. })
        ));
        // A segment under the wrong joint of its chain.
        assert!(matches!(
            read_athlete(&swapped(
                "athleteLeftIndexIntermediate",
                "athleteLeftIndexDistal"
            )),
            Err(AthleteError::Helper { .. })
        ));
        refused_with(
            &with_node("athleteRightPinkyProximal", |n| {
                n["name"] = "athleteRightPinkyKnuckle".into();
            }),
            "not in the skin",
        );
    }

    #[test]
    fn the_measured_constants_are_refused_when_they_drift() {
        let refused = |joint: &str, edit: &dyn Fn(&mut Value)| {
            read_athlete(&with_node(joint, |n| edit(&mut n["extras"])))
        };
        let measurement = |result: Result<Athlete, AthleteError>| {
            matches!(result, Err(AthleteError::Measurement { .. }))
        };
        assert!(measurement(refused("athleteLeftHand", &|e| {
            e["curlAxis"] = serde_json::json!([1.0, 1.0, 0.0]);
        })));
        assert!(measurement(refused("athleteRightHand", &|e| {
            e["tipLengths"]["pinky"] = 0.5.into();
        })));
        // Flesh outside the exporter's bounds, either way, or not a number.
        for value in [0.5, 0.001, -0.01] {
            assert!(measurement(refused("athleteLeftHand", &|e| {
                e["digitFlesh"]["ring"]["pad"] = value.into();
            })));
        }
        assert!(measurement(refused("athleteLeftHand", &|e| {
            e["digitFlesh"]["thumb"]["distal"] = Value::Null;
        })));
        // A station the closure does not hold.
        assert!(measurement(refused("athleteRightHand", &|e| {
            e["digitFlesh"]["index"]["proximal"] = 0.01.into();
        })));
        // A foot without its sole landmark.
        refused_with(
            &with_node("athleteRightFoot", |n| {
                n.as_object_mut().expect("node").remove("extras");
            }),
            "athleteRightFoot's extras",
        );
    }

    #[test]
    fn the_mesh_is_skinned_by_the_skin() {
        let glb = with_json(|json| {
            let node = json["nodes"]
                .as_array_mut()
                .expect("nodes")
                .iter_mut()
                .find(|n| n.get("mesh").is_some())
                .expect("the mesh node");
            node.as_object_mut().expect("node").remove("skin");
        });
        refused_with(&glb, "not mesh 0 skinned by skin 0");
    }

    #[test]
    fn the_armature_root_moves_nothing() {
        let glb = with_json(|json| {
            let root = json["nodes"]
                .as_array_mut()
                .expect("nodes")
                .iter_mut()
                .find(|n| n["name"] == "rowplay-athlete-root")
                .expect("the armature root");
            root["translation"] = serde_json::json!([0.0, 0.1, 0.0]);
        });
        refused_with(&glb, "is not an identity transform");
    }

    #[test]
    fn inverse_binds_are_finite() {
        let glb = committed();
        let skin = json_of(&glb)["skins"][0]["inverseBindMatrices"]
            .as_u64()
            .expect("inverse binds") as usize;
        let broken = with_element(skin, 5, &f32::NAN.to_le_bytes());
        refused_with(&broken, "is not finite");
    }

    #[test]
    fn the_glb_carries_the_reference_strokes() {
        let athlete = read_athlete(&committed()).expect("the committed athlete");
        let clips = athlete.skierg_stroke.clips();
        // `tools/blender/skierg_stroke.py`'s `CLIPS`, in rising distance.
        let meters: Vec<f64> = clips
            .iter()
            .map(crate::replay::stroke_clip::StrokeClip::meters)
            .collect();
        assert_eq!(meters, [5.7, 6.5, 8.0, 9.4]);
        // One cycle of 120 frames and the closing one.
        assert!(clips.iter().all(|clip| clip.len() == 121));
    }

    #[test]
    fn an_animation_that_is_not_a_stroke_is_refused() {
        let glb = with_json(|json| {
            json["animations"][0]["name"] = serde_json::json!("Wave");
        });
        refused_with(&glb, "is not a SkiErgStroke");
    }

    #[test]
    fn a_glb_without_a_stroke_is_refused() {
        let glb = with_json(|json| {
            json.as_object_mut().expect("the JSON").remove("animations");
        });
        refused_with(&glb, "carries no SkiErgStroke animation");
    }

    #[test]
    fn a_stroke_channel_aimed_at_nothing_is_refused() {
        let past = with_json(|json| {
            json["animations"][0]["channels"][0]["target"]["node"] = serde_json::json!(100_000);
        });
        refused_with(&past, "animations[0].channels[0].target.node");
        let unknown = with_json(|json| {
            json["animations"][0]["channels"][0]["target"]["path"] = serde_json::json!("wobble");
        });
        refused_with(&unknown, "animations[0].channels[0].target.path");
    }

    #[test]
    fn a_stroke_needs_its_own_positive_distance() {
        let glb = with_json(|json| {
            json["animations"][1]["extras"]["rowplayStrokeMeters"] = serde_json::json!(5.7);
        });
        refused_with(&glb, "do not strictly rise");
        let negative = with_json(|json| {
            json["animations"][2]["extras"]["rowplayStrokeMeters"] = serde_json::json!(-8.0);
        });
        refused_with(&negative, "positive rowplayStrokeMeters");
    }

    #[test]
    fn indices_name_the_primitives_vertices() {
        let glb = committed();
        let indices = json_of(&glb)["meshes"][0]["primitives"][0]["indices"]
            .as_u64()
            .expect("indices") as usize;
        let broken = with_element(indices, 0, &u16::MAX.to_le_bytes());
        refused_with(&broken, "is past its");
    }

    #[test]
    fn weights_come_with_joints_of_the_skin() {
        let glb = with_json(|json| {
            json["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("JOINTS_0");
        });
        refused_with(&glb, "primitive has no JOINTS_0");
        let pack = committed();
        let joints = json_of(&pack)["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]
            .as_u64()
            .expect("joints") as usize;
        let broken = with_element(joints, 0, &[200]);
        refused_with(&broken, "is past the skin's 53 joints");
    }

    #[test]
    fn an_accessor_stays_inside_its_buffer_view() {
        let glb = committed();
        let json = json_of(&glb);
        let skin = json["skins"][0]["inverseBindMatrices"]
            .as_u64()
            .expect("binds") as usize;
        let view = json["accessors"][skin]["bufferView"]
            .as_u64()
            .expect("view") as usize;
        let broken = with_json(|edited| {
            let length = edited["bufferViews"][view]["byteLength"]
                .as_u64()
                .expect("length");
            edited["bufferViews"][view]["byteLength"] = (length - 64).into();
        });
        refused_with(&broken, "overruns its buffer view");
    }

    #[test]
    fn the_rest_transforms_compose_to_the_inverse_binds() {
        let athlete = read_athlete(&committed()).expect("athlete");
        let mut joints = athlete.joints;
        // Move one joint's rest: its binding no longer matches the GLB's skin.
        let forearm = athlete.bones[BoneRole::LeftForearm.index()];
        joints[forearm].translation[1] += 0.01;
        assert!(matches!(
            check_inverse_binds(&joints),
            Err(AthleteError::Skin(_))
        ));
    }

    /// A new tightly packed buffer view holding `bytes`.
    fn add_view(json: &mut Value, bin: &mut Vec<u8>, bytes: &[u8]) -> usize {
        bin.resize(bin.len().next_multiple_of(4), 0);
        let view = serde_json::json!({
            "buffer": 0,
            "byteOffset": bin.len(),
            "byteLength": bytes.len(),
        });
        bin.extend_from_slice(bytes);
        let views = json["bufferViews"].as_array_mut().expect("views");
        views.push(view);
        views.len() - 1
    }

    fn add_accessor(json: &mut Value, accessor: Value) -> usize {
        let accessors = json["accessors"].as_array_mut().expect("accessors");
        accessors.push(accessor);
        accessors.len() - 1
    }

    fn le_bytes(values: &[[f32; 3]]) -> Vec<u8> {
        values
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    /// A dense delta of `count` vertices, whose first moves by `first`.
    fn add_dense(json: &mut Value, bin: &mut Vec<u8>, count: usize, first: [f32; 3]) -> usize {
        let mut deltas = vec![[0.0; 3]; count];
        deltas[0] = first;
        let view = add_view(json, bin, &le_bytes(&deltas));
        add_accessor(
            json,
            serde_json::json!({
                "bufferView": view, "componentType": 5126, "type": "VEC3", "count": count,
            }),
        )
    }

    /// A sparse delta of `count` vertices, as Blender writes a shape: no
    /// buffer view of its own, and the `moved` vertices' indices and deltas.
    fn add_sparse(
        json: &mut Value,
        bin: &mut Vec<u8>,
        count: usize,
        moved: &[(u16, [f32; 3])],
    ) -> usize {
        let indices: Vec<u8> = moved.iter().flat_map(|(i, _)| i.to_le_bytes()).collect();
        let deltas: Vec<[f32; 3]> = moved.iter().map(|(_, d)| *d).collect();
        let indices = add_view(json, bin, &indices);
        let values = add_view(json, bin, &le_bytes(&deltas));
        add_accessor(
            json,
            serde_json::json!({
                "componentType": 5126, "type": "VEC3", "count": count,
                "sparse": {
                    "count": moved.len(),
                    "indices": { "bufferView": indices, "componentType": 5123 },
                    "values": { "bufferView": values },
                },
            }),
        )
    }

    /// The vertex count of primitive `at`.
    fn vertices_of(json: &Value, at: usize) -> usize {
        let positions = &json["meshes"][0]["primitives"][at]["attributes"]["POSITION"];
        let positions = usize::try_from(positions.as_u64().expect("positions")).expect("small");
        let count = json["accessors"][positions]["count"]
            .as_u64()
            .expect("count");
        usize::try_from(count).expect("small")
    }

    /// The first primitive's first shape, as [`with_shapes`] made it.
    fn own(json: &mut Value) -> Value {
        json["meshes"][0]["primitives"][0]["targets"][0].clone()
    }

    /// The committed athlete with every corrective shape on every
    /// primitive, each moving one vertex by 2 mm; `first` replaces the first
    /// primitive's first shape.
    fn with_shapes_in(first: impl FnOnce(&mut Value, &mut Vec<u8>) -> Value) -> Vec<u8> {
        with_chunks(|json, bin| {
            json["meshes"][0]["extras"] = serde_json::json!({
                "targetNames": frame::CORRECTIVE_NAMES,
                "correctiveKeys": vec![[0.0, 0.0, 0.6, 0.8]; frame::CORRECTIVE_COUNT],
            });
            json["meshes"][0]["weights"] = Value::from(vec![0.0; frame::CORRECTIVE_COUNT]);
            let primitives = json["meshes"][0]["primitives"]
                .as_array()
                .expect("primitives")
                .len();
            for at in 0..primitives {
                let count = vertices_of(json, at);
                let delta = add_sparse(json, bin, count, &[(0, [0.0, 0.002, 0.0])]);
                json["meshes"][0]["primitives"][at]["targets"] = Value::from(vec![
                    serde_json::json!({ "POSITION": delta });
                    frame::CORRECTIVE_COUNT
                ]);
            }
            json["meshes"][0]["primitives"][0]["targets"][0] = first(json, bin);
        })
    }

    /// [`with_shapes_in`] for a replacement that adds no data.
    fn with_shapes(first: impl FnOnce(&mut Value) -> Value) -> Vec<u8> {
        with_shapes_in(|json, _| first(json))
    }

    /// Shapes whose first moves a vertex by `delta`, stored dense or sparse.
    fn with_delta(delta: [f32; 3], sparse: bool) -> Vec<u8> {
        with_shapes_in(|json, bin| {
            let count = vertices_of(json, 0);
            let accessor = if sparse {
                add_sparse(json, bin, count, &[(7, delta)])
            } else {
                add_dense(json, bin, count, delta)
            };
            serde_json::json!({ "POSITION": accessor })
        })
    }

    /// Shapes whose first is a sparse delta of two vertices, then edited.
    fn with_sparse_edit(moved: [u16; 2], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
        with_shapes_in(|json, bin| {
            let count = vertices_of(json, 0);
            let moved = moved.map(|at| (at, [0.0, 0.002, 0.0]));
            let accessor = add_sparse(json, bin, count, &moved);
            edit(&mut json["accessors"][accessor]);
            serde_json::json!({ "POSITION": accessor })
        })
    }

    /// Shapes whose first is a dense delta, then it and its view edited.
    fn with_dense_edit(edit: impl FnOnce(&mut Value, usize)) -> Vec<u8> {
        with_shapes_in(|json, bin| {
            let count = vertices_of(json, 0);
            let accessor = add_dense(json, bin, count, [0.0, 0.002, 0.0]);
            let view = json["accessors"][accessor]["bufferView"]
                .as_u64()
                .expect("view");
            edit(json, usize::try_from(view).expect("small"));
            serde_json::json!({ "POSITION": accessor })
        })
    }

    #[test]
    fn a_corrective_shape_stays_inside_its_data() {
        let past = "reaches past its data";
        read_athlete(&with_dense_edit(|_, _| ())).expect("the dense fixture");
        // A view shorter than the delta, and one past the binary chunk.
        refused_with(
            &with_dense_edit(|json, view| json["bufferViews"][view]["byteLength"] = 12.into()),
            past,
        );
        refused_with(
            &with_dense_edit(|json, view| {
                json["bufferViews"][view]["byteOffset"] = 1_000_000_000.into();
            }),
            past,
        );
        read_athlete(&with_sparse_edit([1, 2], |_| ())).expect("the sparse fixture");
        // More substitutions than the views hold, offsets past them, an index
        // past the mesh, and indices that do not increase.
        for broken in [
            with_sparse_edit([1, 2], |a| a["sparse"]["count"] = 3.into()),
            with_sparse_edit([1, 2], |a| a["sparse"]["indices"]["byteOffset"] = 2.into()),
            with_sparse_edit([1, 2], |a| a["sparse"]["values"]["byteOffset"] = 4.into()),
            with_sparse_edit([1, u16::MAX], |_| ()),
            with_sparse_edit([2, 1], |_| ()),
            with_sparse_edit([2, 2], |_| ()),
        ] {
            refused_with(&broken, past);
        }
        // `float32` indices are the schema's to refuse, before `gltf` reads
        // their type.
        let typed = with_sparse_edit([1, 2], |a| {
            a["sparse"]["indices"]["componentType"] = 5126.into();
        });
        refused_with(&typed, "componentType");
    }

    #[test]
    fn a_morph_target_name_that_is_not_a_string_is_refused() {
        let named = |names: Value| {
            with_shapes(|json| {
                json["meshes"][0]["extras"]["targetNames"] = names;
                own(json)
            })
        };
        // A stray entry beside the eight names is not dropped.
        for stray in [
            Value::Null,
            1.into(),
            serde_json::json!(["correctiveLeftElbow"]),
        ] {
            let mut names = vec![stray];
            names.extend(frame::CORRECTIVE_NAMES.map(Value::from));
            refused_with(&named(Value::Array(names)), "not a list of strings");
        }
        refused_with(
            &named("correctiveLeftElbow".into()),
            "not a list of strings",
        );
        let empty = with_json(|json| {
            // The committed athlete without its shapes.
            let mesh = &mut json["meshes"][0];
            mesh["extras"] = serde_json::json!({ "targetNames": [] });
            mesh.as_object_mut().expect("mesh").remove("weights");
            for primitive in mesh["primitives"].as_array_mut().expect("primitives") {
                primitive
                    .as_object_mut()
                    .expect("primitive")
                    .remove("targets");
            }
        });
        read_athlete(&empty).expect("an empty list names no shapes");
    }

    #[test]
    fn a_corrective_shape_moves_no_vertex_over_30_mm() {
        for sparse in [false, true] {
            read_athlete(&with_delta([0.0, -0.03, 0.0], sparse)).expect("30 mm");
            for far in [[0.0301, 0.0, 0.0], [0.02, 0.02, -0.02]] {
                refused_with(&with_delta(far, sparse), "over 30 mm");
            }
            for broken in [f32::NAN, f32::INFINITY] {
                refused_with(&with_delta([0.0, broken, 0.0], sparse), "not finite");
            }
        }
    }

    #[test]
    fn the_committed_athlete_has_its_deformation_parts() {
        let athlete = read_athlete(&committed()).expect("the committed athlete");
        assert_eq!(athlete.corrective_shapes, frame::CORRECTIVE_COUNT);
        assert!(athlete.corrective_keys.is_some());
        let halves = athlete.shoulder_halves.expect("the shoulder helpers");
        for side in Side::BOTH {
            assert_eq!(
                athlete.joints[*halves.get(side)].name,
                shoulder_half_joint_name(side)
            );
        }
    }

    #[test]
    fn the_corrective_shapes_come_with_their_keys() {
        let keyless = with_shapes(|json| {
            json["meshes"][0]["extras"]
                .as_object_mut()
                .expect("extras")
                .remove("correctiveKeys");
            own(json)
        });
        refused_with(&keyless, "come together or not at all");
        // 0.6, 0.7 is not a unit quaternion.
        let long = with_shapes(|json| {
            json["meshes"][0]["extras"]["correctiveKeys"][5] =
                serde_json::json!([0.0, 0.0, 0.6, 0.7]);
            own(json)
        });
        refused_with(&long, "not one unit quaternion a shape");
        let short = with_shapes(|json| {
            json["meshes"][0]["extras"]["correctiveKeys"]
                .as_array_mut()
                .expect("keys")
                .pop();
            own(json)
        });
        refused_with(&short, "not one unit quaternion a shape");
    }

    #[test]
    fn the_corrective_shapes_are_read_dense_or_sparse() {
        for sparse in [false, true] {
            let athlete = read_athlete(&with_delta([0.0, 0.01, 0.0], sparse))
                .expect("an athlete with corrective shapes");
            assert_eq!(athlete.corrective_shapes, frame::CORRECTIVE_COUNT);
        }
    }

    #[test]
    fn the_corrective_shapes_come_whole_named_and_at_rest() {
        // Another order is another meaning for the frame's weights.
        let mut swapped = json_of(&with_shapes(own));
        let names = swapped["meshes"][0]["extras"]["targetNames"]
            .as_array_mut()
            .expect("names");
        names.swap(0, 1);
        let names = names.clone();
        let reordered = with_shapes(|json| {
            let shape = own(json);
            json["meshes"][0]["extras"]["targetNames"] = Value::Array(names);
            shape
        });
        refused_with(&reordered, "expected the corrective shapes");
        // A shape that also moves normals.
        let with_normals = with_shapes(|json| {
            let attributes = &json["meshes"][0]["primitives"][0]["attributes"];
            let normals = attributes["NORMAL"].clone();
            let mut shape = own(json);
            shape["NORMAL"] = normals;
            shape
        });
        refused_with(&with_normals, "not one float32 position delta per vertex");
        // A shape of another primitive's vertex count.
        let miscounted =
            with_shapes(|json| json["meshes"][0]["primitives"][1]["targets"][0].clone());
        refused_with(&miscounted, "not one float32 position delta per vertex");
        // A shape left on.
        let left_on = with_shapes(|json| {
            let shape = own(json);
            json["meshes"][0]["weights"][3] = serde_json::json!(0.5);
            shape
        });
        refused_with(&left_on, "do not rest at weight 0");
        // Shapes on some primitives only, and shapes nobody named.
        let partial = with_shapes(|json| {
            json["meshes"][0]["primitives"][2]
                .as_object_mut()
                .expect("primitive")
                .remove("targets");
            own(json)
        });
        refused_with(&partial, "each primitive with every corrective shape");
        let unnamed = with_shapes(|json| {
            let shape = own(json);
            let mesh = json["meshes"][0].as_object_mut().expect("mesh");
            mesh.remove("extras");
            mesh.remove("weights");
            shape
        });
        refused_with(&unnamed, "each primitive with every corrective shape");
    }

    /// The committed skeleton with a shoulder helper a side, as the exporter
    /// would write it: under the clavicle, resting on the upper arm.
    fn with_shoulder_halves(athlete: &Athlete) -> Vec<Joint> {
        let mut joints = athlete.joints.clone();
        for side in Side::BOTH {
            let arm = athlete.joint(BoneRole::sided(side, Limb::UpperArm));
            let mut helper = joints[arm].clone();
            helper.name = shoulder_half_joint_name(side);
            joints.push(helper);
        }
        joints
    }

    #[test]
    fn the_shoulder_helpers_come_as_a_pair_resting_on_the_upper_arms() {
        let mut athlete = read_athlete(&committed()).expect("the committed athlete");
        assert_eq!(
            shoulder_half_joint_name(Side::Left),
            "athleteLeftShoulderHalf"
        );
        // The committed skeleton without its helpers: under other names,
        // they are not looked for.
        let halves = athlete.shoulder_halves.expect("the shoulder helpers");
        for side in Side::BOTH {
            athlete.joints[*halves.get(side)].name = format!("spare{side:?}");
        }
        assert_eq!(
            read_shoulder_halves(&athlete.joints, &athlete.bones),
            Ok(None)
        );
        let joints = with_shoulder_halves(&athlete);
        let count = joints.len();
        assert_eq!(
            read_shoulder_halves(&joints, &athlete.bones),
            Ok(Some(PerSide {
                left: count - 2,
                right: count - 1
            }))
        );
        // One without the other.
        assert!(matches!(
            read_shoulder_halves(&joints[..count - 1], &athlete.bones),
            Err(AthleteError::Skin(_))
        ));
        // Under the upper arm, it would turn with it in full.
        let mut wrong_parent = joints.clone();
        wrong_parent[count - 2].parent = Some(athlete.joint(BoneRole::LeftUpperArm));
        assert!(matches!(
            read_shoulder_halves(&wrong_parent, &athlete.bones),
            Err(AthleteError::Helper { reason, .. }) if reason.contains("expected athleteLeftClavicle")
        ));
        // Off the upper arm's rest by more than the tolerance (1e-5).
        let mut moved = joints;
        moved[count - 1].translation[0] += 1e-4;
        assert!(matches!(
            read_shoulder_halves(&moved, &athlete.bones),
            Err(AthleteError::Helper { reason, .. }) if reason.contains("does not rest on its upper arm")
        ));
    }

    #[test]
    fn the_bone_hierarchy_is_a_tree_rooted_at_the_hips() {
        for role in BoneRole::ALL {
            let mut steps = 0;
            let mut at = role;
            while let Some(parent) = at.parent() {
                assert!(parent.index() < at.index(), "{role:?} parent precedes it");
                at = parent;
                steps += 1;
            }
            assert_eq!(at, BoneRole::Hips, "{role:?}");
            assert!(steps <= 6, "{role:?}: the hand is six bones from the hips");
        }
        for side in Side::BOTH {
            assert_eq!(
                BoneRole::sided(side, Limb::Hand).parent(),
                Some(BoneRole::sided(side, Limb::Forearm))
            );
        }
    }
}
