// SPDX-License-Identifier: GPL-3.0-or-later
//! The modelled athlete (Blender Phase 5.4, ADR 0021): its skeleton read out
//! of `rowplay-athlete.glb` and the meaning `rowplay-athlete.contract.json`
//! gives it.
//!
//! The GLB is the only source of the skeleton: joint names, the hierarchy,
//! rest transforms and inverse binds, and the material parameters. The
//! contract adds only what a GLB cannot say: which joint plays which of the
//! 19 semantic roles the 225-float frame packs ([`BoneRole`]), which hand,
//! digit and segment each of the 32 hand helpers is ([`Helper`]), the hand
//! and sole constants measured on the saved source, and the length and
//! SHA-256 of the GLB it was exported with. Keeping the skeleton out of the
//! contract means the two can never disagree about it.
//!
//! The GLB carries no animation: the body is posed in Rust (ADR 0022).
//! Reading is a gate, like the other asset readers: every disagreement is a
//! named [`AthleteError`], never a silent default.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use super::glb::{AssetError, Node, chunks, is_identity, parse_nodes, validate_accessors};
use super::materials::MaterialRole;

/// The contract schema this reader accepts. It carries no version: the
/// contract and the reader change together, in one commit.
pub const SCHEMA: &str = "rowplay.replay.athlete";

/// The athlete's eight surface roles, one GLB material and primitive each.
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

/// ADR 0021's hard ceiling for the whole athlete, in exported triangles.
pub const TRIANGLE_CEILING: u64 = 75_000;

/// Number of hand helpers: per hand, a finger carrier and three segments for
/// each of the five digits.
pub const HELPER_COUNT: usize = 32;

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

/// `float32` in glTF.
const FLOAT32: u64 = 5126;
/// `unsigned byte`, `unsigned short` and `unsigned int` in glTF.
const UNSIGNED_BYTE: u64 = 5121;
const UNSIGNED_SHORT: u64 = 5123;
const UNSIGNED_INT: u64 = 5125;

/// Why an athlete pack was refused.
#[derive(Debug, Error, PartialEq)]
pub enum AthleteError {
    /// The GLB container or its JSON chunk is unreadable.
    #[error(transparent)]
    Glb(#[from] AssetError),
    /// The contract is not valid JSON of the expected shape.
    #[error("athlete contract unreadable: {0}")]
    Contract(String),
    /// The contract names another schema.
    #[error("athlete contract schema is {found:?}, expected {SCHEMA:?}")]
    Schema {
        /// The schema the contract names.
        found: String,
    },
    /// The GLB is not the one the contract was exported with.
    #[error("{file}: {reason}")]
    ExportPair {
        /// The GLB file name the contract pins.
        file: String,
        /// What differs (length or SHA-256).
        reason: String,
    },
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
    /// A measured hand or sole constant is out of range.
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

/// The 19 semantic bones, in the order the 225-float frame packs them.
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
/// space (Blender's convention: +Y along the bone).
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

/// A foot's constants, measured on the saved source in the foot bone's space.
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

/// The GLB a contract was exported with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlbPin {
    /// File name of the GLB, without a directory.
    pub file: String,
    /// Its exact length in bytes.
    pub bytes: u64,
    /// Its SHA-256, lower-case hexadecimal.
    pub sha256: String,
}

/// The loaded and cross-checked athlete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Athlete {
    /// Every skin joint, in the GLB skin's order (the order balsam's `Skin`
    /// lists them in).
    pub joints: Vec<Joint>,
    /// The joint of each semantic role, indexed by [`BoneRole::index`].
    pub bones: [usize; 19],
    /// The 32 hand helpers, contract order.
    pub helpers: Vec<Helper>,
    /// Each hand's measured constants.
    pub hands: PerSide<HandConstants>,
    /// Each foot's measured constants.
    pub feet: PerSide<FootConstants>,
    /// The eight surfaces, GLB material order.
    pub materials: Vec<SurfaceMaterial>,
    /// The eyes' centre in the rest pose, metres, in the skin's space (the
    /// soles at `y = 0`, the athlete facing `+z`): the middle of the eye
    /// surface's bounds, both eyes together. Its height is the eye line the
    /// SkiErg pull's top is measured against.
    pub rest_eyes: [f64; 3],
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

/// Read the GLB pin of a contract.
///
/// # Errors
/// Unreadable contract JSON, or a pin that is missing or not a SHA-256.
pub fn glb_pin(contract_json: &str) -> Result<GlbPin, AthleteError> {
    Ok(parse_contract(contract_json)?.glb)
}

/// Check that a GLB and a contract come from the same export.
///
/// The exporter writes the GLB first and records its length and SHA-256 in
/// the contract: a GLB from one export beside a contract from another could
/// pass every structural check. This crate has no hasher, so the caller passes
/// the GLB's SHA-256 (lower-case hexadecimal).
///
/// # Errors
/// A contract problem, or a GLB whose length or SHA-256 differs from the pin.
pub fn verify_export_pair(
    glb: &[u8],
    contract_json: &str,
    glb_sha256: &str,
) -> Result<(), AthleteError> {
    let pin = glb_pin(contract_json)?;
    check_length(&pin, glb.len())?;
    if glb_sha256 != pin.sha256 {
        return Err(AthleteError::ExportPair {
            file: pin.file,
            reason: format!(
                "has SHA-256 {glb_sha256}, but its contract was exported with {}",
                pin.sha256
            ),
        });
    }
    Ok(())
}

/// Read the athlete: the skeleton and materials from the GLB, their meaning
/// from the contract, each checked against the other.
///
/// The GLB's length is checked against the contract's pin here; its SHA-256
/// is not, since this crate has no hasher: a caller checks it with
/// [`verify_export_pair`] first. The committed pair's is checked by this
/// module's tests.
///
/// # Errors
/// Any decode failure or disagreement, naming the bone, helper, constant or
/// GLB part involved.
pub fn read_athlete(glb: &[u8], contract_json: &str) -> Result<Athlete, AthleteError> {
    let contract = parse_contract(contract_json)?;
    check_length(&contract.glb, glb.len())?;
    let (json, bin) = chunks(glb)?;
    let nodes = parse_nodes(&json)?;
    validate_accessors(&json, &nodes)?;
    check_mesh_node(&nodes)?;
    let joints = read_skin(&json, bin, &nodes)?;
    let (materials, rest_eyes) = read_surfaces(&json, bin, joints.len())?;
    let bones = read_bones(&contract.bones, &joints)?;
    let helpers = read_helpers(&contract.helpers, &joints, &bones)?;
    if bones.len() + helpers.len() != joints.len() {
        return Err(AthleteError::Skin(format!(
            "has {} joints, but the contract gives roles to {} bones and {} helpers",
            joints.len(),
            bones.len(),
            helpers.len()
        )));
    }
    for side in Side::BOTH {
        check_hand(side, contract.hands.get(side))?;
        check_finite(side, "sole contact", contract.feet.get(side).sole_contact)?;
    }
    Ok(Athlete {
        joints,
        bones,
        helpers,
        hands: contract.hands,
        feet: contract.feet,
        materials,
        rest_eyes,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    schema: String,
    glb: GlbPin,
    bones: Vec<BoneRecord>,
    helpers: Vec<HelperRecord>,
    hands: PerSide<HandConstants>,
    feet: PerSide<FootConstants>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoneRecord {
    role: BoneRole,
    joint: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HelperRecord {
    joint: String,
    hand: Side,
    digit: Option<Digit>,
    segment: Segment,
}

fn parse_contract(contract_json: &str) -> Result<Contract, AthleteError> {
    let contract: Contract = serde_json::from_str(contract_json)
        .map_err(|error| AthleteError::Contract(error.to_string()))?;
    if contract.schema != SCHEMA {
        return Err(AthleteError::Schema {
            found: contract.schema,
        });
    }
    let sha = &contract.glb.sha256;
    if sha.len() != 64 || !sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(AthleteError::Contract(format!(
            "the GLB pin {sha:?} is not a lower-case SHA-256"
        )));
    }
    Ok(contract)
}

fn check_length(pin: &GlbPin, length: usize) -> Result<(), AthleteError> {
    if length as u64 == pin.bytes {
        return Ok(());
    }
    Err(AthleteError::ExportPair {
        file: pin.file.clone(),
        reason: format!(
            "is {length} bytes, but its contract was exported with {} bytes",
            pin.bytes
        ),
    })
}

/// The bone roles: each joint exists, appears once and has the parent its
/// role's parent plays.
fn read_bones(records: &[BoneRecord], joints: &[Joint]) -> Result<[usize; 19], AthleteError> {
    if records.len() != BoneRole::ALL.len() {
        return Err(AthleteError::Contract(format!(
            "{} semantic bones, expected {}",
            records.len(),
            BoneRole::ALL.len()
        )));
    }
    let mut bones = [0; 19];
    for (record, role) in records.iter().zip(BoneRole::ALL) {
        if record.role != role {
            return Err(AthleteError::Bone {
                role,
                reason: format!("the contract lists {:?} in its place", record.role),
            });
        }
        let joint = joint_named(joints, &record.joint).ok_or_else(|| AthleteError::Bone {
            role,
            reason: format!("joint {} is not in the skin", record.joint),
        })?;
        if let Some(earlier) = BoneRole::ALL[..role.index()]
            .iter()
            .find(|earlier| bones[earlier.index()] == joint)
        {
            return Err(AthleteError::Bone {
                role,
                reason: format!("joint {} already plays {earlier:?}", record.joint),
            });
        }
        bones[role.index()] = joint;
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
fn read_helpers(
    records: &[HelperRecord],
    joints: &[Joint],
    bones: &[usize; 19],
) -> Result<Vec<Helper>, AthleteError> {
    if records.len() != HELPER_COUNT {
        return Err(AthleteError::Contract(format!(
            "{} helpers, expected {HELPER_COUNT}",
            records.len()
        )));
    }
    let mut helpers = Vec::with_capacity(records.len());
    for record in records {
        let fail = |reason: String| AthleteError::Helper {
            joint: record.joint.clone(),
            reason,
        };
        if (record.segment == Segment::Carrier) != record.digit.is_none() {
            return Err(fail("only the finger carrier has no digit".to_owned()));
        }
        let joint =
            joint_named(joints, &record.joint).ok_or_else(|| fail("not in the skin".to_owned()))?;
        if bones.contains(&joint) || helpers.iter().any(|h: &Helper| h.joint == joint) {
            return Err(fail("given two roles".to_owned()));
        }
        if helpers.iter().any(|h: &Helper| {
            h.hand == record.hand && h.digit == record.digit && h.segment == record.segment
        }) {
            return Err(fail(format!(
                "its slot ({:?} {:?} {:?}) is given twice",
                record.hand, record.digit, record.segment
            )));
        }
        helpers.push(Helper {
            joint,
            hand: record.hand,
            digit: record.digit,
            segment: record.segment,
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
fn read_skin(json: &Value, bin: &[u8], nodes: &[Node]) -> Result<Vec<Joint>, AthleteError> {
    let skins = json.get("skins").and_then(Value::as_array);
    let [skin] = skins.map(Vec::as_slice).unwrap_or_default() else {
        return Err(skin_error("must hold exactly one skin"));
    };
    let joint_nodes: Vec<usize> = skin
        .get("joints")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_u64).map(index).collect())
        .unwrap_or_default();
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
        .get("inverseBindMatrices")
        .and_then(Value::as_u64)
        .ok_or_else(|| skin_error("skin has no inverse bind matrices"))?;
    let (inverse, width) = read_floats(json, bin, index(inverse_binds), "inverse binds")?;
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
                Some(parent) => world[parent].map(|p| mat_mul(&p, &local)),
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
        let product = mat_mul(&matrix, &joint.inverse_bind);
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

/// Column-major `a · b`.
fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    out
}

/// The eight surfaces: one mesh of one primitive per athlete material role,
/// ordinary skinned triangles under the ceiling whose indices name its
/// vertices, and per vertex four normalised weights on joints of the skin's
/// `joint_count`. No animation: the body is posed in Rust (ADR 0022).
/// The surfaces in material order, and the eyes' rest centre: the middle of
/// the bounds of the eye surface's vertices ([`Athlete::rest_eyes`]).
fn read_surfaces(
    json: &Value,
    bin: &[u8],
    joint_count: usize,
) -> Result<(Vec<SurfaceMaterial>, [f64; 3]), AthleteError> {
    for key in [
        "extensionsUsed",
        "extensionsRequired",
        "images",
        "textures",
        "animations",
    ] {
        if json
            .get(key)
            .is_some_and(|v| v.as_array().is_none_or(|a| !a.is_empty()))
        {
            return Err(skin_error(format!("may not use {key}")));
        }
    }
    let meshes = json.get("meshes").and_then(Value::as_array);
    let [mesh] = meshes.map(Vec::as_slice).unwrap_or_default() else {
        return Err(skin_error("must hold exactly one mesh"));
    };
    let empty = Vec::new();
    let materials = json
        .get("materials")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut surfaces = Vec::with_capacity(materials.len());
    for material in materials {
        let name = material.get("name").and_then(Value::as_str).unwrap_or("");
        let role = MaterialRole::from_id(name)
            .filter(|role| MATERIAL_ROLES.contains(role))
            .ok_or_else(|| skin_error(format!("material {name:?} is not an athlete role")))?;
        if surfaces.iter().any(|s: &SurfaceMaterial| s.role == role) {
            return Err(skin_error(format!("material {name} appears twice")));
        }
        let pbr = material.get("pbrMetallicRoughness");
        // glTF's defaults for an absent factor are 1.0.
        let factor = |key| {
            pbr.and_then(|p| p.get(key))
                .map_or(Some(1.0), Value::as_f64)
                .filter(|v| (0.0..=1.0).contains(v))
                .ok_or_else(|| skin_error(format!("material {name} has an invalid {key}")))
        };
        surfaces.push(SurfaceMaterial {
            role,
            metalness: factor("metallicFactor")?,
            roughness: factor("roughnessFactor")?,
        });
    }
    if surfaces.len() != MATERIAL_ROLES.len() {
        return Err(skin_error(format!(
            "has {} materials, expected the {} athlete roles",
            surfaces.len(),
            MATERIAL_ROLES.len()
        )));
    }
    let primitives = mesh
        .get("primitives")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut used: Vec<u64> = primitives
        .iter()
        .filter_map(|p| p.get("material").and_then(Value::as_u64))
        .collect();
    used.sort_unstable();
    if primitives.len() != surfaces.len() || used != (0..surfaces.len() as u64).collect::<Vec<_>>()
    {
        return Err(skin_error("needs one primitive per material role"));
    }
    let mut triangles: u64 = 0;
    let mut eyes = None;
    for primitive in primitives {
        if primitive.get("mode").and_then(Value::as_u64).unwrap_or(4) != 4
            || primitive.get("targets").is_some()
        {
            return Err(skin_error("may hold only ordinary skinned triangles"));
        }
        let attribute = |name: &str| {
            primitive
                .get("attributes")
                .and_then(|a| a.get(name))
                .and_then(Value::as_u64)
                .map(index)
                .ok_or_else(|| skin_error(format!("primitive has no {name}")))
        };
        let positions = accessor(json, bin, attribute("POSITION")?, "positions")?;
        if positions.component != FLOAT32 || positions.width != 3 {
            return Err(skin_error("positions are not float32 VEC3"));
        }
        let vertices = positions.count;
        let role = primitive
            .get("material")
            .and_then(Value::as_u64)
            .and_then(|at| surfaces.get(index(at)))
            .map(|surface| surface.role);
        if role == Some(MaterialRole::AthleteEye) {
            let (points, _) = read_floats(json, bin, attribute("POSITION")?, "positions")?;
            let mut low = [f64::INFINITY; 3];
            let mut high = [f64::NEG_INFINITY; 3];
            for point in points.as_chunks::<3>().0 {
                for axis in 0..3 {
                    let value = f64::from(point[axis]);
                    low[axis] = low[axis].min(value);
                    high[axis] = high[axis].max(value);
                }
            }
            let centre = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
            if centre.iter().any(|value| !value.is_finite()) {
                return Err(skin_error("the eye surface has no finite vertices"));
            }
            eyes = Some(centre);
        }
        let indices = primitive
            .get("indices")
            .and_then(Value::as_u64)
            .ok_or_else(|| skin_error("primitive has no indices"))?;
        let (indices, width) = read_uints(json, bin, index(indices), "indices")?;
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
        let (weights, width) = read_floats(json, bin, attribute("WEIGHTS_0")?, "weights")?;
        if width != 4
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
        let joints = attribute("JOINTS_0")?;
        if !matches!(
            accessor(json, bin, joints, "joints")?.component,
            UNSIGNED_BYTE | UNSIGNED_SHORT
        ) {
            return Err(skin_error("joints are not unsigned bytes or shorts"));
        }
        let (joints, width) = read_uints(json, bin, joints, "joints")?;
        if width != 4 || joints.len() != weights.len() {
            return Err(skin_error("joints are not four indices per weight vector"));
        }
        if let Some(past) = joints.iter().find(|&&j| j as usize >= joint_count) {
            return Err(skin_error(format!(
                "joint index {past} is past the skin's {joint_count} joints"
            )));
        }
    }
    let eyes = eyes.ok_or_else(|| skin_error("has no eye surface"))?;
    Ok((surfaces, eyes))
}

fn index(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// A dense accessor's bytes, its element count, components per element and
/// component type.
struct Accessor<'a> {
    bytes: &'a [u8],
    count: usize,
    width: usize,
    component: u64,
}

/// Read accessor `accessor`: dense, tightly packed, inside its buffer view,
/// and the view inside the binary chunk.
fn accessor<'a>(
    json: &Value,
    bin: &'a [u8],
    at: usize,
    what: &str,
) -> Result<Accessor<'a>, AthleteError> {
    let fail = |reason: &str| skin_error(format!("{what} (accessor {at}): {reason}"));
    let a = json
        .get("accessors")
        .and_then(|list| list.get(at))
        .ok_or_else(|| fail("missing"))?;
    if a.get("sparse").is_some() {
        return Err(fail("only dense accessors are read"));
    }
    let component = a
        .get("componentType")
        .and_then(Value::as_u64)
        .ok_or_else(|| fail("no component type"))?;
    let size = match component {
        UNSIGNED_BYTE => 1,
        UNSIGNED_SHORT => 2,
        UNSIGNED_INT | FLOAT32 => 4,
        _ => return Err(fail("unsupported component type")),
    };
    let width = match a.get("type").and_then(Value::as_str) {
        Some("SCALAR") => 1,
        Some("VEC3") => 3,
        Some("VEC4") => 4,
        Some("MAT4") => 16,
        _ => return Err(fail("unsupported type")),
    };
    let count = index(a.get("count").and_then(Value::as_u64).unwrap_or(0));
    let view = a
        .get("bufferView")
        .and_then(Value::as_u64)
        .and_then(|v| json.get("bufferViews")?.get(index(v)))
        .ok_or_else(|| fail("no buffer view"))?;
    let element = width * size;
    if view
        .get("byteStride")
        .is_some_and(|s| s.as_u64() != Some(element as u64))
    {
        return Err(fail("only tightly packed views are read"));
    }
    let view_offset = index(view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0));
    let view_length = view
        .get("byteLength")
        .and_then(Value::as_u64)
        .map(index)
        .ok_or_else(|| fail("its buffer view has no length"))?;
    let view_bytes = view_offset
        .checked_add(view_length)
        .and_then(|end| bin.get(view_offset..end))
        .ok_or_else(|| fail("its buffer view overruns the binary chunk"))?;
    let offset = index(a.get("byteOffset").and_then(Value::as_u64).unwrap_or(0));
    let bytes = count
        .checked_mul(element)
        .and_then(|length| offset.checked_add(length))
        .and_then(|end| view_bytes.get(offset..end))
        .ok_or_else(|| fail("overruns its buffer view"))?;
    Ok(Accessor {
        bytes,
        count,
        width,
        component,
    })
}

/// A dense `float32` accessor: its values and components per element.
fn read_floats(
    json: &Value,
    bin: &[u8],
    at: usize,
    what: &str,
) -> Result<(Vec<f32>, usize), AthleteError> {
    let read = accessor(json, bin, at, what)?;
    if read.component != FLOAT32 {
        return Err(skin_error(format!(
            "{what} (accessor {at}): only float32 is read"
        )));
    }
    let values = read
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    Ok((values, read.width))
}

/// A dense unsigned integer accessor (indices, joints): its values and
/// components per element.
fn read_uints(
    json: &Value,
    bin: &[u8],
    at: usize,
    what: &str,
) -> Result<(Vec<u32>, usize), AthleteError> {
    let read = accessor(json, bin, at, what)?;
    let values = match read.component {
        UNSIGNED_BYTE => read.bytes.iter().map(|&b| u32::from(b)).collect(),
        UNSIGNED_SHORT => read
            .bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u32::from(u16::from_le_bytes(*b)))
            .collect(),
        UNSIGNED_INT => read
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect(),
        _ => {
            return Err(skin_error(format!(
                "{what} (accessor {at}): only unsigned integers are read"
            )));
        }
    };
    Ok((values, read.width))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn committed() -> (Vec<u8>, String) {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/replay/authored");
        (
            std::fs::read(dir.join("rowplay-athlete.glb")).expect("the athlete GLB"),
            std::fs::read_to_string(dir.join("rowplay-athlete.contract.json"))
                .expect("the athlete contract"),
        )
    }

    fn edited(contract: &str, edit: impl FnOnce(&mut Value)) -> String {
        let mut value: Value = serde_json::from_str(contract).expect("contract JSON");
        edit(&mut value);
        value.to_string()
    }

    #[test]
    fn the_committed_athlete_reads() {
        let (glb, contract) = committed();
        let athlete = read_athlete(&glb, &contract).expect("the committed athlete");
        assert_eq!(athlete.joints.len(), 51);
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

    /// The committed GLB with its JSON chunk edited, and the contract's pin
    /// moved to the new length: the reader checks the pin's length, and a
    /// caller its SHA-256.
    fn with_json(edit: impl FnOnce(&mut Value)) -> (Vec<u8>, String) {
        let (glb, contract) = committed();
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("chunk length")) as usize;
        let mut json: Value = serde_json::from_slice(&glb[20..20 + length]).expect("JSON chunk");
        edit(&mut json);
        let mut text = serde_json::to_vec(&json).expect("JSON");
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let rest = &glb[20 + length..];
        let total = 20 + text.len() + rest.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&glb[..8]);
        out.extend_from_slice(&u32::try_from(total).expect("size").to_le_bytes());
        out.extend_from_slice(&u32::try_from(text.len()).expect("size").to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(rest);
        let contract = edited(&contract, |c| c["glb"]["bytes"] = out.len().into());
        (out, contract)
    }

    /// The committed GLB with element `element` of accessor `at` overwritten.
    fn with_element(at: usize, element: usize, bytes: &[u8]) -> (Vec<u8>, String) {
        let (mut glb, contract) = committed();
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
        (glb, contract)
    }

    fn json_of(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("chunk length")) as usize;
        serde_json::from_slice(&glb[20..20 + length]).expect("JSON chunk")
    }

    fn refused_with(glb: &[u8], contract: &str, needle: &str) {
        match read_athlete(glb, contract) {
            Err(error) => assert!(
                error.to_string().contains(needle),
                "refused, but not for {needle:?}: {error}"
            ),
            Ok(_) => panic!("accepted an athlete that should fail with {needle:?}"),
        }
    }

    #[test]
    fn the_export_pair_is_checked_by_length_and_hash() {
        let (glb, contract) = committed();
        // The committed pair: the GLB's own SHA-256 against the contract's pin.
        let sha = rowplay_fixtures::sha256_hex(&glb);
        verify_export_pair(&glb, &contract, &sha).expect("the committed pair");
        assert_eq!(glb_pin(&contract).expect("pin").sha256, sha);
        let other = "0".repeat(64);
        assert!(matches!(
            verify_export_pair(&glb, &contract, &other),
            Err(AthleteError::ExportPair { .. })
        ));
        let mut longer = glb.clone();
        longer.extend_from_slice(&[0; 4]);
        assert!(matches!(
            read_athlete(&longer, &contract),
            Err(AthleteError::ExportPair { .. })
        ));
    }

    #[test]
    fn the_contract_is_refused_when_its_meaning_drifts() {
        let (glb, contract) = committed();
        let refused = |edit: &dyn Fn(&mut Value)| read_athlete(&glb, &edited(&contract, edit));
        assert!(matches!(
            refused(&|c| c["schema"] = "rowplay.replay.athlete.v4".into()),
            Err(AthleteError::Schema { .. })
        ));
        assert!(matches!(
            refused(&|c| c["jointCentresMetres"] = Value::Null),
            Err(AthleteError::Contract(_))
        ));
        // Two roles swapped: each joint's parent is then the wrong role's.
        assert!(matches!(
            refused(&|c| {
                c["bones"][1]["joint"] = "athleteChest".into();
                c["bones"][2]["joint"] = "athleteSpine".into();
            }),
            Err(AthleteError::Bone { .. })
        ));
        assert!(matches!(
            refused(&|c| c["bones"][3]["joint"] = "athleteNose".into()),
            Err(AthleteError::Bone { .. })
        ));
        // A segment that names another digit's chain.
        assert!(matches!(
            refused(&|c| c["helpers"][2]["digit"] = "ring".into()),
            Err(AthleteError::Helper { .. })
        ));
        assert!(matches!(
            refused(&|c| c["hands"]["left"]["curlAxis"] = serde_json::json!([1.0, 1.0, 0.0])),
            Err(AthleteError::Measurement { .. })
        ));
        assert!(matches!(
            refused(&|c| c["hands"]["right"]["tipLengths"]["pinky"] = 0.5.into()),
            Err(AthleteError::Measurement { .. })
        ));
        // Flesh outside the exporter's bounds, either way, or not a number.
        for value in [0.5, 0.001, -0.01] {
            assert!(matches!(
                refused(&|c| c["hands"]["left"]["digitFlesh"]["ring"]["pad"] = value.into()),
                Err(AthleteError::Measurement { .. })
            ));
        }
        assert!(matches!(
            refused(&|c| c["hands"]["left"]["digitFlesh"]["thumb"]["distal"] = Value::Null),
            Err(AthleteError::Contract(_))
        ));
        // A station the closure does not hold.
        assert!(matches!(
            refused(&|c| c["hands"]["right"]["digitFlesh"]["index"]["proximal"] = 0.01.into()),
            Err(AthleteError::Contract(_))
        ));
    }

    #[test]
    fn a_joint_plays_one_role() {
        // The right leg's roles on the left leg's joints: every parent
        // check passes, so only the claim check can refuse it.
        let (glb, contract) = committed();
        let contract = edited(&contract, |c| {
            for record in c["bones"].as_array_mut().expect("bones") {
                if record["role"].as_str().is_some_and(|r| {
                    r.starts_with("rightUpperLeg")
                        || r.starts_with("rightLowerLeg")
                        || r == "rightFoot"
                }) {
                    let joint = record["joint"]
                        .as_str()
                        .expect("joint")
                        .replace("Right", "Left");
                    record["joint"] = joint.into();
                }
            }
        });
        refused_with(&glb, &contract, "already plays LeftUpperLeg");
    }

    #[test]
    fn a_helper_slot_is_given_once() {
        let (glb, contract) = committed();
        let contract = edited(&contract, |c| {
            let record = c["helpers"]
                .as_array_mut()
                .expect("helpers")
                .iter_mut()
                .find(|h| h["hand"] == "left" && h["digit"] == "pinky" && h["segment"] == "distal")
                .expect("the left pinky's distal helper");
            record["digit"] = "ring".into();
        });
        refused_with(&glb, &contract, "is given twice");
    }

    #[test]
    fn the_mesh_is_skinned_by_the_skin() {
        let (glb, contract) = with_json(|json| {
            let node = json["nodes"]
                .as_array_mut()
                .expect("nodes")
                .iter_mut()
                .find(|n| n.get("mesh").is_some())
                .expect("the mesh node");
            node.as_object_mut().expect("node").remove("skin");
        });
        refused_with(&glb, &contract, "not mesh 0 skinned by skin 0");
    }

    #[test]
    fn the_armature_root_moves_nothing() {
        let (glb, contract) = with_json(|json| {
            let root = json["nodes"]
                .as_array_mut()
                .expect("nodes")
                .iter_mut()
                .find(|n| n["name"] == "rowplay-athlete-root")
                .expect("the armature root");
            root["translation"] = serde_json::json!([0.0, 0.1, 0.0]);
        });
        refused_with(&glb, &contract, "is not an identity transform");
    }

    #[test]
    fn inverse_binds_are_finite() {
        let (glb, _) = committed();
        let skin = json_of(&glb)["skins"][0]["inverseBindMatrices"]
            .as_u64()
            .expect("inverse binds") as usize;
        let (glb, contract) = with_element(skin, 5, &f32::NAN.to_le_bytes());
        refused_with(&glb, &contract, "is not finite");
    }

    #[test]
    fn the_glb_carries_no_animation() {
        let (glb, contract) = with_json(|json| {
            json["animations"] = serde_json::json!([{"channels": [], "samplers": []}]);
        });
        refused_with(&glb, &contract, "may not use animations");
    }

    #[test]
    fn indices_name_the_primitives_vertices() {
        let (glb, _) = committed();
        let indices = json_of(&glb)["meshes"][0]["primitives"][0]["indices"]
            .as_u64()
            .expect("indices") as usize;
        let (glb, contract) = with_element(indices, 0, &u16::MAX.to_le_bytes());
        refused_with(&glb, &contract, "is past its");
    }

    #[test]
    fn weights_come_with_joints_of_the_skin() {
        let (glb, contract) = with_json(|json| {
            json["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("JOINTS_0");
        });
        refused_with(&glb, &contract, "primitive has no JOINTS_0");
        let (glb, _) = committed();
        let joints = json_of(&glb)["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]
            .as_u64()
            .expect("joints") as usize;
        let (glb, contract) = with_element(joints, 0, &[200]);
        refused_with(&glb, &contract, "is past the skin's 51 joints");
    }

    #[test]
    fn an_accessor_stays_inside_its_buffer_view() {
        let (glb, _) = committed();
        let json = json_of(&glb);
        let skin = json["skins"][0]["inverseBindMatrices"]
            .as_u64()
            .expect("binds") as usize;
        let view = json["accessors"][skin]["bufferView"]
            .as_u64()
            .expect("view") as usize;
        let (glb, contract) = with_json(|json| {
            let length = json["bufferViews"][view]["byteLength"]
                .as_u64()
                .expect("length");
            json["bufferViews"][view]["byteLength"] = (length - 64).into();
        });
        refused_with(&glb, &contract, "overruns its buffer view");
    }

    #[test]
    fn the_rest_transforms_compose_to_the_inverse_binds() {
        let (glb, contract) = committed();
        let athlete = read_athlete(&glb, &contract).expect("athlete");
        let mut joints = athlete.joints;
        // Move one joint's rest: its binding no longer matches the GLB's skin.
        let forearm = athlete.bones[BoneRole::LeftForearm.index()];
        joints[forearm].translation[1] += 0.01;
        assert!(matches!(
            check_inverse_binds(&joints),
            Err(AthleteError::Skin(_))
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
