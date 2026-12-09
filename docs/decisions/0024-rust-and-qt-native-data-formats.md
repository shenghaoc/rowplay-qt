# ADR 0024 — rowplay-qt is the lead implementation; its data formats are Rust's and Qt's

Status: accepted (2026-12-09, owner-directed).

## Context

RowPlay exists in three implementations by the same owner: rowplay (web),
rowplay-studio (Swift) and rowplay-qt. The first two are not being actively
developed.

## Decision

1. **rowplay-qt is the lead implementation.** rowplay and rowplay-studio are
   prior art to read when useful, not authorities. Nothing in this
   repository needs to match their format, structure, naming or output, and
   work here does not wait on them.
2. **Behaviour may be read from their source; their code is never run**
   (ADR 0020). Anything actually copied from them keeps exact licence and
   provenance facts (ADR 0002).
3. **Format, structure and naming are Rust's and Qt's.** The core is
   idiomatic Rust, and the UI and the scene are Qt. What Qt and Cargo
   already provide is preferred over a mechanism of our own, and a
   general-purpose tool written to move data between two parts of this
   project is a sign the data is in the wrong place. Existing names, module
   layout, fixtures and i18n ids are not renamed or removed for this.
4. **Rust computes what it consumes from the embedded assets.** An asset
   whose values Rust needs is embedded with `include_bytes!` and read once,
   at first use, behind `std::sync::LazyLock`, by the readers in
   `rowplay_viewmodel::replay`: the V3 pack's mesh roles and leaf bounds,
   and the athlete. A value that takes more than about 20 ms to compute in
   a release build is computed by `build.rs` instead, which writes a table
   of that type with plain `write!` lines: the measured grip surfaces
   (110 ms).
5. **What only QML consumes never passes through Rust.** It lives where Qt
   expects it: in the asset, so balsam generates it (the venues' light
   materials), or as QML properties (each venue component's dark colours,
   texture bindings and instance groups, which `build.rs` writes beside
   balsam's component).
6. **Numbers cross the bridge as lists of numbers.** Per-frame and per-step
   values are flat numeric lists with their names beside them, like the
   pose frame and the grip poses. Structured values that QML reads once per
   change stay `serde_json` values, as in Qt's qtbridge examples.

## Consequences

- The formats this gives are recorded with the decisions they belong to:
  the replay packs in ADR 0008, the instance tables in ADR 0016, the venue
  components in ADR 0020 and the athlete's GLB in ADR 0022.
- Start-up reads the V3 pack (1.3 ms) and the athlete (1.3 ms) on first use,
  measured as medians of 21 runs in a release build on the owner's Windows
  machine; the two GLBs add 2.7 MB to the binary.
- A change of format in an asset is a re-export, and a re-pin of the bytes
  that changed.
