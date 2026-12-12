// SPDX-License-Identifier: GPL-3.0-or-later
//! Detail-column navigation state.

use rowplay_core::models::WorkoutDetail;

/// A route in the detail column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// The replay screen for one workout.
    Replay {
        /// The workout.
        workout_id: i64,
    },
}

/// The reason why the Replay command cannot run. The menu item and the push
/// use the same policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayUnavailability {
    /// The library loads or syncs.
    LibraryLoading,
    /// No workout is selected.
    NoSelection,
    /// The selected workout has no stroke data.
    NoStrokeData,
    /// The replay screen is on the stack.
    AlreadyPresented,
}

/// Navigation state for the detail column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetailNavigationState {
    /// The route stack.
    pub path: Vec<Route>,
}

impl DetailNavigationState {
    /// Makes a state with an empty stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` while a route is on the stack.
    #[must_use]
    pub fn is_replay_presented(&self) -> bool {
        !self.path.is_empty()
    }

    /// Pushes the replay route for `workout_id` without a check.
    pub fn show_replay(&mut self, workout_id: i64) {
        self.path.push(Route::Replay { workout_id });
    }

    /// Returns the reason why the replay command cannot run, or `None`.
    #[must_use]
    pub fn replay_unavailability(
        &self,
        selected_detail: Option<&WorkoutDetail>,
        is_library_loading: bool,
    ) -> Option<ReplayUnavailability> {
        if is_library_loading {
            return Some(ReplayUnavailability::LibraryLoading);
        }
        if self.is_replay_presented() {
            return Some(ReplayUnavailability::AlreadyPresented);
        }
        let Some(selected_detail) = selected_detail else {
            return Some(ReplayUnavailability::NoSelection);
        };
        if !selected_detail.workout.has_stroke_data {
            return Some(ReplayUnavailability::NoStrokeData);
        }
        None
    }

    /// Pushes the replay route for the workout that is selected when the
    /// command runs, and returns the route. Returns `None` when
    /// [`replay_unavailability`](Self::replay_unavailability) gives a reason.
    ///
    /// Do not put a workout id into a UI closure. A menu or toolbar bridge
    /// can dispatch a closure from an earlier render pass.
    pub fn show_replay_for(
        &mut self,
        selected_detail: Option<&WorkoutDetail>,
        is_library_loading: bool,
    ) -> Option<Route> {
        if self
            .replay_unavailability(selected_detail, is_library_loading)
            .is_some()
        {
            return None;
        }
        let workout_id = selected_detail?.id();
        self.show_replay(workout_id);
        self.path.last().copied()
    }

    /// Clears the route stack on a selection change.
    pub fn reset_for_selection_change(&mut self) {
        self.path.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use rowplay_core::demo::demo_details;
    use rowplay_core::models::Sport;

    use super::*;

    fn demo_by_id() -> HashMap<i64, WorkoutDetail> {
        demo_details().into_iter().map(|d| (d.id(), d)).collect()
    }

    /// Demo ids. 9001 has no strokes.
    const ROWER_WORKOUT_ID: i64 = 1001;
    const SKIERG_WORKOUT_ID: i64 = 1003;
    const BIKE_WORKOUT_ID: i64 = 1004;
    const STROKELESS_WORKOUT_ID: i64 = 9001;

    #[test]
    fn replay_action_routes_selected_workout() {
        let mut navigation = DetailNavigationState::new();
        navigation.show_replay(42);
        assert_eq!(navigation.path, [Route::Replay { workout_id: 42 }]);
    }

    /// A command closure from the time when
    /// workout A was selected must replay workout B after the selection
    /// changes.
    #[test]
    fn stale_replay_command_targets_newly_selected_workout() {
        let demo = demo_by_id();
        let mut navigation = DetailNavigationState::new();
        let mut selected: Option<i64> = Some(ROWER_WORKOUT_ID);
        // The stale command must not capture the id of the rower test.
        assert!(demo.contains_key(&selected.unwrap_or_default()));

        let selection_sequence = [
            (SKIERG_WORKOUT_ID, Sport::Skierg),
            (BIKE_WORKOUT_ID, Sport::Bike),
            (ROWER_WORKOUT_ID, Sport::Rower),
        ];
        for (workout_id, sport) in selection_sequence {
            selected = Some(workout_id);
            navigation.reset_for_selection_change();

            // The stale closure resolves the selection when it runs.
            let detail = selected.and_then(|id| demo.get(&id));
            navigation.show_replay_for(detail, false);

            assert_eq!(
                navigation.path,
                [Route::Replay { workout_id }],
                "replay command must target the newly selected workout"
            );
            assert_eq!(demo[&workout_id].workout.sport, sport);
        }
    }

    #[test]
    fn replay_command_returns_pushed_route_for_current_selection() {
        let demo = demo_by_id();
        let mut navigation = DetailNavigationState::new();
        let route = navigation.show_replay_for(demo.get(&SKIERG_WORKOUT_ID), false);
        assert_eq!(
            route,
            Some(Route::Replay {
                workout_id: SKIERG_WORKOUT_ID
            })
        );
        assert_eq!(
            navigation.path,
            [Route::Replay {
                workout_id: SKIERG_WORKOUT_ID
            }]
        );
    }

    #[test]
    fn replay_unavailability_matches_push_outcome() {
        type Case<'a> = (
            &'a str,
            Option<&'a WorkoutDetail>,
            bool,
            &'a DetailNavigationState,
            Option<ReplayUnavailability>,
        );

        let demo = demo_by_id();
        let mut presented = DetailNavigationState::new();
        presented.show_replay(1);

        let cases: [Case; 5] = [
            (
                "available",
                demo.get(&ROWER_WORKOUT_ID),
                false,
                &DetailNavigationState::new(),
                None,
            ),
            (
                "loading",
                demo.get(&ROWER_WORKOUT_ID),
                true,
                &DetailNavigationState::new(),
                Some(ReplayUnavailability::LibraryLoading),
            ),
            (
                "already presented",
                demo.get(&ROWER_WORKOUT_ID),
                false,
                &presented,
                Some(ReplayUnavailability::AlreadyPresented),
            ),
            (
                "no selection",
                None,
                false,
                &DetailNavigationState::new(),
                Some(ReplayUnavailability::NoSelection),
            ),
            (
                "no stroke data",
                demo.get(&STROKELESS_WORKOUT_ID),
                false,
                &DetailNavigationState::new(),
                Some(ReplayUnavailability::NoStrokeData),
            ),
        ];

        for (name, detail, loading, state, expected) in cases {
            assert_eq!(
                state.replay_unavailability(detail, loading),
                expected,
                "case {name}"
            );
            let mut state = state.clone();
            let pushed = state.show_replay_for(detail, loading);
            assert_eq!(
                pushed.is_some(),
                expected.is_none(),
                "push outcome must match the policy for {name}"
            );
        }
    }

    #[test]
    fn selection_change_resets_the_stack() {
        let mut navigation = DetailNavigationState::new();
        navigation.show_replay(7);
        assert!(navigation.is_replay_presented());
        navigation.reset_for_selection_change();
        assert!(!navigation.is_replay_presented());
        assert!(navigation.path.is_empty());
    }
}
