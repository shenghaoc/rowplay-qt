// SPDX-License-Identifier: GPL-3.0-or-later
//! A replay race: the player's workout and, beside it, an optional rival
//! (the ghost), both of one sport (#218).
//!
//! The replay draws one sport's venue and equipment and poses the rival
//! with that sport, so a rival of another sport would be drawn as the wrong
//! athlete on the wrong machine. The web races like with like as well
//! (`areComparable` in `comparabilityGuard.ts` starts with the sport).
//!
//! [`Race`] is the rule's one owner. Its sport is stored once and its
//! fields are private, so the only ways to a rival are the ones here:
//!
//! - a race starts from the player's workout, alone, and takes that
//!   workout's sport ([`Race::new`]), so no rival exists without a workout;
//! - a rival joins only from a workout of the race's sport
//!   ([`Race::set_rival`]); any other is refused and changes nothing;
//! - another workout for the player keeps the rival only when the sport
//!   stays the same ([`Race::set_workout`]).
//!
//! The race also keeps the rival on the player's clock, so it hands out no
//! mutable playback: the transport is the race's own.

use rowplay_core::models::{Sport, WorkoutDetail};
use rowplay_core::replay::engine::ReplayState;
use rowplay_core::replay::race_gap::ghost_elapsed_at;
use rowplay_core::replay::stroke_model::{StrokeTimeline, build_stroke_timeline};

/// One participant's playback: the replay state over its strokes and the
/// stroke timeline its pose is sampled from.
///
/// It has no sport to choose: only a [`Race`] builds one, for its own sport.
#[derive(Debug, Clone)]
pub struct Playback {
    state: ReplayState,
    timeline: StrokeTimeline,
}

impl Playback {
    fn new(workout: &WorkoutDetail) -> Self {
        Playback {
            state: ReplayState::new(workout.strokes.clone()),
            timeline: build_stroke_timeline(
                &workout.strokes,
                workout.workout.sport,
                workout.workout.has_stroke_data,
            ),
        }
    }

    /// The replay state: the strokes, the clock and the frame at it.
    #[must_use]
    pub fn state(&self) -> &ReplayState {
        &self.state
    }

    /// The stroke timeline the pose is sampled from.
    #[must_use]
    pub fn timeline(&self) -> &StrokeTimeline {
        &self.timeline
    }
}

/// Why a workout cannot be a race's rival: it is of another sport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a {rival:?} workout cannot be the rival in a {race:?} race")]
pub struct OtherSport {
    /// The race's sport.
    pub race: Sport,
    /// The refused workout's sport.
    pub rival: Sport,
}

/// The race being replayed: one sport, the player and an optional rival.
#[derive(Debug, Clone)]
pub struct Race {
    sport: Sport,
    player: Playback,
    rival: Option<Playback>,
}

impl Race {
    /// A race of `workout` alone. Its sport is the race's.
    #[must_use]
    pub fn new(workout: &WorkoutDetail) -> Self {
        Race {
            sport: workout.workout.sport,
            player: Playback::new(workout),
            rival: None,
        }
    }

    /// Replaces the player's workout, paused at its start. The race takes
    /// the new workout's sport, and the rival stays only when that is the
    /// sport it joined.
    pub fn set_workout(&mut self, workout: &WorkoutDetail) {
        let sport = workout.workout.sport;
        if sport != self.sport {
            self.rival = None;
        }
        self.sport = sport;
        self.player = Playback::new(workout);
        self.sync_rival();
    }

    /// Makes `workout` the rival, in place of any other.
    ///
    /// # Errors
    ///
    /// [`OtherSport`] when the workout is not of the race's sport. The race
    /// is then unchanged: a rival already racing stays.
    pub fn set_rival(&mut self, workout: &WorkoutDetail) -> Result<(), OtherSport> {
        let rival = workout.workout.sport;
        if rival != self.sport {
            return Err(OtherSport {
                race: self.sport,
                rival,
            });
        }
        self.rival = Some(Playback::new(workout));
        self.sync_rival();
        Ok(())
    }

    /// Sends the rival away, if there is one.
    pub fn dismiss_rival(&mut self) {
        self.rival = None;
    }

    /// The race's one sport: the player's workout's, and so the rival's.
    #[must_use]
    pub fn sport(&self) -> Sport {
        self.sport
    }

    /// The player's playback.
    #[must_use]
    pub fn player(&self) -> &Playback {
        &self.player
    }

    /// The rival's playback, at the player's instant.
    #[must_use]
    pub fn rival(&self) -> Option<&Playback> {
        self.rival.as_ref()
    }

    /// Starts playback, from the beginning when the player is at the end.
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

    /// Seeks the player to `time` seconds, clamped to the workout.
    pub fn seek(&mut self, time: f64) {
        self.player.state.seek(time);
        self.sync_rival();
    }

    /// Sets the playback speed (a raw factor snaps to the nearest preset).
    pub fn set_speed(&mut self, factor: f64) {
        self.player.state.set_speed(factor);
    }

    /// Advances the clock by `dt` seconds of wall time while playing.
    /// Returns whether the frame changed; playback stops at the end.
    pub fn tick(&mut self, dt: f64) -> bool {
        let moved = self.player.state.tick(dt);
        if moved {
            self.sync_rival();
        }
        moved
    }

    /// Puts the rival at the player's instant.
    ///
    /// The rival runs on the player's clock: the web samples it at the
    /// player's absolute frame time (`sampleAt(ghostStrokes, f.t)`), so it
    /// is sought to that instant on its own axis. Studio samples at the
    /// player's elapsed time from the ghost's first stroke
    /// (`ReplayRaceGap.ghostFrame`), which differs whenever the two
    /// workouts' first strokes do; the web wins. The rival's state is only
    /// ever sought, never played, so a play, pause, seek or speed change
    /// moves both at once, and past the end of a shorter rival it holds its
    /// last stroke (#97).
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

    use super::*;

    /// A demo workout. 1001, 1002 and 1007 are RowErg pieces, 1003 and 1008
    /// SkiErg, 1004 and 1016 BikeErg.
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

    /// Everything a race holds, for "nothing changed".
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

            // With nobody to race, and mid-race with a rival beside.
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

    /// A rival lives only inside a race, and a race is built only from a
    /// workout, so no rival exists without one: that case is the type's.
    /// What a test can still hold is that a race starts alone and that a
    /// dismissed rival is gone.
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

        // The new sport's rivals are welcome, the old one's are not.
        race.set_workout(&demo(1004));
        assert!(race.set_rival(&demo(1002)).is_err());
        assert_eq!(race.set_rival(&demo(1016)), Ok(()));
    }

    /// The web samples the rival at the player's absolute frame time
    /// (`sampleAt(ghostStrokes, f.t)`): the player's first stroke plus its
    /// elapsed time. Expected here straight from `sample_at`, which holds
    /// the last stroke past a rival's end, not through `ghost_elapsed_at`.
    /// 1e-9 m: the two routes differ only in rounding.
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
}
