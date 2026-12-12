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

    /// Clears the route stack on a selection change.
    pub fn reset_for_selection_change(&mut self) {
        self.path.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use rowplay_core::demo::demo_details;

    use super::*;

    fn demo_by_id() -> HashMap<i64, WorkoutDetail> {
        demo_details().into_iter().map(|d| (d.id(), d)).collect()
    }

    /// Demo ids. 9001 has no strokes.
    const ROWER_WORKOUT_ID: i64 = 1001;
    const STROKELESS_WORKOUT_ID: i64 = 9001;

    #[test]
    fn replay_action_routes_selected_workout() {
        let mut navigation = DetailNavigationState::new();
        navigation.show_replay(42);
        assert_eq!(navigation.path, [Route::Replay { workout_id: 42 }]);
    }

    #[test]
    fn replay_unavailability_cases() {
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
