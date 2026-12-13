# ADR 0014 — Distribution on Linux, macOS and Windows; tooling and agents verify the builds

Status: accepted

## Context

ADR 0012 gives the packaging procedure for the three platforms. The author
distributes rowplay-qt on Linux, macOS and Windows. The verification uses
framework and language tooling, and an AI agent with computer use. No
person examines a build.

## Decision

### All three platforms are distributed

- A release contains the Linux AppImage, the macOS disk image, and the
  Windows installer and portable `.zip`.
- Each file has its `.sha256` file. One `SHA256SUMS` file lists only the
  attached files.
- Releases are drafts that the author publishes (ADR 0012). Each artifact
  comes only from `release.yml`.

### Windows: CI, then an agent with computer use

CI does these checks:

- The nightly Windows leg builds the application and passes clippy and the
  tests of the application crate. The tests include the gate walk, which
  shows that each screen loads without a QML runtime error.
- The Windows package of `release.yml` passes the launch check of ADR 0012.

CI does not do these checks on Windows:

- The tests of the crates without Qt, which run on Linux only. The test that
  prevents the `keyring` mock store does not run on Windows. In the gate
  walk, a keychain failure changes to a store in memory and does not fail.
- All that is on the screen or uses input: the rendered image, the fonts and
  text scale, the accent and contrast theme, the keyboard and mouse, the 3D
  replay on real GPUs, the installer screens, the uninstall and SmartScreen.

An agent with computer use on a Windows machine does these checks. One run
examined commit `7cee553`, and [roadmap.md](../roadmap.md) lists the open
defects. A run applies only to the build that it examined. If no such check
ran for a release, the release notes say that only CI verifies the Windows
build.

### macOS: an agent with computer use

- Before the author publishes a release, an agent with computer use opens
  the packaged application on a Mac and examines its screens.
- On a Mac, the gate walk can run in a real window, capture each screen
  and run the visual assertions ([CONTRIBUTING.md](../../CONTRIBUTING.md)).

### Signing

- The signing defaults of ADR 0012 apply.
- Distribution does not depend on Developer ID signing, notarisation or
  Windows code signing. The author has not decided on them.

### Release workflow

The release job of `release.yml` does not obey this policy yet. It attaches
only the AppImage, and it does not make sure that the tagged commit passed
CI. Until the workflow changes:

- Tag only a commit whose `CI` run passed.
- The macOS and Windows packages are workflow artifacts of the tagged run. A
  GitHub sign-in is necessary for a download, and the artifacts expire after
  90 days.

The change runs the paid package matrix. Thus it must have the approval of
the author.

## Consequences

- A defect that the tooling and the agent cannot find can get to users. Each
  Windows report gets its own issue.
- An agent cannot hear a screen reader and cannot touch a touch screen. For
  VoiceOver, it examines the text and the accessibility tree instead, by the
  method of the macOS check in [roadmap.md](../roadmap.md). Thus the audio is
  not examined.
- Gatekeeper and SmartScreen warnings are part of the installation until the
  author decides on signing.
- For macOS notarisation, an Apple Developer Program membership, a
  Developer ID certificate and `notarytool` credentials as repository
  secrets are necessary. `macos.sh` must then run
  `notarytool submit --wait` and `stapler staple`.
- For Windows code signing, a certificate and a `signtool sign` step in
  `windows.ps1` are necessary, for the executable and the installer.
  SmartScreen can continue to show a warning until the certificate has a
  reputation.
