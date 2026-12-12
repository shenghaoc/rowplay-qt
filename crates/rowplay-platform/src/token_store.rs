// SPDX-License-Identifier: GPL-3.0-or-later
//! The token storage boundary.
//!
//! The Concept2 API token is the only credential of the app. Only the OS
//! keychain holds it ([`KeyringTokenStore`]).

use std::sync::{Arc, Mutex};

use rowplay_core::privacy::PrivacySafeLogger;

use crate::logging::logger;

/// The service name in the OS credential store.
pub(crate) const KEYCHAIN_SERVICE: &str = "com.rowplay-qt.concept2-token";

/// The account name in the OS credential store.
pub(crate) const KEYCHAIN_ACCOUNT: &str = "default";

/// The environment variable that turns on the tests of the real keychain
/// (value `1`). CI has no Secret Service, and macOS shows a prompt.
#[cfg(test)]
const KEYRING_TEST_ENV: &str = "ROWPLAY_KEYRING_TESTS";

pub(crate) const MAX_TOKEN_LEN: usize = 512;

/// A Concept2 personal API token.
///
/// Only `SecretToken::expose` gives the value. The type has no `Display`, is
/// not serializable, and its `Debug` prints a placeholder. The drop overwrites
/// the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretToken(Vec<u8>);

impl SecretToken {
    /// Validates and wraps a token: trimmed, not empty, printable ASCII, limited length.
    pub fn new(raw: &str) -> Result<Self, TokenStoreError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TokenStoreError::Invalid("token is empty"));
        }
        if trimmed.len() > MAX_TOKEN_LEN {
            return Err(TokenStoreError::Invalid("token is too long"));
        }
        if !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(TokenStoreError::Invalid(
                "token contains non-printable or non-ASCII characters",
            ));
        }
        Ok(SecretToken(trimmed.as_bytes().to_vec()))
    }

    /// Returns the raw token. Use it only for the HTTP `Authorization` header.
    #[must_use]
    pub(crate) fn expose(&self) -> &str {
        std::str::from_utf8(&self.0).expect("validated ASCII")
    }

    /// Returns the length in bytes, which is safe to log.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `false` for each constructed token.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for SecretToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretToken([REDACTED])")
    }
}

impl Drop for SecretToken {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

/// Token store failures. A message does not contain the token.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum TokenStoreError {
    /// The token is not valid.
    #[error("invalid Concept2 token: {0}")]
    Invalid(&'static str),
    /// The store is not available, for example a locked keychain.
    #[error("token store unavailable: {0}")]
    Unavailable(String),
}

/// Keychain storage for the Concept2 token.
pub trait TokenStore: Send + Sync {
    /// Returns the stored token, if there is one.
    fn load(&self) -> Result<Option<SecretToken>, TokenStoreError>;
    /// Stores the token.
    fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError>;
    /// Removes the token. Succeeds if no token is stored.
    fn clear(&self) -> Result<(), TokenStoreError>;
}

/// An in-memory token store for tests and demo mode.
#[derive(Debug, Default)]
pub struct InMemoryTokenStore {
    token: Mutex<Option<SecretToken>>,
}

impl TokenStore for InMemoryTokenStore {
    fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
        Ok(self.token.lock().expect("token lock").clone())
    }

    fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError> {
        *self.token.lock().expect("token lock") = Some(token.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), TokenStoreError> {
        *self.token.lock().expect("token lock") = None;
        Ok(())
    }
}

type OpenKeychain = dyn Fn() -> Result<Arc<dyn TokenStore>, TokenStoreError> + Send + Sync;

/// An in-memory token store that replaces a keychain that did not open.
///
/// The keychain can hold the token of an earlier run. Thus
/// [`TokenStore::clear`] removes the token in memory, then opens the
/// keychain again and removes the token there. If the keychain does not
/// open or the removal fails, the clear returns that error, but the token
/// in memory is already removed.
pub struct FallbackTokenStore {
    memory: InMemoryTokenStore,
    open_keychain: Box<OpenKeychain>,
}

impl FallbackTokenStore {
    /// Makes an empty store. `open_keychain` opens the keychain that it
    /// replaces.
    #[must_use]
    pub fn new(
        open_keychain: impl Fn() -> Result<Arc<dyn TokenStore>, TokenStoreError> + Send + Sync + 'static,
    ) -> Self {
        FallbackTokenStore {
            memory: InMemoryTokenStore::default(),
            open_keychain: Box::new(open_keychain),
        }
    }
}

impl std::fmt::Debug for FallbackTokenStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FallbackTokenStore")
            .field("memory", &self.memory)
            .finish_non_exhaustive()
    }
}

impl TokenStore for FallbackTokenStore {
    fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
        self.memory.load()
    }

    fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError> {
        self.memory.save(token)
    }

    fn clear(&self) -> Result<(), TokenStoreError> {
        self.memory.clear()?;
        (self.open_keychain)()?.clear()
    }
}

/// The token store in the OS keychain.
///
/// keyring selects the native store of the platform: Keychain Services on
/// macOS, the Credential Manager on Windows and the Secret Service on Linux.
/// It has no fallback store in memory. If the platform store is not
/// available, [`KeyringTokenStore::new`] fails.
///
/// `keyring::Entry::get_password` returns a `String`, which is not zeroed.
/// [`SecretToken`] copies it into memory that the drop wipes.
pub struct KeyringTokenStore {
    entry: keyring::Entry,
    logger: PrivacySafeLogger<'static>,
}

impl std::fmt::Debug for KeyringTokenStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyringTokenStore")
    }
}

impl KeyringTokenStore {
    /// Makes a store for the Concept2 entry of the app.
    pub fn new() -> Result<Self, TokenStoreError> {
        Self::with_service(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
    }

    /// Makes a store for a service and account pair, for the opt-in tests.
    pub(crate) fn with_service(service: &str, account: &str) -> Result<Self, TokenStoreError> {
        let entry = keyring::Entry::new(service, account)
            .map_err(|error| TokenStoreError::Unavailable(backend_class(&error).to_owned()))?;
        Ok(KeyringTokenStore {
            entry,
            logger: logger("token-store"),
        })
    }

    fn fail(&self, action: &str, error: &keyring::Error) -> TokenStoreError {
        let class = backend_class(error);
        self.logger.warn(
            "Concept2 token store operation failed",
            &[
                &action as &dyn std::fmt::Display,
                &class as &dyn std::fmt::Display,
            ],
        );
        TokenStoreError::Unavailable(class.to_owned())
    }
}

impl TokenStore for KeyringTokenStore {
    fn load(&self) -> Result<Option<SecretToken>, TokenStoreError> {
        match self.entry.get_password() {
            Ok(password) => SecretToken::new(&password).map(Some),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(self.fail("load", &error)),
        }
    }

    fn save(&self, token: &SecretToken) -> Result<(), TokenStoreError> {
        self.entry
            .set_password(token.expose())
            .map_err(|error| self.fail("save", &error))
    }

    fn clear(&self) -> Result<(), TokenStoreError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(self.fail("clear", &error)),
        }
    }
}

/// Returns a coarse class of a keyring failure. Do not format the error
/// itself: `keyring::Error::Ambiguous` formats its credentials with `Debug`.
fn backend_class(error: &keyring::Error) -> &'static str {
    match error {
        keyring::Error::PlatformFailure(_) => "platform credential store failure",
        keyring::Error::NoStorageAccess(_) => "credential store is not accessible",
        keyring::Error::NoEntry => "no stored credential",
        keyring::Error::BadEncoding(_) => "stored credential is not UTF-8",
        keyring::Error::TooLong(_, _) => "credential attribute is too long",
        keyring::Error::Invalid(_, _) => "credential attribute is invalid",
        keyring::Error::Ambiguous(_) => "stored credential is ambiguous",
        keyring::Error::NoDefaultStore => "no credential store on this platform",
        _ => "unknown credential store failure",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keychain that opens at sign-out gets the removal.
    #[test]
    fn a_fallback_clears_the_keychain_that_opens_again() {
        let keychain = Arc::new(InMemoryTokenStore::default());
        keychain
            .save(&SecretToken::new("earlier-run").unwrap())
            .unwrap();
        let reopened = Arc::clone(&keychain);
        let store =
            FallbackTokenStore::new(move || Ok(Arc::clone(&reopened) as Arc<dyn TokenStore>));
        store.save(&SecretToken::new("this-run").unwrap()).unwrap();
        store.clear().expect("the keychain opened");
        assert!(
            keychain.load().unwrap().is_none(),
            "removed from the keychain"
        );
        assert!(store.load().unwrap().is_none(), "removed from memory");
    }

    #[test]
    fn validates_tokens() {
        assert!(SecretToken::new("").is_err());
        assert!(SecretToken::new("   ").is_err());
        assert!(SecretToken::new("has space").is_err());
        assert!(SecretToken::new("ünïcode").is_err());
        assert!(SecretToken::new(&"a".repeat(MAX_TOKEN_LEN + 1)).is_err());
        let token = SecretToken::new("  abc123DEF  ").unwrap();
        assert_eq!(token.expose(), "abc123DEF");
        assert_eq!(token.len(), 9);
        assert!(!token.is_empty());
    }

    #[test]
    fn debug_never_prints_the_token() {
        let token = SecretToken::new("supersecretvalue").unwrap();
        let debug = format!("{token:?}");
        assert!(!debug.contains("supersecretvalue"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn in_memory_store_round_trips() {
        let store = InMemoryTokenStore::default();
        assert_eq!(store.load().unwrap(), None);
        let token = SecretToken::new("abc123").unwrap();
        store.save(&token).unwrap();
        assert_eq!(
            store.load().unwrap().as_ref().map(SecretToken::expose),
            Some("abc123")
        );
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
        store.clear().unwrap();
    }

    #[test]
    fn errors_do_not_leak_tokens() {
        let err = TokenStoreError::Unavailable("keychain locked".into());
        assert_eq!(err.to_string(), "token store unavailable: keychain locked");
    }

    /// A host with no session bus (a CI runner on Linux) has no Secret
    /// Service. There the constructor must give a privacy-safe class.
    #[test]
    fn the_keyring_store_constructs_with_the_app_identifier() {
        match KeyringTokenStore::new() {
            Ok(store) => assert_eq!(format!("{store:?}"), "KeyringTokenStore"),
            Err(error) => assert!(
                error.to_string().starts_with("token store unavailable: "),
                "{error}"
            ),
        }
    }

    #[test]
    fn backend_classes_are_privacy_safe() {
        for error in [
            keyring::Error::NoEntry,
            keyring::Error::BadEncoding(vec![b's', b'e', b'c']),
            keyring::Error::TooLong("service".into(), 32),
            keyring::Error::Invalid("service".into(), "cannot be empty".into()),
        ] {
            let class = backend_class(&error);
            let message = TokenStoreError::Unavailable(class.to_owned()).to_string();
            assert!(!message.contains("sec"), "{message}");
            assert!(message.len() < 80, "{message}");
        }
    }

    fn keyring_tests_enabled() -> bool {
        std::env::var(KEYRING_TEST_ENV).is_ok_and(|value| value == "1")
    }

    /// The account name contains the process id, so that the test cannot
    /// overwrite a real token.
    #[test]
    fn keychain_round_trip_is_opt_in() {
        if !keyring_tests_enabled() {
            return;
        }
        let account = format!("rowplay-qt-test-{}", std::process::id());
        let store = KeyringTokenStore::with_service(KEYCHAIN_SERVICE, &account).unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);

        let token = SecretToken::new("test-token-abc123").unwrap();
        store.save(&token).unwrap();
        assert_eq!(
            store.load().unwrap().as_ref().map(SecretToken::expose),
            Some("test-token-abc123")
        );

        // The keyring mock makes a new, empty credential for each entry. Thus
        // a second store shows that the value is in the OS store.
        let reopened = KeyringTokenStore::with_service(KEYCHAIN_SERVICE, &account).unwrap();
        assert_eq!(
            reopened.load().unwrap().as_ref().map(SecretToken::expose),
            Some("test-token-abc123"),
            "the token did not survive a second entry"
        );

        store
            .save(&SecretToken::new("replaced-token").unwrap())
            .unwrap();
        assert_eq!(
            store.load().unwrap().as_ref().map(SecretToken::expose),
            Some("replaced-token")
        );

        store.clear().unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }
}
