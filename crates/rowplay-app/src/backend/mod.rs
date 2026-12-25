// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared state of the QML backends for the process.
//!
//! qtbridge creates a QML singleton with `Default::default()`, thus a
//! constructor cannot supply the platform services. The singletons get them
//! from one lazy `AppState`.
//!
//! Privacy invariants: the Concept2 token does not cross the Qt bridge,
//! only the `has_token` flag does. Each string of user data that can go to
//! QML or to a log line goes through `rowplay_core::privacy::redact`.
//!
//! A log out (`Settings.logOut`) runs the ordered teardown of
//! `rowplay_platform::account`. The workers that write the cache (`Sync`,
//! `Live`) hold a lease from [`AppState::writers`]. After the delete,
//! `Settings.accountDataCleared` (connected in `Main.qml`) resets `Sync`,
//! `Live`, `Replay` and `Library`, and the `Library` reload refreshes
//! `Detail`.

pub(crate) mod capture_check;
pub(crate) mod detail;
pub(crate) mod gate;
pub(crate) mod library;
pub(crate) mod live;
pub(crate) mod replay;
pub(crate) mod settings;
pub(crate) mod srgb_probe;
pub(crate) mod sync;
pub(crate) mod trace;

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
    FallbackTokenStore, InMemoryTokenStore, KeyringTokenStore, SecretToken, TokenStore,
    TokenStoreError,
};
use rowplay_platform::workout_cache::{FallbackWorkoutCache, SqliteWorkoutCache, WorkoutCache};
use rowplay_viewmodel::settings::Language;

static APP_STATE: OnceLock<AppState> = OnceLock::new();

/// Reads an environment variable that only tests and CI use.
///
/// Release builds ignore `ROWPLAY_SYNC_MOCK` and `ROWPLAY_GATE_MEMBER_CHECK`,
/// thus a release binary cannot show demo data as a real sync.
/// `ROWPLAY_SYNC_MOCK` also keeps the token in memory, to protect the real
/// token of the developer in the OS keychain.
///
/// `ROWPLAY_DATA_DIR`, `ROWPLAY_FORCE_COLOR_SCHEME`, `ROWPLAY_FORCE_CONTRAST`
/// and `ROWPLAY_EXIT_AFTER_FRAMES` are user overrides and do not use this
/// function. The package scripts in `tools/package/` use the last one.
#[cfg(debug_assertions)]
pub(crate) fn test_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

#[cfg(not(debug_assertions))]
pub(crate) fn test_env(_name: &str) -> Option<String> {
    None
}

/// The services that all QML backend singletons share.
pub(crate) struct AppState {
    /// The preferences: a JSON file, or memory if the file is not writable.
    pub prefs_store: Arc<dyn PreferencesStore>,
    /// The token store: the OS keychain, or memory if the keyring fails.
    pub token_store: Arc<dyn TokenStore>,
    /// The workout cache.
    pub cache: Arc<dyn WorkoutCache>,
    /// The redacted reason why the cache did not open, or `None`.
    pub cache_error: Option<String>,
    /// The workers that write the cache, and the log out that waits for them.
    pub writers: Arc<AccountWriters>,
    /// The current preferences. Only the Qt thread changes them.
    prefs: Mutex<Preferences>,
    /// The result of `token_store.load()` as a flag for QML.
    has_token: AtomicBool,
    /// True if `token_store` is in memory because the OS keychain did not
    /// open.
    keychain_fallback: bool,
    /// True with `ROWPLAY_SYNC_MOCK`. No call goes to the keychain, thus
    /// `keychain_available` keeps the value from start-up.
    tokens_in_memory: bool,
    /// True if the OS keychain answered its last load, save or clear. False
    /// after a `TokenStoreError::Unavailable` and with the store in memory.
    /// Settings shows this state.
    keychain_available: AtomicBool,
    /// The loaded workout library. `Library.reload` writes it, and `Detail`
    /// reads it.
    details: Mutex<Arc<Vec<WorkoutDetail>>>,
}

impl AppState {
    /// Returns the state of the process. The first call opens each service.
    /// A test build opens the services in memory (`AppState::in_memory`).
    pub(crate) fn get() -> &'static AppState {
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
                    // A log out must remove the token that an earlier run
                    // saved in the keychain, or fail and keep the token.
                    let fallback = FallbackTokenStore::new(|| {
                        KeyringTokenStore::new().map(|store| Arc::new(store) as Arc<dyn TokenStore>)
                    });
                    (Arc::new(fallback), true)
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
        // See `test_env` for `ROWPLAY_SYNC_MOCK`.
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
                    // A log out must empty the file that this run did not open,
                    // or fail and keep the token.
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

    /// Returns a copy of the current preferences.
    #[must_use]
    pub(crate) fn prefs(&self) -> Preferences {
        self.prefs.lock().expect("preferences lock").clone()
    }

    /// Applies `update` to the preferences and saves them.
    pub(crate) fn update_prefs(&self, update: impl FnOnce(&mut Preferences)) -> Result<(), String> {
        let next = {
            let mut prefs = self.prefs.lock().expect("preferences lock");
            update(&mut prefs);
            prefs.clone()
        };
        self.prefs_store
            .save(&next)
            .map_err(|error| redact(&error.to_string()))
    }

    /// Returns true if the store holds a Concept2 token.
    #[must_use]
    pub(crate) fn has_token(&self) -> bool {
        self.has_token.load(Ordering::Relaxed)
    }

    /// Reads the keyring again and returns the new flag. If the keychain is
    /// not readable, the flag keeps its last value, thus Log out stays
    /// available.
    pub(crate) fn refresh_has_token(&self) -> bool {
        let loaded = self.token_store.load();
        self.note_keychain(&loaded);
        let has = token_flag(self.has_token(), &loaded);
        self.has_token.store(has, Ordering::Relaxed);
        has
    }

    /// Returns true if the OS keychain answered its last call.
    #[must_use]
    pub(crate) fn keychain_available(&self) -> bool {
        self.keychain_available.load(Ordering::Relaxed)
    }

    /// Records if the keychain answered a token-store call. The store in
    /// memory is not the keychain.
    pub(crate) fn note_keychain<T>(&self, result: &Result<T, TokenStoreError>) {
        if self.tokens_in_memory {
            return;
        }
        let available = !self.keychain_fallback && keychain_answered(result);
        self.keychain_available.store(available, Ordering::Relaxed);
    }

    /// Returns the UI language, with English as the fallback.
    #[must_use]
    pub(crate) fn language(&self) -> Language {
        Language::from_preference(self.prefs().language.as_deref())
    }

    /// Returns the current library snapshot.
    #[must_use]
    pub(crate) fn details(&self) -> Arc<Vec<WorkoutDetail>> {
        Arc::clone(&self.details.lock().expect("details lock"))
    }

    /// Publishes a new library snapshot.
    pub(crate) fn set_details(&self, details: Vec<WorkoutDetail>) {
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
    pub(crate) fn open_in_memory() {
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
    pub(crate) fn open_with_cache_file(path: &std::path::Path) {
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

/// Runs the body of a worker. Returns `None` if it panics, thus the worker can
/// report the panic to the Qt thread. The panic hook writes the panic to the
/// log.
fn catch_panic<T>(body: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).ok()
}

/// Takes every queued event of a worker. Returns `None` when there is no
/// receiver. When the worker has stopped, the receiver is dropped.
fn drain_events<T>(events: &mut Option<std::sync::mpsc::Receiver<T>>) -> Option<Vec<T>> {
    let receiver = events.take()?;
    let mut drained = Vec::new();
    loop {
        match receiver.try_recv() {
            Ok(event) => drained.push(event),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                *events = Some(receiver);
                break;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
        }
    }
    Some(drained)
}

/// Returns true if a token-store call reached the keychain, that is, for
/// each result other than `Unavailable`.
fn keychain_answered<T>(result: &Result<T, TokenStoreError>) -> bool {
    !matches!(result, Err(TokenStoreError::Unavailable(_)))
}

/// Returns the token flag after a read of the store: true for a token, or
/// `last` if the read failed. A failed read gives no data about the token,
/// and an empty result hides Log out.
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
