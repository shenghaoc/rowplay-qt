// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Replay` QML singleton (Phase 5a assets and scene, Phase 5b
//! playback): asset metadata, load state, the resolved venue palette and
//! key light, and the playback transport whose every tick produces one flat
//! frame bundle for the scene.
//!
//! A thin adapter over `rowplay_viewmodel::replay` and
//! `rowplay_core::replay`: the contract validation, the material-role table,
//! the palettes, the rig-pose solver, the athlete posing, the chase camera
//! and the race with its one-sport rule (`race::Race`) all live Qt-free;
//! this object shapes them into bridge types. QML
//! drives `tick(dt)` from one `FrameAnimation` and reads `poseFrame` in one
//! `onFrameChanged` handler — exactly one bridge crossing per frame (spec
//! R1.3), counted at the single emission site.

use qtbridge::QmlElement;
use qtbridge::qobject;
use rowplay_core::demo::DEFAULT_WORKOUT_ID;
use rowplay_core::models::Sport;
use rowplay_core::replay::engine::ReplaySpeed;
use rowplay_core::replay::motion::PerfGovernor;
use rowplay_core::replay::motion_graph::sample_motion_graph;
use rowplay_core::replay::quality::RenderQuality;
use rowplay_core::replay::rig_pose::{SportRigPose, solve_rig_pose};
use rowplay_core::replay::stroke_model::{
    StrokePose, catch_transitions, fallback_stroke_pose, reduced_motion, stroke_pose_at,
};
use rowplay_platform::logging::logger;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Side};
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::camera::{CameraInput, CameraState, chase, mirror_view};
use rowplay_viewmodel::replay::course::{
    AccentCues, GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS, Placement, accents, advance_anim_phase, place,
};
use rowplay_viewmodel::replay::equipment::{
    crank_rotation, layout_json as equipment_layout_json, pole_rotation, pole_visual_rotation,
    roll_rotation, wheel_rotation, write_rower_frame, yaw_rotation,
};
use rowplay_viewmodel::replay::frame;
use rowplay_viewmodel::replay::grip::{athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::hud::{hud_bundle, hud_numbers, hud_strings, race_finished};
use rowplay_viewmodel::replay::pose::{PolePlacement, rig_targets};
use rowplay_viewmodel::replay::race::Race;
use rowplay_viewmodel::replay::tier::tier_settings_json;
use rowplay_viewmodel::replay::water;
use rowplay_viewmodel::replay::{anchors, glb, materials, palette, venue_runtime};

use crate::backend::{AppState, trace};
use crate::replay::assets;

/// The three sports in the sidebar filter's order.
const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

/// The playback speed presets (core `ReplaySpeed`, sidebar order).
const SPEEDS: [ReplaySpeed; 5] = [
    ReplaySpeed::Half,
    ReplaySpeed::One,
    ReplaySpeed::OneAndHalf,
    ReplaySpeed::Two,
    ReplaySpeed::Four,
];

/// The web clamps a frame delta to 100 ms (`clampDt`).
const MAX_DT_SECONDS: f64 = 0.1;

/// Backend for the 3D replay route.
pub struct ReplayBackend {
    // Constants resolved at construction.
    asset_mode: String,
    validation_mode: String,
    material_specs: serde_json::Value,
    mesh_roles: serde_json::Value,
    /// The 19 frame bones' joint names, frame order, from the athlete's GLB.
    bone_names: serde_json::Value,
    /// The shoulder half-angle helpers' joint names, left then right, or
    /// none when the athlete has no such helpers (ADR 0025).
    shoulder_half_names: serde_json::Value,
    anchors: serde_json::Value,
    mirror_anchors: serde_json::Value,
    scene_names: Vec<String>,
    frame_layout: serde_json::Value,
    equipment_layout: serde_json::Value,
    speed_labels: Vec<String>,
    // Tier settings resolved from (quality, sport) — the scene reads this
    // to apply shadows, MSAA, textures.
    tier_settings: serde_json::Value,
    quality_index: i64,
    // Load state: the startup validation result, then the scene's report.
    load_state: String,
    error_text: String,
    // Palette inputs.
    sport_index: i64,
    scheme_dark: bool,
    sky_sun: String,
    ground_color: String,
    live_paint: String,
    ghost_paint: String,
    // Key light (web SUN_OFFSETS / SHADOW_TARGET_HEIGHT), metres.
    sun_offset: Vec<f64>,
    shadow_target_height: f64,
    // Playback (Phase 5b).
    athlete: &'static Athlete,
    solver: Option<BodySolver>,
    // Capture-walk close-up camera (T8): frames the athlete's torso and
    // hands instead of the chase view while the phase-shot walk takes a
    // "-closeup" twin. Chase state is untouched so it flips back cleanly.
    closeup_camera: bool,
    // Capture-walk blade lens (issue #129): frames both RowErg blades for the
    // rower phase shots' "-blades" twin, so their roll reads (squared through
    // the drive, feathered in the recovery). Chase state is untouched.
    blade_camera: bool,
    // Capture-walk corrective probe (ADR 0025): the frame's two shoulder
    // shape weights are forced far past their range for one twin grab, so
    // the gate sees whether Qt draws the model's last shapes on the shirt.
    corrective_probe: bool,
    /// Capture-strip override: when ≥ 0, `advance` poses with the guard's
    /// `fallback_stroke_pose(sport, step/2000·τ, 30)` and `metres = step·3`
    /// so a frame named `stepN.png` is the same sample as guard step N.
    /// −1 (default) uses the loaded workout's timeline.
    guard_cycle_step: i64,
    /// The loaded workout and its rival. The view-model's [`Race`] decides
    /// which rival may join and when it leaves; this object only shows it.
    race: Option<Race>,
    camera: CameraState,
    anim_phase: f64,
    last_distance: f64,
    dirty: bool,
    reduce_motion: bool,
    aspect: f64,
    // Water effects (Blender Phase 7): what the Qt particle systems read.
    // The bundle is beside the 241-float frame, not in it.
    water_frame: Vec<f32>,
    water_layout: serde_json::Value,
    /// The trail behind each stern, for laying it at once after a seek.
    wake_trail: Vec<f32>,
    ghost_wake_trail: Vec<f32>,
    /// The foam colour for the scheme (`theme.foam`).
    foam_color: String,
    /// The last stroke the catch counter saw; `None` after a seek or a
    /// load, so the jump itself is never counted as a catch.
    water_last_stroke: Option<StrokePose>,
    water_catches: u32,
    water_seek_serial: u32,
    /// `ROWPLAY_WATER_EFFECTS=off`: a look-only override, read in every build.
    water_switched_off: bool,
    frame: Vec<f32>,
    frame_seq: i64,
    hud_text: String,
    playing: bool,
    progress: f64,
    duration_seconds: f64,
    speed_index: i64,
    has_workout: bool,
    workout_id: i64,
    emit_count: u64,
    /// `replayChanged` emissions, counted at the single emission site like
    /// `emit_count` (the scene re-walks its rules on every one of them).
    replay_notify_count: u64,
    /// `playbackChanged` emissions, counted the same way (the scene's tick
    /// animation runs only while `playing` says so, #93).
    playback_notify_count: u64,
    // Per-sport finger grip table (Phase 7): the helpers' objectNames and
    // their final local rotations, solved once per sport switch and applied
    // QML-side.
    grip_helpers: Vec<String>,
    /// Four floats per helper of `grip_helpers`, the rotation's `x, y, z, w`.
    grip_poses: Vec<f32>,
    /// Contact count of the current table ("n/m digit contacts").
    grip_contacts: String,
    /// The rowing water's mirror camera for this frame (`camera::mirror_view`);
    /// empty for the other sports.
    mirror_camera: Vec<f64>,
    // Ghost (Phase 5c); its strokes are the rival's, in `race`.
    ghost_frame: Vec<f32>,
    ghost_camera: CameraState,
    ghost_anim_phase: f64,
    ghost_last_distance: f64,
    has_ghost: bool,
    gap_text: String,
    verdict_text: String,
    /// The ghost workout's id (−1 without a ghost), kept so its labels can be
    /// re-formatted when the language or time zone changes.
    ghost_id: i64,
    /// The ghost workout's date and distance, formatted like the web's
    /// `fmtDate(ghost.date)` / `fmtDistance(ghost.distance)` for the race
    /// verdict's `{date}` / `{distance}` (#79). Empty without a ghost.
    ghost_date_text: String,
    ghost_distance_text: String,
    // Governor (Phase 5c).
    governor: PerfGovernor,
    /// True = Automatic (governor applies degradation); false = pinned tier.
    governor_auto: bool,
    /// The effective quality after governor degradation (may differ from
    /// `quality_index` when the governor has stepped down).
    effective_quality: i64,
    /// Diagnostics text for the developer strip (updated at ~4 Hz).
    diagnostics_text: String,
    diag_counter: u32,
}

impl Default for ReplayBackend {
    fn default() -> Self {
        let dev_dir = assets::dev_assets_dir();

        // Development re-validates the on-disk pack at startup so an edited
        // asset fails loudly with its slot name; release relies on the
        // build-time validation of exactly the bundled bytes.
        let (validation_mode, mesh_roles, load_state, error_text) = match &dev_dir {
            Some(dir) => match assets::validate_on_disk(dir, "rowplay-rigs-v3.glb") {
                Ok(library) => (
                    "startup".to_owned(),
                    mesh_roles_json(&library),
                    "loading".to_owned(),
                    String::new(),
                ),
                Err(error) => (
                    "startup".to_owned(),
                    serde_json::Value::Object(serde_json::Map::new()),
                    "error".to_owned(),
                    error.to_string(),
                ),
            },
            None => (
                "build".to_owned(),
                mesh_roles_json(assets::library()),
                "loading".to_owned(),
                String::new(),
            ),
        };
        if load_state == "error" {
            logger("replay").error("replay assets failed validation:", &[&error_text]);
        }

        let athlete = assets::embedded_athlete();
        let mut specs = Vec::new();
        for role in materials::ALL_ROLES {
            let spec = role.spec();
            // The athlete's surfaces keep the PBR values authored on it.
            let (metalness, roughness) = athlete.material(role).map_or(
                (f64::from(spec.metalness), f64::from(spec.roughness)),
                |authored| (authored.metalness, authored.roughness),
            );
            specs.push(serde_json::json!({
                "id": role.as_id(),
                "themeKey": spec.theme_key,
                "venue": spec.venue,
                "metalness": metalness,
                "roughness": roughness,
                "ghostOpacity": spec.ghost_opacity(role),
            }));
        }
        let bone_names = serde_json::Value::Array(
            athlete
                .bones
                .iter()
                .map(|&joint| {
                    // The loader checked every bone against the skeleton; an
                    // empty name would fail the scene's joint check.
                    serde_json::Value::from(
                        athlete.joints.get(joint).map_or("", |j| j.name.as_str()),
                    )
                })
                .collect(),
        );
        let shoulder_half_names = serde_json::Value::Array(
            athlete
                .shoulder_halves
                .iter()
                .flat_map(|halves| [halves.left, halves.right])
                .map(|joint| serde_json::Value::from(athlete.joints[joint].name.as_str()))
                .collect(),
        );

        // The README anchor table: primary clone (index 0) and mirror clone
        // (index 1) positions and yaws. QML places one `Rigs` at the primary
        // anchors and a second at the mirror anchors for multi-instance
        // templates (oars, skis, wheels).
        let build_anchors = |clone_index: u8| -> Vec<serde_json::Value> {
            anchors::ANCHORS
                .iter()
                .map(|row| {
                    let position = anchors::clone_position(row.template, clone_index);
                    let yaw = anchors::clone_yaw(row.template, clone_index);
                    serde_json::json!({
                        "template": row.template,
                        "position": [position[0], position[1], position[2]],
                        "yaw": yaw,
                        "instances": row.instances,
                        "space": row.space,
                    })
                })
                .collect()
        };
        let anchors = build_anchors(0);
        let mirror_anchors = build_anchors(1);

        let (solver, load_state, error_text) =
            match BodySolver::new(athlete, assets::embedded_grip_surfaces().clone()) {
                Ok(solver) => (Some(solver), load_state, error_text),
                Err(error) if load_state != "error" => {
                    logger("replay").error("replay athlete cannot be posed:", &[&error]);
                    (None, "error".to_owned(), error.to_string())
                }
                Err(_) => (None, load_state, error_text),
            };
        let equipment_layout = equipment_layout_json();

        let mut backend = ReplayBackend {
            asset_mode: assets::ASSET_MODE.to_owned(),
            validation_mode,
            material_specs: serde_json::Value::Array(specs),
            mesh_roles,
            bone_names,
            shoulder_half_names,
            anchors: serde_json::Value::Array(anchors),
            mirror_anchors: serde_json::Value::Array(mirror_anchors),
            scene_names: assets::scene_names(),
            frame_layout: frame::layout_json(),
            equipment_layout,
            speed_labels: SPEEDS
                .iter()
                .map(|speed| speed.label().to_owned())
                .collect(),
            tier_settings: tier_settings_json(
                quality_from_index(AppState::get().prefs().replay_quality),
                Sport::Rower,
            ),
            quality_index: i64::from(AppState::get().prefs().replay_quality.unwrap_or(1)),
            load_state,
            error_text,
            sport_index: 0,
            scheme_dark: false,
            sky_sun: String::new(),
            ground_color: String::new(),
            live_paint: String::new(),
            ghost_paint: String::new(),
            sun_offset: Vec::new(),
            shadow_target_height: f64::from(palette::SHADOW_TARGET_HEIGHT),
            athlete,
            solver,
            race: None,
            camera: CameraState::new(Sport::Rower),
            closeup_camera: false,
            blade_camera: false,
            corrective_probe: false,
            guard_cycle_step: -1,
            anim_phase: 0.0,
            last_distance: 0.0,
            dirty: false,
            reduce_motion: false,
            aspect: 1.5,
            water_frame: vec![0.0; water::bundle::LENGTH],
            water_layout: water::layout_json(),
            wake_trail: Vec::new(),
            ghost_wake_trail: Vec::new(),
            foam_color: String::new(),
            water_last_stroke: None,
            water_catches: 0,
            water_seek_serial: 0,
            water_switched_off: std::env::var("ROWPLAY_WATER_EFFECTS").is_ok_and(|v| v == "off"),
            frame: frame::empty_frame(),
            frame_seq: 0,
            hud_text: String::new(),
            playing: false,
            progress: 0.0,
            duration_seconds: 0.0,
            speed_index: 1,
            has_workout: false,
            workout_id: -1,
            emit_count: 0,
            replay_notify_count: 0,
            playback_notify_count: 0,
            grip_helpers: Vec::new(),
            grip_poses: Vec::new(),
            grip_contacts: String::from("0/0"),
            mirror_camera: Vec::new(),
            ghost_frame: Vec::new(),
            ghost_camera: CameraState::new(Sport::Rower),
            ghost_anim_phase: 0.0,
            ghost_last_distance: 0.0,
            has_ghost: false,
            gap_text: String::new(),
            verdict_text: String::new(),
            ghost_id: -1,
            ghost_date_text: String::new(),
            ghost_distance_text: String::new(),
            // Governor: 22 ms budget, 30-frame window, 60-frame grace,
            // max 3 levels, 120-frame calibration (web defaults).
            governor: PerfGovernor::new(22.0, 30, 60, 3, 120),
            governor_auto: true,
            effective_quality: i64::from(AppState::get().prefs().replay_quality.unwrap_or(1)),
            diagnostics_text: String::new(),
            diag_counter: 0,
        };
        backend.refresh_palette();
        backend.refresh_tier();
        backend.refresh_grip();
        backend
    }
}

fn mesh_roles_json(library: &glb::V3Library) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for entry in &library.mesh_roles {
        map.insert(
            entry.name.clone(),
            serde_json::json!({
                "role": entry.role,
                "template": entry.template,
                "slot": entry.slot,
            }),
        );
    }
    serde_json::Value::Object(map)
}

fn quality_from_index(index: Option<u8>) -> RenderQuality {
    match index.unwrap_or(1) {
        0 => RenderQuality::Low,
        2 => RenderQuality::High,
        3 => RenderQuality::Ultra,
        _ => RenderQuality::Medium,
    }
}

/// Athlete close-up framing for the capture walk (T8): a front three-quarter
/// view of the torso and the hands' stroke path, in rig-local space.
///
/// `placement` places the rig on the loop and gives its rig→world yaw.
/// `aim_local` is the point to frame, in rig-local coordinates — the midpoint
/// of the athlete's torso and hands for the current frame. The camera offset
/// is *not* a fixed rig offset: the seat slides 0.44 m and the torso lays
/// back, so a fixed offset cropped the near body at the catch and the finish
/// (the two phases the lens exists to judge) while mid-drive framed well.
/// Following the contact midpoint keeps the athlete in frame through the
/// stroke. `distance` scales the offset: small for a tight wrist read, larger
/// to keep the whole draw path inside the frustum at its extremes.
/// Camera stand-off for the close-up walk: far enough that the reach and the
/// layback stay inside the frustum at both stroke extremes, close enough to
/// read the wrist and the draw onset.
const CLOSEUP_DISTANCE: f64 = 2.4;
/// Chest lift above the SkiErg pelvis so the close-up frames torso and arms
/// rather than the hips.
const SKI_CLOSEUP_CHEST: f64 = 0.45;

fn yaw_to_world(yaw: f64, x: f64, y: f64, z: f64) -> [f64; 3] {
    let (sin, cos) = yaw.sin_cos();
    [x * cos + z * sin, y, -x * sin + z * cos]
}

fn closeup_offset(placement: &Placement, distance: f64) -> [f64; 3] {
    // Front three-quarter: inboard of the athlete and above, ahead of the aim
    // along rig +z (the direction the athlete faces).
    yaw_to_world(
        placement.yaw,
        0.62 * distance,
        0.20 * distance,
        0.55 * distance,
    )
}

/// What the frame's equipment and camera read from one participant's pose.
#[derive(Debug, Clone, Copy)]
struct Posed {
    /// RowErg: the oar yaws solved with the arms.
    oar_yaw: Option<[f64; 2]>,
    /// SkiErg: the poles the posed hands hold.
    poles: Option<[PolePlacement; 2]>,
    /// The hip bone's position, rig frame.
    pelvis: [f64; 3],
    /// SkiErg: the posed trunk's forward lean, radians, which the poles'
    /// grip leaves roll with; 0 for the other sports.
    torso_lean: f64,
}

/// The shoulder shapes' places among the frame's corrective weights, and the
/// weight the capture walk's probe forces on them: a shape that moves the
/// shirt 6 mm at weight 1 moves it 6 cm, which no noise bound can hide.
const SHOULDER_SHAPES: std::ops::Range<usize> = 6..8;
const CORRECTIVE_PROBE_WEIGHT: f32 = 10.0;

/// Pose one participant and pack it into `out`: the SkiErg from its
/// reference strokes (`BodySolver::pose_stroke`), the RowErg and the
/// BikeErg from their rigs.
fn pose_participant(
    solver: &BodySolver,
    rig: &SportRigPose,
    warped_phase: f64,
    out: &mut [f32],
) -> Posed {
    let (posed, torso_lean) = if let SportRigPose::SkiErg(_) = rig {
        let stroke = solver.pose_stroke(rig);
        (stroke.posed, stroke.torso_lean)
    } else {
        (solver.pose(rig, warped_cycle(warped_phase)), 0.0)
    };
    BodySolver::pack(&posed, out);
    Posed {
        oar_yaw: posed.oar_yaw,
        poles: posed.poles,
        pelvis: posed.locals[BoneRole::Hips.index()].translation,
        torso_lean,
    }
}

fn closeup_aim_world(placement: &Placement, aim_local: [f64; 3]) -> [f64; 3] {
    let aim = yaw_to_world(placement.yaw, aim_local[0], aim_local[1], aim_local[2]);
    [placement.x + aim[0], aim_local[1], placement.z + aim[2]]
}

fn closeup_camera_view(
    placement: &Placement,
    aim_local: [f64; 3],
    distance: f64,
) -> ([f64; 3], [f64; 3], f64) {
    let offset = closeup_offset(placement, distance);
    let aim_world = closeup_aim_world(placement, aim_local);
    // Placement-relative stand-off: the whole RowErg draw path stays in the
    // frustum at the catch and the finish.
    let position = [
        placement.x + offset[0],
        aim_local[1] + offset[1],
        placement.z + offset[2],
    ];
    (position, aim_world, 45.0)
}

/// SkiErg close-up: stand off the surged torso. The 1.45 m surge lives on
/// the rig group, not in the contact targets, and a placement-relative lens
/// of 1.32 m sits *inside* the figure.
fn closeup_camera_view_from_aim(
    placement: &Placement,
    aim_local: [f64; 3],
    distance: f64,
) -> ([f64; 3], [f64; 3], f64) {
    let offset = closeup_offset(placement, distance);
    let aim_world = closeup_aim_world(placement, aim_local);
    let position = [
        aim_world[0] + offset[0],
        aim_world[1] + offset[1],
        aim_world[2] + offset[2],
    ];
    (position, aim_world, 45.0)
}

/// Rig-local eye of the blade lens (issue #129): on the centreline, 6 m
/// toward the stern (rig +z, the way the athlete faces) and 2 m up.
const BLADE_LENS_EYE: [f64; 3] = [0.0, 2.0, 6.0];
/// Rig-local aim of the blade lens: just aft of the seat, near the water.
const BLADE_LENS_AIM: [f64; 3] = [0.0, 0.3, -0.2];

/// The blade lens for the capture walk: a fixed rig-local view from ahead of
/// the athlete, looking back down the boat. Both blades, up to 2.7 m
/// outboard, stay in frame from the catch to the finish, and a squared
/// blade turns its drive face toward the lens while a feathered one lies
/// flat, so the roll is legible on both sides.
fn blade_camera_view(placement: &Placement) -> ([f64; 3], [f64; 3], f64) {
    let world = |local: [f64; 3]| {
        let v = yaw_to_world(placement.yaw, local[0], local[1], local[2]);
        [placement.x + v[0], v[1], placement.z + v[2]]
    };
    (world(BLADE_LENS_EYE), world(BLADE_LENS_AIM), 45.0)
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl ReplayBackend {
    // "balsam": the generated RowPlay.ReplayAssets components (build.rs).
    qproperty!("assetMode", Member = asset_mode, Constant);
    // "startup" re-validated the on-disk pack at launch (development);
    // "build" relied on the compile-time validation of the bundled bytes.
    qproperty!("validationMode", Member = validation_mode, Constant);
    // [{id, themeKey, venue, metalness, roughness, ghostOpacity}] per role.
    qproperty!("materialSpecs", Member = material_specs, Constant);
    // { node name: {role, template, slot} } for the QML material walker.
    qproperty!("meshRoles", Member = mesh_roles, Constant);
    // The frame's 19 bones as joint node names, frame order: the scene poses
    // these nodes from the frame's joint block.
    qproperty!("boneNames", Member = bone_names, Constant);
    // The shoulder half-angle helpers' joint node names, left then right
    // (empty when the athlete has none): the scene turns these nodes from
    // the frame's deformation block.
    qproperty!("shoulderHalfNames", Member = shoulder_half_names, Constant);
    // [{template, position, yaw, instances, space}] — the asset README's
    // anchor table (primary clone), applied to the loaded template roots.
    qproperty!("anchors", Member = anchors, Constant);
    // Same table for clone index 1 (the mirror side: left oarlock, left
    // ski, second wheel); the scene places a second Rigs component here.
    qproperty!("mirrorAnchors", Member = mirror_anchors, Constant);
    // Every node name the loaded scene must contain (gate assertion).
    qproperty!("sceneNames", Member = scene_names, Constant);
    // The frame bundle's named offsets (rowplay_viewmodel::replay::frame).
    qproperty!("frameLayout", Member = frame_layout, Constant);
    // Static instance placements and leaf fits (replay::equipment).
    qproperty!("equipmentLayout", Member = equipment_layout, Constant);
    // The playback speed preset labels, in speedIndex order.
    qproperty!("speedLabels", Member = speed_labels, Constant);
    // "loading" | "ready" | "error".
    qproperty!("loadState", Member = load_state, Notify = replay_changed);
    qproperty!("errorText", Member = error_text, Notify = replay_changed);
    // The resolved tier settings JSON for the current quality + sport.
    qproperty!(
        "tierSettings",
        Member = tier_settings,
        Notify = replay_changed
    );
    qproperty!(
        "qualityIndex",
        Member = quality_index,
        Notify = replay_changed
    );
    // The effective quality after governor degradation (may differ from
    // qualityIndex when the governor has stepped down).
    qproperty!(
        "effectiveQuality",
        Member = effective_quality,
        Notify = replay_changed
    );
    qproperty!(
        "governorAuto",
        Member = governor_auto,
        Notify = replay_changed
    );
    // Its own signal: the ~4 Hz refresh must not re-run the scene's
    // `replayChanged` handler (the full rule walk) during playback.
    qproperty!(
        "diagnosticsText",
        Member = diagnostics_text,
        Notify = diagnostics_changed
    );
    // 0 = RowErg, 1 = SkiErg, 2 = BikeErg.
    qproperty!("sportIndex", Member = sport_index, Notify = replay_changed);
    qproperty!("schemeDark", Member = scheme_dark, Notify = replay_changed);
    // The SkiErg and BikeErg key light's colour, the venue palette's sun.
    // The skies themselves are baked per sport and scheme (issue #67).
    qproperty!("skySun", Member = sky_sun, Notify = replay_changed);
    qproperty!(
        "groundColor",
        Member = ground_color,
        Notify = replay_changed
    );
    // Lane paint for the live and ghost participants.
    qproperty!("livePaint", Member = live_paint, Notify = replay_changed);
    qproperty!("ghostPaint", Member = ghost_paint, Notify = replay_changed);
    // The key light's position relative to its target, [x, y, z] metres
    // (web SUN_OFFSETS).
    qproperty!("sunOffset", Member = sun_offset, Notify = replay_changed);
    // Height of the key light's target above the ground, metres.
    qproperty!(
        "shadowTargetHeight",
        Member = shadow_target_height,
        Constant
    );
    // Playback: the frame bundle (read in one onFrameChanged handler) and
    // the HUD strings, updated together by tick.
    qproperty!("poseFrame", Member = frame, Notify = frame_changed);
    qproperty!("frameSeq", Member = frame_seq, Notify = frame_changed);
    qproperty!("hudText", Member = hud_text, Notify = frame_changed);
    qproperty!("progress", Member = progress, Notify = frame_changed);
    // Water effects (Blender Phase 7): one small bundle a frame for the Qt
    // particle systems, its named offsets, the trail to lay after a seek on
    // each lane, and the foam colour.
    qproperty!("waterFrame", Member = water_frame, Notify = frame_changed);
    qproperty!("waterLayout", Member = water_layout, Constant);
    qproperty!("wakeTrail", Member = wake_trail, Notify = frame_changed);
    qproperty!(
        "ghostWakeTrail",
        Member = ghost_wake_trail,
        Notify = frame_changed
    );
    qproperty!("foamColor", Member = foam_color, Notify = replay_changed);
    // The rowing water's mirror camera for the frame: position, aim and a
    // row-major projection (camera::mirror_view). Empty off the water.
    qproperty!(
        "mirrorCamera",
        Member = mirror_camera,
        Notify = frame_changed
    );
    // Ghost frame (same layout as poseFrame, empty when no ghost).
    qproperty!("ghostFrame", Member = ghost_frame, Notify = frame_changed);
    qproperty!("hasGhost", Member = has_ghost, Notify = playback_changed);
    qproperty!("gapText", Member = gap_text, Notify = frame_changed);
    qproperty!("verdictText", Member = verdict_text, Notify = frame_changed);
    // The ghost workout's date and distance for the verdict's {date} and
    // {distance} (#79); QML words the sentence with Tr.t.
    qproperty!(
        "ghostDateText",
        Member = ghost_date_text,
        Notify = ghost_labels_changed
    );
    qproperty!(
        "ghostDistanceText",
        Member = ghost_distance_text,
        Notify = ghost_labels_changed
    );
    // Finger grip table for the current sport (the helpers and, four floats
    // per helper, their final local rotations `x, y, z, w`) and its contact
    // count, solved once per sport switch.
    qproperty!(
        "gripHelpers",
        Member = grip_helpers,
        Notify = replay_changed
    );
    qproperty!("gripPoses", Member = grip_poses, Notify = replay_changed);
    qproperty!(
        "gripContacts",
        Member = grip_contacts,
        Notify = replay_changed
    );
    // Transport state.
    qproperty!("playing", Member = playing, Notify = playback_changed);
    qproperty!(
        "durationSeconds",
        Member = duration_seconds,
        Notify = playback_changed
    );
    qproperty!(
        "speedIndex",
        Member = speed_index,
        Notify = playback_changed
    );
    qproperty!(
        "hasWorkout",
        Member = has_workout,
        Notify = playback_changed
    );
    qproperty!("workoutId", Member = workout_id, Notify = playback_changed);
    qproperty!(
        "reduceMotion",
        Member = reduce_motion,
        Notify = playback_changed
    );

    /// Emitted when load state, sport or scheme changed.
    #[qsignal]
    fn replay_changed(&mut self);

    /// Emitted once per tick that produced a frame (and once per seek/load).
    #[qsignal(qml_name = "frameChanged")]
    fn frame_changed(&mut self);

    /// Emitted when the transport state changed.
    #[qsignal(qml_name = "playbackChanged")]
    fn playback_changed(&mut self);

    /// Emitted when the developer strip's diagnostics text changed (~4 Hz
    /// while frames render).
    #[qsignal(qml_name = "diagnosticsChanged")]
    fn diagnostics_changed(&mut self);

    /// Emitted when the ghost's date or distance label changed (a ghost
    /// loaded or dismissed, or a language or time-zone change).
    #[qsignal(qml_name = "ghostLabelsChanged")]
    fn ghost_labels_changed(&mut self);

    /// Re-formats the strings that depend on the preferences (the ghost's
    /// date) after a language or time-zone change.
    #[qslot]
    fn refresh_strings(&mut self) {
        self.format_ghost_labels();
    }

    /// Selects the sport whose equipment and palette the scene shows.
    #[qslot]
    fn set_sport(&mut self, index: i64) {
        let clamped = index.clamp(0, (SPORTS.len() as i64) - 1);
        if clamped == self.sport_index {
            return;
        }
        self.sport_index = clamped;
        self.refresh_palette();
        self.refresh_tier();
        self.refresh_grip();
        self.notify_replay();
    }

    /// Sets the quality tier (0 Low, 1 Medium, 2 High, 3 Ultra).
    #[qslot]
    fn set_quality_index(&mut self, index: i64) {
        let clamped = index.clamp(0, 3);
        if clamped == self.quality_index {
            return;
        }
        self.quality_index = clamped;
        self.effective_quality = clamped; // user override resets degradation
        self.governor.reset();
        self.refresh_tier();
        self.notify_replay();
    }

    /// Toggle automatic quality degradation (governor on/off).
    #[qslot]
    fn set_governor_auto(&mut self, auto: bool) {
        if auto == self.governor_auto {
            return;
        }
        self.governor_auto = auto;
        if auto {
            self.governor.reset();
        }
        self.notify_replay();
    }

    /// Called from QML with `renderStats.frameTime` after each rendered
    /// frame. Feeds the governor and, in Automatic mode, applies any
    /// degradation step to the effective tier.
    ///
    /// Guard: zero, negative or absurdly large samples (>250 ms) are
    /// dropped — `PerfGovernor::sample` rejects them — so a lost stats
    /// source makes the governor sit still rather than slide to Low.
    #[qslot]
    fn sample_render_time(&mut self, ms: f64) {
        if !self.governor_auto || !ms.is_finite() || ms <= 0.0 {
            return;
        }
        if let Some(new_level) = self.governor.sample(ms) {
            let base = quality_from_index(Some(self.quality_index as u8));
            let degraded = base.degraded(new_level as u8);
            let new_effective = degraded as i64;
            if new_effective != self.effective_quality {
                self.effective_quality = new_effective;
                self.refresh_tier();
                self.notify_replay();
            }
        }
        // Diagnostics: update at ~4 Hz (every 15th sample).
        self.diag_counter += 1;
        if self.diag_counter.is_multiple_of(15) {
            let tier_names = ["Low", "Medium", "High", "Ultra"];
            let base_idx = self.quality_index.clamp(0, 3) as usize;
            let eff_idx = self.effective_quality.clamp(0, 3) as usize;
            self.diagnostics_text = format!(
                "{} → {} | gov L{} | {:.1} ms",
                tier_names[base_idx],
                tier_names[eff_idx],
                self.governor.level(),
                self.governor.active_budget_ms()
            );
            if self.attached() {
                self.diagnostics_changed();
            }
        }
    }

    /// Mirrors `Theme.dark` so the Rust palette follows the scheme.
    #[qslot]
    fn set_scheme_dark(&mut self, dark: bool) {
        if dark == self.scheme_dark {
            return;
        }
        self.scheme_dark = dark;
        self.refresh_palette();
        self.notify_replay();
    }

    /// The key light's shadow roles of one baked venue mesh, by its node
    /// name: a mask of 1 (casts) and 2 (receives), the web's flags (#96,
    /// `venue_runtime::venue_shadow_flags`). The scene asks once per mesh
    /// while it walks a venue variant, never per frame.
    // A slot is a method taking an owned String (qtbridge implements
    // `QMetaCallArg` for `String`, not `&str`), so this pure lookup keeps a
    // receiver it does not read (qt-bridges-notes #20).
    #[allow(clippy::unused_self, clippy::needless_pass_by_value)]
    #[qslot]
    fn venue_shadow_flags(&self, name: String) -> i64 {
        i64::from(venue_runtime::venue_shadow_flags(&name))
    }

    /// The scene reports that both components instantiated and the scene
    /// rules were applied. A startup validation failure stays an error.
    #[qslot]
    fn report_ready(&mut self) {
        if self.load_state != "loading" {
            return;
        }
        trace::mark("scene.ready", "");
        "ready".clone_into(&mut self.load_state);
        self.notify_replay();
    }

    /// The scene reports a failure while applying its rules; the overlay
    /// shows the message.
    #[qslot]
    fn report_error(&mut self, error: String) {
        self.error_text = error;
        "error".clone_into(&mut self.load_state);
        self.notify_replay();
    }

    /// Loads workout `id` from the library (the demo default when `id` is
    /// −1 or unknown), switches the scene to its sport and renders the first
    /// frame paused.
    #[qslot]
    fn load_workout(&mut self, id: i64) {
        trace::mark("load.begin", "");
        if !self.load_playback(id) {
            self.race = None;
            self.clear_absent_ghost();
            self.has_workout = false;
            self.workout_id = -1;
            self.notify_playback();
            trace::mark("load.end", "loaded=0");
            return;
        }
        self.dirty = true;
        self.advance(0.0);
        trace::mark("load.first-pass", "");
        self.notify_playback();
        self.notify_frame();
        trace::mark("load.end", "loaded=1");
    }

    /// Drops the loaded workout and ghost after a log out (issue #77): a
    /// closed replay keeps its playback, and with it the workout's strokes,
    /// until the next load. The scene keeps its sport, tier and venue; the
    /// next replay loads its workout as it always does.
    #[qslot]
    fn unload(&mut self) {
        self.race = None;
        // The rival's labels name a workout of the signed-out account (#79);
        // with its id gone, a later language change formats nothing.
        self.clear_absent_ghost();
        self.has_workout = false;
        self.workout_id = -1;
        self.playing = false;
        self.progress = 0.0;
        self.duration_seconds = 0.0;
        self.hud_text.clear();
        self.notify_playback();
        self.notify_frame();
    }

    /// Offers workout `id` from the library to the race as its rival (the
    /// ghost). The [`Race`] takes only a workout of its own sport; one it
    /// refuses changes nothing, like an unknown id, and so does any id while
    /// no workout is loaded.
    ///
    /// The ghost is posed from its own strokes, which the race keeps at the
    /// player's time. Pass −1 to dismiss it. A paused replay emits no
    /// frames, so either way the change pushes one the way a seek does: the
    /// ghost appears (or leaves) and the chase camera re-frames for it.
    #[qslot]
    fn load_ghost(&mut self, id: i64) {
        if id < 0 {
            if let Some(race) = self.race.as_mut() {
                race.dismiss_rival();
            }
            self.clear_absent_ghost();
            // The rival's wake goes with it.
            self.water_jumped();
            self.notify_playback();
            self.dirty = true;
            if self.advance(0.0) {
                self.notify_frame();
            }
            return;
        }
        let Some(race) = self.race.as_mut() else {
            return;
        };
        let state = AppState::get();
        let details = state.details();
        let Some(detail) = details.iter().find(|d| d.id() == id) else {
            return;
        };
        if race.set_rival(detail).is_err() {
            return;
        }
        self.ghost_frame = frame::empty_frame();
        self.ghost_camera = CameraState::new(race.sport());
        self.ghost_anim_phase = 0.0;
        self.ghost_last_distance = 0.0;
        self.water_jumped();
        // The verdict belongs to the rival being raced. A rival swapped in
        // at the finish must re-derive it from the new rival's strokes, not
        // keep showing the departed one's margin (the web's `raceFinished`
        // formats against the active ghost).
        self.verdict_text.clear();
        self.ghost_id = id;
        self.format_ghost_labels();
        self.has_ghost = true;
        self.dirty = true;
        self.notify_playback();
        // One pass places the ghost and frames the pair: the camera places
        // the ghost itself, before the ghost pipeline packs it.
        if self.advance(0.0) {
            self.notify_frame();
        }
    }

    /// Advance playback by `dt` seconds of wall time (one call per rendered
    /// frame from the scene's `FrameAnimation`); emits `frameChanged` at most
    /// once, and `playbackChanged` when playback reached the end and stopped
    /// itself: the transport shows play again, and the scene's tick
    /// animation stops with it (#93).
    #[qslot]
    fn tick(&mut self, dt: f64) {
        let was_playing = self.playing;
        if self.advance(dt) {
            self.notify_frame();
        }
        if self.playing != was_playing {
            self.notify_playback();
        }
    }

    /// Start playback.
    #[qslot]
    fn play(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.play();
            self.playing = race.player().state().playing();
            self.notify_playback();
        }
    }

    /// Pause playback.
    #[qslot]
    fn pause(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.pause();
            self.playing = false;
            self.notify_playback();
        }
    }

    /// Toggle playback (Space).
    #[qslot]
    fn toggle(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.toggle();
            self.playing = race.player().state().playing();
            self.notify_playback();
        }
    }

    /// Seek to a fraction 0..1 of the workout (the transport slider).
    #[qslot]
    fn seek(&mut self, fraction: f64) {
        let Some(race) = self.race.as_mut() else {
            return;
        };
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        race.seek(fraction * race.player().state().duration());
        self.water_jumped();
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Seek by `delta` seconds (the web's ±10 s arrows, ±30 s with Shift).
    #[qslot]
    fn seek_by(&mut self, delta: f64) {
        let Some(race) = self.race.as_mut() else {
            return;
        };
        if !delta.is_finite() {
            return;
        }
        race.seek(race.player().state().time() + delta);
        self.water_jumped();
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Select a speed preset by index into `speedLabels`.
    #[qslot]
    fn set_speed_index(&mut self, index: i64) {
        let clamped = index.clamp(0, (SPEEDS.len() as i64) - 1);
        self.speed_index = clamped;
        if let Some(race) = self.race.as_mut() {
            race.set_speed(SPEEDS[clamped as usize].factor());
        }
        self.notify_playback();
    }

    /// Capture-walk hook: pose as the dense continuity guard does at `step`
    /// (`fallback_stroke_pose` at 30 spm, metres = step·3). Pass −1 to return
    /// to the loaded workout. A paused replay emits no frames, so the flip
    /// must push one the way a seek does.
    #[qslot]
    fn set_guard_cycle_step(&mut self, step: i64) {
        if self.guard_cycle_step == step {
            return;
        }
        self.guard_cycle_step = step;
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Capture-walk hook: frame the athlete's torso and hands instead of the
    /// chase view (the phase-shot close-up twins judge wrist and posture).
    /// A paused replay emits no frames, so the flip must push one the way a
    /// seek does or the lens never swaps.
    #[qslot]
    fn set_closeup_camera(&mut self, on: bool) {
        if self.closeup_camera == on {
            return;
        }
        self.closeup_camera = on;
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Capture-walk hook: frame both RowErg blades instead of the chase view
    /// (the rower phase shots' "-blades" twin, issue #129). Other sports
    /// ignore it. Like the close-up, the flip pushes a frame itself.
    #[qslot]
    fn set_blade_camera(&mut self, on: bool) {
        if self.blade_camera == on {
            return;
        }
        self.blade_camera = on;
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Capture-walk hook: force the two shoulder shapes' weights (ADR 0025's
    /// gate check). They are the model's seventh and eighth shapes and move
    /// only the shirt, a primitive past the first, so a grab that changes
    /// shows Qt driving the shirt from the list's seventh and eighth
    /// entries, and nothing about the other shapes.
    #[qslot]
    fn set_corrective_probe(&mut self, on: bool) {
        if self.corrective_probe == on {
            return;
        }
        self.corrective_probe = on;
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// The capture walk's probe (ADR 0025): the vertices its forced shapes
    /// move, 14 numbers each (rest position, position at the probed weight,
    /// four joints, four weights), from which the scene says where the
    /// forced twin may differ.
    #[allow(clippy::unused_self)]
    #[qslot]
    fn corrective_probe_vertices(&self) -> Vec<f64> {
        let weight = f64::from(CORRECTIVE_PROBE_WEIGHT);
        let mut packed = Vec::new();
        for vertex in assets::athlete_shape_vertices(SHOULDER_SHAPES) {
            packed.extend(vertex.position);
            packed.extend((0..3).map(|k| vertex.position[k] + weight * vertex.delta[k]));
            packed.extend(vertex.joints.map(f64::from));
            packed.extend(vertex.weights);
        }
        packed
    }

    /// Step the speed preset up or down (the web's `[` and `]`).
    #[qslot]
    fn step_speed(&mut self, direction: i64) {
        let next = self.speed_index + direction.signum();
        if (0..SPEEDS.len() as i64).contains(&next) {
            self.set_speed_index(next);
        }
    }

    /// Mirrors the reduce-motion preference into the replay.
    #[qslot]
    fn set_reduce_motion(&mut self, enabled: bool) {
        if enabled == self.reduce_motion {
            return;
        }
        self.reduce_motion = enabled;
        self.dirty = true;
        self.notify_playback();
        if self.race.is_some() {
            self.advance(0.0);
            self.notify_frame();
        }
    }

    /// The scene's viewport size, for the chase camera's aspect rules. While
    /// paused, a new aspect pushes a frame so the camera re-frames now (a
    /// narrow window pulls it back) instead of on the next play; playing,
    /// the next tick picks it up.
    #[qslot]
    fn set_viewport(&mut self, width: f64, height: f64) {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return;
        }
        let aspect = width / height;
        if aspect == self.aspect {
            return;
        }
        self.aspect = aspect;
        if !self.playing {
            // Paused, nothing converges on the new target afterwards, and
            // the chase keeps a position under 3 m from it unless the
            // narrow threshold is crossed: place the camera afresh, as a
            // first frame does. A ghost pair's pullback changes with every
            // aspect.
            self.camera.initialised = false;
            self.dirty = true;
            if self.advance(0.0) {
                self.notify_frame();
            }
        }
    }
}

impl ReplayBackend {
    fn sport(&self) -> Sport {
        SPORTS[self.sport_index as usize]
    }

    /// Clears everything here that shows the rival (its frame, its labels,
    /// the gap and the verdict) unless the race reports one. Called after
    /// every change that can leave the race without a rival; the caller
    /// notifies.
    fn clear_absent_ghost(&mut self) {
        if self
            .race
            .as_ref()
            .is_some_and(|race| race.rival().is_some())
        {
            return;
        }
        self.ghost_frame = Vec::new();
        self.has_ghost = false;
        self.gap_text.clear();
        self.verdict_text.clear();
        self.ghost_id = -1;
        self.format_ghost_labels();
    }

    /// Sets the ghost workout's verdict labels ([`ghost_labels`]) from the
    /// loaded library and the current language and home time zone. Empty
    /// without a ghost. Notifies only on a change.
    fn format_ghost_labels(&mut self) {
        let (date, distance) = {
            let state = AppState::get();
            let details = state.details();
            match details.iter().find(|d| d.id() == self.ghost_id) {
                Some(detail) if self.ghost_id >= 0 => ghost_labels(
                    &detail.workout,
                    state.language(),
                    state.prefs().home_timezone.as_deref(),
                ),
                _ => (String::new(), String::new()),
            }
        };
        if date != self.ghost_date_text || distance != self.ghost_distance_text {
            self.ghost_date_text = date;
            self.ghost_distance_text = distance;
            if self.attached() {
                self.ghost_labels_changed();
            }
        }
    }

    /// Build a `Workout` for `race_result` from the loaded library.
    fn workout_for_result(&self) -> Option<rowplay_core::models::Workout> {
        let state = AppState::get();
        let details = state.details();
        details
            .iter()
            .find(|d| d.id() == self.workout_id)
            .map(|d| d.workout.clone())
    }

    fn refresh_palette(&mut self) {
        palette::sky_palette(self.sport(), self.scheme_dark)
            .sun
            .clone_into(&mut self.sky_sun);
        palette::ground_color(self.sport(), self.scheme_dark).clone_into(&mut self.ground_color);
        palette::live_paint(self.scheme_dark).clone_into(&mut self.live_paint);
        palette::ghost_paint(self.scheme_dark).clone_into(&mut self.ghost_paint);
        palette::foam(self.scheme_dark).clone_into(&mut self.foam_color);
        self.sun_offset = palette::sun_offset(self.sport())
            .iter()
            .map(|value| f64::from(*value))
            .collect();
    }

    fn refresh_tier(&mut self) {
        // Use effective_quality (which reflects governor degradation) rather
        // than the user's selected quality_index.
        let quality = quality_from_index(Some(self.effective_quality as u8));
        self.tier_settings = tier_settings_json(quality, self.sport());
    }

    /// Solve the finger grip table for the current sport: collect both
    /// hands' digit chains from the athlete's rest hierarchy, close each
    /// around the sport's equipment surface in the hand's measured frame,
    /// and bake the helpers' final local rotations for the QML sport walk.
    /// A hand whose helpers are incomplete keeps the previous table rather
    /// than blanking the scene.
    fn refresh_grip(&mut self) {
        let sport = SPORTS[self.sport_index as usize];
        let Some(solver) = &self.solver else {
            return;
        };
        let mut helpers = Vec::new();
        let mut poses = Vec::new();
        let mut contacts = 0;
        let mut digits = 0;
        for side in Side::BOTH {
            let table = match athlete_grip_table(
                self.athlete,
                sport,
                side,
                solver.hand_frame(side),
                solver.grip_surface(sport, side),
            ) {
                Ok(table) => table,
                Err(error) => {
                    logger("replay").error("replay grip cannot be solved:", &[&error]);
                    continue;
                }
            };
            for (helper, rotation) in &table.poses {
                helpers.push(helper.clone());
                poses.extend(rotation.map(|value| value as f32));
            }
            contacts += table.contacts;
            digits += table.digits;
        }
        if !helpers.is_empty() {
            self.grip_helpers = helpers;
            self.grip_poses = poses;
            self.grip_contacts = format!("{contacts}/{digits}");
        }
    }

    /// The single emission site of the per-frame notify (spec R1.3): counted
    /// always, emitted only when a QML engine holds this object.
    /// A seek or a load moved the replay: the scene resets its particles,
    /// and the jump is not a catch.
    fn water_jumped(&mut self) {
        self.water_seek_serial = self.water_seek_serial.wrapping_add(1);
        self.water_last_stroke = None;
    }

    fn notify_frame(&mut self) {
        self.emit_count += 1;
        if self.attached() {
            self.frame_changed();
        }
    }

    /// Resolve `id` in the loaded library (the demo default for −1 / unknown)
    /// and make it the race's workout.
    fn load_playback(&mut self, id: i64) -> bool {
        let state = AppState::get();
        let details = state.details();
        let detail = details
            .iter()
            .find(|detail| detail.id() == id)
            .or_else(|| {
                details
                    .iter()
                    .find(|detail| detail.id() == DEFAULT_WORKOUT_ID)
            })
            .or_else(|| details.first());
        let Some(detail) = detail else {
            return false;
        };
        let race = match &mut self.race {
            Some(race) => {
                race.set_workout(detail);
                race
            }
            none => none.insert(Race::new(detail)),
        };
        race.set_speed(SPEEDS[self.speed_index as usize].factor());
        let sport = race.sport();
        self.duration_seconds = race.player().state().duration();
        // The race decided whether the rival stays. A departed one leaves
        // the screen before the scene hears of the new sport below.
        self.clear_absent_ghost();
        self.workout_id = detail.id();
        self.has_workout = true;
        self.playing = false;
        self.progress = 0.0;
        self.camera = CameraState::new(sport);
        self.anim_phase = 0.0;
        self.last_distance = 0.0;
        self.water_jumped();
        let index = SPORTS.iter().position(|s| *s == sport).unwrap_or(0) as i64;
        let tag = trace::sport_tag(sport);
        if index == self.sport_index {
            trace::mark("load.sport", &format!("sport={tag} changed=0"));
        } else {
            trace::mark("load.sport", &format!("sport={tag} changed=1"));
            self.sport_index = index;
            self.refresh_palette();
            self.refresh_tier();
            // As `set_sport` does: QML switches sport through here, and the
            // hands must close around this sport's equipment (#85).
            self.refresh_grip();
            trace::mark("load.sport-prepared", &format!("sport={tag}"));
            // The scene's rule walk and venue walk run inside this emission.
            self.notify_replay();
            trace::mark("load.sport-applied", &format!("sport={tag}"));
        }
        true
    }

    /// The Qt signals panic on an object no QML engine holds (qtbridge's
    /// generated `expect("No proxy")`), so every emission goes through a
    /// guard; the unit tests drive the object unattached.
    fn attached(&self) -> bool {
        // Keep the data-only replay path free of bridge notifications. In 0.3
        // generated signals also guard attachment; this preserves our policy.
        use qtbridge::QObjectHolder;
        self.try_get_rust_proxy_ptr().is_some()
    }

    fn notify_replay(&mut self) {
        self.replay_notify_count += 1;
        if self.attached() {
            self.replay_changed();
        }
    }

    fn notify_playback(&mut self) {
        self.playback_notify_count += 1;
        if self.attached() {
            self.playback_changed();
        }
    }

    /// Run the per-frame pipeline. Returns whether a new frame was produced
    /// (playing, or a pending seek / load / preference change while paused).
    fn advance(&mut self, dt: f64) -> bool {
        let Some(race) = self.race.as_mut() else {
            return false;
        };
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_DT_SECONDS)
        } else {
            0.0
        };
        let moved = race.tick(dt);
        if !moved && !self.dirty {
            return false;
        }
        self.dirty = false;

        let sport = race.sport();
        let player = race.player();
        let sampled = player.state().current_frame();
        let time = player.state().time();
        let duration = player.state().duration();
        let playing = player.state().playing();
        // The dense guard samples `fallback_stroke_pose(..., 30 spm)` and
        // `metres = step·3`, not the loaded workout. A capture named
        // `stepN.png` must use that same sample or the rendered jump and
        // the guard's failing step disagree (live 1003: drive_frac 0.46
        // vs 0.34, jump at 522 vs 529).
        let (mut stroke, distance) = if self.guard_cycle_step >= 0 {
            let step_f = self.guard_cycle_step as f64;
            let phase = step_f / 2000.0 * std::f64::consts::TAU;
            (fallback_stroke_pose(sport, phase, 30.0), step_f * 3.0)
        } else {
            (stroke_pose_at(player.timeline(), time), sampled.d)
        };
        // Water effects (Blender Phase 7): meaning and timing for the Qt
        // particle systems. A catch is the web's (the stroke index stepping
        // forward while playing); a seek cleared the last stroke, so the
        // jump is not one.
        let budgets = quality_from_index(Some(self.effective_quality as u8)).budgets();
        let water_on = water::effects_on(
            sport,
            budgets.wake_entry_capacity_per_participant,
            self.reduce_motion,
            self.water_switched_off,
        );
        if moved && playing && self.guard_cycle_step < 0 {
            self.water_catches = self.water_catches.wrapping_add(catch_transitions(
                self.water_last_stroke.as_ref(),
                Some(&stroke),
            ));
        }
        self.water_last_stroke = Some(stroke);
        let playback_rate = if playing {
            SPEEDS[self.speed_index.clamp(0, SPEEDS.len() as i64 - 1) as usize].factor()
        } else {
            0.0
        };
        let wake_budget = if water_on {
            budgets.wake_entry_capacity_per_participant
        } else {
            0
        };
        let wake = water::wake_emission(
            water::scene_speed(
                water::speed_from_pace(sampled.pace),
                playback_rate,
                LIVE_LOOP_RADIUS,
            ),
            wake_budget,
        );
        self.wake_trail = water::wake_trail(sport, distance, LIVE_LOOP_RADIUS, wake_budget);
        {
            use water::bundle as b;
            let w = &mut self.water_frame;
            w[b::ENABLED] = f32::from(u8::from(water_on));
            w[b::CATCH_COUNT] = self.water_catches as f32;
            w[b::MIST] = f32::from(u8::from(
                water_on && water::mist_active(sport, &stroke, playing),
            ));
            w[b::WAKE_RATE] = wake.rate as f32;
            w[b::WAKE_LIFE_MS] = wake.life_ms as f32;
            w[b::GHOST_WAKE_RATE] = 0.0;
            w[b::GHOST_WAKE_LIFE_MS] = water::WAKE_LIFE_MAX_MS as f32;
            w[b::SEEK_SERIAL] = self.water_seek_serial as f32;
            w[b::EMITTER_Z] = water::wake_emitter_z(sport) as f32;
        }
        self.ghost_wake_trail.clear();
        if self.reduce_motion {
            stroke = reduced_motion(&stroke);
        }

        // Rig pose → the posed athlete. The posed result is kept for the
        // equipment pack below: the RowErg oar rotations are the
        // arm-authority yaws solved with the arms, not `oar_sweep`.
        let rig = solve_rig_pose(sport, &stroke, distance, self.reduce_motion);
        let targets = rig_targets(&rig);
        let posed = self
            .solver
            .as_ref()
            .map(|solver| pose_participant(solver, &rig, stroke.warped_phase, &mut self.frame));
        if self.corrective_probe {
            self.frame[frame::CORRECTIVES + SHOULDER_SHAPES.start
                ..frame::CORRECTIVES + SHOULDER_SHAPES.end]
                .fill(CORRECTIVE_PROBE_WEIGHT);
        }
        let live_oar_yaw = posed.and_then(|posed| posed.oar_yaw);
        let live_poles = posed.and_then(|posed| posed.poles);

        // Course placement and the profile accents.
        let placement = place(sport, distance, LIVE_LOOP_RADIUS);
        let cues = AccentCues::from_graph(&sample_motion_graph(sport, &stroke));
        self.anim_phase = advance_anim_phase(
            self.anim_phase,
            sampled.spm,
            dt,
            playing,
            self.reduce_motion,
        );
        let accent = accents(
            sport,
            cues,
            self.anim_phase,
            sampled.spm,
            self.reduce_motion,
        );

        // Chase camera.
        let advanced = distance - self.last_distance;
        self.last_distance = distance;
        // The race keeps the ghost at the player's instant (#97), so its
        // course position is read here, before the camera, which frames
        // the pair from it. The web reads the placement its previous ghost
        // render pass left, and its continuous loop corrects that a frame
        // later; a paused replay renders no later pass, so reading last
        // pass's packed position framed a sought pair around where the
        // ghost had been.
        let ghost_placement = race.rival().and_then(|ghost| {
            let at = place(sport, ghost.state().current_frame().d, GHOST_LOOP_RADIUS);
            (at.x.is_finite() && at.z.is_finite()).then_some((at.x, at.z))
        });
        self.camera = chase(
            sport,
            CameraInput {
                focus_x: placement.x,
                focus_z: placement.z,
                tangent_x: placement.tx,
                tangent_z: placement.tz,
                advanced,
                dt,
                playing,
                aspect: self.aspect,
                reduce_motion: self.reduce_motion,
                ghost_placement,
            },
            self.camera,
        );

        // HUD.
        let unit = AppState::get().prefs().preferred_distance_unit;
        self.hud_text = hud_bundle(&hud_strings(&sampled, duration, unit));

        // Pack the scalar blocks (the joints were packed above).
        self.frame_seq += 1;
        let f = &mut self.frame;
        f[frame::SEQUENCE] = f32::from_bits(self.frame_seq as u32);
        f[frame::HUD_DISTANCE..=frame::HUD_PROGRESS]
            .copy_from_slice(&hud_numbers(&sampled, duration));
        // Camera for this frame: the chase view, or the capture walk's
        // athlete close-up (chase state untouched, so flipping back to it
        // mid-session resumes smoothly).
        // The close-up frames the midpoint of the pelvis and the hands: those
        // follow the seat slide and the torso layback, so the athlete stays in
        // frame at the catch and the finish where a fixed rig offset cropped
        // the near body. Rig-local, matching `contacts`.
        // SkiErg: the 1.45 m surge lives on the rig group, not in the contact
        // targets. Aim at the surged chest and stand off from that point or
        // the figure sits inside the lens (a flesh sliver on the viewport
        // edge — the 2026-09 step-529 recapture).
        // The SkiErg has no rig targets: it aims at its posed hips (the rig
        // root without a solver).
        let closeup_aim = if let Some(targets) = targets {
            let contacts = targets.contacts;
            [
                (contacts.pelvis[0] + contacts.left_hand[0] + contacts.right_hand[0]) / 3.0,
                (contacts.pelvis[1] + contacts.left_hand[1] + contacts.right_hand[1]) / 3.0,
                (contacts.pelvis[2] + contacts.left_hand[2] + contacts.right_hand[2]) / 3.0,
            ]
        } else {
            let pelvis = posed.map_or([0.0; 3], |posed| posed.pelvis);
            [
                pelvis[0],
                pelvis[1] + accent.bob + SKI_CLOSEUP_CHEST,
                pelvis[2] + accent.surge,
            ]
        };
        let (camera_position, camera_aim, camera_fov) =
            if self.blade_camera && sport == Sport::Rower {
                blade_camera_view(&placement)
            } else if self.closeup_camera {
                if sport == Sport::Skierg {
                    closeup_camera_view_from_aim(&placement, closeup_aim, CLOSEUP_DISTANCE)
                } else {
                    closeup_camera_view(&placement, closeup_aim, CLOSEUP_DISTANCE)
                }
            } else {
                (self.camera.position, self.camera.aim, self.camera.fov)
            };
        for i in 0..3 {
            f[frame::CAMERA_POSITION + i] = camera_position[i] as f32;
            f[frame::CAMERA_AIM + i] = camera_aim[i] as f32;
        }
        f[frame::CAMERA_FOV] = camera_fov as f32;
        self.mirror_camera = if sport == Sport::Rower {
            mirror_view(camera_position, camera_aim, camera_fov, self.aspect).to_vec()
        } else {
            Vec::new()
        };
        f[frame::COURSE_X] = placement.x as f32;
        f[frame::COURSE_Z] = placement.z as f32;
        write_quat(f, frame::COURSE_YAW, yaw_rotation(placement.yaw));
        f[frame::ACCENT_BOB] = accent.bob as f32;
        f[frame::ACCENT_SURGE] = accent.surge as f32;
        write_quat(f, frame::ACCENT_ROLL, roll_rotation(accent.roll));
        for value in &mut f[frame::EQUIPMENT..frame::EQUIPMENT + frame::EQUIPMENT_COUNT] {
            *value = 0.0;
        }
        match rig {
            SportRigPose::Rower(rower) => {
                // The composed arm-authority yaw when the pose pass ran (the
                // web renders this); `oar_sweep` is only its branch fallback,
                // used when there is no solver/clip (e.g. reduced motion).
                write_rower_frame(f, &rower, live_oar_yaw);
            }
            SportRigPose::SkiErg(_) => {
                let torso_lean = posed.map_or(0.0, |posed| posed.torso_lean);
                if let Some([left, right]) = live_poles {
                    for (at, leaves_at, pole) in [
                        (frame::EQ_POLE_LEFT, frame::EQ_POLE_LEAVES_LEFT, left),
                        (frame::EQ_POLE_RIGHT, frame::EQ_POLE_LEAVES_RIGHT, right),
                    ] {
                        let pole_pos = pole.root;
                        let pole_rot = pole_rotation(pole.direction);
                        let visual = pole_visual_rotation(pole.direction, torso_lean);
                        let visual_at = if at == frame::EQ_POLE_LEFT {
                            frame::EQ_POLE_VISUAL_LEFT
                        } else {
                            frame::EQ_POLE_VISUAL_RIGHT
                        };
                        write_quat(f, visual_at, visual);
                        for i in 0..3 {
                            f[at + i] = pole_pos[i] as f32;
                        }
                        write_quat(f, at + 3, pole_rot);
                        // The three pole leaves: the authored pole draws each
                        // in the pole's frame, so each stands at its root.
                        for leaf in 0..3 {
                            write_vec3(f, leaves_at + leaf * 3, pole_pos);
                        }
                    }
                }
            }
            SportRigPose::Bike(bike) => {
                write_quat(f, frame::EQ_CRANK, crank_rotation(bike.crank_angle));
                write_quat(f, frame::EQ_WHEEL, wheel_rotation(bike.wheel_angle));
            }
        }
        self.playing = playing;
        self.progress = if duration > 0.0 {
            (time / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Ghost pipeline: the race's sport, the rival's strokes, the same
        // pose/course/equipment but into ghost_frame.
        if let Some(race) = &self.race
            && let Some(ghost) = race.rival()
        {
            // At the player's instant, as the camera read it above.
            let g_time = ghost.state().time();
            let g_sampled = ghost.state().current_frame();
            // The ghost's wake: its own speed on its own loop, and none
            // once its workout has ended while the player's goes on (its
            // sampled pace keeps its last value there).
            let g_moving = g_time < ghost.state().duration();
            let g_speed = if g_moving {
                water::speed_from_pace(g_sampled.pace)
            } else {
                0.0
            };
            let g_wake = water::wake_emission(
                water::scene_speed(g_speed, playback_rate, GHOST_LOOP_RADIUS),
                wake_budget,
            );
            self.water_frame[water::bundle::GHOST_WAKE_RATE] = g_wake.rate as f32;
            self.water_frame[water::bundle::GHOST_WAKE_LIFE_MS] = g_wake.life_ms as f32;
            self.ghost_wake_trail =
                water::wake_trail(sport, g_sampled.d, GHOST_LOOP_RADIUS, wake_budget);
            let mut g_stroke = stroke_pose_at(ghost.timeline(), g_time);
            if self.reduce_motion {
                g_stroke = reduced_motion(&g_stroke);
            }
            let g_distance = g_sampled.d;

            let g_rig = solve_rig_pose(sport, &g_stroke, g_distance, self.reduce_motion);
            let g_posed = self.solver.as_ref().map(|solver| {
                pose_participant(solver, &g_rig, g_stroke.warped_phase, &mut self.ghost_frame)
            });
            let ghost_oar_yaw = g_posed.and_then(|posed| posed.oar_yaw);
            let ghost_poles = g_posed.and_then(|posed| posed.poles);

            // Ghost course placement (the camera computed the same one).
            let g_placement = place(sport, g_distance, GHOST_LOOP_RADIUS);
            let g_cues = AccentCues::from_graph(&sample_motion_graph(sport, &g_stroke));
            self.ghost_anim_phase = advance_anim_phase(
                self.ghost_anim_phase,
                g_sampled.spm,
                dt,
                playing,
                self.reduce_motion,
            );
            let g_accent = accents(
                sport,
                g_cues,
                self.ghost_anim_phase,
                g_sampled.spm,
                self.reduce_motion,
            );

            // Pack ghost course/accents into ghost_frame.
            let gf = &mut self.ghost_frame;
            gf[frame::COURSE_X] = g_placement.x as f32;
            gf[frame::COURSE_Z] = g_placement.z as f32;
            write_quat(gf, frame::COURSE_YAW, yaw_rotation(g_placement.yaw));
            gf[frame::ACCENT_BOB] = g_accent.bob as f32;
            gf[frame::ACCENT_SURGE] = g_accent.surge as f32;
            write_quat(gf, frame::ACCENT_ROLL, roll_rotation(g_accent.roll));

            // Ghost equipment (same structure as player).
            for value in &mut gf[frame::EQUIPMENT..frame::EQUIPMENT + frame::EQUIPMENT_COUNT] {
                *value = 0.0;
            }
            match g_rig {
                SportRigPose::Rower(rower) => {
                    write_rower_frame(gf, &rower, ghost_oar_yaw);
                }
                SportRigPose::SkiErg(_) => {
                    let torso_lean = g_posed.map_or(0.0, |posed| posed.torso_lean);
                    if let Some([left_pole, right_pole]) = ghost_poles {
                        for (pole_at, leaves_at, pole) in [
                            (frame::EQ_POLE_LEFT, frame::EQ_POLE_LEAVES_LEFT, left_pole),
                            (
                                frame::EQ_POLE_RIGHT,
                                frame::EQ_POLE_LEAVES_RIGHT,
                                right_pole,
                            ),
                        ] {
                            for i in 0..3 {
                                gf[pole_at + i] = pole.root[i] as f32;
                            }
                            let pr = pole_rotation(pole.direction);
                            let visual = pole_visual_rotation(pole.direction, torso_lean);
                            let visual_at = if pole_at == frame::EQ_POLE_LEFT {
                                frame::EQ_POLE_VISUAL_LEFT
                            } else {
                                frame::EQ_POLE_VISUAL_RIGHT
                            };
                            write_quat(gf, visual_at, visual);
                            write_quat(gf, pole_at + 3, pr);
                            for leaf in 0..3 {
                                write_vec3(gf, leaves_at + leaf * 3, pole.root);
                            }
                        }
                    }
                }
                SportRigPose::Bike(bike) => {
                    write_quat(gf, frame::EQ_CRANK, crank_rotation(bike.crank_angle));
                    write_quat(gf, frame::EQ_WHEEL, wheel_rotation(bike.wheel_angle));
                }
            }

            // Race gap: passed as structured data, so QML words it with the
            // web's locale ids (replay.ahead / replay.behind) and Rust only
            // formats the numbers. Format: "ahead|<metres>|<seconds>" or
            // "behind|<metres>|<seconds>"; a level race is ahead, as on the
            // web.
            use rowplay_viewmodel::replay::hud::race_gap_bundle;
            self.gap_text = race_gap_bundle(&sampled, &g_sampled);

            // Race result at finish: computed by race_result from the
            // player and rival strokes and passed as structured data, so
            // QML formats it with the web's locale ids (replay.raceVerdict
            // Win/LoseSession) rather than deciding the winner. Format:
            // "win|<seconds>|<metres>", "lose|<seconds>|<metres>" or "tie".
            // It belongs to the finish line (the web's `raceFinished`): it
            // appears when the player's clock reaches the end and leaves
            // when a seek goes back, never merely because playback is
            // paused, on the start line least of all (#97).
            if !race_finished(time, duration) {
                self.verdict_text.clear();
            } else if self.verdict_text.is_empty() {
                use rowplay_core::replay::race_result::{RaceOutcome, race_result};
                if let Some(workout) = self.workout_for_result() {
                    let result = race_result(
                        race.player().state().strokes(),
                        ghost.state().strokes(),
                        &workout,
                    );
                    if let Some(result) = result {
                        let seconds = result.time_margin.unwrap_or(0.0);
                        let metres = result.distance_margin.unwrap_or(0.0);
                        self.verdict_text = match result.outcome {
                            RaceOutcome::PlayerWon => {
                                format!("win|{seconds:.1}|{metres:.0}")
                            }
                            RaceOutcome::RivalWon => {
                                format!("lose|{seconds:.1}|{metres:.0}")
                            }
                            RaceOutcome::Tie => "tie".to_owned(),
                        };
                    }
                }
            }
        }

        true
    }
}

fn write_quat(frame: &mut [f32], at: usize, q: [f64; 4]) {
    for i in 0..4 {
        frame[at + i] = q[i] as f32;
    }
}

fn write_vec3(frame: &mut [f32], at: usize, v: [f64; 3]) {
    for i in 0..3 {
        frame[at + i] = v[i] as f32;
    }
}

// qtbridge derives the module URI from the Cargo package name; the manual
// impl keeps the QML-facing name `RowPlay` (qt-bridges-notes #1).
impl QmlElement for ReplayBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Replay";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

/// The race verdict's `{date}` and `{distance}` for a session rival, as the
/// web's `fmtDate(ghost.date)` and `fmtDistance(ghost.distance)` (#79):
/// - the date by `dates::fmt_date`, in the UI language and home time zone,
///   as the detail header;
/// - the distance by `formatting::fmt_distance`, the web's `fmtDistance`
///   (`X.XX km` from 1 km, whole metres below). It takes no unit: the
///   verdict template writes its margin in metres ("you finished {m} m
///   ahead"), so the rival's distance in miles would mix units in one
///   sentence.
fn ghost_labels(
    workout: &rowplay_core::models::Workout,
    language: rowplay_viewmodel::settings::Language,
    home_timezone: Option<&str>,
) -> (String, String) {
    (
        rowplay_viewmodel::dates::fmt_date(&workout.date, language, home_timezone),
        rowplay_core::formatting::fmt_distance(workout.distance),
    )
}

#[cfg(test)]
mod tests {
    use rowplay_viewmodel::replay::camera::MIRROR_VIEW_LEN;
    use rowplay_viewmodel::replay::race::Playback;

    use super::*;

    /// The library is loaded by the `Library` singleton in the app; the
    /// tests publish the demo library directly.
    fn seed_demo_library() {
        AppState::get().set_details(rowplay_core::demo::demo_details());
    }

    /// The loaded race's rival, if any.
    fn ghost_of(replay: &ReplayBackend) -> Option<&Playback> {
        replay.race.as_ref()?.rival()
    }

    #[test]
    fn a_same_workout_ghost_packs_the_same_contact_equipment() {
        seed_demo_library();
        for id in [1001, 1003, 1004] {
            let mut replay = ReplayBackend::default();
            replay.load_workout(id);
            replay.load_ghost(id);
            for progress in [0.0, 0.25, 0.5, 0.75] {
                replay.seek(progress);
                assert_eq!(
                    &replay.frame[frame::EQUIPMENT..],
                    &replay.ghost_frame[frame::EQUIPMENT..],
                    "workout {id}, progress {progress}: ghost dropped contact equipment state"
                );
            }
        }
    }

    /// Spec R6.2: 600 driven ticks produce exactly one notify bundle each,
    /// and every bundle has the layout's length. The singleton is built
    /// without a QML engine, so the notify is counted at its single
    /// emission site and the Qt signal itself is skipped (unattached).
    #[test]
    fn six_hundred_ticks_cross_the_bridge_once_each() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        assert_eq!(replay.load_state, "loading", "{}", replay.error_text);
        replay.load_workout(-1);
        assert!(replay.has_workout, "the demo default loads without a token");
        assert_eq!(replay.emit_count, 1, "loading renders one paused frame");
        let seq_after_load = replay.frame_seq;
        replay.play();
        for _ in 0..600 {
            replay.tick(1.0 / 60.0);
        }
        assert_eq!(replay.emit_count, 601);
        assert_eq!(replay.frame_seq, seq_after_load + 600);
        assert_eq!(replay.frame.len(), frame::LENGTH);
        assert!(
            replay
                .frame
                .iter()
                .skip(1)
                .all(|v| v.is_finite() || v.is_nan())
        );
        assert!(replay.frame[frame::HUD_ELAPSED] > 9.9, "ten seconds played");
        assert_eq!(replay.hud_text.split('|').count(), 7);
        // Paused ticks produce no frame; a seek produces exactly one.
        replay.pause();
        replay.tick(1.0 / 60.0);
        assert_eq!(replay.emit_count, 601);
        replay.seek(0.5);
        assert_eq!(replay.emit_count, 602);
        assert!((replay.progress - 0.5).abs() < 1e-9);
    }

    /// #93: the scene's tick animation runs only while `playing` says so.
    /// Playback that reaches the end stops itself inside `advance`, and
    /// until then nothing told QML: the transport kept showing pause, and
    /// the animation (and the window) kept running.
    #[test]
    fn playback_that_reaches_the_end_tells_the_transport() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.seek(0.999);
        replay.play();
        assert!(replay.playing);
        let before = replay.playback_notify_count;
        let mut ticks = 0;
        while replay.playing && ticks < 1000 {
            replay.tick(MAX_DT_SECONDS);
            ticks += 1;
        }
        assert!(!replay.playing, "playback stopped at the end");
        assert_eq!(
            replay.playback_notify_count,
            before + 1,
            "the stop notifies the transport exactly once"
        );
        // Further ticks change nothing and notify nothing.
        replay.tick(MAX_DT_SECONDS);
        assert_eq!(replay.playback_notify_count, before + 1);
    }

    /// #93: a paused replay renders on demand, so a change made while
    /// paused must push its own frame, as a seek does. A ghost loaded or
    /// dismissed waited for the next tick, which a stopped tick animation
    /// never delivers.
    #[test]
    fn a_ghost_loaded_or_dismissed_while_paused_renders_a_frame() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        assert!(!replay.playing);
        let before = replay.emit_count;
        replay.load_ghost(1002);
        assert_eq!(replay.emit_count, before + 1, "loading pushes a frame");
        assert!(
            replay.ghost_frame[frame::COURSE_X] != 0.0
                || replay.ghost_frame[frame::COURSE_Z] != 0.0,
            "the pushed frame places the ghost"
        );
        replay.load_ghost(-1);
        assert_eq!(replay.emit_count, before + 2, "dismissing pushes a frame");
        assert!(!replay.has_ghost);
    }

    /// The rowing water's mirror camera travels with the frame: the frame's
    /// camera with its height negated, and nothing for the sports with no
    /// water. The frame stores `f32`, so the comparison is at its precision
    /// (1e-4 m on tens of metres).
    #[test]
    fn the_mirror_camera_follows_the_rowing_frame() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.seek(0.4);
        let mirror = replay.mirror_camera.clone();
        assert_eq!(mirror.len(), MIRROR_VIEW_LEN);
        for (block, at) in [(frame::CAMERA_POSITION, 0), (frame::CAMERA_AIM, 3)] {
            let sign = [1.0, -1.0, 1.0];
            for i in 0..3 {
                let expected = f64::from(replay.frame[block + i]) * sign[i];
                assert!(
                    (mirror[at + i] - expected).abs() < 1e-4,
                    "{} against {expected}",
                    mirror[at + i]
                );
            }
        }
        assert!(
            replay.frame[frame::CAMERA_POSITION + 1] > 0.0,
            "the chase camera is above the water"
        );
        for id in [1003, 1004] {
            replay.load_workout(id);
            assert!(replay.mirror_camera.is_empty(), "workout {id} has no water");
        }
    }

    /// #93: while paused, a new viewport aspect re-frames the chase camera
    /// at once (a narrow window pulls it back) instead of on the next play.
    /// An unchanged aspect pushes nothing, and while playing the next tick
    /// picks the aspect up.
    #[test]
    fn a_new_aspect_reframes_a_paused_replay() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.set_viewport(1600.0, 900.0);
        let wide = replay.frame[frame::CAMERA_POSITION..frame::CAMERA_POSITION + 3].to_vec();
        let before = replay.emit_count;
        replay.set_viewport(1600.0, 900.0);
        assert_eq!(replay.emit_count, before, "the same aspect pushes nothing");
        replay.set_viewport(800.0, 900.0);
        assert_eq!(replay.emit_count, before + 1, "a new aspect pushes a frame");
        let narrow = &replay.frame[frame::CAMERA_POSITION..frame::CAMERA_POSITION + 3];
        assert_ne!(wide, narrow, "the narrow aspect moved the camera");
        replay.play();
        let playing = replay.emit_count;
        replay.set_viewport(1600.0, 900.0);
        assert_eq!(
            replay.emit_count, playing,
            "playing, the next tick re-frames"
        );
    }

    /// A ghost loaded while paused is framed with the live athlete at once:
    /// the camera frames the pair from the ghost's packed position, which
    /// the pipeline writes after the camera runs, and no later paused tick
    /// would re-frame.
    #[test]
    fn a_ghost_loaded_while_paused_is_framed_with_the_athlete() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.set_viewport(1600.0, 900.0);
        replay.load_ghost(1002);
        assert!(!replay.playing);
        assert_ne!(
            replay.camera.layout_mode & 0b100,
            0,
            "the camera's layout includes the ghost"
        );
        // One more paused frame changes nothing: the pair is framed already.
        let framed = replay.camera.position;
        replay.dirty = true;
        replay.advance(0.0);
        assert_eq!(replay.camera.position, framed);
    }

    /// Paused, any new aspect places the camera on its new target, not only
    /// one that crosses the narrow threshold: a ghost pair's pullback
    /// changes continuously with the aspect.
    #[test]
    fn a_small_aspect_change_reframes_a_paused_ghost_pair() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.set_viewport(1500.0, 1000.0);
        replay.load_ghost(1002);
        let at_1_5 = replay.camera.position;
        // 1.5 to 1.3: both wide (the threshold is 1.25).
        replay.set_viewport(1300.0, 1000.0);
        let at_1_3 = replay.camera.position;
        assert_ne!(at_1_5, at_1_3, "the camera moved for the new aspect");
        // It sits where a camera placed afresh at 1.3 sits.
        let mut fresh = ReplayBackend::default();
        fresh.load_workout(1001);
        fresh.set_viewport(1300.0, 1000.0);
        fresh.load_ghost(1002);
        for (axis, (placed, resized)) in fresh.camera.position.iter().zip(at_1_3).enumerate() {
            assert!(
                (placed - resized).abs() < 1e-9,
                "axis {axis}: {placed} vs {resized}"
            );
        }
    }

    /// The developer strip's diagnostics refresh on every 15th render-time
    /// sample. They must not ride `replayChanged`: its QML handler re-walks
    /// the whole scene (materials, templates, grip helpers, venue check), so
    /// a diagnostics notify there stalled playback every 15 frames. A
    /// governor step, by contrast, changes the effective tier, and the scene
    /// must still hear about that.
    #[test]
    fn render_time_samples_notify_the_scene_only_on_a_tier_change() {
        let mut replay = ReplayBackend::default();
        replay.set_quality_index(2);
        let before = replay.replay_notify_count;
        for _ in 0..600 {
            replay.sample_render_time(16.0);
        }
        assert_eq!(
            replay.replay_notify_count, before,
            "steady frames under budget re-notified the scene"
        );
        assert!(
            !replay.diagnostics_text.is_empty(),
            "the diagnostics text still refreshes"
        );
        // Sustained frames far over the calibrated budget: one step down.
        for _ in 0..200 {
            replay.sample_render_time(60.0);
        }
        assert!(
            replay.effective_quality < 2,
            "the governor stepped High down"
        );
        assert!(
            replay.replay_notify_count > before,
            "a tier step must re-notify the scene"
        );
    }

    /// The athlete's skin has 53 joints: the 19 bones the body solver packs
    /// into the frame, the 32 helpers the grip table poses and the two
    /// shoulder helpers of the deformation block (ADR 0025). A bone role
    /// pointing past the skeleton would pose nothing, so assert the counts,
    /// that every role resolves, and that the solver can be built.
    #[test]
    fn the_embedded_athlete_has_the_frame_bones() {
        let athlete = assets::embedded_athlete();
        assert_eq!(athlete.joints.len(), 53, "19 bones and 34 helpers");
        assert!(athlete.shoulder_halves.is_some());
        assert_eq!(athlete.bones.len(), frame::JOINT_COUNT);
        assert_eq!(athlete.helpers.len(), 32);
        for (slot, &joint) in athlete.bones.iter().enumerate() {
            assert!(
                joint < athlete.joints.len(),
                "bone slot {slot} points at joint {joint} but the skeleton has only {}",
                athlete.joints.len()
            );
        }
        assert!(
            BodySolver::new(athlete, assets::embedded_grip_surfaces().clone()).is_ok(),
            "the body solver must accept the embedded athlete"
        );
    }

    #[test]
    fn loading_a_workout_switches_the_scene_to_its_sport() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1003);
        assert_eq!(replay.workout_id, 1003);
        assert_eq!(replay.sport_index, 1, "1003 is the demo SkiErg workout");
        assert_eq!(replay.sky_sun, "#fff5cf", "the SkiErg light key colour");
        replay.load_workout(1004);
        assert_eq!(replay.sport_index, 2);
        replay.load_workout(424_242);
        assert_eq!(
            replay.workout_id, DEFAULT_WORKOUT_ID,
            "unknown ids fall back to the demo default"
        );
    }

    /// Issue #218: a rival the race refuses shows nothing. Which rivals a
    /// race takes is `Race`'s rule, tested in the view-model; this is what
    /// QML sees of a refusal: no ghost, no frame, no labels, no emission.
    /// Demo 1003 is a SkiErg piece, 1001 and 1002 are rowing.
    #[test]
    fn a_refused_rival_shows_nothing() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_ghost(1002);
        assert!(!replay.has_ghost, "no workout, no ghost");
        assert!(replay.ghost_frame.is_empty());

        replay.load_workout(1001);
        let frames = replay.emit_count;
        let notified = replay.playback_notify_count;
        replay.load_ghost(1003);
        assert!(!replay.has_ghost && replay.ghost_frame.is_empty());
        assert_eq!(replay.ghost_id, -1);
        assert!(replay.ghost_date_text.is_empty() && replay.gap_text.is_empty());
        assert_eq!(replay.emit_count, frames, "nothing changed, no frame");
        assert_eq!(replay.playback_notify_count, notified);

        // Like an unknown id, it leaves the current rival on screen.
        replay.load_ghost(1002);
        let shown = replay.ghost_frame.clone();
        replay.load_ghost(1003);
        assert!(replay.has_ghost);
        assert_eq!(replay.ghost_id, 1002);
        assert_eq!(replay.ghost_frame, shown);
    }

    /// Issue #218: a workout change the rival survives keeps it on screen,
    /// and one that drops it clears the ghost's frame, labels, gap and
    /// verdict, as a dismissal does. `Race` decides which is which.
    #[test]
    fn a_rival_the_race_drops_leaves_the_screen() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);

        replay.load_workout(1007);
        assert!(replay.has_ghost, "another rowing workout keeps the rival");
        assert_eq!(replay.ghost_id, 1002);
        assert_eq!(replay.ghost_frame.len(), frame::LENGTH);

        replay.seek(1.0);
        assert!(!replay.gap_text.is_empty() && !replay.verdict_text.is_empty());
        replay.load_workout(1003);
        assert!(!replay.has_ghost);
        assert!(replay.ghost_frame.is_empty());
        assert_eq!(replay.ghost_id, -1);
        assert!(replay.ghost_date_text.is_empty() && replay.ghost_distance_text.is_empty());
        assert!(replay.gap_text.is_empty() && replay.verdict_text.is_empty());
    }

    /// Issue #77: a log out drops the loaded workout and ghost, strokes
    /// and all, and leaves the scene's sport as it was.
    #[test]
    fn unloading_drops_the_workout_and_the_ghost() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1003);
        replay.load_ghost(1008);
        replay.play();
        replay.tick(0.5);
        assert!(replay.has_workout && replay.has_ghost);
        assert!(!replay.hud_text.is_empty());
        assert!(!replay.ghost_date_text.is_empty() && !replay.ghost_distance_text.is_empty());

        replay.unload();
        assert!(replay.race.is_none(), "the ghost went with it");
        assert!(!replay.has_workout && !replay.has_ghost && !replay.playing);
        assert_eq!(replay.workout_id, -1);
        assert_eq!(replay.ghost_id, -1, "no rival id outlives the account");
        assert!(
            replay.ghost_date_text.is_empty() && replay.ghost_distance_text.is_empty(),
            "the rival's date and distance leave with the account (#79)"
        );
        replay.refresh_strings();
        assert!(
            replay.ghost_date_text.is_empty(),
            "a language change after the log out formats no departed rival"
        );
        assert!(replay.ghost_frame.is_empty());
        assert!(replay.hud_text.is_empty() && replay.gap_text.is_empty());
        assert!(replay.verdict_text.is_empty());
        assert!(replay.duration_seconds == 0.0 && replay.progress == 0.0);
        assert_eq!(replay.sport_index, 1, "the scene keeps its sport");
        assert!(!replay.advance(0.1), "no workout, no frame");
    }

    /// Issue #85: QML switches sport through `load_workout`, which refreshed
    /// the palette and the tier but kept the rower's finger grip table, so
    /// SkiErg and BikeErg closed the hands around the rower's handle.
    /// `set_sport` solves the right table; loading must match it.
    #[test]
    fn loading_a_workout_solves_its_sports_grip() {
        seed_demo_library();
        let rower = ReplayBackend::default();
        for (id, sport) in [(1003, 1), (1004, 2)] {
            let mut switched = ReplayBackend::default();
            switched.set_sport(sport);
            assert_ne!(
                switched.grip_poses, rower.grip_poses,
                "sport {sport} solves a table of its own"
            );
            let mut loaded = ReplayBackend::default();
            loaded.load_workout(id);
            assert_eq!(loaded.sport_index, sport);
            assert_eq!(
                loaded.grip_poses, switched.grip_poses,
                "load_workout({id}) kept another sport's grip table"
            );
            assert_eq!(loaded.grip_contacts, switched.grip_contacts);
        }
    }

    /// The capture-walk close-up camera must frame the athlete, not the venue
    /// centre: it is the lens used to judge wrist and posture detail, and
    /// a camera ~one loop radius away frames venue geometry on all
    /// three sports. Assert the camera lands within a couple of metres of the
    /// athlete's placement, on the far side of the loop too.
    ///
    /// It must also *track* the stroke: a fixed rig offset cropped the near
    /// body at the catch and the finish (where the seat slide and layback are
    /// extreme) — the two phases this lens exists to judge. The aim follows
    /// the contact midpoint, so it must move between catch and finish.
    #[test]
    fn the_closeup_camera_tracks_the_athlete_through_the_stroke() {
        seed_demo_library();
        let replay_state = |fraction: f64| {
            let mut replay = ReplayBackend::default();
            replay.load_workout(1001);
            replay.seek(fraction);
            replay.set_closeup_camera(true);
            let frame = replay.frame.clone();
            (
                [
                    frame[frame::CAMERA_POSITION],
                    frame[frame::CAMERA_POSITION + 1],
                    frame[frame::CAMERA_POSITION + 2],
                ],
                [
                    frame[frame::CAMERA_AIM],
                    frame[frame::CAMERA_AIM + 1],
                    frame[frame::CAMERA_AIM + 2],
                ],
            )
        };
        // Catch and finish are the two extremes of the stroke.
        let (_, catch_aim) = replay_state(0.49995);
        let (_, finish_aim) = replay_state(0.50187);
        let moved = ((catch_aim[0] - finish_aim[0]).powi(2)
            + (catch_aim[2] - finish_aim[2]).powi(2))
        .sqrt();
        assert!(
            moved > 0.05,
            "the close-up aim barely moves between catch {catch_aim:?} and finish {finish_aim:?} \
             ({moved:.3} m) — it must follow the athlete, not a fixed rig offset"
        );
    }

    #[test]
    fn the_closeup_camera_frames_the_athlete_not_the_venue_centre() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        for (id, expect_sport) in [(1001i64, 0i64), (1003, 1i64), (1004, 2i64)] {
            replay.load_workout(id);
            replay.seek(0.5);
            assert_eq!(replay.sport_index, expect_sport, "workout {id}");
            replay.set_closeup_camera(true);
            let f = &replay.frame;
            let camera = [
                f[frame::CAMERA_POSITION],
                f[frame::CAMERA_POSITION + 1],
                f[frame::CAMERA_POSITION + 2],
            ];
            let aim = [
                f[frame::CAMERA_AIM],
                f[frame::CAMERA_AIM + 1],
                f[frame::CAMERA_AIM + 2],
            ];
            let athlete = [f[frame::COURSE_X], 0.0f32, f[frame::COURSE_Z]];
            let camera_distance =
                ((camera[0] - athlete[0]).powi(2) + (camera[2] - athlete[2]).powi(2)).sqrt();
            assert!(
                (1.0..5.0).contains(&camera_distance),
                "workout {id}: close-up camera is {camera_distance:.2} m from the athlete \
                 (camera {camera:?}, athlete {athlete:?}) — it must frame the athlete, \
                 not the venue centre"
            );
            let aim_distance =
                ((aim[0] - athlete[0]).powi(2) + (aim[2] - athlete[2]).powi(2)).sqrt();
            // SkiErg aim includes the 1.45 m surge, so it sits farther from
            // the unsurged course root than the row/bike midpoint.
            let aim_budget = if id == 1003 { 2.5 } else { 1.2 };
            assert!(
                aim_distance < aim_budget,
                "workout {id}: close-up aim is {aim_distance:.2} m off the athlete"
            );
            let cam_to_aim = ((camera[0] - aim[0]).powi(2)
                + (camera[1] - aim[1]).powi(2)
                + (camera[2] - aim[2]).powi(2))
            .sqrt();
            assert!(
                cam_to_aim > 1.5,
                "workout {id}: close-up stand-off is {cam_to_aim:.2} m — the lens is \
                 inside the figure"
            );
            replay.set_closeup_camera(false);
        }
    }

    /// The blade lens (issue #129) keeps both RowErg blades inside the view,
    /// above the HUD card, at the four rower phase shots' seeks, so each
    /// "-blades" twin shows both blades' roll. The blades are projected from
    /// the frame the scene reads, in `ReplayScene.qml`'s order: rig-local
    /// leaf positions, `rigGroup`'s hull roll, bob and surge, then the
    /// course placement.
    #[test]
    fn the_blade_camera_frames_both_blades_through_the_stroke() {
        fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
            [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
        }
        fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
            a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
        }
        fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        }
        fn unit(a: [f64; 3]) -> [f64; 3] {
            let n = dot(a, a).sqrt();
            [a[0] / n, a[1] / n, a[2] / n]
        }
        // The narrowest viewport the captures use (1200 × 752 under the
        // header) is 1.6 wide; 1.5 leaves a margin. The HUD card's top edge
        // sits at NDC y ≈ −0.67 in that viewport.
        const ASPECT: f64 = 1.5;
        seed_demo_library();
        for (phase, fraction) in [
            ("catch", 0.49995),
            ("middrive", 0.50091),
            ("finish", 0.50187),
            ("midrecovery", 0.50343),
        ] {
            let mut replay = ReplayBackend::default();
            replay.load_workout(1001);
            replay.seek(fraction);
            replay.set_blade_camera(true);
            let pack = replay.frame.clone();
            let vec3 = |at: usize| {
                [
                    f64::from(pack[at]),
                    f64::from(pack[at + 1]),
                    f64::from(pack[at + 2]),
                ]
            };
            let eye = vec3(frame::CAMERA_POSITION);
            let aim = vec3(frame::CAMERA_AIM);
            let half = (f64::from(pack[frame::CAMERA_FOV]) / 2.0)
                .to_radians()
                .tan();
            let course_yaw: [f64; 4] =
                std::array::from_fn(|i| f64::from(pack[frame::COURSE_YAW + i]));
            let hull_roll: [f64; 4] =
                std::array::from_fn(|i| f64::from(pack[frame::ACCENT_ROLL + i]));
            let forward = unit(sub(aim, eye));
            let right = unit(cross(forward, [0.0, 1.0, 0.0]));
            let up = cross(right, forward);
            for (side, at) in [
                ("left", frame::EQ_BLADE_LEFT),
                ("right", frame::EQ_BLADE_RIGHT),
            ] {
                // rigGroup rotates by the hull roll, then moves by bob and
                // surge.
                let rolled = rowplay_viewmodel::replay::equipment::rotate_vec(hull_roll, vec3(at));
                let accented = [
                    rolled[0],
                    rolled[1] + f64::from(pack[frame::ACCENT_BOB]),
                    rolled[2] + f64::from(pack[frame::ACCENT_SURGE]),
                ];
                let turned = rowplay_viewmodel::replay::equipment::rotate_vec(course_yaw, accented);
                let world = [
                    f64::from(pack[frame::COURSE_X]) + turned[0],
                    turned[1],
                    f64::from(pack[frame::COURSE_Z]) + turned[2],
                ];
                let offset = sub(world, eye);
                let depth = dot(offset, forward);
                let screen_x = dot(offset, right) / (depth * half * ASPECT);
                let screen_y = dot(offset, up) / (depth * half);
                assert!(
                    depth > 1.0 && screen_x.abs() < 0.9 && screen_y > -0.6 && screen_y < 0.9,
                    "{phase}: the {side} blade projects to ({screen_x:.2}, {screen_y:.2}) at depth {depth:.2} m \
                     — outside the blade lens's view or under the HUD card"
                );
            }
            replay.set_blade_camera(false);
        }
    }

    /// The race gap crosses the bridge as data (`hud::race_gap_bundle` over
    /// the player's and the ghost's frames), and QML words it with the web's
    /// `replay.ahead` / `replay.behind`: never English composed here
    /// ("20 m (0:04 ahead)") in every language, nor a "—" under half a
    /// metre that the web does not show.
    #[test]
    fn the_race_gap_crosses_the_bridge_as_data() {
        use rowplay_core::replay::engine::Frame;
        use rowplay_viewmodel::replay::hud::race_gap_bundle;

        fn frames(replay: &ReplayBackend) -> (Frame, Frame) {
            let race = replay.race.as_ref().expect("a workout is loaded");
            let ghost = race.rival().expect("a ghost is loaded");
            (
                race.player().state().current_frame(),
                ghost.state().current_frame(),
            )
        }

        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        // The two first samples are about a metre apart, so a swapped pair
        // shows the other side already on the start line.
        let (player, ghost) = frames(&replay);
        assert_eq!(
            replay.gap_text,
            race_gap_bundle(&player, &ghost),
            "the player's frame first, the ghost's second"
        );

        replay.play();
        for _ in 0..600 {
            replay.tick(1.0 / 60.0);
        }
        let (player, ghost) = frames(&replay);
        assert_eq!(replay.gap_text, race_gap_bundle(&player, &ghost));
        let (side, _) = replay.gap_text.split_once('|').unwrap_or_default();
        let ahead = player.d >= ghost.d;
        assert_eq!(
            side,
            if ahead { "ahead" } else { "behind" },
            "player at {} m, ghost at {} m",
            player.d,
            ghost.d
        );

        replay.load_ghost(-1);
        assert!(replay.gap_text.is_empty(), "no ghost, no gap");
    }

    /// Ghost rendering: loading a rival workout produces a ghost frame
    /// that advances in parallel with the player.
    #[test]
    fn ghost_advances_on_the_ghost_loop() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001); // rower
        replay.load_ghost(1002); // another rower as rival
        assert!(replay.has_ghost);
        assert_eq!(replay.ghost_frame.len(), frame::LENGTH);
        replay.play();
        for _ in 0..60 {
            replay.tick(1.0 / 60.0);
        }
        // The ghost frame should have moved on the course.
        assert!(
            replay.ghost_frame[frame::COURSE_X] != 0.0
                || replay.ghost_frame[frame::COURSE_Z] != 0.0,
            "ghost should be placed on the course loop"
        );
        // Gap text should be populated.
        assert!(!replay.gap_text.is_empty(), "gap text should be set");
        // Dismissing the ghost clears the frame.
        replay.load_ghost(-1);
        assert!(!replay.has_ghost);
        assert!(replay.ghost_frame.is_empty());
    }

    /// #97: the ghost runs on the player's clock, as the web samples it at
    /// the player's absolute frame time (`sampleAt(ghostStrokes, f.t)`).
    /// Its own state was built and never played, so it stayed on its start
    /// line and the gap grew by all the ground the player covered. Studio's
    /// `ReplayRaceGap.ghostFrame` samples at the player's elapsed time from
    /// the ghost's own first stroke instead, which the demo pair tells
    /// apart: their first strokes fall at different times.
    #[test]
    fn the_ghost_runs_on_the_players_clock() {
        use rowplay_core::replay::engine::sample_at;
        use rowplay_viewmodel::replay::hud::race_gap_bundle;

        fn assert_on_one_clock(replay: &ReplayBackend, rival: &[rowplay_core::models::Stroke]) {
            let race = replay.race.as_ref().expect("a workout is loaded");
            let player = race.player().state().current_frame();
            let player_first = race.player().state().strokes()[0].t;
            let ghost = ghost_of(replay)
                .expect("a ghost is loaded")
                .state()
                .current_frame();
            let expected = sample_at(rival, player_first + player.t).d;
            assert!(
                (ghost.d - expected).abs() < 1e-9,
                "at {:.2} s the ghost is at {:.1} m, its strokes say {expected:.1} m",
                player.t,
                ghost.d
            );
            // The gap the bridge carries is the one these two frames give, at
            // this instant — so it is built from the ghost on the player's
            // clock, not from a stale frame (`hud::race_gap_bundle` is itself
            // pinned to the web's own output in the view-model test).
            assert_eq!(
                replay.gap_text,
                race_gap_bundle(&player, &ghost),
                "the gap does not come from the pair as sampled"
            );
        }

        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        let rival = ghost_of(&replay)
            .map(|ghost| ghost.state().strokes().to_vec())
            .unwrap_or_default();
        let player_first = replay
            .race
            .as_ref()
            .map_or(f64::NAN, |race| race.player().state().strokes()[0].t);
        assert!(
            (player_first - rival[0].t).abs() > 0.1,
            "the pair must start at different stroke times to tell the web's \
             sampling from Studio's: {player_first} and {}",
            rival[0].t
        );
        let start = [
            replay.ghost_frame[frame::COURSE_X],
            replay.ghost_frame[frame::COURSE_Z],
        ];

        replay.play();
        for _ in 0..600 {
            replay.tick(1.0 / 60.0);
        }
        assert!(replay.frame[frame::HUD_ELAPSED] > 9.9, "ten seconds played");
        assert_on_one_clock(&replay, &rival);
        let moved = [
            replay.ghost_frame[frame::COURSE_X],
            replay.ghost_frame[frame::COURSE_Z],
        ];
        assert!(
            (moved[0] - start[0]).hypot(moved[1] - start[1]) > 1.0,
            "the ghost left its start line: {start:?} → {moved:?}"
        );

        // A seek moves both, paused as well as playing, and past the end of
        // a shorter rival the ghost holds its last stroke.
        replay.pause();
        for fraction in [0.5, 0.1, 1.0] {
            replay.seek(fraction);
            assert_on_one_clock(&replay, &rival);
        }
    }

    /// #97: a paused seek frames the pair around where the ghost is now.
    /// The camera read the ghost's course position as the previous pass had
    /// packed it, a lag only a moving ghost shows: after a seek the pair
    /// was framed around where the ghost had been, and a paused replay
    /// renders no further pass to correct it. The seek's camera must equal
    /// one placed afresh at the same instant.
    #[test]
    fn a_paused_seek_frames_the_ghost_where_it_is_now() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        for fraction in [0.5, 0.25, 0.75, 0.0] {
            replay.seek(fraction);
            let after_seek = replay.camera;
            replay.camera.initialised = false;
            replay.dirty = true;
            replay.advance(0.0);
            for (axis, (placed, sought)) in replay
                .camera
                .position
                .iter()
                .chain(&replay.camera.aim)
                .zip(after_seek.position.iter().chain(&after_seek.aim))
                .enumerate()
            {
                assert!(
                    (placed - sought).abs() < 1e-9,
                    "seek to {fraction}, camera component {axis}: {sought} after the seek, \
                     {placed} placed afresh"
                );
            }
        }
    }

    /// #97: the verdict belongs to the finish line, as the web's
    /// `raceFinished` (the player's clock within 0.05 s of the end). A
    /// pause must not show it, on the start line least of all, and a seek
    /// back takes it down.
    #[test]
    fn the_verdict_waits_for_the_finish() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        assert!(
            replay.verdict_text.is_empty(),
            "no verdict on the start line: {:?}",
            replay.verdict_text
        );
        replay.seek(0.5);
        assert!(replay.verdict_text.is_empty(), "no verdict halfway");
        replay.seek(1.0);
        assert!(!replay.verdict_text.is_empty(), "the finish has a verdict");
        replay.seek(0.25);
        assert!(
            replay.verdict_text.is_empty(),
            "a seek back takes the verdict away"
        );

        // Playing across the line gives it too.
        replay.seek(0.999);
        replay.play();
        let mut ticks = 0;
        while replay.playing && ticks < 1000 {
            replay.tick(MAX_DT_SECONDS);
            ticks += 1;
        }
        assert!(!replay.playing, "playback stopped at the end");
        assert!(!replay.verdict_text.is_empty(), "the finish has a verdict");
    }

    /// Swapping the rival at the finish re-derives the verdict from the new
    /// rival's strokes: it belongs to the race being run, not to whatever
    /// ghost was raced when the line was crossed (the web formats
    /// `raceFinished` against the active ghost).
    #[test]
    fn swapping_the_rival_at_the_finish_replaces_the_verdict() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        replay.seek(1.0);
        let first = replay.verdict_text.clone();
        assert!(!first.is_empty(), "the finish has a verdict to replace");

        replay.load_ghost(1006);
        let mut fresh = ReplayBackend::default();
        fresh.load_workout(1001);
        fresh.load_ghost(1006);
        fresh.seek(1.0);
        assert_ne!(
            first, fresh.verdict_text,
            "the two demo rivals must give different verdicts, or the test \
             cannot tell a re-derived verdict from a stale one"
        );
        assert_eq!(
            replay.verdict_text, fresh.verdict_text,
            "the swapped rival's verdict reads as if it had been raced from the start"
        );
    }

    /// #79: the verdict names the rival session by its date and distance,
    /// as the web's `fmtDate(ghost.date)` / `fmtDistance(ghost.distance)`.
    /// Passing both as "" reads "You beat your   by …".
    /// Demo 1002 is the 5000 m steady piece of 24 May 2026; the player's own
    /// workout (1001, a 2000 m test) must not leak into the labels.
    #[test]
    fn the_ghost_labels_name_the_rival_session() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        assert_eq!(replay.ghost_date_text, "", "no ghost, no date");
        assert_eq!(replay.ghost_distance_text, "", "no ghost, no distance");

        replay.load_ghost(1002);
        assert_eq!(replay.ghost_date_text, "May 24, 2026");
        assert_eq!(replay.ghost_distance_text, "5.00 km");
        replay.seek(1.0);
        assert!(
            !replay.verdict_text.is_empty(),
            "the labels serve a verdict at the finish"
        );
        assert_eq!(replay.ghost_date_text, "May 24, 2026", "kept at the finish");

        // A swapped rival brings its own labels; dismissing clears them.
        replay.load_ghost(1013);
        assert_eq!(replay.ghost_distance_text, "1.00 km");
        replay.load_ghost(-1);
        assert_eq!(replay.ghost_date_text, "");
        assert_eq!(replay.ghost_distance_text, "");
    }

    /// The rival's distance is the web's `fmtDistance` output in every case,
    /// whatever the preferred unit: `(m / 1000).toFixed(2) + " km"` from
    /// 1 km, `Math.round(m) + " m"` below. `ghost_labels` takes no unit, so
    /// the verdict never puts miles beside its "{m} m" margin. The date
    /// follows the language: the German detail header's form.
    #[test]
    fn ghost_labels_format_like_the_web() {
        use rowplay_core::models::Workout;
        use rowplay_viewmodel::settings::Language;
        let workout = |distance: f64| Workout {
            distance,
            ..rowplay_core::demo::demo_details()[1].workout.clone()
        };
        for (distance, expected) in [
            (5000.0, "5.00 km"),
            (1000.0, "1.00 km"),
            (21_097.5, "21.10 km"),
            (999.4, "999 m"),
            (500.0, "500 m"),
        ] {
            let (_, text) = ghost_labels(&workout(distance), Language::En, None);
            assert_eq!(text, expected, "{distance} m");
        }
        let detail_1002 = &rowplay_core::demo::demo_details()[1];
        assert_eq!(detail_1002.id(), 1002, "demo order changed");
        let (date_en, _) = ghost_labels(&detail_1002.workout, Language::En, None);
        let (date_de, _) = ghost_labels(&detail_1002.workout, Language::De, None);
        assert_eq!(date_en, "May 24, 2026");
        assert_eq!(date_de, "24. Mai 2026");
        // Pins the signature: no unit parameter can creep back in.
        let _: fn(&Workout, Language, Option<&str>) -> (String, String) = ghost_labels;
    }
}
