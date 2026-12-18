// SPDX-License-Identifier: GPL-3.0-or-later
//! A replay race: the workout of the player and an optional rival (the
//! ghost) of the same sport.
//!
//! The replay draws the venue and the equipment of one sport and poses the
//! rival with that sport. Thus a rival of a different sport is not
//! permitted.
//!
//! [`Race`] applies the rule. Its fields are private, and
//! [`Race::set_rival`] and [`Race::set_workout`] keep only a rival of the
//! race sport. The race also keeps the rival on the clock of the player.
//! Thus it gives no mutable playback: only the race controls the transport.

use noise::Perlin;
use rowplay_core::models::{Sport, WorkoutDetail};
use rowplay_core::replay::engine::ReplayState;
use rowplay_core::replay::monotone_curve::CurvePoint;
use rowplay_core::replay::race_gap::ghost_elapsed_at;
use rowplay_core::replay::stroke_model::{
    StrokePose, StrokeTimeline, build_stroke_timeline, stroke_pose_at,
};
use rowplay_core::replay::surge::Surge;

use super::course::{AccentCues, Accents, Course, Lane, accents, roll_noise};

/// The playback of one participant: its replay state and the stroke timeline
/// that gives its pose. Only a [`Race`] builds a playback.
#[derive(Debug, Clone)]
pub struct Playback {
    state: ReplayState,
    timeline: StrokeTimeline,
    surge: Option<Surge>,
    roll: Perlin,
}

impl Playback {
    fn new(workout: &WorkoutDetail) -> Self {
        let state = ReplayState::new(workout.strokes.clone());
        let timeline = build_stroke_timeline(
            &workout.strokes,
            workout.workout.sport,
            workout.workout.has_stroke_data,
        );
        let id = workout.id();
        Playback {
            surge: Surge::new(&timeline, &state),
            // The low bits of the identifier, with the high bits mixed in.
            roll: Perlin::new((id ^ (id >> 32)) as u32),
            state,
            timeline,
        }
    }

    /// Returns the replay state.
    #[must_use]
    pub fn state(&self) -> &ReplayState {
        &self.state
    }

    /// Returns the pose at the playback time. The catch of each stroke is on
    /// its logged sample.
    #[must_use]
    pub fn stroke_pose(&self) -> StrokePose {
        stroke_pose_at(&self.timeline, self.state.logged_time())
    }

    /// Returns the displacement from the mean distance (m) and its speed
    /// (m/s) at the playback time. The position is the sum of
    /// [`ReplayState::position`] and this.
    #[must_use]
    pub fn surge(&self) -> CurvePoint {
        self.surge
            .as_ref()
            .map_or_else(CurvePoint::default, |surge| {
                surge.at(self.state.logged_time())
            })
    }

    /// Returns the accents of the rig at the playback time. `cues` are those
    /// of the pose.
    #[must_use]
    pub fn accents(
        &self,
        cues: AccentCues,
        course: &Course,
        lane: Lane,
        reduce_motion: bool,
    ) -> Accents {
        // The surge has the scale of the course, as the mean distance. With a
        // larger one, the boat goes back on the course in each stroke.
        let scale = course.lane_scale(self.state.position().value, lane);
        let strokes = self.timeline.phase.at(self.state.logged_time()).value;
        accents(
            course.sport(),
            cues,
            self.surge().value * scale,
            roll_noise(&self.roll, strokes),
            reduce_motion,
        )
    }

    /// Returns the stroke timeline that gives the pose.
    #[must_use]
    pub fn timeline(&self) -> &StrokeTimeline {
        &self.timeline
    }
}

/// The error for a rival workout that has a different sport from the race.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a {rival:?} workout cannot be the rival in a {race:?} race")]
pub struct OtherSport {
    /// The sport of the race.
    pub race: Sport,
    /// The sport of the refused workout.
    pub rival: Sport,
}

/// The race in the replay: one sport and its course, the player and an
/// optional rival.
#[derive(Debug, Clone)]
pub struct Race {
    course: Course,
    player: Playback,
    rival: Option<Playback>,
}

impl Race {
    /// Creates a race of `workout` with no rival, in the sport of the workout.
    #[must_use]
    pub fn new(workout: &WorkoutDetail) -> Self {
        Race {
            course: Course::for_sport(workout.workout.sport),
            player: Playback::new(workout),
            rival: None,
        }
    }

    /// Replaces the workout of the player. The new workout is paused at its
    /// start. The race uses the sport of the new workout and keeps the rival
    /// only if the sport is the same.
    pub fn set_workout(&mut self, workout: &WorkoutDetail) {
        let sport = workout.workout.sport;
        if sport != self.sport() {
            self.rival = None;
            self.course = Course::for_sport(sport);
        }
        self.player = Playback::new(workout);
        self.sync_rival();
    }

    /// Makes `workout` the rival and replaces the current rival.
    ///
    /// # Errors
    ///
    /// Returns [`OtherSport`] if the workout does not have the race sport.
    /// The race does not change, and the current rival stays.
    pub fn set_rival(&mut self, workout: &WorkoutDetail) -> Result<(), OtherSport> {
        let rival = workout.workout.sport;
        if rival != self.sport() {
            return Err(OtherSport {
                race: self.sport(),
                rival,
            });
        }
        self.rival = Some(Playback::new(workout));
        self.sync_rival();
        Ok(())
    }

    /// Removes the rival, if there is one.
    pub fn dismiss_rival(&mut self) {
        self.rival = None;
    }

    /// Returns the sport of the race.
    #[must_use]
    pub fn sport(&self) -> Sport {
        self.course.sport()
    }

    /// Returns the course of the race.
    #[must_use]
    pub fn course(&self) -> &Course {
        &self.course
    }

    /// Returns the playback of the player.
    #[must_use]
    pub fn player(&self) -> &Playback {
        &self.player
    }

    /// Returns the playback of the rival, at the time of the player.
    #[must_use]
    pub fn rival(&self) -> Option<&Playback> {
        self.rival.as_ref()
    }

    /// Starts playback. If the player is at the end, playback starts from
    /// the start.
    pub fn play(&mut self) {
        self.player.state.play();
        self.sync_rival();
    }

    /// Pauses playback.
    pub fn pause(&mut self) {
        self.player.state.pause();
    }

    /// Toggles between play and pause.
    pub fn toggle(&mut self) {
        self.player.state.toggle();
        self.sync_rival();
    }

    /// Moves the player to `time` seconds, clamped to the workout.
    pub fn seek(&mut self, time: f64) {
        self.player.state.seek(time);
        self.sync_rival();
    }

    /// Sets the playback speed to the preset nearest to `factor`.
    pub fn set_speed(&mut self, factor: f64) {
        self.player.state.set_speed(factor);
    }

    /// Moves the clock forward by `dt` seconds of wall time during playback.
    /// Returns true if the frame changed. Playback stops at the end.
    pub fn tick(&mut self, dt: f64) -> bool {
        let moved = self.player.state.tick(dt);
        if moved {
            self.sync_rival();
        }
        moved
    }

    /// Puts the rival at the absolute frame time of the player, not at a time
    /// from the first stroke of the rival.
    ///
    /// The rival state gets a seek only, not a play. After the end of a
    /// shorter rival, the rival stays at its last stroke.
    fn sync_rival(&mut self) {
        if let Some(rival) = &mut self.rival {
            let player = &self.player.state;
            let at = ghost_elapsed_at(player.time(), player.strokes(), rival.state.strokes());
            rival.state.seek(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use rowplay_core::demo::demo_details;
    use rowplay_core::replay::engine::sample_at;
    use rowplay_core::replay::motion_graph::sample_motion_graph;

    use super::*;

    /// Returns a demo workout. 1001, 1002 and 1007 are RowErg workouts, 1003
    /// and 1008 are SkiErg workouts and 1004 and 1016 are BikeErg workouts.
    fn demo(id: i64) -> WorkoutDetail {
        let detail = demo_details()
            .into_iter()
            .find(|detail| detail.id() == id)
            .expect("a demo workout");
        let expected = match id {
            1001 | 1002 | 1007 => Sport::Rower,
            1003 | 1008 => Sport::Skierg,
            _ => Sport::Bike,
        };
        assert_eq!(detail.workout.sport, expected, "demo {id}");
        detail
    }

    fn snapshot(race: &Race) -> String {
        format!("{race:?}")
    }

    #[test]
    fn a_rival_of_the_races_sport_joins() {
        for (player, rival) in [(1001, 1002), (1003, 1008), (1004, 1016)] {
            let (player, rival) = (demo(player), demo(rival));
            let mut race = Race::new(&player);
            assert_eq!(race.sport(), player.workout.sport);

            assert_eq!(race.set_rival(&rival), Ok(()));
            let joined = race.rival().expect("the rival joined");
            assert_eq!(joined.state().strokes(), rival.strokes.as_slice());
            assert_eq!(joined.timeline().sport, race.sport());
            assert_eq!(race.player().state().strokes(), player.strokes.as_slice());
        }
    }

    #[test]
    fn a_rival_of_another_sport_is_refused_and_nothing_changes() {
        for (player, same, other) in [(1001, 1002, 1003), (1003, 1008, 1001), (1004, 1016, 1008)] {
            let (same, other) = (demo(same), demo(other));
            let mut race = Race::new(&demo(player));
            let refused = OtherSport {
                race: race.sport(),
                rival: other.workout.sport,
            };

            let alone = snapshot(&race);
            assert_eq!(race.set_rival(&other), Err(refused));
            assert_eq!(snapshot(&race), alone);
            assert!(race.rival().is_none());

            race.set_rival(&same).expect("its own sport");
            race.seek(30.0);
            let racing = snapshot(&race);
            assert_eq!(race.set_rival(&other), Err(refused));
            assert_eq!(snapshot(&race), racing, "the rival racing stays");
        }
    }

    #[test]
    fn without_a_workout_there_is_no_rival() {
        let mut race = Race::new(&demo(1001));
        assert!(race.rival().is_none(), "a race starts alone");

        race.set_rival(&demo(1002)).expect("its own sport");
        race.dismiss_rival();
        assert!(race.rival().is_none());
        race.dismiss_rival();
        assert!(race.rival().is_none(), "dismissing nobody is no error");
    }

    #[test]
    fn a_workout_of_the_same_sport_keeps_the_rival() {
        let (rival, next) = (demo(1002), demo(1007));
        let mut race = Race::new(&demo(1001));
        race.set_rival(&rival).expect("its own sport");
        race.seek(60.0);

        race.set_workout(&next);
        assert_eq!(race.sport(), Sport::Rower);
        assert_eq!(race.player().state().strokes(), next.strokes.as_slice());
        assert!(race.player().state().time().abs() < f64::EPSILON);
        assert!(!race.player().state().playing());
        let kept = race.rival().expect("the rival stays");
        assert_eq!(kept.state().strokes(), rival.strokes.as_slice());
    }

    #[test]
    fn a_workout_of_another_sport_drops_the_rival() {
        let mut race = Race::new(&demo(1001));
        race.set_rival(&demo(1002)).expect("its own sport");

        race.set_workout(&demo(1003));
        assert_eq!(race.sport(), Sport::Skierg);
        assert!(race.rival().is_none());
        assert_eq!(race.player().timeline().sport, Sport::Skierg);

        race.set_workout(&demo(1001));
        assert!(race.rival().is_none(), "going back does not bring it back");

        race.set_workout(&demo(1004));
        assert!(race.set_rival(&demo(1002)).is_err());
        assert_eq!(race.set_rival(&demo(1016)), Ok(()));
    }

    /// The expected value comes from `sample_at` and not from
    /// `ghost_elapsed_at`. The tolerance is for the rounding difference
    /// between the two calculations.
    #[test]
    fn the_rival_stays_at_the_players_instant() {
        let (player, rival) = (demo(1001), demo(1002));
        let mut race = Race::new(&player);
        race.seek(45.0);
        race.set_rival(&rival).expect("its own sport");

        let check = |checked: &Race, what: &str| {
            let state = checked.player().state();
            let at = state.strokes()[0].t + state.time();
            let expected = sample_at(&rival.strokes, at).d;
            let d = checked.rival().expect("a rival").state().current_frame().d;
            assert!((d - expected).abs() < 1e-9, "{what}: {d} vs {expected}");
        };
        check(&race, "joining mid-race");

        race.seek(120.0);
        check(&race, "a seek");

        race.play();
        assert!(race.tick(0.1));
        check(&race, "a tick");
        assert!(!race.rival().expect("a rival").state().playing());

        race.pause();
        assert!(!race.tick(0.1), "paused, nothing moves");
        check(&race, "paused");

        race.seek(f64::MAX);
        check(&race, "the player's finish");
        race.play();
        check(&race, "a restart from the finish");
        assert!(race.player().state().time().abs() < f64::EPSILON);

        race.set_workout(&demo(1007));
        check(&race, "another workout of the sport");
    }

    /// The largest distance between the scene (the curve) and the figures
    /// (the logged line) in the demo workouts with stroke data. The curve is
    /// that of the playback, through each row.
    ///
    /// In each interval the scene is at most one quarter of the distance of
    /// the interval from the figures (ADR 0031). The last row of a demo
    /// workout is not a full stroke: it makes the curve slow at the row
    /// before it, thus the two intervals at that row have the larger
    /// distance, and the 0.5 m is for the intervals before them.
    #[test]
    fn the_scene_stays_near_the_logged_distance() {
        let (mut largest, mut at_the_end) = (0.0_f64, 0.0_f64);
        for detail in demo_details() {
            if !detail.workout.has_stroke_data {
                continue;
            }
            let rows = &detail.strokes;
            let full = rows[rows.len() - 3].t - rows[0].t;
            let mut race = Race::new(&detail);
            let duration = race.player().state().duration();
            for step in 0..=20_000 {
                race.seek(duration * f64::from(step) / 20_000.0);
                let state = race.player().state();
                let gap = (state.position().value - state.current_frame().d).abs();
                let t = state.time() + rows[0].t;
                let next = rows
                    .partition_point(|row| row.t <= t)
                    .clamp(1, rows.len() - 1);
                let rise = rows[next].d - rows[next - 1].d;
                assert!(gap <= 0.25 * rise + 1e-9, "{gap} m of {rise} m at {t} s");
                if state.time() <= full {
                    largest = largest.max(gap);
                } else {
                    at_the_end = at_the_end.max(gap);
                }
            }
        }
        println!("scene to figures: {largest:.3} m, and {at_the_end:.3} m at the last row");
        assert!(largest < 0.5, "{largest}");
    }

    /// Playback to a time and a seek to it give the same scene.
    #[test]
    fn a_seek_gives_the_frame_of_the_playback() {
        for id in [1001, 1003, 1004] {
            let scene = |race: &Race| {
                let player = race.player();
                let pose = player.stroke_pose();
                let cues = AccentCues::from_graph(&sample_motion_graph(race.sport(), &pose));
                let accents = player.accents(cues, race.course(), Lane::Live, false);
                (player.state().position(), pose, player.surge(), accents)
            };
            let mut played = Race::new(&demo(id));
            let mut sought = Race::new(&demo(id));
            played.play();
            for step in 1..=3_000 {
                played.tick(f64::from(step % 7 + 1) * 0.004);
                if step % 50 == 0 {
                    sought.seek(played.player().state().time());
                    assert_eq!(scene(&played), scene(&sought), "{id} {step}");
                }
            }
        }
    }

    /// The catch of each stroke is on its logged sample, for the player and
    /// the ghost, also where the first sample is not at 0 s.
    #[test]
    fn each_catch_is_on_its_logged_sample() {
        let mut race = Race::new(&demo(1001));
        race.set_rival(&demo(1002)).expect("a RowErg rival");
        let origin = race.player().state().logged_time();
        assert!(origin > 0.0, "the first sample is the end of a stroke");
        let entries = race.player().timeline().entries.clone();
        for pair in entries.windows(2).step_by(9) {
            race.seek(pair[0].end_t - origin + 1e-6);
            let pose = race.player().stroke_pose();
            assert_eq!(pose.index, pair[1].index);
            assert!(pose.cycle_frac < 1e-5, "{pose:?}");
        }
    }
}
