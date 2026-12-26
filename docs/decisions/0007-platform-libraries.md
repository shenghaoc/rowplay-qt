# ADR 0007 — Platform libraries and the dependency rule

Status: accepted

## Context

`rowplay-platform` has the production services: the Concept2 Logbook client,
the token store in the OS keychain, the workout cache and the
preferences. ADR 0006 sets the crate layers. These constraints apply:

- No tokio. The application runs a Qt event loop. A second
  reactor in a Qt process is a risk.
- The token stays in the OS credential store. A redirect must not send it
  to a different host.
- CI builds on Linux, macOS and Windows.

## Decision

`rowplay-platform` uses these I/O crates. No other crate uses them.

| Crate | Version and features | Function | Reason |
| --- | --- | --- | --- |
| `ureq` | `3.4.1`, no default features, `rustls` | Concept2 client | A Qt worker thread uses blocking I/O. `rustls` makes an OpenSSL build unnecessary. The client needs no `cookies`, `json`, `charset` or proxy feature. `max_redirects(0)` with the redirect policy of the project prevents a token leak. |
| `keyring` | `4.2.0`, default features (`v1`) | token store | `v1` selects the native store of each platform: Keychain Services, the Credential Manager and the Secret Service. The Secret Service store uses `zbus` and `crypto-rust`, thus it needs no C library and no OpenSSL. |
| `rusqlite` | `0.40.2`, `bundled` | workout cache | `bundled` compiles SQLite, thus no platform must have a system library or headers. |

Other choices:

- `QStandardPaths` gives the directories: `AppLocalDataLocation` for the
  cache and `StateLocation` for the log. Qt has no location for logs on
  macOS, thus the log is in `~/Library/Logs`, which Console.app shows.
- `QSettings` keeps the preferences in the native store of each platform:
  the property list `io.github.shenghaoc.rowplay-qt` on macOS, the registry
  key `HKCU\Software\shenghaoc.github.io\rowplay-qt` on Windows and
  `~/.config/shenghaoc.github.io/rowplay-qt.conf` on Linux. The names are
  the application name and the organization domain. With `ROWPLAY_DATA_DIR`
  the store is `<dir>/preferences.ini`. If that path is not Unicode, the
  preferences are off, because a `QString` cannot have the path. Qt replaces
  a file in one step. The file has the usual mode of a settings file,
  `0644`, because it holds no logbook data and no token.
- `tracing` is the log interface, and `tracing-subscriber` writes the lines.
  One formatter redacts each line, thus no call can omit the redaction. The
  events of other crates are off, because they can contain user data.
- `rolling-file` `0.2.0` rolls the log file. It writes each line in one
  piece. When a rename fails, it continues with the current file. It cannot
  set the mode of a file, thus the mode `0700` of the folder protects the
  files. The application sets that mode at each start, because the folder
  can exist with a different one.
  - `file-rotate` `0.9.0` can set the mode, but it panics if a user deletes
    an older file while the application runs, or if a second instance rolls
    the same file.
  - `logroller` `0.2.0` can also set the mode, but it loses each line while
    the rename fails.
- `serde_json` is a dependency of `rowplay-core`, because the Concept2
  mapper gets byte slices and gives core models.
- `rowplay-platform` uses `chrono` for the sync timestamps.
- `url` parses the URLs of the client and resolves the `Location` of a
  redirect (the WHATWG URL Standard). The redirect policy stays ours,
  because it is a policy and not a parser:
  - Before `url` resolves a `Location`, `HttpUri` refuses white space,
    control characters, backslashes, at signs, a scheme with no `//` and
    `..` segments (plain or percent-encoded).
  - After the resolve, it refuses a path with an interior `//`.
  - `redirect_target` then refuses each target that is not same-origin and
    secure. Loopback is the exception.

## The dependency rule

This rule applies to each crate of the workspace and to the tools: use a
maintained, established and tested library before you write the code. Code
that only this project maintains gets only this project's review. The size
of a dependency, the compile time and the number of crates in `Cargo.lock`
are not reasons to write the code.

1. A library is acceptable if:
   - many projects use it (its downloads and reverse dependencies show
     this);
   - it is maintained (a release in approximately the last year, or a
     stable format that needs no release);
   - its licence is compatible with GPL-3.0-or-later;
   - it builds on the MSRV of the workspace.
2. `rowplay-core` can use such a crate, in addition to `serde`,
   `serde_json`, `regex`, `chrono` and `chrono-tz`, if the crate has no
   file or network I/O, no clock read and no global state. The clock
   stays behind `datetime::now_*`. If the I/O of a crate is behind a
   feature, core uses the crate with that feature off.
   - Core bounds the input length before a crate gets the input, and it
     maps the errors of the crate to its own typed errors.
   - Exception: `fitparser` changes FIT timestamps into `chrono` local
     date-times, which read the time zone of the host. Core keeps only the
     instant, which the time zone does not change. The alternative is to
     write part of the FIT profile again.
3. The tools obey the same rule. Python in `tools/` uses what its
   environment supplies (NumPy in Blender). QML uses the types and controls
   of Qt before a component of the project.
4. Code that the project writes stays only with a reason. Record the reason
   in a comment, in its ADR or in the list
   [below](#hand-written-code-that-stays). These are the permitted reasons:
   - No acceptable library builds on the MSRV. If the owner agrees, raise
     the MSRV in a separate pull request.
   - The output is a contract that a library changes, and the owner did not
     accept the change. Examples: pinned values, byte-pinned assets and the
     placeholder form of the catalogues.
   - The code is a boundary for input that is not trusted, and the library
     accepts more than the boundary permits. A check around the library
     cannot close the gap.
   - No library does the work.
5. Put each replacement in a separate pull request. Keep the tests, which
   then become the acceptance tests of the library. In the description,
   give each output that changes.
6. When a library replaces code of the project, the behaviour of the
   library becomes the behaviour of the project. Do not write code that
   copies the old behaviour. Keep old behaviour only if correctness,
   security or data integrity makes it necessary, and record each output
   that changes.

### Hand-written code that stays

- **Accessor readers** (`rowplay-geometry::glb`). The gltf-rs readers do
  unchecked arithmetic on counts and offsets from the file.
- **`rowplay_core::num` and the `demo` generator.** Their output is the web
  output. Their unit tests pin selected web values. No fixture pins all of
  their output.
- **The i18n placeholders and `Tr.t`.** `i18n/README.md` fixes the
  catalogue format.
- **Periodic stroke solution** (`rowplay-geometry::surge`). The ODE
  crates (`ode_solvers`) solve an initial-value problem. The stroke is a
  periodic problem, and a fixed-point iteration on one cycle is shorter than
  a shooting method on top of such a crate.
- **Monotone cubic curve** (`rowplay-geometry::monotone_curve`).
  `scirs2-interpolate` is the one crate with many users. It brings file I/O,
  a clock and global state, which the replay does not permit, and its PCHIP reads
  out of bounds for two samples.
- **`ChartUtils.niceInterval`.** The automatic interval of Qt Graphs does not
  give the ticks of the chart.

## Consequences

- A build needs no system library for `keyring`. At run time, Linux needs a
  session bus and a Secret Service.
- `keyring` has no store in memory. With `v1` it selects the platform store
  at the first `Entry::new`. If that store is not available (for example,
  no session bus on Linux), `Entry::new` fails, and the token store reports
  `Unavailable`. The application then keeps the token in memory
  (`FallbackTokenStore`). A log out removes the token in memory, then opens
  the keychain again to remove the token of an earlier run. If the keychain
  still does not open, the user is signed out on this device, and the
  application tells the user that the keychain can still hold a token.
- Tests that use the keychain run only with `ROWPLAY_KEYRING_TESTS=1`. CI
  has no Secret Service, and macOS shows a prompt.
- No default test opens a socket to a different host. The tests of the HTTP
  rules use a local `TcpListener`.
- Before you change the `keyring` major version, examine the store that
  `v1` selects on each platform.
- The client changes each `ureq` transport error to a static class before
  it makes a `Concept2Error`. Thus no error text can contain request data.
  The cost is less diagnostic data.
- The I/O crates of `rowplay-platform` stay out of `rowplay-core`. The pure
  crates of core build on the MSRV, as all other code does.
