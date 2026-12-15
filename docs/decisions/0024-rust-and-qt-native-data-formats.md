# ADR 0024 — rowplay-qt is the lead implementation; its data formats are Rust's and Qt's

Status: accepted.

## Context

RowPlay has three implementations by the same owner: rowplay (web),
rowplay-studio (Swift) and rowplay-qt. The owner does not develop the first
two actively.

## Decision

1. **rowplay-qt is the lead implementation.** rowplay and rowplay-studio
   are prior art, not authorities. Nothing in this repository must agree
   with their format, structure, names or output. Work here does not wait
   for them.
2. **Their source can be read for behaviour. Their code is never run**
   (ADR 0020). Material copied from them keeps exact licence and
   provenance facts (ADR 0002).
3. **Format, structure and names are those of Rust and Qt.** The core is
   idiomatic Rust. The UI and the scene are Qt.
   - Use a mechanism that Qt or Cargo supplies before you write one.
   - A general-purpose tool that moves data between two parts of this
     project shows that the data is in the incorrect location.
   - Do not rename or remove names, module layout, fixtures or i18n ids
     for this rule.
4. **Rust computes the values that it uses from the embedded assets.**
   - `crates/rowplay-app/src/replay/assets.rs` embeds each such asset with
     `include_bytes!` and reads it one time, at first use, behind
     `std::sync::LazyLock`.
   - The readers are in `rowplay_viewmodel::replay`. They read the mesh
     roles and leaf bounds of the V3 pack, and the athlete.
   - If a value takes more than approximately 20 ms to compute in a
     release build, `build.rs` computes it. `build.rs` writes a Rust table
     of that type with plain `write!` lines. The measured grip surfaces
     (110 ms) are such a value.
5. **Data that only QML uses does not go through Rust.** It is in the
   asset, where balsam generates it (the light materials of the venues).
   Or it is QML properties that `build.rs` writes into the balsam
   component: the colours, texture bindings, shadow roles and instance
   groups of each venue component.
6. **Numbers cross the bridge as lists of numbers.** Per-frame and
   per-step values are flat numeric lists, with their names adjacent to
   them. Examples are the pose frame and the grip poses. Structured values
   that QML reads one time for each change stay `serde_json` values, as in
   the qtbridge examples of Qt.

## Consequences

- Each format is recorded with its decision: the replay packs in ADR 0008,
  the instance tables in ADR 0016, the venue components in ADR 0020 and
  the athlete GLB in ADR 0022.
- At first use, the read of the V3 pack takes 1.3 ms and the read of the
  athlete takes 1.3 ms (medians, release build, Windows). The two GLBs
  add 2.7 MB to the binary.
- A change of format in an asset is a new export and a new pin of the
  changed bytes.
