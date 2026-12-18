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
//!
//! The clock has the rests of the player in it ([`RestClock`]). The rival is
//! on the work time of the player: it rests when the player rests, and its
//! own rests are not shown (`docs/rests-and-pauses.md`).

use noise::Perlin;
use rowplay_core::models::{Sport, WorkoutDetail};
use rowplay_core::replay::engine::ReplayState;
use rowplay_core::replay::monotone_curve::CurvePoint;
use rowplay_core::replay::rests::{RestClock, work_rows};
use rowplay_core::replay::scene::Scene;
use rowplay_core::replay::stroke_model::{StrokePose, StrokeTimeline, build_stroke_timeline};

use super::course::{AccentCues, Accents, Course, Lane, accents, roll_noise};

/// The playback of one participant: its replay state, the stroke timeline
/// of its figures and its scene. Only a [`Race`] builds a playback.
///
/// The state holds the figures, which stop at the end of the workout. The
/// scene has the time of the race: a rival that ends first glides on while
/// the player rows.
#[derive(Debug, Clone)]
pub struct Playback {
    state: ReplayState,
    timeline: StrokeTimeline,
    scene: Scene,
    roll: Perlin,
    /// The time of the scene (s) on the workout clock.
    clock: f64,
}

impl Playback {
    /// The playback of the work of `workout` ([`work_rows`]) on the clock
    /// of `rests`.
    fn new(workout: &WorkoutDetail, rests: &RestClock) -> Self {
        let mut state = ReplayState::for_workout(
            work_rows(workout).into_owned(),
            workout.workout.time,
            workout.workout.distance,
        );
        state.set_rests(rests.clone());
        let sport = workout.workout.sport;
        let real = workout.workout.has_stroke_data;
        let timeline = build_stroke_timeline(state.line(), sport, real);
        let id = workout.id();
        Playback {
            scene: Scene::new(state.line(), sport, real, rests),
            // The low bits of the identifier, with the high bits mixed in.
            roll: Perlin::new((id ^ (id >> 32)) as u32),
            clock: state.time(),
            state,
            timeline,
        }
    }

    /// Puts the playback on the clock of `rests`: those of the player.
    fn set_rests(&mut self, rests: &RestClock) {
        if self.state.rests() == rests {
            return;
        }
        self.state.set_rests(rests.clone());
        self.scene = Scene::new(
            self.state.line(),
            self.timeline.sport,
            self.timeline.real,
            rests,
        );
    }

    /// Returns the replay state.
    #[must_use]
    pub fn state(&self) -> &ReplayState {
        &self.state
    }

    /// Returns the mean distance in the scene (m) and its speed (m/s): the
    /// distance for the course, the camera and the wake. The position of
    /// the athlete is the sum of this and [`Self::surge`].
    #[must_use]
    pub fn position(&self) -> CurvePoint {
        self.scene.mean(self.clock)
    }

    /// Returns the pose at the time of the scene. In a log of strokes the
    /// end of the drive of each stroke is on its logged sample (ADR 0035),
    /// and in a log of splits a catch is on each sample. After the last row
    /// of a part the athlete goes to the rest pose, and before the next
    /// part back to the catch.
    #[must_use]
    pub fn stroke_pose(&self) -> StrokePose {
        self.scene.pose(self.clock)
    }

    /// Returns the displacement from the mean distance (m) and its speed
    /// (m/s) at the time of the scene.
    #[must_use]
    pub fn surge(&self) -> CurvePoint {
        self.scene.accent(self.clock)
    }

    /// Returns the accents of the rig at the time of the scene. `cues` are
    /// those of the pose.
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
        let scale = course.lane_scale(self.position().value, lane);
        let strokes = self.scene.cycle(self.clock).value;
        accents(
            course.sport(),
            cues,
            self.surge().value * scale,
            roll_noise(&self.roll, strokes),
            reduce_motion,
        )
    }

    /// Returns the stroke timeline of the whole workout on the work time:
    /// the figures of its rows.
    #[must_use]
    pub fn timeline(&self) -> &StrokeTimeline {
        &self.timeline
    }

    /// Returns the scene of the athlete.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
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
            player: Playback::new(workout, &RestClock::of(workout, &work_rows(workout))),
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
        self.player = Playback::new(workout, &RestClock::of(workout, &work_rows(workout)));
        if let Some(rival) = &mut self.rival {
            rival.set_rests(self.player.state.rests());
        }
        self.sync_clocks();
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
        self.rival = Some(Playback::new(workout, self.player.state.rests()));
        self.sync_clocks();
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
        self.sync_clocks();
    }

    /// Pauses playback.
    pub fn pause(&mut self) {
        self.player.state.pause();
    }

    /// Toggles between play and pause.
    pub fn toggle(&mut self) {
        self.player.state.toggle();
        self.sync_clocks();
    }

    /// Moves the player to `time` seconds, clamped to the workout.
    pub fn seek(&mut self, time: f64) {
        self.player.state.seek(time);
        self.sync_clocks();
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
            self.sync_clocks();
        }
        moved
    }

    /// Puts the rival at the time of the player on the shared workout
    /// clock, and the scene of the player at its own time.
    ///
    /// The rival state gets a seek only, not a play. After the end of a
    /// shorter rival its figures stay at its finish, and its scene glides on
    /// at the time of the player.
    fn sync_clocks(&mut self) {
        let time = self.player.state.time();
        self.player.clock = time;
        if let Some(rival) = &mut self.rival {
            rival.state.seek(time);
            rival.clock = time;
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

    /// The rival is at the time of the player on the shared workout clock.
    /// Its figures stop at its finish; its scene goes on.
    #[test]
    fn the_rival_stays_at_the_players_instant() {
        let (player, rival) = (demo(1001), demo(1002));
        let mut race = Race::new(&player);
        race.seek(45.0);
        race.set_rival(&rival).expect("its own sport");

        let check = |checked: &Race, what: &str| {
            let time = checked.player().state().time();
            let ghost = checked.rival().expect("a rival");
            let at = time.min(ghost.state().finish());
            let expected = sample_at(ghost.state().line(), at).d;
            let d = ghost.state().current_frame().d;
            assert!((d - expected).abs() < 1e-9, "{what}: {d} vs {expected}");
            assert_eq!(ghost.position(), ghost.scene().mean(time), "{what}");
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

    /// The largest distance between the scene (the mean distance) and the
    /// figures (the logged line) in the demo workouts with stroke data, from
    /// the end of the second row to the start of the second last one, less
    /// the glides of the rests. The athlete starts from rest in the first
    /// row, and in the first row after a rest. The last row of a demo
    /// workout ends at the finish line and is not always a whole stroke.
    #[test]
    fn the_scene_stays_near_the_logged_distance() {
        let mut largest = 0.0_f64;
        for detail in demo_details() {
            if !detail.workout.has_stroke_data {
                continue;
            }
            let mut race = Race::new(&detail);
            let line = race.player().state().line().to_vec();
            let (from, to) = (line[2].t, line[line.len() - 3].t);
            let rests = race.player().state().rests().clone();
            let starts: Vec<(f64, f64)> = race
                .player()
                .scene()
                .part_starts()
                .into_iter()
                .zip(race.player().scene().start_ends())
                .collect();
            for step in 0..=20_000 {
                let work = from + (to - from) * f64::from(step) / 20_000.0;
                let clock = rests.clock(work);
                // The standing start of a rep after a rest.
                if starts
                    .iter()
                    .any(|(start, end)| (*start..*end).contains(&clock))
                {
                    continue;
                }
                race.seek(clock);
                let player = race.player();
                // The scene is ahead of the figures by the glides of the
                // rests before it.
                let lead = player.scene().lead(player.state().time());
                let off = player.position().value - lead - player.state().current_frame().d;
                largest = largest.max(off.abs());
            }
        }
        println!("scene to figures: {largest:.3} m");
        assert!(largest < 0.5, "{largest}");
    }

    /// The rival is on the work time of the player: in a rest of the player
    /// its figures hold and it glides to a stop, and it starts from rest
    /// with the player. Its own rests are not on the clock.
    #[test]
    fn the_rival_rests_when_the_player_rests() {
        let intervals = demo_details()
            .into_iter()
            .find(|detail| detail.id() == 1005)
            .expect("demo 1005");
        assert_eq!(intervals.workout.sport, Sport::Rower);
        let mut race = Race::new(&intervals);
        race.set_rival(&demo(1001)).expect("a RowErg rival");
        let rests = race.player().state().rests().clone();
        let rest = rests.rests()[0];
        let joined = race.rival().expect("a rival");
        assert_eq!(joined.state().rests(), &rests, "the rests of the player");
        let (start, end) = (rests.clock(rest.work), rests.clock_after(rest.work));
        race.seek(start);
        let held = race.rival().expect("a rival").state().current_frame();
        for into in [1.0, 45.0, rest.seconds - 0.5] {
            race.seek(start + into);
            let resting = race.rival().expect("a rival");
            let frame = resting.state().current_frame();
            assert_eq!((frame.t, frame.d), (held.t, held.d), "{into}");
            assert_eq!(resting.state().resting(), race.player().state().resting());
        }
        race.seek(end);
        let started = race.rival().expect("a rival");
        assert_eq!(started.scene().at(end).slope, 0.0, "from rest");
        // The rival ends before the later rests of the player.
        assert_eq!(
            started.scene().part_starts(),
            race.player().scene().part_starts()[..2]
        );

        // A workout with rests as the rival of one without: no rest.
        let mut steady = Race::new(&demo(1001));
        steady.set_rival(&intervals).expect("a RowErg rival");
        let ghost = steady.rival().expect("a rival");
        assert!(ghost.state().rests().is_empty());
        assert_eq!(ghost.scene().part_starts(), vec![0.0]);
    }

    /// Playback to a time and a seek to it give the same scene, in the
    /// strokes and in the finish glide.
    #[test]
    fn a_seek_gives_the_frame_of_the_playback() {
        for id in [1001, 1003, 1004] {
            let scene = |race: &Race| {
                let player = race.player();
                let pose = player.stroke_pose();
                let cues = AccentCues::from_graph(
                    &sample_motion_graph(race.sport(), &pose),
                    player.position().slope,
                );
                let accents = player.accents(cues, race.course(), Lane::Live, false);
                (player.position(), pose, player.surge(), accents)
            };
            let mut played = Race::new(&demo(id));
            let mut sought = Race::new(&demo(id));
            let finish = played.player().state().finish();
            for start in [0.0, finish - 3.0] {
                played.seek(start);
                played.play();
                for step in 1..=2_500 {
                    played.tick(f64::from(step % 7 + 1) * 0.004);
                    if step % 50 == 0 {
                        sought.seek(played.player().state().time());
                        assert_eq!(scene(&played), scene(&sought), "{id} {step}");
                    }
                }
            }
            assert!(!played.player().state().playing(), "{id}: the end");
        }
    }

    /// The end of the drive of each stroke is on its logged sample on the
    /// workout clock: the monitor logs a row there
    /// (`docs/rows-and-strokes.md`).
    #[test]
    fn each_drive_ends_on_its_logged_sample() {
        let mut race = Race::new(&demo(1001));
        race.set_rival(&demo(1002)).expect("a RowErg rival");
        let entries = race.player().timeline().entries.clone();
        assert!(entries[0].start_t == 0.0 && entries[0].end_t > 0.0);
        for entry in entries.iter().step_by(9) {
            race.seek(entry.end_t);
            let pose = race.player().stroke_pose();
            assert_eq!(pose.index, entry.index, "{pose:?}");
            assert!((pose.cycle_frac - pose.drive_frac).abs() < 1e-5, "{pose:?}");
        }
    }
}
