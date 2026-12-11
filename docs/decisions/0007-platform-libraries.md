# ADR 0007 — Platform libraries and the dependency rule

Status: accepted (2026-09-12); amended 2026-12-11 (the dependency rule)

## Context

Phase 3 gives `rowplay-platform` its production implementations: an HTTP client
for the Concept2 Logbook, an OS-keychain token store, a local workout cache and
a preferences file. ADR 0006 fixed the layering (`app → platform → core`) but
left the external crates open. The constraints were:

- no Qt, and **no tokio**: the app is a Qt event loop, not an async runtime, and
  a second reactor inside a Qt process is a liability;
- the token must never leave the OS credential store, and never reach another
  host over a redirect;
- the MSRV when this decision was made was 1.87 (now 1.88 for qtbridge
  0.3), and CI runs Ubuntu, macOS
  and Windows plus an MSRV job.

## Decision

Four crates, all in `rowplay-platform` only:

| Crate | Version | Role | Why this one |
| --- | --- | --- | --- |
| `ureq` | `3.4.1`, `default-features = false`, `features = ["rustls"]` | blocking Concept2 client | Blocking I/O is what a Qt worker thread wants; `rustls` avoids an OpenSSL build dependency on every platform; `cookies`, `json`, `charset` and the proxy features stay off because the client needs none of them. Its `max_redirects(0)` plus our own redirect policy is what makes the token-leak rules ours. |
| `keyring` | `3.6.3`, `default-features = false`, features `apple-native`, `windows-native`, `sync-secret-service`, `crypto-rust` | Concept2 token store | keyring 4 requires Rust 1.88, above the MSRV at the time of this decision. The later qtbridge 0.3 MSRV increase does not upgrade keyring. keyring 3's backends are `cfg`-gated dependencies, so naming all three in one declaration is safe on every target. It has **no default features**: without one it silently substitutes an in-memory mock store, which would lose the token on quit, so `the_default_credential_store_is_not_the_mock` fails the build's tests if the features are ever dropped. `crypto-rust` encrypts secrets in transit over the session bus without pulling OpenSSL. |
| `rusqlite` | `0.40.2`, `features = ["bundled"]` | workout cache | The only mature Rust SQLite binding, and `bundled` compiles SQLite itself so Windows and macOS CI need no system library or `sqlite3` headers. |
| `directories` | `6.0.0` | data/config paths | Follows each platform's convention (XDG, `Library/Application Support`, `%APPDATA%`) instead of hard-coding one. |

Supporting choices:

- `tempfile` writes the preferences file's temporary (a unique name in the
  same directory, `0600` on Unix, removed if the write fails) before it is
  renamed over the file; the tests use its throwaway directories.
- `serde_json` moves from `rowplay-core`'s dev-dependencies to its dependencies,
  because the Concept2 mapper's contract is "byte slices in, core models out".
  When this ADR was first written no other crate was added to core; the
  amendment below lets core take pure libraries too.
- `chrono` also gains a `rowplay-platform` dependency edge (it was already a
  workspace dependency used by core) for the sync timestamps.
- **`url`** parses the client's URLs and resolves a redirect's `Location`
  (the WHATWG URL Standard). This ADR first kept it out for the size of its
  tree (`idna` → ICU4X) and used a hand-written parser; under the dependency
  rule below size is not a reason. The redirect policy stays ours, because it
  is a policy, not a parser: before `url` resolves a `Location`, `HttpUri`
  refuses whitespace, control characters, backslashes, at-signs and `..`
  segments (plain or percent-encoded), and after it a resolved path with an
  interior `//`; `redirect_target` then fails closed on anything not
  same-origin and secure (loopback excepted).

## The dependency rule (amendment of 2026-12-11)

The owner's rule, for every crate in the workspace and for the tools: **prefer
a maintained, well-established, well-tested library to code we write
ourselves.** Code we maintain alone gets only our own review; a widely used
library gets everyone's. Dependency weight, compile time and the number of
crates in `Cargo.lock` are not, by themselves, reasons to hand-write
something.

1. A library qualifies when it is widely used (its downloads and reverse
   dependencies show it), maintained (a release in about the last year, or a
   stable format that needs none), carries a licence compatible with
   GPL-3.0-or-later, and builds on the workspace MSRV.
2. `rowplay-core` takes such crates too, on top of `serde`, `serde_json`,
   `regex`, `chrono` and `chrono-tz`, when the crate is pure: no file or
   network I/O, no Qt, no clock reads (the clock stays behind
   `datetime::now_*`), no global state. A crate whose I/O sits behind a
   feature is used with that feature off. Core's own rules still sit on top:
   input length is bounded before a crate sees it, and its errors are mapped to
   core's typed errors. One recorded exception: `fitparser` (rival FIT files)
   turns FIT timestamps into `chrono` local date-times, which reads the
   host's time-zone setting. Core keeps only the instant, which that setting
   cannot change; the alternative, decoding raw messages and scaling the
   fields ourselves, would hand-write part of the FIT profile again.
3. The tools follow the same rule: Python in `tools/` uses what its
   environment already ships (NumPy inside Blender), and QML uses Qt's own
   types and controls before a component of ours.
4. Hand-written code stays only with a reason recorded beside it (in a
   comment, its ADR or the roadmap section below):
   - no qualifying library builds on the MSRV (raise the MSRV in its own pull
     request rather than hand-write the feature, when the owner agrees);
   - the output is a contract that a library would change, and the owner has
     not accepted the change (pinned figures, byte-pinned assets, the i18n
     placeholder form);
   - the code is a boundary for untrusted input and the library is looser than
     the boundary needs, in a way a check around it cannot close;
   - nothing does the job.
5. Each replacement lands in its own pull request, keeps the existing tests
   (they become the library's acceptance tests), and states in its
   description every output that changed.
6. When a library replaces hand-written code, the library's behaviour becomes
   the project's behaviour. Don't hand-write code to reproduce the old
   implementation's quirks, leniency or strictness for the sake of preserving
   existing behaviour. Keep old behaviour only where correctness, security or
   data integrity requires it, and record every output that changes.

## Consequences

- Linux builds need the Secret Service client library (`libdbus-1-dev` plus
  `pkg-config`, or `dbus-devel`/`pkgconf` on RHEL) for `libdbus-sys`. CI installs
  it in the Qt-free and MSRV jobs and in the Linux app job; macOS and Windows
  need nothing extra.
- Tests that touch the OS keychain are opt-in via `ROWPLAY_KEYRING_TESTS=1`,
  because CI has no Secret Service and macOS prompts. Everything else uses the
  in-memory mock, and no default-run test opens a socket: the HTTP rules are
  tested against a local `TcpListener`.
- keyring's version, like `qtbridge`'s, is a deliberate pin: bumping it means
  re-checking the backend features and the mock-store guard.
- `ureq`'s transport errors are reduced to a static class before they reach a
  `Concept2Error`, so no error string can carry request detail. That costs some
  diagnostic detail; it is the right trade for a client that holds a bearer
  token.
- Platform's I/O crates stay out of `rowplay-core`. Core's pure crates build
  on the MSRV like everything else, so the parity test oracle keeps building
  with the minimum toolchain.
- Every hand-written routine a library could replace is either replaced or
  listed, with its reason, in the roadmap section "Delegating to established
  libraries".
