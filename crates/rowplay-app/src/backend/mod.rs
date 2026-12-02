// SPDX-License-Identifier: GPL-3.0-or-later
//! Process-wide composition root for the QML backends.
//!
//! qtbridge creates QML singletons through `Default::default()` when QML first
//! resolves them, so the platform services they share cannot be handed in
//! through a constructor: they live in one lazily-initialised `AppState`
//! (Studio's `Concept2SyncController` + `AppPreferences` + library wiring,
//! which Phase 3 deferred to this layer).
//!
//! Privacy invariants: the Concept2 token never crosses the Qt bridge — only
//! the `has_token` flag does — and every user-data string that can reach QML
//! or a log line goes through `rowplay_core::privacy::redact`.

pub mod detail;
pub mod gate;
pub mod library;
pub mod live;
pub mod replay;
pub mod settings;
pub mod sync;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use rowplay_core::models::WorkoutDetail;
use rowplay_core::privacy::redact;
use rowplay_platform::logging::logger;
use rowplay_platform::preferences::{
    FilePreferencesStore, InMemoryPreferencesStore, Preferences, PreferencesStore,
};
use rowplay_platform::token_store::{
    InMemoryTokenStore, KeyringTokenStore, TokenStore, TokenStoreError,
};
use rowplay_platform::workout_cache::{InMemoryWorkoutCache, SqliteWorkoutCache, WorkoutCache};
use rowplay_viewmodel::settings::Language;

static APP_STATE: OnceLock<AppState> = OnceLock::new();

/// Test/CI-only environment hooks.
///
/// `ROWPLAY_SYNC_MOCK` and `ROWPLAY_GATE_MEMBER_CHECK` exist for automated
/// runs; compiled out of release builds so a stray variable in a user's
/// environment cannot make a shipped binary serve demo data while looking
/// like a real sync. (`ROWPLAY_DATA_DIR`, `ROWPLAY_FORCE_COLOR_SCHEME`,
/// `ROWPLAY_FORCE_CONTRAST` and `ROWPLAY_EXIT_AFTER_FRAMES` are deliberately
/// *not* here: those are documented user-facing overrides, and the last one
/// is what the packaged release bundles are launched with to prove they
/// start — see `tools/package/`.)
#[cfg(debug_assertions)]
pub fn test_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

#[cfg(not(debug_assertions))]
pub fn test_env(_name: &str) -> Option<String> {
    None
}

/// The services shared by every QML backend singleton.
pub struct AppState {
    /// Durable preferences (atomic JSON file; in-memory when unwritable).
    pub prefs_store: Arc<dyn PreferencesStore>,
    /// OS keychain token store (in-memory mock when the keyring is unusable).
    pub token_store: Arc<dyn TokenStore>,
    /// Workout cache; `cache_error` explains why it is unusable, if it is.
    pub cache: Arc<dyn WorkoutCache>,
    /// Redacted reason the cache could not be opened (`None` when healthy).
    pub cache_error: Option<String>,
    /// Live preferences copy, mutated only on the Qt thread.
    prefs: Mutex<Preferences>,
    /// Mirrors `token_store.load()` so QML only ever sees a bool.
    has_token: AtomicBool,
    /// True when `token_store` is the in-memory stand-in because the OS
    /// keychain could not be opened at all.
    keychain_fallback: bool,
    /// Whether the OS keychain answered its last load, save or clear: false
    /// after a `TokenStoreError::Unavailable` (no Secret Service, a locked
    /// or denied keychain) and with the in-memory stand-in. Settings says so
    /// beside the token instead of only logging it (issue #172).
    keychain_available: AtomicBool,
    /// The loaded workout library, shared by the `Library` and `Detail`
    /// singletons (written by `Library.reload`, read by `Detail`).
    details: Mutex<Arc<Vec<WorkoutDetail>>>,
}

impl AppState {
    /// The process-wide state, opening every service on first use.
    pub fn get() -> &'static AppState {
        APP_STATE.get_or_init(AppState::open)
    }

    fn open() -> AppState {
        let log = logger("app-state");
        let prefs_store: Arc<dyn PreferencesStore> = match FilePreferencesStore::open_default() {
            Ok(store) => Arc::new(store),
            Err(error) => {
                log.warn(
                    "preferences unavailable; using an in-memory store:",
                    &[&error],
                );
                Arc::new(InMemoryPreferencesStore::default())
            }
        };
        let prefs = prefs_store.load().unwrap_or_else(|error| {
            log.warn("preferences unreadable; using defaults:", &[&error]);
            Preferences::default()
        });

        let (token_store, keychain_fallback): (Arc<dyn TokenStore>, bool) =
            match KeyringTokenStore::new() {
                Ok(store) => (Arc::new(store), false),
                Err(error) => {
                    log.warn(
                        "OS keychain unavailable; tokens will not persist:",
                        &[&error],
                    );
                    (Arc::new(InMemoryTokenStore::default()), true)
                }
            };
        let loaded = token_store.load();
        let has_token = matches!(loaded, Ok(Some(_)));
        let keychain_available = !keychain_fallback && keychain_answered(&loaded);
        if !keychain_available {
            log.warn(
                "OS keychain unavailable; the Concept2 token cannot be saved",
                &[],
            );
        }

        let (cache, cache_error): (Arc<dyn WorkoutCache>, Option<String>) =
            match SqliteWorkoutCache::open_default() {
                Ok(store) => (Arc::new(store), None),
                Err(error) => {
                    let message = redact(&error.to_string());
                    log.warn(
                        "workout cache unavailable; workouts will not persist:",
                        &[&message],
                    );
                    (Arc::new(InMemoryWorkoutCache::default()), Some(message))
                }
            };

        AppState {
            prefs_store,
            token_store,
            cache,
            cache_error,
            prefs: Mutex::new(prefs),
            has_token: AtomicBool::new(has_token),
            keychain_fallback,
            keychain_available: AtomicBool::new(keychain_available),
            details: Mutex::new(Arc::new(Vec::new())),
        }
    }

    /// The current preferences snapshot.
    #[must_use]
    pub fn prefs(&self) -> Preferences {
        self.prefs.lock().expect("preferences lock").clone()
    }

    /// Applies `update` to the live preferences and persists them.
    pub fn update_prefs(&self, update: impl FnOnce(&mut Preferences)) -> Result<(), String> {
        let next = {
            let mut prefs = self.prefs.lock().expect("preferences lock");
            update(&mut prefs);
            prefs.clone()
        };
        self.prefs_store
            .save(&next)
            .map_err(|error| redact(&error.to_string()))
    }

    /// Whether a Concept2 token is stored. QML only ever sees this flag.
    #[must_use]
    pub fn has_token(&self) -> bool {
        self.has_token.load(Ordering::Relaxed)
    }

    /// Re-reads the keyring and returns the new flag.
    pub fn refresh_has_token(&self) -> bool {
        let loaded = self.token_store.load();
        self.note_keychain(&loaded);
        let has = matches!(loaded, Ok(Some(_)));
        self.has_token.store(has, Ordering::Relaxed);
        has
    }

    /// Whether the OS keychain answered its last call (see the field).
    #[must_use]
    pub fn keychain_available(&self) -> bool {
        self.keychain_available.load(Ordering::Relaxed)
    }

    /// Records whether the keychain answered a token-store call. The
    /// in-memory stand-in never counts as the keychain.
    pub fn note_keychain<T>(&self, result: &Result<T, TokenStoreError>) {
        let available = !self.keychain_fallback && keychain_answered(result);
        self.keychain_available.store(available, Ordering::Relaxed);
    }

    /// The active UI language (English fallback like the web).
    #[must_use]
    pub fn language(&self) -> Language {
        Language::from_preference(self.prefs().language.as_deref())
    }

    /// The current library snapshot (cheap `Arc` clone).
    #[must_use]
    pub fn details(&self) -> Arc<Vec<WorkoutDetail>> {
        Arc::clone(&self.details.lock().expect("details lock"))
    }

    /// Publishes a freshly loaded library snapshot.
    pub fn set_details(&self, details: Vec<WorkoutDetail>) {
        *self.details.lock().expect("details lock") = Arc::new(details);
    }
}

/// Whether a token-store call reached the keychain: anything but
/// `Unavailable` (an invalid token is the token's fault, not the store's).
fn keychain_answered<T>(result: &Result<T, TokenStoreError>) -> bool {
    !matches!(result, Err(TokenStoreError::Unavailable(_)))
}

#[cfg(test)]
mod tests {
    use super::keychain_answered;
    use rowplay_platform::token_store::TokenStoreError;

    #[test]
    fn only_an_unavailable_store_counts_as_a_missing_keychain() {
        assert!(keychain_answered::<()>(&Ok(())));
        assert!(keychain_answered::<()>(&Err(TokenStoreError::Invalid(
            "token is empty"
        ))));
        assert!(!keychain_answered::<()>(&Err(
            TokenStoreError::Unavailable("platform credential store failure".to_owned())
        )));
    }
}
