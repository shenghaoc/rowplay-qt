# Blender Phase 5.4 — the athlete

Status: **authored, not yet drawn.** The athlete, its sources, its contract
and its exporter are in the tree and tested. The app still draws the old
athlete. ADR 0021's approved Route 3A is used; Route 4 has not been
invoked.

In this document "the athlete" is the modelled one. "The old athlete" is
the copy of the web's hero athlete that the app draws.

## Authoritative source

`assets/replay/authored/rowplay-athlete.blend` is the modelled source
(SHA-256 `38394be6c6a9506aa940ca24ee34f55f191c8928d0204661c71beb8501f783e9`).
Its objects are `rowplayAthlete` and `rowplay-athlete-root`, saved in the
rest pose with no action.
`ASSET_PROVENANCE.md` holds the record of its identity, with every hash in
full.
`sources/rowplay-human-base-male-v1.4.1.blend` preserves the exact reviewed
CC0 snapshot. ASSET_PROVENANCE.md and MANIFEST.json pin both; the anatomical
base remains CC0, with MIT RowPlay modifications. Export/validation tooling
is GPL-3.0-or-later. No human regeneration script is retained.

Bounded one-off Blender editing was explicitly authorized by the owner.
The source anatomy received a uniform scale of 1.1064884850315604, to 1.87 m
before hair. The modelling operations reduced head/feet density, kept hand
loops, cut deliberate jersey/shorts/cuff regions, shaped a short integrated
scalp, and fitted closed shoes from the base's foot dimensions. Eye iris
colour is albedo; no vertex lighting or downloaded maps are used.

The saved mesh has 48,632 triangles against the 60,000 target and 75,000
hard ceiling. The initial allocation is hands 10,992; arms 9,608; torso
7,236; legs 11,392; feet/shoes 1,058; head/neck 6,984; eyes 596; hair 766.
Full height is 1.875918525 m including hair. Shoulder joint breadth is
0.440382419 m. The exporter prints these with the other source
measurements; the joint centres and bone lengths are the GLB's rest pose.
These counts alone do not establish quality.

New anatomical bone centres, helper pivots and heat-solved skin weights are
stored in the .blend. Four normalized influences at most are exported.
The source distribution is 7,029 vertices with one influence, 8,921 with
two, 4,156 with three, and 4,220 with four (28.895% single-influence).
It is a diagnostic, not a quality target. All 19 semantic and 32 helper
hierarchies survive. Each joint is named `athlete` and then its part
(`athleteHips`, `athleteLeftThumbProximal`), without the version prefix
the web athlete's names carry. Final palm/flesh/closure calibration is pending.

## Export

`tools/blender/export_athlete.py` validates the saved source and exports
eight material primitives in Blender 5.3.0, in the rest pose and with no
animation: the body is posed in Rust (ADR 0022). It creates no artistic
geometry. The repeat export is byte-identical for both GLB and contract.
The outputs are `rowplay-athlete.glb` (1,982,036 bytes, SHA-256
`378ea1803427075a4855a4633d1feda85ed4027e4b17303305ec3379f90e0c71`) and
`rowplay-athlete.contract.json` (67 lines, SHA-256
`325f380161e1e697cc31003466854ed07a65e59575f53801cea83113a8b4702a`).
The source SHA is required explicitly, and an incorrect SHA fails before
the source is opened. Ordinary Cargo builds need only committed outputs.

The contract (schema `rowplay.replay.athlete`, no version) holds only what
the GLB does not say: the 19 bone roles, the 32 helper roles, the hand and
sole constants measured on the source's bones and the GLB pin, one record
per line. `replay::athlete` reads joints, rest transforms, inverse binds and
material parameters from the GLB and checks the inverse binds against the
rest transforms, the roles against the hierarchy and the constants'
ranges. `athlete::verify_export_pair` checks that the GLB and the contract
come from one export (the pin's length and SHA-256).

Earlier drafts of this stack exported the web's three cycle clips, carried
over to the new rest bases, with a contract that repeated the skeleton and
held per-vertex hand masks (8,007 lines). Both are gone; the capture tools
derive the hand masks from the source when they need them.
