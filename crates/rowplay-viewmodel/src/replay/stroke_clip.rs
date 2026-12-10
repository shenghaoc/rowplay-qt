// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg's reference strokes, read from the athlete's GLB and sampled
//! by the stroke's cycle position and its distance (ADR 0022, the
//! reference clips).
//!
//! `tools/blender/skierg_stroke.py` authors one cycle of double poling on
//! the athlete's rig for each of a few distances a stroke, and the exporter
//! writes each as its own glTF animation, named [`SKIERG_STROKE`] and its
//! distance (`SkiErgStroke 8.0 m`): a rotation channel on each of the 19
//! semantic joints and a translation channel on the hips, all on one
//! `LINEAR` sampler input. The input's times are the cycle position, 0
//! (the plant) to 1 (the next plant), and the last sample repeats the
//! first.
//!
//! Each animation's `extras` carry what no channel can:
//! - `rowplayStrokeMeters`: the distance a stroke the clip is authored for.
//!   Its tip glides that distance times the poling share in contact, as the
//!   replay's tip does.
//! - `rowplayPolePivot`: the pole's pivot in each closed hand at every
//!   sample (radians, `left` and `right`, one value per input time), which
//!   the IK layer reads with the hands' pivot ranges
//!   (`grip::ski_pole_pivot`).
//!
//! Rust samples them; Qt never plays them (`build.rs` strips animations
//! from the balsam components). A clip's sample is a pure function of the
//! position: the two samples either side are interpolated as glTF's
//! `LINEAR` asks, a spherical linear interpolation for a rotation and a
//! linear one for the translation (glTF 2.0, "Animations",
//! "Interpolation"). [`StrokeClips`] is the blend space over the distance:
//! a stroke's distance picks the two clips either side of it, and their
//! samples are interpolated the same way, by where the distance lies
//! between theirs ([`Blend`]). Outside the clips' range the nearest clip
//! is used alone, and the tip slips on the snow by the difference
//! (`body::stroke`).
//!
//! A clip and a blend space keep their rules however they are made: the
//! GLB reader and deserialization build them through the same checks.

use serde::{Deserialize, Serialize};

use gltf::accessor::{DataType, Dimensions};
use gltf::animation::{Interpolation, Property};

use super::athlete::BoneRole;
use super::glb::{Glb, dense};

/// The start of every stroke animation's name in the athlete's GLB.
pub const SKIERG_STROKE: &str = "SkiErgStroke";

/// The extras key of a clip's distance a stroke, metres.
const STROKE_METERS: &str = "rowplayStrokeMeters";

/// The bones the clip poses.
const BONES: usize = BoneRole::ALL.len();

/// How far the last sample may lie from the first, as a rotation (radians)
/// or a translation (metres): `f32` rounding of the same pose, written
/// twice.
const PERIODIC: f64 = 1e-5;

/// How far a stored rotation's norm may lie from 1: `f32` rounding.
const UNIT: f64 = 1e-5;

/// One cycle of the stroke: the rotations of the 19 semantic bones and the
/// hips' translation, each relative to its parent as glTF stores them, at
/// increasing cycle positions from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedClip")]
pub struct StrokeClip {
    meters: f64,
    times: Vec<f64>,
    rotations: Vec<[[f64; 4]; BONES]>,
    hips: Vec<[f64; 3]>,
    pivots: Vec<[f64; 2]>,
}

/// A [`StrokeClip`] as it is stored, before its rules are checked.
#[derive(Deserialize)]
struct UncheckedClip {
    meters: f64,
    times: Vec<f64>,
    rotations: Vec<[[f64; 4]; BONES]>,
    hips: Vec<[f64; 3]>,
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

/// The extras key of the pole's pivot in each hand.
const POLE_PIVOT: &str = "rowplayPolePivot";

/// The clip at one cycle position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipSample {
    /// Each bone's rotation relative to its parent, quaternion `x, y, z,
    /// w`, in [`BoneRole::ALL`] order.
    pub rotations: [[f64; 4]; BONES],
    /// The hips' translation, the rig's frame, metres.
    pub hips: [f64; 3],
    /// The pole's pivot in each hand (left, right), radians.
    pub pivots: [f64; 2],
}

impl StrokeClip {
    /// The rules every clip keeps: a positive distance; two samples or more,
    /// at times that rise from 0 to 1; one rotation set, hips translation
    /// and pivot pair a sample, all finite and the rotations unit; and a
    /// last sample that closes the cycle on the first.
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
            for (role, q) in BoneRole::ALL.into_iter().zip(rotations) {
                let norm = q.iter().map(|v| v * v).sum::<f64>().sqrt();
                if !norm.is_finite() || (norm - 1.0).abs() > UNIT {
                    return Err(format!(
                        "{} has a rotation of norm {norm}, not 1",
                        role.joint_name()
                    ));
                }
            }
        }
        if self
            .hips
            .iter()
            .flatten()
            .chain(self.pivots.iter().flatten())
            .any(|value| !value.is_finite())
        {
            return Err("holds a value that is not finite".to_owned());
        }
        let (first, last) = (0, times.len() - 1);
        for role in BoneRole::ALL {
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
        if distance(self.hips[first], self.hips[last]) > PERIODIC {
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

    /// Read one stroke animation.
    ///
    /// # Errors
    /// A missing or extra channel, a sampler that is not `LINEAR` or does
    /// not share the one input, extras without a positive distance and a
    /// pivot per sample, or a clip [`Self::validate`] refuses.
    fn read(glb: &Glb, animation: &gltf::Animation<'_>) -> Result<Self, String> {
        let mut input = None;
        let mut channels: [Option<Vec<[f64; 4]>>; BONES] = [const { None }; BONES];
        let mut hips = None;
        for channel in animation.channels() {
            let node = channel.target().node();
            let name = node.name().unwrap_or("");
            let role = BoneRole::ALL
                .into_iter()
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
                    let values: Vec<[f64; 4]> = values.as_chunks::<4>().0.to_vec();
                    if channels[role.index()].replace(values).is_some() {
                        return Err(format!("{name}'s rotation is animated twice"));
                    }
                }
                (Property::Translation, BoneRole::Hips) => {
                    let values = floats(glb, &sampler.output(), Dimensions::Vec3, name)?;
                    if hips.replace(values.as_chunks::<3>().0.to_vec()).is_some() {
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
        for role in BoneRole::ALL {
            let values = channels[role.index()]
                .take()
                .ok_or_else(|| format!("does not animate {}'s rotation", role.joint_name()))?;
            per_role.push(values);
        }
        if hips.len() != times.len() || per_role.iter().any(|values| values.len() != times.len()) {
            return Err("its outputs and its times differ in count".to_owned());
        }
        let rotations: Vec<[[f64; 4]; BONES]> = (0..times.len())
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
        // The checked rotations are unit to `float32`; make them so to `f64`.
        for q in clip.rotations.iter_mut().flatten() {
            let norm = q.iter().map(|v| v * v).sum::<f64>().sqrt();
            *q = q.map(|v| v / norm);
        }
        Ok(clip)
    }

    /// The distance a stroke the clip is authored for, metres.
    #[must_use]
    pub fn meters(&self) -> f64 {
        self.meters
    }

    /// The number of samples, the closing one included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.times.len()
    }

    /// Whether the clip has no samples (never, once read).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// The sample times, rising from 0 to 1.
    #[must_use]
    pub fn times(&self) -> &[f64] {
        &self.times
    }

    /// The samples either side of the cycle position `position` (wrapped
    /// into 0..1; not a number reads as 0) and how far it lies from the
    /// first toward the second.
    #[must_use]
    pub fn bracket(&self, position: f64) -> (usize, usize, f64) {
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

    /// The clip at `position`, the cycle position (wrapped into 0..1).
    #[must_use]
    pub fn sample(&self, position: f64) -> ClipSample {
        let (before, after, f) = self.bracket(position);
        let (a, b) = (&self.rotations[before], &self.rotations[after]);
        ClipSample {
            rotations: std::array::from_fn(|bone| slerp(a[bone], b[bone], f)),
            hips: std::array::from_fn(|k| {
                self.hips[before][k] + (self.hips[after][k] - self.hips[before][k]) * f
            }),
            pivots: std::array::from_fn(|k| {
                self.pivots[before][k] + (self.pivots[after][k] - self.pivots[before][k]) * f
            }),
        }
    }

    /// The stored sample `k`, as it is: the closing one too, which
    /// [`Self::sample`] at its time 1 wraps to the first.
    ///
    /// # Panics
    /// If `k` is not below [`Self::len`].
    #[must_use]
    pub fn key(&self, k: usize) -> ClipSample {
        ClipSample {
            rotations: self.rotations[k],
            hips: self.hips[k],
            pivots: self.pivots[k],
        }
    }

    /// Every sample's pivots (left, right), radians.
    #[must_use]
    pub fn pivots(&self) -> &[[f64; 2]] {
        &self.pivots
    }
}

/// The SkiErg's reference strokes, one a distance a stroke, in rising
/// order: the blend space [`StrokeClips::blend`] samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedClips")]
pub struct StrokeClips {
    clips: Vec<StrokeClip>,
}

/// A [`StrokeClips`] as it is stored, before its rules are checked.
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

/// Where a stroke's distance lies among the clips: the two either side
/// and the upper one's weight, and the distance the blend is authored for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blend {
    /// The clip below (or at) the distance.
    pub lower: usize,
    /// The clip above (or at) the distance.
    pub upper: usize,
    /// The upper clip's weight, 0 to 1.
    pub weight: f64,
    /// The distance a stroke the blend glides the tip by: the stroke's own,
    /// clamped to the clips' range, metres.
    pub meters: f64,
}

impl StrokeClips {
    /// The rules every blend space keeps: one clip or more, in strictly
    /// rising distance, which [`Self::blend`] searches.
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

    /// Read every animation of the GLB as a stroke clip.
    ///
    /// # Errors
    /// No animation, an animation whose name does not start with
    /// [`SKIERG_STROKE`], a clip [`StrokeClip::read`] refuses, or two clips
    /// at the same distance.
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

    /// The clips, in rising distance.
    #[must_use]
    pub fn clips(&self) -> &[StrokeClip] {
        &self.clips
    }

    /// Where `stroke_meters` lies among the clips. A distance outside
    /// their range, or one that is not finite, takes the nearest end's
    /// clip alone.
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

    /// The blend at `position`, the cycle position: the two clips' samples
    /// interpolated by the blend's weight, rotations by spherical linear
    /// interpolation.
    #[must_use]
    pub fn sample(&self, position: f64, blend: &Blend) -> ClipSample {
        let a = self.clips[blend.lower].sample(position);
        if blend.lower == blend.upper {
            return a;
        }
        let b = self.clips[blend.upper].sample(position);
        let f = blend.weight;
        ClipSample {
            rotations: std::array::from_fn(|bone| slerp(a.rotations[bone], b.rotations[bone], f)),
            hips: std::array::from_fn(|k| a.hips[k] + (b.hips[k] - a.hips[k]) * f),
            pivots: std::array::from_fn(|k| a.pivots[k] + (b.pivots[k] - a.pivots[k]) * f),
        }
    }
}

/// A dense `float32` accessor of `dimensions`, widened to `f64`, every value
/// finite.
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

/// The angle between two unit rotations, radians, on the shorter arc:
/// `2·atan2(|a − b|, |a + b|)` with `b` on `a`'s side, which stays exact
/// where `acos` of their dot product loses half its digits.
fn angle_between(a: [f64; 4], b: [f64; 4]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let b = if dot < 0.0 { b.map(|v| -v) } else { b };
    let norm = |v: [f64; 4]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let apart: [f64; 4] = std::array::from_fn(|k| a[k] - b[k]);
    let together: [f64; 4] = std::array::from_fn(|k| a[k] + b[k]);
    2.0 * norm(apart).atan2(norm(together))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt()
}

/// Spherical linear interpolation from `a` to `b` by `f`, on the shorter
/// arc, normalised.
pub(super) fn slerp(a: [f64; 4], mut b: [f64; 4], f: f64) -> [f64; 4] {
    let mut dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    if dot < 0.0 {
        b = b.map(|v| -v);
        dot = -dot;
    }
    let (wa, wb) = if dot > 1.0 - 1e-12 {
        (1.0 - f, f)
    } else {
        let theta = dot.min(1.0).acos();
        let sin = theta.sin();
        (((1.0 - f) * theta).sin() / sin, (f * theta).sin() / sin)
    };
    let q: [f64; 4] = std::array::from_fn(|k| wa * a[k] + wb * b[k]);
    let norm = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    q.map(|v| v / norm)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounding only: 1e-12.
    const EXACT: f64 = 1e-12;

    fn turn_z(angle: f64) -> [f64; 4] {
        let half = angle / 2.0;
        [0.0, 0.0, half.sin(), half.cos()]
    }

    #[test]
    fn slerp_turns_at_an_even_rate_along_the_shorter_arc() {
        // A quarter turn about Z, sampled at a third: a twelfth of a turn
        // (30 degrees), whatever the sign the end is stored with.
        let a = turn_z(0.0);
        let b = turn_z(std::f64::consts::FRAC_PI_2);
        let flipped = b.map(|v| -v);
        for end in [b, flipped] {
            let q = slerp(a, end, 1.0 / 3.0);
            let expected = turn_z(std::f64::consts::FRAC_PI_6);
            assert!(angle_between(q, expected) < EXACT, "{q:?}");
        }
    }

    #[test]
    fn a_sample_between_two_stored_ones_interpolates_both_channels() {
        let mut clip = StrokeClip {
            meters: 8.0,
            times: vec![0.0, 0.5, 1.0],
            rotations: vec![[[0.0, 0.0, 0.0, 1.0]; BONES]; 3],
            hips: vec![[0.0, 1.0, 0.0], [0.0, 1.0, 0.2], [0.0, 1.0, 0.0]],
            pivots: vec![[0.0; 2]; 3],
        };
        clip.rotations[1][0] = turn_z(0.4);
        // A quarter of the way from 0 to 0.5: half of 0.5's values.
        let at = clip.sample(0.25);
        assert!(angle_between(at.rotations[0], turn_z(0.2)) < EXACT);
        assert!((at.hips[2] - 0.1).abs() < EXACT);
        // The position wraps: 1.25 is 0.25.
        assert_eq!(clip.sample(1.25), at);
        assert_eq!(clip.sample(-0.75), at);
    }

    /// Whether `value` is refused as a `T`, for a reason holding `needle`.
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
        // No sample and one sample.
        for kept in [0, 1] {
            let mut short = good.clone();
            for field in ["times", "rotations", "hips", "pivots"] {
                let samples = short[field].as_array_mut().expect("samples");
                samples.truncate(kept);
            }
            refused::<StrokeClip>(&short, rise);
        }
        // A late start, an early end, a repeated time and two swapped.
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
        // The closing key 0.3 m off the first.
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
        // Time 1 is position 0 to a sample, and the second key to `key`.
        assert_eq!(clip.sample(1.0).pivots, [0.0; 2]);
        assert_eq!(clip.key(1).pivots, [0.1; 2]);
        assert_eq!(clip.key(0), clip.sample(0.0));
    }

    /// A constant clip at `meters`: every bone turned by `angle` about z,
    /// the hips at height `height`, both pivots at `pivot`.
    fn constant(meters: f64, angle: f64, height: f64, pivot: f64) -> StrokeClip {
        StrokeClip {
            meters,
            times: vec![0.0, 1.0],
            rotations: vec![[turn_z(angle); BONES]; 2],
            hips: vec![[0.0, height, 0.0]; 2],
            pivots: vec![[pivot; 2]; 2],
        }
    }

    #[test]
    fn a_distance_between_two_clips_blends_them_and_one_outside_takes_the_nearest() {
        let clips = StrokeClips {
            clips: vec![constant(6.0, 0.0, 1.0, 0.0), constant(8.0, 0.4, 1.2, 0.2)],
        };
        // 7 m is halfway from 6 to 8: weight 1/2, so a turn of 0.2 rad,
        // a height of 1.1 m and a pivot of 0.1 rad.
        let blend = clips.blend(7.0);
        assert_eq!((blend.lower, blend.upper), (0, 1));
        assert!((blend.weight - 0.5).abs() < EXACT && (blend.meters - 7.0).abs() < EXACT);
        let at = clips.sample(0.3, &blend);
        assert!(angle_between(at.rotations[3], turn_z(0.2)) < EXACT);
        assert!((at.hips[1] - 1.1).abs() < EXACT);
        assert!((at.pivots[1] - 0.1).abs() < EXACT);
        // 7.5 m is three quarters of the way.
        assert!((clips.blend(7.5).weight - 0.75).abs() < EXACT);
        // Outside the range: the nearest clip alone, at its own distance.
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
