# Parity coverage

This document shows how tests and fixtures hold each replay module to its
source. The modules are those of `crates/rowplay-geometry/src/`,
`crates/rowplay-core/src/replay/` and
`crates/rowplay-viewmodel/src/replay/`. A source is the rowplay web
application ("web") or rowplay-studio ("Studio").

rowplay-qt is the lead implementation. No rule tells it to agree with the
web. The tables show only how well the tests examine the code that came
from a source. [source-map.md](source-map.md) gives the source file of each
port and the intended divergences.

## Evidence rule

The source code of rowplay and rowplay-studio is read and is not run
([ADR 0020](decisions/0020-venues-vendored-rowplay-code-is-read-not-run.md)).
The repository holds no fixture that a run of that code made. Thus an
expected value in a test comes from one of these:

- the tests of the source, read and written again in Rust;
- a manual calculation from the constants of the source;
- an invariant;
- a fixture in `tests/fixtures/`, which `tests/fixtures/PROVENANCE.md`
  lists.

A test suite that passes shows that the examined behaviour agrees with the
source. It does not show that the port is correct.

## How to read a row

- **Module** is the Rust module.
- **Source** is the file that the code follows. "Web" and "Studio" name the
  repository.
- **Verdict** is one of three words:
  - `covered`: tests hold each behaviour that came from the source, with
    expected values from the list above.
  - `partial`: tests exist, but the last column names a part that no test
    holds.
  - `none`: no test compares the module with a source. The last column
    gives the reason.
- **Evidence** names the tests or the fixture. A test without a path is a
  unit test in the module.
- **Gap or reason** names the part without a test, or the reason for
  `none`. "Intended divergence" shows that the code does not follow the
  source by design.

## Fixtures

`crates/rowplay-core/tests/parity.rs` reads four replay fixtures. All four
came from Studio.

| Fixture | Test | Tolerance |
| --- | --- | --- |
| `replay-race-gap-parity.json` | `race_gap_parity` | 1e-6 |
| `replay-race-result-parity.json` | `race_result_parity` | The outcome is exact. Times: 0.05 s. Margins: 0.5 m. |
| `replay-rival-sources-parity.json` | `rival_sources_parity` | End points: 1e-3. The bike divisor is exact. |

The same file reads `performance-predictor-parity.json` in
`performance_predictor_matches_pauls_law`, with a tolerance of 0.006 s. Its
cases are Studio's. Its expected values are Paul's Law, calculated by hand,
and not the values of Studio or the web, which compute Riegel's power law
(`docs/source-map.md`). The unit tests of `performance_predictor` hold the
examples of Paul Smith's post (the source of Paul's Law), hand
calculations, the personal fit, the fallbacks to Paul's Law and the rule
that each row of the table names.

## `rowplay-geometry` modules

| Module | Source | Verdict | Evidence | Gap or reason |
| --- | --- | --- | --- | --- |
| `stroke_model` | Web `strokeModel.ts` | partial | 21 unit tests hold `build_stroke_timeline`, `stroke_pose_at` and `fallback_stroke_pose`. | No fixture holds the pipeline. Intended divergences: the pose has no intensity, amplitude or fatigue (ADR 0037), the C1 warp, and the SkiErg drive share, which is the published poling share (`SKIERG_POLING_SHARE`), and the RowErg drive share (`rower_drive_share`). Fix to port back to rowplay (ADR 0035): a row of a log of strokes ends at the end of a drive, or of a crank turn, and holds `round(Δt · spm / 60)` strokes. |
| `motion` | Web `motion.ts` | partial | 10 `warp_*` tests (boundaries, identity at 0.5, monotonic, C1), 10 `governor_*` tests, `damp_factor_is_frame_rate_independent` | Intended divergences: the warp is C1 and the governor has a rollback. Thus no source value exists for them. |
| `motion_graph` | Web `motionGraph.ts` | partial | `timing_sanitises_the_pose` (exact clamps), `rower_sequences_legs_body_arms`, `the_blade_centre_goes_into_the_water_at_the_published_time`, `each_segment_has_its_peak_speed_at_the_published_time`, `the_feather_times_do_not_follow_the_rate`, `the_rower_channels_have_the_correct_derivatives`, `bike_pedals_are_phase_opposed`, `channels_are_c2_across_the_cycle_seam` | No test holds a channel value from the source in the middle of a cycle. Each test pose sets `warped_phase` equal to `phase`, thus no test finds a read of the incorrect phase. |
| `rig_pose` | Studio `ReplayRigPose.swift`. Web `renderer3dRowAvatar.ts` and `renderer3dBikeAvatar.ts` for the calibration. | partial | `rower_seat_leads_the_cycle_from_the_catch` (seat 0.357, sweep 62.0°), `the_rower_trunk_swings_from_the_catch_to_the_finish` (manual calculation, 1e-12), `rower_pose_stays_inside_its_calibration_ranges`, `bike_pedals_ride_the_crank_circle_and_the_wheel_rolls_on_distance`, `the_bike_trunk_leans_into_the_aero_position` | Between the catch and the finish, tests hold the RowErg values only in ranges. The SkiErg rig pose has only the stroke distances, because the reference strokes pose the SkiErg. |
| `row_equipment` | Web `rowRig.ts` | partial | Oar yaw solve: `the_closest_grip_distance_is_the_circles_nearest_point`, `reachable_staged_yaw_passes_through`, `degenerate_oar_falls_back_to_staged_yaw`. Arm: `straight_arm_reaches_full_extension`. Rig: `the_rig_sits_inside_the_real_single_scull_bounds`, `the_blade_goes_from_its_clearance_to_its_depth`. | No test holds an oar yaw from the source. Intended divergence: the rig is a real single scull (span, gate height, inboard, oar length, blade height, catch and finish angles). |
| `ski_equipment` | Web `skiEquipment.ts` | partial | `pole_rubber_matches_fist_calibration`, `pole_sits_inside_the_band` | The tests hold relations and bands. No test holds the other constants. The pole length is the FIS measure, 83 % of the stature. |
| `bike_equipment` | None: Kautz et al. (1991) | not applicable | `the_shoe_pitch_goes_through_the_table` | The table is the source. |
| `hand_grip` | Web `handGrip.ts` | partial | 21 tests of invariants and manual calculations, for example `stage_application_composes_rest_oppose_flex`, `segment_clearance_by_hand`, `every_solved_flexion_stays_within_anatomical_limits`, `closure_is_deterministic` | No test holds a solved closure from the source. The flesh, the sections and the profiles are additions of this project. |
| `wrist` | Web `handGrip.ts` (hand orientation) and the wrist budget of the web motion controller | partial | 7 orientation tests, which follow the web `handGrip.test.ts`, for example `curl_axis_lands_on_the_shaft` and `tilt_relief_preserves_palm_facing`. Budget: `twist_beyond_budget_moves_into_the_forearm`, `in_budget_pose_passes_through_untouched`, `swing_beyond_budget_clamps_on_its_own_axis`. | No test holds a full hand orientation from the source. |
| `quality` | Web `replayRenderer.ts` and `renderer3d.ts` `QUALITY`. Studio `ReplayRenderQuality`. | partial | `budgets_match_the_documented_tiers`, `the_ceilings_are_the_ultra_tier`, `default_is_medium_and_degradation_is_sticky` | The wake, spray and per-catch budgets are the web values. The ring segments (48, 72, 96, 144) are the Studio values. The web lane segments are 48, 80, 112 and 160. No decision exists for them. |
| `arm_ik` | None. The method is from Tolani and others (2000) and Kallmann (2008). | none | 23 tests of the closed form and the feasible ranges | No rowplay source exists. |
| `joint_angles` | None. The convention is the ISB recommendation (Wu and others, 2005). | none | 20 tests of the convention and the ranges | No rowplay source exists. |
| `anchors` | Web `static/replay-assets/README.md` | covered | `the_table_matches_the_readme_rows`, `every_v3_template_has_a_row` | |
| `glb` | Web `renderer3dAssets.ts` (the V3 contract) | covered | `the_vendored_rig_pack_validates` (733,864 bytes), `a_valid_pack_validates`, `failures_name_the_offending_slot` and 8 tests of the reader | |
| `course` | Web `renderer3d.ts` `placeAvatar` and `SPORT_PROFILES`, `renderer3dAvatarKit.ts` | partial | `a_kilometre_is_one_lap_and_the_tangent_follows_the_circle`, `the_route_keeps_the_scaled_loop`, `the_rowing_course_is_the_exported_line_at_the_true_scale`, `the_rowing_circuit_has_two_half_circles_and_the_return_lane`, `the_velodrome_course_is_the_exported_track_at_the_true_scale`, `buried_blades_steady_the_hull_roll`. The lean is not that of the web or of the banking (ADR 0039): `the_curvature_is_that_of_each_turn`, `the_rider_leans_with_the_speed_and_not_with_the_banking`, `the_lean_has_no_step_round_the_velodrome`, `the_skier_leans_into_the_loop`. The surge and the roll noise are not those of the web (ADR 0033), and the heave and the pitch are those of the float (ADR 0037): `the_surge_is_in_the_direction_of_travel`, `the_roll_has_the_measured_range`, and the tests of `surge` and `hull_float`. The gate walk examines the roll of the drawn hull with buried blades. | The web rowed and rode loops; here the RowErg rows the exported 2,000 m line, with a return lane after it (ADR 0038), and the BikeErg rides the measuring line, both at one metre on the screen for each logged metre (ADR 0030). Only the SkiErg keeps the web's loop. |
| `velodrome` | Web `renderer3d.ts` (`makeLaneGeometry`, `addBikeCourseDetails`) for the colours; the geometry and the markings follow the UCI track page, UCI Regulations Part 3 and arXiv 2207.13556 (ADR 0029), not the web. | partial | `the_measuring_line_is_one_lap_long`, `the_lap_closes_and_starts_on_the_home_straight`, `the_banking_is_that_of_a_250_m_track`, `the_route_is_a_stadium_and_not_a_circle`, `the_exported_glb_meets_its_contract`, `the_line_lies_on_the_track_of_the_glb`, `a_line_from_another_export_is_refused` (`build.rs` makes the same check); the export: `the_velodrome_export_matches_its_source` (`asset_hashes`). The colours: `the_track_paint_is_the_webs` (`palette`). The captures of a native window show the track; no gate step examines it. No fixture from a run of the web exists. | The web rides a circle; here the riders ride the stadium-shaped measurement line with its banking, so no position matches the web away from the start. Not ported: the web's lane dashes, its seams on the two riders' lines and its sprint markers. |
| `piste` | Web `renderer3d.ts`, the SkiErg course layer (`addSkierCourseDetails`, the course ring and its edge lines) | partial | `each_rider_has_a_packed_lane_with_two_grooves`, `the_gates_go_into_the_two_sectors_in_turn`, `the_course_faces_up`, `the_venue_radii_agree`, `the_venue_surfaces_and_the_course_do_not_cross`. The comb and gate counts: `snow_marks_and_gates_match_the_web` (`quality`). The colours: `the_snow_paint_is_the_webs` (`palette`). The captures of a native window show the course; no gate step examines it. No fixture from a run of the web exists. | No test holds the lane, groove, comb or gate sizes or the gate sectors against the source. Not ported: the web's groom texture on the ring, its `snow-02` maps, its undulating ground, and the tube shape of the lanes, which are flat strips here. |
| `equipment` | Web sport avatars, `rowRig.ts`, `bikeRig.js` | partial | `a_swept_and_feathered_oar_follows_the_web_euler_xyz_composition`, `the_right_oar_sweeps_and_feathers_and_the_left_mirrors`, `blade_roll_squares_in_the_drive`, `poles_cranks_and_wheels_turn_about_their_axes`, `the_layout_places_the_repeated_templates`. The gate walk examines the blade roll of each drawn leaf. | No test holds the blade roll signs of each side against the source. The gate walk examines them from the direction of the drawn blade faces. |
| `grip` | Web sport avatars (grip frames) and `handGrip.ts` | partial | `closure_surfaces_use_the_per_sport_grip_contract_options`, `shafts_point_where_the_anatomy_needs_them`, `flat_window_opens_through_the_drive_only`, `smoothstep_matches_the_three_blend`, `warped_cycle_wraps_like_euclidean_modulo`. `tests/athlete_body.rs`: `the_grip_seats_the_recorded_digits`, `the_skierg_thumb_wraps_onto_the_fingers`. `tests/athlete_deformation.rs`: `the_skierg_thumb_wraps_the_grip_on_the_skin`. The gate walk examines the digit contact counts. | No test holds a grip frame from the source. The contact counts are the record of this athlete, not source values. |
| `pose` | Web `rowRig.ts` and `bikeRig.js` (rig geometry) | partial | `rower_targets_mirror_and_feet_stay_on_the_stretcher`, `bike_soles_ride_the_pedals_and_the_pelvis_sits_over_the_saddle`, `the_skierg_has_no_rig_targets` | Intended divergence: the RowErg cockpit is a real single scull (seat, heels, pelvis). `just hero-fit` and `the_athlete_fits_the_boat_inside_every_bound` hold its bounds. |
| `body` | ADR 0022. The RowErg oar solve follows web `placeArms`. | partial | `tests/athlete_body.rs`: `the_rower_oar_yaw_is_solved_with_the_arm`, `the_hands_close_on_every_step`, `the_soles_reach_their_targets_on_every_step`, `nothing_jumps_between_steps` | No test holds the solved oar yaw against the source. |
| `materials` | Web `renderer3dAssets.ts` (material roles) | partial | `ids_round_trip_and_match_the_v3_pack_order`, `every_role_resolves_to_a_theme_key_or_the_venue_palette`, `theme_keys_exist_in_theme_qml` | No test holds the metalness and roughness values against a source. |
| `venue`, `venue_runtime`, `venue_qml` | The vendored venues, which a bake of the web builder made | none | `tests/venue_contract.rs` validates each venue against its contract. `crates/rowplay-app/tests/asset_hashes.rs` holds the SHA-256 of each file. The unit tests of `venue_qml` rewrite a sample of balsam's QML and fail on a form, a material or a group that the build cannot place. | The repository has no generator, thus no test can compare a venue with the web builder (ADR 0020). |

These modules have no source. Their verdict is `none`, because
no parity exists to examine. Their own tests hold them.

| Module | Subject | Tests |
| --- | --- | --- |
| `athlete` | The reader of the athlete GLB | 28 unit tests |
| `body/stroke`, `stroke_clip` | The SkiErg reference strokes and their IK | 6 unit tests in `stroke_clip`, `tests/athlete_checks.rs`, `tests/athlete_body.rs` |
| `body/deformation` | The deformation block of the frame | 2 unit tests, `tests/athlete_deformation.rs` |
| `grip_surface` | The grip surfaces, measured on the drawn equipment | 9 unit tests |
| `hand_flesh` | The finger backs, the thumb pad, the thumb flesh and the skin of the distal thumb phalanx, measured on the athlete mesh | `tests/athlete_body.rs`: `the_skierg_thumb_wraps_onto_the_fingers`. `tests/athlete_deformation.rs`: `the_skierg_thumb_wraps_the_grip_on_the_skin` |
| `rowing_shell`, `ski_pole`, `bike`, `environment`, `dressing` | The contracts of the authored assets | 12, 4, 4, 3 and 3 unit tests |
| `instance_table` | The tier prefixes of the instance tables | 2 unit tests |
| `frame` | The frame layout (255 floats) | `the_blocks_are_contiguous_and_the_length_is_stable`, `the_json_layout_names_every_offset` |

`tests/pose_budget.rs` holds the time of the pose solve. It is not a parity
test.

## `rowplay-core` replay modules

| Module | Source | Verdict | Evidence | Gap or reason |
| --- | --- | --- | --- | --- |
| `engine` | Web `engine.ts`. Studio for the tick-driven `ReplayState`. | covered | 12 tests: `sample_at_*`, `replay_state_*`, `replay_speed_presets_round_trip`. `the_position_is_smooth_and_the_frame_is_linear`, the property test of the seek, `the_clock_is_the_workout_clock`, `the_figures_hold_in_the_finish_glide`, `the_figures_hold_in_a_rest` and `the_line_ends_at_the_logbook_time` have no source. | Fix to port back to rowplay (ADR 0034): the playback is on the workout clock from 0 s, the line starts at (0, 0) and ends at the logbook time, and a finish glide follows the last row. The clock has the rests of an interval workout in it (ADR 0036). |
| `comparability` | Web `comparabilityGuard.ts` | covered | `classifies_time_axis_markers` | |
| `race_gap` | Web `replayGap.ts`, Studio `ReplayRaceGap` | covered | `race_gap_parity` and the unit tests, among them `the_gap_is_the_time_since_the_leader_was_there` (hand-computed cases) | Fix to port back to rowplay (ADR 0034): the gap in seconds is the time since the leader was at the trailer's logged distance, and the ghost is on the shared workout clock with no first-stroke offset. The fixture holds the new values. |
| `travel` | — | rowplay-qt only | `each_athlete_starts_from_rest`, `the_blades_hold_the_hull_only_at_the_start`, `the_glide_is_the_motion_with_no_push`, `the_guard_never_acts_on_a_log`, `the_athlete_goes_to_the_rest_pose`, `the_cranks_turn_with_the_wheel_after_the_finish`, two property tests, and on three public Concept2 logs, read in their source formats (`test_logs`, `the_readers_give_the_rows_of_the_sources`), `a_log_of_strokes_has_one_stroke_for_each_row`, `a_real_log_needs_no_guard` and `the_scene_meets_the_logbook_finish` | The standing start and the finish glide (ADR 0034). The start runs to the end of the second drive (ADR 0035). |
| `rests` | — | rowplay-qt only | `the_clock_holds_the_work_time_in_a_rest`, `the_rests_come_from_the_splits`, `a_rest_is_at_the_end_of_its_rep_in_the_rows` | The rests on the clock (ADR 0036). |
| `scene` | — | rowplay-qt only | `the_scene_of_each_log_is_continuous` (real logs, fixtures, demos), `each_rest_is_a_glide_to_a_stop` (a public interval log and demo 1005), `the_clock_holds_the_rests`, `a_pause_is_in_its_row`, `a_short_pause_holds_water`, `a_rest_at_the_finish_is_no_part` and a property test | The scene in parts, cut at the rests and the pauses (ADR 0036). |
| `race_result` | Studio `ReplayRaceResult` | covered | `race_result_parity` and 8 unit tests | Intended divergence from the web: the finish is the first interpolated crossing. Fix to port back to rowplay (ADR 0034): the finish times are on the workout clock from 0 s, not from the first stroke. The fixture holds the new values. |
| `rivals` | Web `sources.ts`, Studio `ReplayRival*` | covered | `rival_sources_parity` and 17 unit tests of the CSV, TCX and FIT parsers | The FIT reader does not make the CRC trailer mandatory. Tracked in #268. |
| `theme` | Web `renderer.ts` `COLORS_*` and `VENUES_*` | partial | `palettes_cover_every_sport_and_theme`. In the view-model: `the_foam_is_the_webs`. | The test examines only the format of each colour. No test holds the colour values, apart from the foam. |

## `rowplay-viewmodel` replay modules

| Module | Source | Verdict | Evidence | Gap or reason |
| --- | --- | --- | --- | --- |
| `hud` | The web replay page | covered | `strings_come_from_the_core_formatters`, `the_race_gap_follows_the_webs_side_and_rounding`, `the_race_is_finished_within_the_webs_tolerance_of_the_end`, `the_rest_counts_down_in_whole_seconds` and 3 other tests | The field order, the numeric block and the rest countdown have no web equivalent. |
| `camera` | Web `renderer3d.ts` (camera rigs and the camera block of `render`) | partial | `constants_match_the_web_source_when_the_reference_checkout_exists` compares the constants with the web lines. Behaviour: `playing_damps_toward_the_target_with_the_web_rates`, `ghost_pullback_and_midpoint_focus_engage_when_ghost_is_placed`, `narrow_ghost_widens_the_pullback_scale_per_sport`, `a_wide_pair_forces_comparison_pullback_from_the_horizontal_fov`, `a_far_ghost_on_the_velodrome_leaves_the_camera_on_the_rider`, `the_velodrome_framing_holds_through_the_hysteresis_band`, `the_velodrome_pair_keeps_both_riders_in_the_picture`, `the_rower_and_the_pair_have_the_long_lens`, `the_rowing_camera_stays_over_the_water`, `the_camera_follows_a_bend_and_does_not_cut_it`; the gate probes the framing on the demo race. | The constants test does nothing if `reference/rowplay` is absent. The behaviour tests use values that the Rust code calculates. The mirror view has no web equivalent. The velodrome framing gate (`GHOST_FRAME_ENGAGE`, ADR 0029) has no web equivalent: the web BikeErg rode a 1 km circle, where the pair framing holds. The vertical fit of the BikeErg pair (`BIKE_PAIR_BOX`) has no web equivalent either. The lag is along the lane and across it (ADR 0038); the web's lag is in the scene. |
| `palette` | Web `renderer3d.ts` `SUN_OFFSETS`. The colours come from `theme`. | partial | `the_outdoor_key_lights_are_the_web_constants`, `the_hall_key_light_is_almost_vertical`, `the_foam_is_the_webs`, `sky_palettes_follow_the_sport_and_scheme`. | The colours have the gap of `theme`. Intended: the BikeErg key light is almost vertical, the light of the hall's roof, and not the web's `SUN_OFFSETS`. |
| `tier` | None. The module maps a tier to Qt settings. | none | 8 tests, for example `texture_set_counts_match_the_readme` and `shadows_only_at_high_and_ultra` | No source exists for the Qt mapping. The entity budgets come from `quality`. |

These modules have no source. Their verdict is `none`, for the same reason.

| Module | Subject | Tests |
| --- | --- | --- |
| `water` | The inputs of the particle effects | 14 unit tests, and `tests/blade_entry.rs` for the entry of the blade |
| `race` | The rule that a rival has the sport of the player | 6 unit tests |

## Open gaps

- **Stroke pipeline.** No fixture holds `build_stroke_timeline` and
  `stroke_pose_at`.
- **Motion graph.** No test holds a channel value from the source. No test
  makes sure that the graph reads `phase` and not `warped_phase`.
- **RowErg oar yaw.** No test holds a yaw of `solve_rower_oar_yaw` or of the
  body solver against the source.
- **Hand and wrist.** No test holds a solved grip closure or a full hand
  orientation from the source.
- **Chase camera.** The constants test does nothing without the reference
  checkout. No test holds the camera output for a state against the source.
- **Quality.** The ring segment counts have no decision: keep the Studio
  values or use the web values.
- **Constants without a test.** These are the 2D palette colours, the
  bike frame constants and the material scalars.
- **Blade roll signs.** No test holds the sign of each side against the
  source.

## When you change a module

- If you add a module that follows a source, add its row in the same pull
  request.
- If you add or remove a test that a row names, change the row.
- If you close a gap, remove it from the list.
