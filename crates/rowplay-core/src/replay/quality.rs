// SPDX-License-Identifier: GPL-3.0-or-later
//! The 3D quality tiers of the replay. The source of each
//! budget: `docs/parity-coverage.md`. The Qt scene allocates its particles
//! one time, at the Ultra values.

/// The quality ceiling that the user selects for the 3D replay. The adaptive
/// degradation can go below it, not above it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderQuality {
    /// A 30 fps target and no effects.
    Low,
    /// The default tier.
    Medium,
    /// All effects at 60 fps.
    High,
    /// The maximum budgets.
    Ultra,
}

impl RenderQuality {
    /// The default tier.
    pub const DEFAULT: RenderQuality = RenderQuality::Medium;

    /// Returns the number of tiers below this tier.
    #[must_use]
    pub(crate) fn maximum_degradation_level(self) -> u8 {
        match self {
            RenderQuality::Low => 0,
            RenderQuality::Medium => 1,
            RenderQuality::High => 2,
            RenderQuality::Ultra => 3,
        }
    }

    /// Returns the next lower tier. `Low` stays `Low`.
    #[must_use]
    pub(crate) fn next_lower_quality(self) -> RenderQuality {
        match self {
            RenderQuality::Low | RenderQuality::Medium => RenderQuality::Low,
            RenderQuality::High => RenderQuality::Medium,
            RenderQuality::Ultra => RenderQuality::High,
        }
    }

    /// Returns the tier `levels` steps down, not below `Low`.
    #[must_use]
    pub fn degraded(self, levels: u8) -> RenderQuality {
        if levels == 0 {
            return self;
        }
        let mut quality = self;
        for _ in 0..levels.min(self.maximum_degradation_level()) {
            quality = quality.next_lower_quality();
        }
        quality
    }

    /// Returns the budgets of this tier.
    #[must_use]
    pub fn budgets(self) -> QualityBudgets {
        match self {
            RenderQuality::Low => QualityBudgets {
                course_ring_segment_count: 48,
                lane_marker_count: 24,
                wake_entry_capacity_per_participant: 0,
                spray_particle_capacity: 0,
                spray_droplets_per_side_per_catch: 0,
                buoys_per_ring: 12,
                track_dash_count: 18,
                snow_comb_count: 14,
                snow_gate_count: 4,
                target_frame_rate: 30,
            },
            RenderQuality::Medium => QualityBudgets {
                course_ring_segment_count: 72,
                lane_marker_count: 48,
                wake_entry_capacity_per_participant: 20,
                spray_particle_capacity: 64,
                spray_droplets_per_side_per_catch: 7,
                buoys_per_ring: 18,
                track_dash_count: 24,
                snow_comb_count: 20,
                snow_gate_count: 6,
                target_frame_rate: 60,
            },
            RenderQuality::High => QualityBudgets {
                course_ring_segment_count: 96,
                lane_marker_count: 64,
                wake_entry_capacity_per_participant: 32,
                spray_particle_capacity: 80,
                spray_droplets_per_side_per_catch: 8,
                buoys_per_ring: 22,
                track_dash_count: 30,
                snow_comb_count: 28,
                snow_gate_count: 8,
                target_frame_rate: 60,
            },
            RenderQuality::Ultra => QualityBudgets {
                course_ring_segment_count: 144,
                lane_marker_count: 96,
                wake_entry_capacity_per_participant: 52,
                spray_particle_capacity: 112,
                spray_droplets_per_side_per_catch: 10,
                buoys_per_ring: 28,
                track_dash_count: 36,
                snow_comb_count: 36,
                snow_gate_count: 10,
                target_frame_rate: 60,
            },
        }
    }
}

/// The budgets of one quality tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualityBudgets {
    /// The segments of the course ring.
    pub course_ring_segment_count: u16,
    /// The lane markers.
    pub lane_marker_count: u16,
    /// The live wake particles for each participant.
    pub wake_entry_capacity_per_participant: u16,
    /// The live spray and mist droplets.
    pub spray_particle_capacity: u16,
    /// The spray droplets for each side at each catch.
    pub spray_droplets_per_side_per_catch: u8,
    /// The course buoys in each ring.
    pub buoys_per_ring: u16,
    /// The lane dashes around the BikeErg track.
    pub track_dash_count: u16,
    /// The comb marks around the SkiErg course.
    pub snow_comb_count: u16,
    /// The gates on the SkiErg course.
    pub snow_gate_count: u16,
    /// 30 for `Low`, 60 for the other tiers.
    pub target_frame_rate: u8,
}

impl QualityBudgets {
    /// The ceiling for [`Self::wake_entry_capacity_per_participant`].
    pub const MAXIMUM_WAKE_ENTRY_CAPACITY_PER_PARTICIPANT: u16 = 52;
    /// The ceiling for [`Self::spray_particle_capacity`].
    pub const MAXIMUM_SPRAY_PARTICLE_CAPACITY: u16 = 112;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets_match_the_documented_tiers() {
        let b = RenderQuality::Low.budgets();
        assert_eq!(
            (
                b.course_ring_segment_count,
                b.lane_marker_count,
                b.wake_entry_capacity_per_participant,
                b.spray_particle_capacity,
                b.spray_droplets_per_side_per_catch,
                b.buoys_per_ring,
                b.target_frame_rate
            ),
            (48, 24, 0, 0, 0, 12, 30)
        );
        let medium = RenderQuality::Medium.budgets();
        assert_eq!(
            (
                medium.course_ring_segment_count,
                medium.lane_marker_count,
                medium.wake_entry_capacity_per_participant,
                medium.spray_particle_capacity,
                medium.spray_droplets_per_side_per_catch,
                medium.buoys_per_ring,
                medium.target_frame_rate
            ),
            (72, 48, 20, 64, 7, 18, 60)
        );
        let high = RenderQuality::High.budgets();
        assert_eq!(
            (
                high.course_ring_segment_count,
                high.lane_marker_count,
                high.wake_entry_capacity_per_participant,
                high.spray_particle_capacity,
                high.spray_droplets_per_side_per_catch,
                high.buoys_per_ring,
                high.target_frame_rate
            ),
            (96, 64, 32, 80, 8, 22, 60)
        );
        let ultra = RenderQuality::Ultra.budgets();
        assert_eq!(
            (
                ultra.course_ring_segment_count,
                ultra.lane_marker_count,
                ultra.wake_entry_capacity_per_participant,
                ultra.spray_particle_capacity,
                ultra.spray_droplets_per_side_per_catch,
                ultra.buoys_per_ring,
                ultra.target_frame_rate
            ),
            (144, 96, 52, 112, 10, 28, 60)
        );
    }

    /// The web's lane dashes per `environmentDetail` (`renderer3d.ts`,
    /// `addBikeCourseDetails`).
    #[test]
    fn track_dashes_match_the_web() {
        let counts = [
            RenderQuality::Low,
            RenderQuality::Medium,
            RenderQuality::High,
            RenderQuality::Ultra,
        ]
        .map(|quality| quality.budgets().track_dash_count);
        assert_eq!(counts, [18, 24, 30, 36]);
    }

    /// The web's comb marks and gates per `environmentDetail`
    /// (`renderer3d.ts`, `addSkierCourseDetails`).
    #[test]
    fn snow_marks_and_gates_match_the_web() {
        let counts = [
            RenderQuality::Low,
            RenderQuality::Medium,
            RenderQuality::High,
            RenderQuality::Ultra,
        ]
        .map(|quality| {
            let budgets = quality.budgets();
            (budgets.snow_comb_count, budgets.snow_gate_count)
        });
        assert_eq!(counts, [(14, 4), (20, 6), (28, 8), (36, 10)]);
    }

    #[test]
    fn the_ceilings_are_the_ultra_tier() {
        let b = RenderQuality::Ultra.budgets();
        assert_eq!(
            b.wake_entry_capacity_per_participant,
            QualityBudgets::MAXIMUM_WAKE_ENTRY_CAPACITY_PER_PARTICIPANT
        );
        assert_eq!(
            b.spray_particle_capacity,
            QualityBudgets::MAXIMUM_SPRAY_PARTICLE_CAPACITY
        );
    }

    #[test]
    fn default_is_medium_and_degradation_is_sticky() {
        assert_eq!(RenderQuality::DEFAULT, RenderQuality::Medium);
        assert_eq!(RenderQuality::Ultra.degraded(0), RenderQuality::Ultra);
        assert_eq!(RenderQuality::Ultra.degraded(1), RenderQuality::High);
        assert_eq!(RenderQuality::Ultra.degraded(3), RenderQuality::Low);
        assert_eq!(RenderQuality::Ultra.degraded(9), RenderQuality::Low);
        assert_eq!(RenderQuality::Low.degraded(2), RenderQuality::Low);
        assert_eq!(RenderQuality::Medium.maximum_degradation_level(), 1);
        assert_eq!(RenderQuality::Ultra.maximum_degradation_level(), 3);
    }
}
