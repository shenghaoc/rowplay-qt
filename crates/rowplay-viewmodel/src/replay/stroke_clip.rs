// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg reference strokes, read from the athlete GLB and sampled by
//! cycle position and stroke distance (ADR 0022).
//!
//! `tools/blender/skierg_stroke.py` authors one double-poling cycle for
//! each stroke distance. Each cycle is a glTF animation with the name
//! `SKIERG_STROKE` and its distance (`SkiErgStroke 8.0 m`). It has a
//! rotation channel for each of the 19 semantic joints and a translation
//! channel for the hips, on one `LINEAR` sampler input. The input times
//! are the cycle position, and the last sample repeats the first. The
//! `extras` hold the stroke distance and the pole pivot in each hand at
//! each sample.
//!
//! Qt does not play the clips: `build.rs` removes animations from the
//! balsam components. [`StrokeClips`] blends the two clips adjacent to the
//! stroke distance. Out of the clip range, the nearest clip applies alone
//! and the tip slips on the snow (`body::stroke`).

use serde::{Deserialize, Serialize};

use gltf::accessor::{DataType, Dimensions};
use gltf::animation::{Interpolation, Property};

use glam::{DQuat, DVec3};

use super::athlete::BoneRole;
use super::glb::{Glb, dense};
use strum::{EnumCount as _, VariantArray as _};

/// The name prefix of each stroke animation in the athlete GLB.
pub(crate) const SKIERG_STROKE: &str = "SkiErgStroke";

/// The extras key of the stroke distance (m).
const STROKE_METERS: &str = "rowplayStrokeMeters";

const BONES: usize = BoneRole::COUNT;

/// The `f32` rounding tolerance between the last sample and the first, as
/// a rotation (radians) or a translation (m).
const PERIODIC: f64 = 1e-5;

/// The tolerance on the norm of a stored rotation.
const UNIT: f64 = 1e-5;

/// One stroke cycle: the bone rotations and the hips translation at cycle
/// positions from 0 to 1, each relative to its parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedClip")]
pub struct StrokeClip {
    meters: f64,
    times: Vec<f64>,
    rotations: Vec<[DQuat; BONES]>,
    hips: Vec<DVec3>,
    pivots: Vec<[f64; 2]>,
}

/// A stored [`StrokeClip`] before validation.
#[derive(Deserialize)]
struct UncheckedClip {
    meters: f64,
    times: Vec<f64>,
    rotations: Vec<[DQuat; BONES]>,
    hips: Vec<DVec3>,
    pivots: Vec<[f64; 2]>,
}

impl TryFrom<UncheckedClip> for StrokeClip {
    type Error = String;

    fn try_from(clip: UncheckedClip) -> Result<Self, String> {
        let clip = StrokeClip {
            meters: clip.meters,
            times: clip.times,
            rotations: clip.rotations,
            hips: clip.hips,
            pivots: clip.pivots,
        };
        clip.validate()?;
        Ok(clip)
    }
}

/// The extras key of the pivot of the pole in each hand.
const POLE_PIVOT: &str = "rowplayPolePivot";

/// The clip at one cycle position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipSample {
    /// The rotation of each bone as a quaternion `x, y, z, w`, in the order
    /// of [`BoneRole::VARIANTS`].
    pub rotations: [DQuat; BONES],
    /// The translation of the hips in the rig frame (m).
    pub hips: DVec3,
    /// The pole pivot in each hand (left, right), in radians.
    pub pivots: [f64; 2],
}

impl StrokeClip {
    /// Validates the clip:
    /// - The distance is positive.
    /// - Two or more samples have times that increase from 0 to 1.
    /// - All values are finite and the rotations are unit.
    /// - The last sample equals the first.
    fn validate(&self) -> Result<(), String> {
        if !(self.meters.is_finite() && self.meters > 0.0) {
            return Err(format!(
                "has no positive distance a stroke: {}",
                self.meters
            ));
        }
        let times = &self.times;
        if times.len() < 2
            || times.iter().any(|time| !time.is_finite())
            || times.first() != Some(&0.0)
            || times.last() != Some(&1.0)
            || times.windows(2).any(|pair| pair[1] <= pair[0])
        {
            return Err("needs two samples or more, at times that rise from 0 to 1".to_owned());
        }
        if [self.rotations.len(), self.hips.len(), self.pivots.len()] != [times.len(); 3] {
            return Err("its outputs and its times differ in count".to_owned());
        }
        for rotations in &self.rotations {
            for (role, q) in BoneRole::VARIANTS.iter().copied().zip(rotations) {
                let norm = q.length();
                if !norm.is_finite() || (norm - 1.0).abs() > UNIT {
                    return Err(format!(
                        "{} has a rotation of norm {norm}, not 1",
                        role.joint_name()
                    ));
                }
            }
        }
        if !self.hips.iter().all(|hips| hips.is_finite())
            || self.pivots.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("holds a value that is not finite".to_owned());
        }
        let (first, last) = (0, times.len() - 1);
        for &role in BoneRole::VARIANTS {
            let angle = angle_between(
                self.rotations[first][role.index()],
                self.rotations[last][role.index()],
            );
            if angle > PERIODIC {
                return Err(format!(
                    "does not close: {}'s last rotation is {angle} rad from its first",
                    role.joint_name()
                ));
            }
        }
        if self.hips[first].distance(self.hips[last]) > PERIODIC {
            return Err(
                "does not close: the hips' last translation differs from the first".to_owned(),
            );
        }
        if (0..2).any(|side| (self.pivots[first][side] - self.pivots[last][side]).abs() > PERIODIC)
        {
            return Err(format!(
                "does not close: {POLE_PIVOT}'s last value differs from its first"
            ));
        }
        Ok(())
    }

    /// Reads one stroke animation.
    ///
    /// # Errors
    /// Returns an error for an incorrect channel set, a sampler that is
    /// not `LINEAR` on the shared input, incorrect extras or a clip that
    /// [`Self::validate`] refuses.
    fn read(glb: &Glb, animation: &gltf::Animation<'_>) -> Result<Self, String> {
        let mut input = None;
        let mut channels: [Option<Vec<DQuat>>; BONES] = [const { None }; BONES];
        let mut hips = None;
        for channel in animation.channels() {
            let node = channel.target().node();
            let name = node.name().unwrap_or("");
            let role = BoneRole::VARIANTS
                .iter()
                .copied()
                .find(|role| role.joint_name() == name)
                .ok_or_else(|| format!("animates {name:?}, which plays no bone role"))?;
            let sampler = channel.sampler();
            if sampler.interpolation() != Interpolation::Linear {
                return Err(format!("{name}'s sampler is not LINEAR"));
            }
            let at = sampler.input().index();
            if *input.get_or_insert(at) != at {
                return Err(format!("{name}'s sampler has its own input"));
            }
            let property = channel.target().property();
            match (property, role) {
                (Property::Rotation, _) => {
                    let values = floats(glb, &sampler.output(), Dimensions::Vec4, name)?;
                    let values: Vec<DQuat> = values
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .copied()
                        .map(DQuat::from_array)
                        .collect();
                    if channels[role.index()].replace(values).is_some() {
                        return Err(format!("{name}'s rotation is animated twice"));
                    }
                }
                (Property::Translation, BoneRole::Hips) => {
                    let values = floats(glb, &sampler.output(), Dimensions::Vec3, name)?;
                    if hips
                        .replace(
                            values
                                .as_chunks::<3>()
                                .0
                                .iter()
                                .copied()
                                .map(DVec3::from_array)
                                .collect::<Vec<_>>(),
                        )
                        .is_some()
                    {
                        return Err(format!("{name}'s translation is animated twice"));
                    }
                }
                (property, _) => {
                    return Err(format!(
                        "animates {name}'s {property:?}; only the bones' rotations and the hips' translation are read"
                    ));
                }
            }
        }
        let input = input.ok_or("has no channel")?;
        let accessor = glb
            .document
            .accessors()
            .nth(input)
            .ok_or("names an input that is not an accessor")?;
        let times = floats(glb, &accessor, Dimensions::Scalar, "the input")?;
        let hips = hips.ok_or("does not animate the hips' translation")?;
        let mut per_role = Vec::with_capacity(BONES);
        for &role in BoneRole::VARIANTS {
            let values = channels[role.index()]
                .take()
                .ok_or_else(|| format!("does not animate {}'s rotation", role.joint_name()))?;
            per_role.push(values);
        }
        if hips.len() != times.len() || per_role.iter().any(|values| values.len() != times.len()) {
            return Err("its outputs and its times differ in count".to_owned());
        }
        let rotations: Vec<[DQuat; BONES]> = (0..times.len())
            .map(|k| std::array::from_fn(|bone| per_role[bone][k]))
            .collect();
        let extras = super::glb::extras(animation.extras())
            .map_err(|error| format!("its extras: {error}"))?;
        let meters = extras
            .get(STROKE_METERS)
            .and_then(serde_json::Value::as_f64)
            .filter(|meters| meters.is_finite() && *meters > 0.0)
            .ok_or_else(|| format!("its extras carry no positive {STROKE_METERS}"))?;
        let table = extras
            .get(POLE_PIVOT)
            .ok_or_else(|| format!("its extras carry no {POLE_PIVOT}"))?;
        let side = |name: &str| -> Result<Vec<f64>, String> {
            let values = table
                .get(name)
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("{POLE_PIVOT} has no {name} list"))?;
            let values: Option<Vec<f64>> = values
                .iter()
                .map(|v| v.as_f64().filter(|v| v.is_finite()))
                .collect();
            let values = values.ok_or_else(|| {
                format!("{POLE_PIVOT}.{name} holds a value that is not a finite number")
            })?;
            if values.len() != times.len() {
                return Err(format!(
                    "{POLE_PIVOT}.{name} has {} values for {} times",
                    values.len(),
                    times.len()
                ));
            }
            Ok(values)
        };
        let (left, right) = (side("left")?, side("right")?);
        let pivots = left.into_iter().zip(right).map(|(l, r)| [l, r]).collect();
        let mut clip = StrokeClip::try_from(UncheckedClip {
            meters,
            times,
            rotations,
            hips,
            pivots,
        })?;
        // Normalise the `float32` rotations to `f64` precision.
        for q in clip.rotations.iter_mut().flatten() {
            *q /= q.length();
        }
        Ok(clip)
    }

    /// Returns the stroke distance of the clip (m).
    #[must_use]
    pub fn meters(&self) -> f64 {
        self.meters
    }

    /// Returns the number of samples.
    #[must_use]
    pub fn len(&self) -> usize {
        self.times.len()
    }

    /// Returns `true` if the clip has no samples.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// Returns the sample times.
    #[must_use]
    pub fn times(&self) -> &[f64] {
        &self.times
    }

    /// Returns the two samples adjacent to `position` and the fraction
    /// between them. `position` wraps into 0..1 and a NaN reads as 0.
    #[must_use]
    pub(crate) fn bracket(&self, position: f64) -> (usize, usize, f64) {
        let position = if position.is_finite() {
            position.rem_euclid(1.0)
        } else {
            0.0
        };
        let after = self
            .times
            .partition_point(|&time| time <= position)
            .clamp(1, self.times.len() - 1);
        let before = after - 1;
        let span = self.times[after] - self.times[before];
        (
            before,
            after,
            ((position - self.times[before]) / span).clamp(0.0, 1.0),
        )
    }

    /// Returns the clip at `position` (wrapped into 0..1).
    #[must_use]
    pub fn sample(&self, position: f64) -> ClipSample {
        let (before, after, f) = self.bracket(position);
        let (a, b) = (&self.rotations[before], &self.rotations[after]);
        ClipSample {
            rotations: std::array::from_fn(|bone| a[bone].slerp(b[bone], f).normalize()),
            hips: self.hips[before] + (self.hips[after] - self.hips[before]) * f,
            pivots: std::array::from_fn(|k| {
                self.pivots[before][k] + (self.pivots[after][k] - self.pivots[before][k]) * f
            }),
        }
    }

    /// Returns the stored sample `k`, without a wrap.
    ///
    /// # Panics
    /// Panics if `k` is not less than [`Self::len`].
    #[must_use]
    pub fn key(&self, k: usize) -> ClipSample {
        ClipSample {
            rotations: self.rotations[k],
            hips: self.hips[k],
            pivots: self.pivots[k],
        }
    }

    /// Returns the pivots (left, right) of each sample, in radians.
    #[must_use]
    pub fn pivots(&self) -> &[[f64; 2]] {
        &self.pivots
    }
}

/// The SkiErg reference strokes in the order of increasing distance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedClips")]
pub struct StrokeClips {
    clips: Vec<StrokeClip>,
}

/// A stored [`StrokeClips`] before validation.
#[derive(Deserialize)]
struct UncheckedClips {
    clips: Vec<StrokeClip>,
}

impl TryFrom<UncheckedClips> for StrokeClips {
    type Error = String;

    fn try_from(clips: UncheckedClips) -> Result<Self, String> {
        let clips = StrokeClips { clips: clips.clips };
        clips.validate()?;
        Ok(clips)
    }
}

/// The position of a stroke distance in the clips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blend {
    /// The clip at or below the distance.
    pub lower: usize,
    /// The clip at or above the distance.
    pub upper: usize,
    /// The weight of the upper clip, 0 to 1.
    pub weight: f64,
    /// The stroke distance clamped to the clip range (m).
    pub meters: f64,
}

impl StrokeClips {
    /// Validates that there is a clip and that the distances strictly
    /// increase.
    fn validate(&self) -> Result<(), String> {
        if self.clips.is_empty() {
            return Err(format!("carries no {SKIERG_STROKE} animation"));
        }
        if self
            .clips
            .windows(2)
            .any(|pair| pair[1].meters <= pair[0].meters)
        {
            return Err("its clips' distances a stroke do not strictly rise".to_owned());
        }
        Ok(())
    }

    /// Reads each animation of the GLB as a stroke clip.
    ///
    /// # Errors
    /// Returns an error if there is no animation, a name without the
    /// [`SKIERG_STROKE`] prefix, a duplicate distance or an invalid clip.
    pub(crate) fn read(glb: &Glb) -> Result<Self, String> {
        let mut clips = Vec::new();
        for animation in glb.document.animations() {
            let name = animation.name().unwrap_or("");
            if !name.starts_with(SKIERG_STROKE) {
                return Err(format!("animation {name:?} is not a {SKIERG_STROKE}"));
            }
            clips.push(
                StrokeClip::read(glb, &animation).map_err(|error| format!("{name} {error}"))?,
            );
        }
        clips.sort_by(|a, b| a.meters.total_cmp(&b.meters));
        StrokeClips::try_from(UncheckedClips { clips })
    }

    /// Returns the clips.
    #[must_use]
    pub fn clips(&self) -> &[StrokeClip] {
        &self.clips
    }

    /// Returns the position of `stroke_meters` in the clips. A distance
    /// that is out of range or not finite uses the nearest clip alone.
    #[must_use]
    pub fn blend(&self, stroke_meters: f64) -> Blend {
        let last = self.clips.len() - 1;
        let (least, most) = (self.clips[0].meters, self.clips[last].meters);
        let meters = if stroke_meters.is_finite() {
            stroke_meters.clamp(least, most)
        } else {
            least
        };
        let upper = self
            .clips
            .partition_point(|clip| clip.meters < meters)
            .min(last);
        if upper == 0 || self.clips[upper].meters == meters {
            return Blend {
                lower: upper,
                upper,
                weight: 0.0,
                meters,
            };
        }
        let lower = upper - 1;
        let (a, b) = (self.clips[lower].meters, self.clips[upper].meters);
        Blend {
            lower,
            upper,
            weight: (meters - a) / (b - a),
            meters,
        }
    }

    /// Returns the blend of the two clips at `position`.
    #[must_use]
    pub fn sample(&self, position: f64, blend: &Blend) -> ClipSample {
        let a = self.clips[blend.lower].sample(position);
        if blend.lower == blend.upper {
            return a;
        }
        let b = self.clips[blend.upper].sample(position);
        let f = blend.weight;
        ClipSample {
            rotations: std::array::from_fn(|bone| {
                a.rotations[bone].slerp(b.rotations[bone], f).normalize()
            }),
            hips: a.hips + (b.hips - a.hips) * f,
            pivots: std::array::from_fn(|k| a.pivots[k] + (b.pivots[k] - a.pivots[k]) * f),
        }
    }
}

/// Reads a dense `float32` accessor as finite `f64` values.
fn floats(
    glb: &Glb,
    accessor: &gltf::Accessor<'_>,
    dimensions: Dimensions,
    what: &str,
) -> Result<Vec<f64>, String> {
    if accessor.dimensions() != dimensions
        || accessor.data_type() != DataType::F32
        || accessor.normalized()
    {
        return Err(format!("{what}'s values are not float32 {dimensions:?}"));
    }
    let values = dense(glb, accessor)
        .map_err(|error| format!("{what}: {error}"))?
        .floats()
        .ok_or_else(|| format!("{what}'s values are not float32"))?;
    if values.iter().any(|v| !v.is_finite()) {
        return Err(format!("{what} holds a value that is not finite"));
    }
    Ok(values.into_iter().map(f64::from).collect())
}

/// Returns the angle between two unit rotations on the shorter arc, in
/// radians. `atan2` stays accurate where `acos` of the dot product loses
/// half its digits.
fn angle_between(a: DQuat, b: DQuat) -> f64 {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    2.0 * (a - b).length().atan2((a + b).length())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rounding tolerance.
    const EXACT: f64 = 1e-12;

    fn turn_z(angle: f64) -> DQuat {
        let half = angle / 2.0;
        DQuat::from_xyzw(0.0, 0.0, half.sin(), half.cos())
    }

    #[test]
    fn slerp_turns_at_an_even_rate_along_the_shorter_arc() {
        // The result is 30 degrees for each sign of the stored end.
        let a = turn_z(0.0);
        let b = turn_z(std::f64::consts::FRAC_PI_2);
        let flipped = -b;
        for end in [b, flipped] {
            let q = a.slerp(end, 1.0 / 3.0).normalize();
            let expected = turn_z(std::f64::consts::FRAC_PI_6);
            assert!(angle_between(q, expected) < EXACT, "{q:?}");
        }
    }

    #[test]
    fn a_sample_between_two_stored_ones_interpolates_both_channels() {
        let mut clip = StrokeClip {
            meters: 8.0,
            times: vec![0.0, 0.5, 1.0],
            rotations: vec![[DQuat::IDENTITY; BONES]; 3],
            hips: vec![DVec3::Y, DVec3::new(0.0, 1.0, 0.2), DVec3::Y],
            pivots: vec![[0.0; 2]; 3],
        };
        clip.rotations[1][0] = turn_z(0.4);
        let at = clip.sample(0.25);
        assert!(angle_between(at.rotations[0], turn_z(0.2)) < EXACT);
        assert!((at.hips[2] - 0.1).abs() < EXACT);
        assert_eq!(clip.sample(1.25), at);
        assert_eq!(clip.sample(-0.75), at);
    }

    /// Returns `true` if `T` refuses `value` with a reason that contains
    /// `needle`.
    fn refused<T: serde::de::DeserializeOwned>(value: &serde_json::Value, needle: &str) {
        match serde_json::from_value::<T>(value.clone()) {
            Err(error) => assert!(error.to_string().contains(needle), "{needle}: {error}"),
            Ok(_) => panic!("accepted what should fail with {needle:?}"),
        }
    }

    #[test]
    fn a_clip_that_breaks_a_rule_does_not_deserialize() {
        let mut clip = constant(8.0, 0.0, 1.0, 0.0);
        clip.times = vec![0.0, 0.5, 1.0];
        clip.rotations = vec![clip.rotations[0]; 3];
        clip.hips = vec![clip.hips[0]; 3];
        clip.pivots = vec![clip.pivots[0]; 3];
        let good = serde_json::to_value(&clip).expect("serialize");
        assert_eq!(
            serde_json::from_value::<StrokeClip>(good.clone()).expect("a clip"),
            clip
        );
        let broken = |field: &str, value: serde_json::Value| {
            let mut broken = good.clone();
            broken[field] = value;
            broken
        };
        let sample = |field: &str, k: usize, value: serde_json::Value| {
            let mut edited = good.clone();
            edited[field][k] = value;
            edited
        };
        let one_sample = |field: &str| broken(field, serde_json::json!([good[field][0]]));
        let rise = "rise from 0 to 1";
        let count = "differ in count";
        for kept in [0, 1] {
            let mut short = good.clone();
            for field in ["times", "rotations", "hips", "pivots"] {
                let samples = short[field].as_array_mut().expect("samples");
                samples.truncate(kept);
            }
            refused::<StrokeClip>(&short, rise);
        }
        // A late start, an early end, a repeated time and two swapped times.
        for times in [
            [0.1, 0.5, 1.0],
            [0.0, 0.5, 0.9],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.5],
        ] {
            refused::<StrokeClip>(&broken("times", serde_json::json!(times)), rise);
        }
        for field in ["rotations", "hips", "pivots"] {
            refused::<StrokeClip>(&one_sample(field), count);
        }
        let mut twice = good["rotations"][1].clone();
        twice[0] = serde_json::json!([0.0, 0.0, 0.0, 3.0]);
        refused::<StrokeClip>(&sample("rotations", 1, twice), "rotation of norm 3");
        let mut turned = good["rotations"][2].clone();
        turned[0] = serde_json::json!(turn_z(0.1));
        refused::<StrokeClip>(&sample("rotations", 2, turned), "does not close");
        let mut off = good["hips"][0].clone();
        off[1] = serde_json::json!(off[1].as_f64().expect("a height") + 0.3);
        refused::<StrokeClip>(&sample("hips", 2, off), "does not close");
        refused::<StrokeClip>(
            &sample("pivots", 2, serde_json::json!([0.1, 0.0])),
            "does not close",
        );
        refused::<StrokeClip>(
            &broken("meters", serde_json::json!(0.0)),
            "positive distance",
        );
    }

    #[test]
    fn a_blend_space_out_of_order_or_empty_does_not_deserialize() {
        refused::<StrokeClips>(&serde_json::json!({"clips": []}), "carries no");
        for meters in [[8.0, 6.0], [8.0, 8.0]] {
            let clips = StrokeClips {
                clips: meters.map(|at| constant(at, 0.0, 1.0, 0.0)).to_vec(),
            };
            let value = serde_json::to_value(&clips).expect("serialize");
            refused::<StrokeClips>(&value, "do not strictly rise");
        }
        let one = StrokeClips {
            clips: vec![constant(8.0, 0.0, 1.0, 0.0)],
        };
        let text = serde_json::to_string(&one).expect("serialize");
        assert_eq!(
            serde_json::from_str::<StrokeClips>(&text).expect("deserialize"),
            one
        );
    }

    #[test]
    fn a_key_is_the_stored_sample_the_closing_one_included() {
        let mut clip = constant(8.0, 0.0, 1.0, 0.0);
        clip.pivots[1] = [0.1; 2];
        // Time 1 is position 0 for `sample` and the second key for `key`.
        assert_eq!(clip.sample(1.0).pivots, [0.0; 2]);
        assert_eq!(clip.key(1).pivots, [0.1; 2]);
        assert_eq!(clip.key(0), clip.sample(0.0));
    }

    fn constant(meters: f64, angle: f64, height: f64, pivot: f64) -> StrokeClip {
        StrokeClip {
            meters,
            times: vec![0.0, 1.0],
            rotations: vec![[turn_z(angle); BONES]; 2],
            hips: vec![DVec3::new(0.0, height, 0.0); 2],
            pivots: vec![[pivot; 2]; 2],
        }
    }

    #[test]
    fn a_distance_between_two_clips_blends_them_and_one_outside_takes_the_nearest() {
        let clips = StrokeClips {
            clips: vec![constant(6.0, 0.0, 1.0, 0.0), constant(8.0, 0.4, 1.2, 0.2)],
        };
        let blend = clips.blend(7.0);
        assert_eq!((blend.lower, blend.upper), (0, 1));
        assert!((blend.weight - 0.5).abs() < EXACT && (blend.meters - 7.0).abs() < EXACT);
        let at = clips.sample(0.3, &blend);
        assert!(angle_between(at.rotations[3], turn_z(0.2)) < EXACT);
        assert!((at.hips[1] - 1.1).abs() < EXACT);
        assert!((at.pivots[1] - 0.1).abs() < EXACT);
        assert!((clips.blend(7.5).weight - 0.75).abs() < EXACT);
        // Out of the range, the nearest clip applies alone.
        for (meters, clip, at_meters) in [
            (5.0, 0, 6.0),
            (2.2, 0, 6.0),
            (9.5, 1, 8.0),
            (8.0, 1, 8.0),
            (f64::NAN, 0, 6.0),
        ] {
            let nearest = clips.blend(meters);
            assert_eq!((nearest.lower, nearest.upper), (clip, clip), "{meters}");
            assert!((nearest.meters - at_meters).abs() < EXACT, "{meters}");
        }
    }
}
