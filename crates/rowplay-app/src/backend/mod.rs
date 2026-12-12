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
//!
//! Signing out (`Settings.logOut`, issue #77) runs
//! `rowplay_platform::account`'s ordered teardown: the workers that write the
//! cache (`Sync`, `Live`) hold a lease from [`AppState::writers`] while they
//! run, and the sign-out cancels and waits for them before it deletes. The
//! in-memory copies are reset afterwards through `Settings.accountDataCleared`
//! (wired in `Main.qml`): `Sync`, `Live`, `Replay` and `Library`, whose reload
//! refreshes `Detail`.

pub mod capture_check;
pub mod detail;
pub mod gate;
pub mod library;
pub mod live;
pub mod replay;
pub mod settings;
pub mod sync;
pub mod trace;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use rowplay_core::models::WorkoutDetail;
use rowplay_core::privacy::redact;
use rowplay_platform::account::AccountWriters;
use rowplay_platform::logging::logger;
use rowplay_platform::preferences::{
    FilePreferencesStore, InMemoryPreferencesStore, Preferences, PreferencesStore,
};
use rowplay_platform::token_store::{
    InMemoryTokenStore, KeyringTokenStore, SecretToken, TokenStore, TokenStoreError,
};
use rowplay_platform::workout_cache::{FallbackWorkoutCache, SqliteWorkoutCache, WorkoutCache};
use rowplay_viewmodel::settings::Language;

static APP_STATE: OnceLock<AppState> = OnceLock::new();

/// Test/CI-only environment hooks.
///
/// `ROWPLAY_SYNC_MOCK` and `ROWPLAY_GATE_MEMBER_CHECK` exist for automated
/// runs; compiled out of release builds so a stray variable in a user's
/// environment cannot make a shipped binary serve demo data while looking
/// like a real sync. `ROWPLAY_SYNC_MOCK` also keeps the token in memory: a
/// walk that connects a test token and logs out must never replace, or
/// delete, the developer's real token in the OS keychain.
/// (`ROWPLAY_DATA_DIR`, `ROWPLAY_FORCE_COLOR_SCHEME`,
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
    /// The workers writing the cache, and the sign-out that waits for them.
    pub writers: Arc<AccountWriters>,
    /// Live preferences copy, mutated only on the Qt thread.
    prefs: Mutex<Preferences>,
    /// Mirrors `token_store.load()` so QML only ever sees a bool.
    has_token: AtomicBool,
    /// True when `token_store` is the in-memory stand-in because the OS
    /// keychain could not be opened at all.
    keychain_fallback: bool,
    /// True under `ROWPLAY_SYNC_MOCK`: `token_store` is an in-memory store
    /// that no call reaches the keychain through, so `keychain_available`
    /// keeps what start-up found.
    tokens_in_memory: bool,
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
    /// The process-wide state, opening every service on first use. A test
    /// build opens the services in memory (`AppState::in_memory`).
    pub fn get() -> &'static AppState {
        #[cfg(not(test))]
        let open = AppState::open;
        #[cfg(test)]
        let open = AppState::in_memory;
        APP_STATE.get_or_init(open)
    }

    #[cfg_attr(
        test,
        expect(dead_code, reason = "a test build opens the services in memory")
    )]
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

        let (keychain, keychain_fallback): (Arc<dyn TokenStore>, bool) =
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
        let loaded = keychain.load();
        let keychain_available = !keychain_fallback && keychain_answered(&loaded);
        if !keychain_available {
            log.warn(
                "OS keychain unavailable; the Concept2 token cannot be saved",
                &[],
            );
        }
        // Under `ROWPLAY_SYNC_MOCK` a saved token stays in memory (see
        // `test_env`); the keychain notice keeps what start-up found.
        let tokens_in_memory = test_env("ROWPLAY_SYNC_MOCK").is_some();
        let (token_store, has_token): (Arc<dyn TokenStore>, bool) = if tokens_in_memory {
            (Arc::new(InMemoryTokenStore::default()), false)
        } else {
            (keychain, matches!(loaded, Ok(Some(_))))
        };

        let (cache, cache_error): (Arc<dyn WorkoutCache>, Option<String>) =
            match SqliteWorkoutCache::open_default() {
                Ok(store) => (Arc::new(store), None),
                Err(error) => {
                    let message = redact(&error.to_string());
                    log.warn(
                        "workout cache unavailable; workouts will not persist:",
                        &[&message],
                    );
                    // A log out must still empty the file this run could not
                    // open, or fail and keep the token (issue #77).
                    let fallback = FallbackWorkoutCache::new(|| {
                        SqliteWorkoutCache::open_default()
                            .map(|database| Box::new(database) as Box<dyn WorkoutCache>)
                    });
                    (Arc::new(fallback), Some(message))
                }
            };

        AppState {
            prefs_store,
            token_store,
            cache,
            cache_error,
            writers: AccountWriters::new(),
            prefs: Mutex::new(prefs),
            has_token: AtomicBool::new(has_token),
            keychain_fallback,
            tokens_in_memory,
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

    /// Re-reads the keyring and returns the new flag. A keychain that cannot
    /// be read (locked) keeps the last known flag: after a log out whose token
    /// removal failed for that reason, Log out stays offered for a retry.
    pub fn refresh_has_token(&self) -> bool {
        let loaded = self.token_store.load();
        self.note_keychain(&loaded);
        let has = token_flag(self.has_token(), &loaded);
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
        if self.tokens_in_memory {
            return;
        }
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

/// The services of a test: all in memory, thus a test reads and writes no
/// file and no keychain.
#[cfg(any(test, feature = "quick-test"))]
impl AppState {
    /// Opens the process-wide state with the services in memory, for the
    /// QML component tests (`set_up_quick_test`).
    ///
    /// # Panics
    ///
    /// When the state is already open.
    #[cfg(feature = "quick-test")]
    pub fn open_in_memory() {
        assert!(
            APP_STATE.set(AppState::in_memory()).is_ok(),
            "the app state is already open"
        );
    }

    /// Opens the process-wide state as [`AppState::open_in_memory`] does,
    /// but with the workout cache in the SQLite file `path`.
    ///
    /// # Panics
    ///
    /// When the file cannot be opened, or the state is already open.
    #[cfg(feature = "quick-test")]
    pub fn open_with_cache_file(path: &std::path::Path) {
        let cache = SqliteWorkoutCache::open(path)
            .unwrap_or_else(|error| panic!("open {}: {error}", path.display()));
        let state = AppState {
            cache: Arc::new(cache),
            ..AppState::in_memory()
        };
        assert!(
            APP_STATE.set(state).is_ok(),
            "the app state is already open"
        );
    }

    fn in_memory() -> AppState {
        use rowplay_platform::workout_cache::InMemoryWorkoutCache;
        AppState {
            prefs_store: Arc::new(InMemoryPreferencesStore::default()),
            token_store: Arc::new(InMemoryTokenStore::default()),
            cache: Arc::new(InMemoryWorkoutCache::default()),
            cache_error: None,
            writers: AccountWriters::new(),
            prefs: Mutex::new(Preferences::default()),
            has_token: AtomicBool::new(false),
            keychain_fallback: false,
            tokens_in_memory: true,
            keychain_available: AtomicBool::new(true),
            details: Mutex::new(Arc::new(Vec::new())),
        }
    }
}

/// Whether a token-store call reached the keychain: anything but
/// `Unavailable` (an invalid token is the token's fault, not the store's).
fn keychain_answered<T>(result: &Result<T, TokenStoreError>) -> bool {
    !matches!(result, Err(TokenStoreError::Unavailable(_)))
}

/// The token flag after reading the store: whether it holds a token, or,
/// when it cannot be read, `last`. An unreadable keychain says nothing about
/// the token, and treating it as empty would hide Log out after a log out
/// whose token removal failed.
fn token_flag(last: bool, read: &Result<Option<SecretToken>, TokenStoreError>) -> bool {
    match read {
        Ok(token) => token.is_some(),
        Err(_) => last,
    }
}

#[cfg(test)]
mod tests {
    use rowplay_platform::token_store::{SecretToken, TokenStoreError};

    use super::{keychain_answered, token_flag};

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

    #[test]
    fn an_unreadable_keychain_keeps_the_last_token_flag() {
        let token = SecretToken::new("backend-test-token").unwrap();
        assert!(token_flag(false, &Ok(Some(token))));
        assert!(!token_flag(true, &Ok(None)));
        let locked = Err(TokenStoreError::Unavailable("locked".into()));
        assert!(token_flag(true, &locked), "a failed log out keeps Log out");
        assert!(!token_flag(false, &locked));
    }
}
