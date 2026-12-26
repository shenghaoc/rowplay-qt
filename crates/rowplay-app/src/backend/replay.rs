// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Replay` QML singleton: the asset metadata, the load state, the venue
//! palette, the key light and the playback transport.
//!
//! This object converts the results of `rowplay_viewmodel::replay` and
//! `rowplay_core::replay` to bridge types. QML calls `tick(dt)` from one
//! `FrameAnimation` and reads `poseFrame` in one `onFrameChanged` handler.
//! Thus each frame crosses the bridge one time.

use glam::{DQuat, DVec3};
use qtbridge::QmlElement;
use qtbridge::qobject;
use rowplay_core::demo::DEFAULT_WORKOUT_ID;
use rowplay_core::formatting::Locale;
use rowplay_core::models::Sport;
use rowplay_core::replay::engine::ReplaySpeed;
use rowplay_core::replay::motion::PerfGovernor;
use rowplay_core::replay::motion_graph::sample_motion_graph;
use rowplay_core::replay::quality::RenderQuality;
use rowplay_core::replay::rig_pose::{SportRigPose, solve_rig_pose};
use rowplay_core::replay::row_equipment::crossover_boat_roll;
use rowplay_core::replay::stroke_model::{StrokePose, catch_transitions, reduced_motion};
use rowplay_platform::logging::logger;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Side};
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::camera::{CameraInput, CameraState, chase_on, mirror_view};
use rowplay_viewmodel::replay::course::{AccentCues, Lane, Placement};
use rowplay_viewmodel::replay::equipment::{
    accent_rotation, crank_rotation, layout_json as equipment_layout_json, pole_rotation,
    pole_visual_rotation, write_rower_frame, yaw_rotation,
};
use rowplay_viewmodel::replay::frame;
use rowplay_viewmodel::replay::grip::{athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::hud::{
    hud_bundle, hud_numbers, hud_strings, race_finished, rest_bundle,
};
use rowplay_viewmodel::replay::materials::MaterialRole;
use rowplay_viewmodel::replay::pose::{PolePlacement, rig_targets};
use rowplay_viewmodel::replay::race::Race;
use rowplay_viewmodel::replay::tier::tier_settings_json;
use rowplay_viewmodel::replay::water;
use rowplay_viewmodel::replay::{anchors, glb, palette};

use crate::backend::{AppState, trace};
use crate::replay::assets;
use strum::VariantArray as _;

/// The sports, in the order of the sidebar filter.
const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

const SPEEDS: [ReplaySpeed; 5] = [
    ReplaySpeed::Half,
    ReplaySpeed::One,
    ReplaySpeed::OneAndHalf,
    ReplaySpeed::Two,
    ReplaySpeed::Four,
];

const MAX_DT_SECONDS: f64 = 0.1;

/// The backend for the 3D replay route.
pub(crate) struct ReplayBackend {
    asset_mode: String,
    validation_mode: String,
    material_specs: serde_json::Value,
    mesh_roles: serde_json::Value,
    /// The joint names of the 19 frame bones, in frame order.
    bone_names: serde_json::Value,
    /// The joint names of the shoulder helpers, left then right (ADR 0025).
    shoulder_half_names: serde_json::Value,
    anchors: serde_json::Value,
    mirror_anchors: serde_json::Value,
    scene_names: Vec<String>,
    frame_layout: serde_json::Value,
    equipment_layout: serde_json::Value,
    speed_labels: Vec<String>,
    tier_settings: serde_json::Value,
    quality_index: i64,
    load_state: String,
    error_text: String,
    sport_index: i64,
    scheme_dark: bool,
    sky_sun: String,
    hall_haze: String,
    sky_colors: serde_json::Value,
    ground_color: String,
    track_colors: serde_json::Value,
    track_paint: serde_json::Value,
    snow_colors: serde_json::Value,
    dressing_colors: serde_json::Value,
    live_paint: String,
    ghost_paint: String,
    // The key light, in m.
    sun_offset: Vec<f64>,
    shadow_target_height: f64,
    athlete: &'static Athlete,
    solver: Option<BodySolver>,
    // The cameras and the probe of the capture walk. They do not change the
    // chase state.
    closeup_camera: bool,
    blade_camera: bool,
    corrective_probe: bool,
    /// The loaded workout and its rival.
    race: Option<Race>,
    camera: CameraState,
    last_distance: f64,
    dirty: bool,
    reduce_motion: bool,
    aspect: f64,
    // Water effects. This data is not in the frame.
    water_frame: Vec<f32>,
    water_layout: serde_json::Value,
    /// The trail behind each stern, for a seek.
    wake_trail: Vec<f32>,
    ghost_wake_trail: Vec<f32>,
    foam_color: String,
    /// The last stroke of the catch counter. `None` after a seek or a load.
    water_last_stroke: Option<StrokePose>,
    water_catches: u32,
    water_seek_serial: u32,
    /// `ROWPLAY_WATER_EFFECTS=off`. All builds read it.
    water_switched_off: bool,
    frame: Vec<f32>,
    frame_seq: i64,
    hud_text: String,
    /// The rest countdown: `<n>|<count>|<time>`, empty out of a rest.
    rest_text: String,
    playing: bool,
    progress: f64,
    /// True from the finish of the workout, in the finish glide too: the
    /// HUD then holds the final figures and the verdict.
    finished: bool,
    duration_seconds: f64,
    speed_index: i64,
    has_workout: bool,
    workout_id: i64,
    emit_count: u64,
    /// The number of `replayChanged` signals.
    replay_notify_count: u64,
    /// The number of `playbackChanged` signals.
    playback_notify_count: u64,
    // The finger grip table of the sport: the helper names and their local
    // rotations.
    grip_helpers: Vec<String>,
    /// Four floats (`x, y, z, w`) for each helper.
    grip_poses: Vec<f32>,
    /// "n/m digit contacts".
    grip_contacts: String,
    /// The mirror camera of the rowing water (`camera::mirror_view`).
    mirror_camera: Vec<f64>,
    // The ghost.
    ghost_frame: Vec<f32>,
    ghost_camera: CameraState,
    ghost_last_distance: f64,
    has_ghost: bool,
    gap_text: String,
    verdict_text: String,
    /// The id of the ghost workout, or −1.
    ghost_id: i64,
    /// The date and distance of the ghost workout, for the race verdict.
    ghost_date_text: String,
    ghost_distance_text: String,
    governor: PerfGovernor,
    /// True for Automatic: the governor can lower the tier.
    governor_auto: bool,
    /// The quality after the governor lowered it.
    effective_quality: i64,
    /// The text for the developer strip.
    diagnostics_text: String,
    diag_counter: u32,
}

impl Default for ReplayBackend {
    fn default() -> Self {
        let dev_dir = assets::dev_assets_dir();

        // A development run examines the pack on disk. A release uses the
        // build-time check of the bundled bytes.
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
        for &role in MaterialRole::VARIANTS {
            let spec = role.spec();
            // The athlete surfaces keep their authored PBR values.
            let (metalness, roughness) = athlete.material(role).map_or(
                (f64::from(spec.metalness), f64::from(spec.roughness)),
                |authored| (authored.metalness, authored.roughness),
            );
            specs.push(serde_json::json!({
                "id": <&str>::from(role),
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
                    // An empty name fails the joint check of the scene.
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

        // The anchor table for the primary clone (index 0) and the mirror
        // clone (index 1) of the templates with two instances.
        let build_anchors = |clone_index: u8| -> Vec<serde_json::Value> {
            anchors::ANCHORS
                .iter()
                .map(|row| {
                    let position = anchors::clone_position(row.template, clone_index);
                    serde_json::json!({
                        "template": row.template,
                        "position": [position[0], position[1], position[2]],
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
            speed_labels: speed_labels(),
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
            hall_haze: String::new(),
            sky_colors: serde_json::Value::Null,
            ground_color: String::new(),
            track_colors: serde_json::Value::Null,
            track_paint: rowplay_viewmodel::replay::velodrome::paint_json(),
            snow_colors: serde_json::Value::Null,
            dressing_colors: serde_json::Value::Null,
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
            rest_text: String::new(),
            playing: false,
            progress: 0.0,
            finished: false,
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
            ghost_last_distance: 0.0,
            has_ghost: false,
            gap_text: String::new(),
            verdict_text: String::new(),
            ghost_id: -1,
            ghost_date_text: String::new(),
            ghost_distance_text: String::new(),
            // 22 ms budget, 30-frame window, 60-frame grace, 3 levels maximum,
            // 120-frame calibration.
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

/// Puts a view of the rig frame, made for a level rig at the placement, on
/// the rig in a bend: up by the height of the surface, and rolled with the
/// rig by `lean` about its direction of travel ([`Course::lean`]).
///
/// A positive roll about the local `+z` tilts the rig to its right. The
/// direction of travel of the rigs that lean is the local `+z`.
fn on_banking(placement: &Placement, lean: f64, view: (DVec3, DVec3, f64)) -> (DVec3, DVec3, f64) {
    let base = DVec3::new(placement.x, 0.0, placement.z);
    let axis = DVec3::new(placement.tx, 0.0, placement.tz).normalize_or_zero();
    let roll = DQuat::from_axis_angle(axis, lean);
    let lift = DVec3::new(0.0, placement.y, 0.0);
    let put = |point: DVec3| base + lift + roll * (point - base);
    (put(view.0), put(view.1), view.2)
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

/// The camera distance of the close-up, which keeps the reach and the
/// layback in the frustum.
///
/// The close-up follows the midpoint of the torso and hands. A fixed rig
/// offset crops the body at the catch and the finish.
const CLOSEUP_DISTANCE: f64 = 2.4;
/// The height of the close-up aim above the SkiErg pelvis.
const SKI_CLOSEUP_CHEST: f64 = 0.45;

fn yaw_to_world(yaw: f64, x: f64, y: f64, z: f64) -> DVec3 {
    let (sin, cos) = yaw.sin_cos();
    DVec3::new(x * cos + z * sin, y, -x * sin + z * cos)
}

fn closeup_offset(placement: &Placement, distance: f64) -> DVec3 {
    // Inboard of the athlete, above, and ahead of the aim along rig +z.
    yaw_to_world(
        placement.yaw,
        0.62 * distance,
        0.20 * distance,
        0.55 * distance,
    )
}

/// The data of one posed participant for the equipment and the camera.
#[derive(Debug, Clone, Copy)]
struct Posed {
    /// RowErg: the oar yaws and the oar rolls.
    oars: Option<[[f64; 2]; 2]>,
    /// RowErg: the roll of the boat where the hands cross, in radians.
    boat_roll: f64,
    /// SkiErg: the poles.
    poles: Option<[PolePlacement; 2]>,
    /// The hip position in the rig frame.
    pelvis: DVec3,
    /// SkiErg: the forward lean of the trunk in radians.
    torso_lean: f64,
}

/// The positions of the shoulder shapes in the corrective weights, and the
/// probe weight. At weight 10, a 6 mm shape moves the sleeve 6 cm, which is
/// more than the capture noise.
const SHOULDER_SHAPES: std::ops::Range<usize> = 6..8;
const CORRECTIVE_PROBE_WEIGHT: f32 = 10.0;

/// Poses one participant and packs it into `out`. The SkiErg uses its
/// reference strokes, and the other sports use their rigs.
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
        oars: posed
            .oar_yaw
            .zip(posed.oar_roll)
            .map(|(yaws, rolls)| [yaws, rolls]),
        boat_roll: crossover_boat_roll(posed.crossover),
        poles: posed.poles,
        pelvis: posed.locals[BoneRole::Hips.index()].translation,
        torso_lean,
    }
}

fn closeup_aim_world(placement: &Placement, aim_local: DVec3) -> DVec3 {
    let aim = yaw_to_world(placement.yaw, aim_local.x, aim_local.y, aim_local.z);
    DVec3::new(placement.x + aim.x, aim_local.y, placement.z + aim.z)
}

fn closeup_camera_view(
    placement: &Placement,
    aim_local: DVec3,
    distance: f64,
) -> (DVec3, DVec3, f64) {
    let offset = closeup_offset(placement, distance);
    let aim_world = closeup_aim_world(placement, aim_local);
    let position = DVec3::new(placement.x, aim_local.y, placement.z) + offset;
    (position, aim_world, 45.0)
}

/// Returns the SkiErg close-up, with the offset from the aim. The aim has
/// the surge of the rig group.
fn closeup_camera_view_from_aim(
    placement: &Placement,
    aim_local: DVec3,
    distance: f64,
) -> (DVec3, DVec3, f64) {
    let offset = closeup_offset(placement, distance);
    let aim_world = closeup_aim_world(placement, aim_local);
    (aim_world + offset, aim_world, 45.0)
}

/// The eye of the blade camera in the rig frame: 6 m toward the stern and
/// 2 m up.
const BLADE_LENS_EYE: DVec3 = DVec3::new(0.0, 2.0, 6.0);
/// The aim of the blade camera: aft of the seat, near the water.
const BLADE_LENS_AIM: DVec3 = DVec3::new(0.0, 0.3, -0.2);

/// Returns the blade camera, a fixed view in the rig frame that looks back
/// along the boat and shows the roll of the two blades.
fn blade_camera_view(placement: &Placement) -> (DVec3, DVec3, f64) {
    let world = |local: DVec3| {
        let v = yaw_to_world(placement.yaw, local.x, local.y, local.z);
        DVec3::new(placement.x + v.x, v.y, placement.z + v.z)
    };
    (world(BLADE_LENS_EYE), world(BLADE_LENS_AIM), 45.0)
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl ReplayBackend {
    // "balsam": the generated RowPlay.ReplayAssets components.
    qproperty!("assetMode", Member = asset_mode, Constant);
    // "startup" (the pack on disk) or "build" (the bundled bytes).
    qproperty!("validationMode", Member = validation_mode, Constant);
    // [{id, themeKey, venue, metalness, roughness, ghostOpacity}]
    qproperty!("materialSpecs", Member = material_specs, Constant);
    // { node name: {role, template, slot} }
    qproperty!("meshRoles", Member = mesh_roles, Constant);
    // The scene poses these joint nodes from the frame.
    qproperty!("boneNames", Member = bone_names, Constant);
    qproperty!("shoulderHalfNames", Member = shoulder_half_names, Constant);
    // [{template, position, yaw, instances, space}] for the primary clone.
    qproperty!("anchors", Member = anchors, Constant);
    // The same table for the mirror clone.
    qproperty!("mirrorAnchors", Member = mirror_anchors, Constant);
    // Each node name that the scene must contain.
    qproperty!("sceneNames", Member = scene_names, Constant);
    // The named offsets of the frame bundle.
    qproperty!("frameLayout", Member = frame_layout, Constant);
    // The fixed instance placements and leaf fits.
    qproperty!("equipmentLayout", Member = equipment_layout, Constant);
    qproperty!(
        "speedLabels",
        Member = speed_labels,
        Notify = playback_changed
    );
    // "loading", "ready" or "error".
    qproperty!("loadState", Member = load_state, Notify = replay_changed);
    qproperty!("errorText", Member = error_text, Notify = replay_changed);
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
    // A separate signal, to prevent the full rule walk of `replayChanged`.
    qproperty!(
        "diagnosticsText",
        Member = diagnostics_text,
        Notify = diagnostics_changed
    );
    // 0 = RowErg, 1 = SkiErg, 2 = BikeErg.
    qproperty!("sportIndex", Member = sport_index, Notify = replay_changed);
    qproperty!("schemeDark", Member = scheme_dark, Notify = replay_changed);
    // The colour of the SkiErg and BikeErg key light.
    qproperty!("skySun", Member = sky_sun, Notify = replay_changed);
    // The colour of the BikeErg hall's haze: the fog and the open side.
    qproperty!("hallHaze", Member = hall_haze, Notify = replay_changed);
    // The sky inputs of the sport and scheme (SkiSky.qml).
    qproperty!("skyColors", Member = sky_colors, Notify = replay_changed);
    qproperty!(
        "groundColor",
        Member = ground_color,
        Notify = replay_changed
    );
    // The paint of the BikeErg track (BikeCourse.qml).
    qproperty!(
        "trackColors",
        Member = track_colors,
        Notify = replay_changed
    );
    // The lines of the BikeErg track (VelodromeTrack.qml).
    qproperty!("trackPaint", Member = track_paint, Constant);
    // The paint of the SkiErg course and its surroundings (SkiCourse.qml,
    // SkiEnvironment.qml).
    qproperty!("snowColors", Member = snow_colors, Notify = replay_changed);
    // The colours of the SkiErg structures, by sport (SkiDressing.qml).
    qproperty!(
        "dressingColors",
        Member = dressing_colors,
        Notify = replay_changed
    );
    qproperty!("livePaint", Member = live_paint, Notify = replay_changed);
    qproperty!("ghostPaint", Member = ghost_paint, Notify = replay_changed);
    // The position of the key light from its target, [x, y, z] in m.
    qproperty!("sunOffset", Member = sun_offset, Notify = replay_changed);
    // The height of the key-light target, in m.
    qproperty!(
        "shadowTargetHeight",
        Member = shadow_target_height,
        Constant
    );
    qproperty!("poseFrame", Member = frame, Notify = frame_changed);
    qproperty!("frameSeq", Member = frame_seq, Notify = frame_changed);
    qproperty!("hudText", Member = hud_text, Notify = frame_changed);
    qproperty!("restText", Member = rest_text, Notify = frame_changed);
    qproperty!("progress", Member = progress, Notify = frame_changed);
    qproperty!("finished", Member = finished, Notify = frame_changed);
    // Water effects: the bundle, its named offsets, the trail for each lane
    // after a seek, and the foam colour.
    qproperty!("waterFrame", Member = water_frame, Notify = frame_changed);
    qproperty!("waterLayout", Member = water_layout, Constant);
    qproperty!("wakeTrail", Member = wake_trail, Notify = frame_changed);
    qproperty!(
        "ghostWakeTrail",
        Member = ghost_wake_trail,
        Notify = frame_changed
    );
    qproperty!("foamColor", Member = foam_color, Notify = replay_changed);
    // Position, aim and a row-major projection (camera::mirror_view).
    qproperty!(
        "mirrorCamera",
        Member = mirror_camera,
        Notify = frame_changed
    );
    // The layout of poseFrame. Empty without a ghost.
    qproperty!("ghostFrame", Member = ghost_frame, Notify = frame_changed);
    qproperty!("hasGhost", Member = has_ghost, Notify = playback_changed);
    qproperty!("gapText", Member = gap_text, Notify = frame_changed);
    qproperty!("verdictText", Member = verdict_text, Notify = frame_changed);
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

    #[qsignal]
    fn replay_changed(&mut self);

    /// One signal for each tick, seek or load that makes a frame.
    #[qsignal(qml_name = "frameChanged")]
    fn frame_changed(&mut self);

    #[qsignal(qml_name = "playbackChanged")]
    fn playback_changed(&mut self);

    #[qsignal(qml_name = "diagnosticsChanged")]
    fn diagnostics_changed(&mut self);

    #[qsignal(qml_name = "ghostLabelsChanged")]
    fn ghost_labels_changed(&mut self);

    /// Formats the text of the frame, the speeds and the ghost labels again
    /// after a change of language or time zone. A paused replay makes no new frame.
    #[qslot]
    fn refresh_strings(&mut self) {
        self.format_ghost_labels();
        self.speed_labels = speed_labels();
        self.notify_playback();
        self.verdict_text.clear();
        self.dirty = true;
        if self.advance(0.0) {
            self.notify_frame();
        }
    }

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
        self.effective_quality = clamped; // A new tier resets the governor.
        self.governor.reset();
        self.refresh_tier();
        self.notify_replay();
    }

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

    /// Gives the frame time of each rendered frame to the governor. In
    /// Automatic mode, a governor step changes the effective tier.
    /// `PerfGovernor::sample` rejects a sample that is not in 0 to 250 ms.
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
        // Each 15th sample (approximately 4 Hz).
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

    /// Sets the scheme from `Theme.dark`.
    #[qslot]
    fn set_scheme_dark(&mut self, dark: bool) {
        if dark == self.scheme_dark {
            return;
        }
        self.scheme_dark = dark;
        self.refresh_palette();
        self.notify_replay();
    }

    /// Returns the level of the venue casters (`VenueCasters::level`). The
    /// generated venue QML compares it with the rank of each mesh (build.rs).
    /// The scene reads it one time.
    #[expect(
        clippy::unused_self,
        reason = "a slot is a method; the value is the bench's, not the object's"
    )]
    #[qslot]
    fn venue_casters(&self) -> i64 {
        // The bench can select the casters. No other walk and no user build
        // reads its variable.
        let casters = crate::backend::gate::bench_shadows()
            .ok()
            .and_then(|shadows| shadows.casters)
            .unwrap_or_default();
        i64::from(casters.level())
    }

    /// Sets the load state to ready on the report of the scene. An error
    /// stays.
    #[qslot]
    fn report_ready(&mut self) {
        if self.load_state != "loading" {
            return;
        }
        trace::mark("scene.ready", "");
        "ready".clone_into(&mut self.load_state);
        self.notify_replay();
    }

    /// Records a failure of the scene rules for the overlay.
    #[qslot]
    fn report_error(&mut self, error: String) {
        self.error_text = error;
        "error".clone_into(&mut self.load_state);
        self.notify_replay();
    }

    /// Loads workout `id`, changes the scene to its sport and renders the
    /// first frame paused. −1 or an unknown `id` gives the demo default.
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
        self.speed_labels = speed_labels();
        self.dirty = true;
        self.advance(0.0);
        trace::mark("load.first-pass", "");
        self.notify_playback();
        self.notify_frame();
        trace::mark("load.end", "loaded=1");
    }

    /// Drops the loaded workout and the ghost after a log out. The scene keeps
    /// its sport, tier and venue.
    #[qslot]
    fn unload(&mut self) {
        self.race = None;
        self.clear_absent_ghost();
        self.has_workout = false;
        self.workout_id = -1;
        self.playing = false;
        self.progress = 0.0;
        self.finished = false;
        self.duration_seconds = 0.0;
        self.hud_text.clear();
        self.rest_text.clear();
        self.notify_playback();
        self.notify_frame();
    }

    /// Offers workout `id` to the race as its rival (the ghost). [`Race`]
    /// accepts only a workout of its sport. −1 dismisses the ghost.
    ///
    /// A paused replay emits no frames, thus a change pushes one frame.
    #[qslot]
    fn load_ghost(&mut self, id: i64) {
        if id < 0 {
            if let Some(race) = self.race.as_mut() {
                race.dismiss_rival();
            }
            self.clear_absent_ghost();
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
        self.ghost_last_distance = 0.0;
        self.water_jumped();
        // A new rival at the finish must get a new verdict.
        self.verdict_text.clear();
        self.ghost_id = id;
        self.format_ghost_labels();
        self.has_ghost = true;
        self.dirty = true;
        self.notify_playback();
        if self.advance(0.0) {
            self.notify_frame();
        }
    }

    /// Advances playback by `dt` seconds for one rendered frame. It emits
    /// `frameChanged` one time at most, and `playbackChanged` when playback
    /// stops at the end.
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

    #[qslot]
    fn play(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.play();
            self.playing = race.player().state().playing();
            self.notify_playback();
        }
    }

    #[qslot]
    fn pause(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.pause();
            self.playing = false;
            self.notify_playback();
        }
    }

    #[qslot]
    fn toggle(&mut self) {
        if let Some(race) = self.race.as_mut() {
            race.toggle();
            self.playing = race.player().state().playing();
            self.notify_playback();
        }
    }

    /// Seeks to a fraction 0..1 of the workout.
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
        self.show_seek();
    }

    #[qslot]
    fn seek_by(&mut self, delta: f64) {
        let Some(race) = self.race.as_mut() else {
            return;
        };
        if !delta.is_finite() {
            return;
        }
        race.seek(race.player().state().time() + delta);
        self.show_seek();
    }

    /// The gate's probe of the velodrome ghost framing. It seeks the race
    /// through fixed fractions and reports the lap gap and the framing at
    /// each, as `<gap>:<0|1>` fields, then returns to its position. Empty
    /// without a BikeErg rival.
    #[qslot]
    fn gate_velodrome_camera(&mut self) -> String {
        let Some(race) = self.race.as_ref() else {
            return String::new();
        };
        if race.sport() != Sport::Bike || race.rival().is_none() {
            return String::new();
        }
        let before = race.player().state().time();
        let duration = race.player().state().duration();
        let mut fields = Vec::new();
        for percent in [0_u32, 15, 30, 45, 60, 75, 90] {
            self.seek(f64::from(percent) / 100.0);
            let race = self.race.as_ref().expect("the race was read above");
            let rival = race.rival().expect("the rival was read above");
            let gap = race
                .course()
                .gap(race.player().position().value, rival.position().value);
            fields.push(format!("{gap:.1}:{}", u8::from(self.camera.framing_ghost)));
        }
        if duration > 0.0 {
            self.seek(before / duration);
        }
        fields.join(" ")
    }

    #[qslot]
    fn set_speed_index(&mut self, index: i64) {
        let clamped = index.clamp(0, (SPEEDS.len() as i64) - 1);
        self.speed_index = clamped;
        if let Some(race) = self.race.as_mut() {
            race.set_speed(SPEEDS[clamped as usize].factor());
        }
        self.notify_playback();
    }

    /// Capture walk: shows the torso and hands of the athlete.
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

    /// Capture walk: shows the two RowErg blades. Other sports ignore it.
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

    /// Capture walk: sets the weights of the two shoulder shapes (ADR 0025).
    /// They are shapes 7 and 8 and move only the upper sleeves. Thus a
    /// changed capture shows that Qt uses list entries 7 and 8 for a later
    /// primitive.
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

    /// Returns the vertices that the probe shapes move, 14 numbers for each:
    /// rest position, position at the probe weight, four joints, four weights.
    #[expect(clippy::unused_self, reason = "a slot is a method")]
    #[qslot]
    fn corrective_probe_vertices(&self) -> Vec<f64> {
        let weight = f64::from(CORRECTIVE_PROBE_WEIGHT);
        let mut packed = Vec::new();
        for vertex in assets::athlete_shape_vertices(SHOULDER_SHAPES) {
            packed.extend(vertex.position.to_array());
            packed.extend((vertex.position + weight * vertex.delta).to_array());
            packed.extend(vertex.joints.map(f64::from));
            packed.extend(vertex.weights);
        }
        packed
    }

    #[qslot]
    fn step_speed(&mut self, direction: i64) {
        let next = self.speed_index + direction.signum();
        if (0..SPEEDS.len() as i64).contains(&next) {
            self.set_speed_index(next);
        }
    }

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

    /// Sets the viewport size for the aspect rules of the chase camera. While
    /// paused, a new aspect pushes one frame.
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
            // A paused camera does not converge, thus put it in position again.
            // The pullback for a ghost pair changes with each aspect.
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

    /// Clears the frame, labels, gap and verdict of the rival, unless the race
    /// has a rival. The caller notifies.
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

    /// Sets the verdict labels of the ghost ([`ghost_labels`]) and notifies on
    /// a change.
    fn format_ghost_labels(&mut self) {
        let (date, distance) = {
            let state = AppState::get();
            let details = state.details();
            match details.iter().find(|d| d.id() == self.ghost_id) {
                Some(detail) if self.ghost_id >= 0 => ghost_labels(
                    &detail.workout,
                    &state.locale(),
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
        self.sky_colors = palette::sky_colors(self.sport(), self.scheme_dark);
        palette::hall_haze(self.scheme_dark).clone_into(&mut self.hall_haze);
        palette::ground_color(self.sport(), self.scheme_dark).clone_into(&mut self.ground_color);
        self.track_colors = palette::track_colors(self.scheme_dark);
        self.snow_colors = palette::snow_colors(self.scheme_dark);
        self.dressing_colors = palette::dressing_colors(self.scheme_dark);
        palette::live_paint(self.scheme_dark).clone_into(&mut self.live_paint);
        palette::ghost_paint(self.scheme_dark).clone_into(&mut self.ghost_paint);
        palette::foam(self.scheme_dark).clone_into(&mut self.foam_color);
        self.sun_offset = palette::sun_offset(self.sport())
            .iter()
            .map(|value| f64::from(*value))
            .collect();
    }

    fn refresh_tier(&mut self) {
        // The effective quality includes the governor steps.
        let quality = quality_from_index(Some(self.effective_quality as u8));
        self.tier_settings = tier_settings_json(quality, self.sport());
    }

    /// Solves the finger grip table of the sport for the two hands. If a hand
    /// has incomplete helpers, the previous table stays.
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
                solver.measured_grip(sport, side),
            ) {
                Ok(table) => table,
                Err(error) => {
                    logger("replay").error("replay grip cannot be solved:", &[&error]);
                    continue;
                }
            };
            for (helper, rotation) in &table.poses {
                helpers.push(helper.clone());
                poses.extend(rotation.as_quat().to_array());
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

    /// Makes the first frame after a seek. The cameras start again at their
    /// rigs, thus their damping does not move them across the course.
    fn show_seek(&mut self) {
        self.water_jumped();
        self.camera.initialised = false;
        self.ghost_camera.initialised = false;
        self.dirty = true;
        self.advance(0.0);
        self.notify_frame();
    }

    /// Records a seek or a load: the scene resets its particles, and the jump
    /// is not a catch.
    fn water_jumped(&mut self) {
        self.water_seek_serial = self.water_seek_serial.wrapping_add(1);
        self.water_last_stroke = None;
    }

    /// The only place that emits the frame notification. It counts each
    /// call.
    fn notify_frame(&mut self) {
        self.emit_count += 1;
        if self.attached() {
            self.frame_changed();
        }
    }

    /// Makes workout `id` the workout of the race. −1 or an unknown `id`
    /// gives the demo default.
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
        // A rival that the race dropped goes off the screen before the scene
        // gets the new sport.
        self.clear_absent_ghost();
        self.workout_id = detail.id();
        self.has_workout = true;
        self.playing = false;
        self.progress = 0.0;
        self.finished = false;
        self.camera = CameraState::new(sport);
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
            // As in `set_sport`.
            self.refresh_grip();
            trace::mark("load.sport-prepared", &format!("sport={tag}"));
            // The scene walks its rules and the venue in this signal.
            self.notify_replay();
            trace::mark("load.sport-applied", &format!("sport={tag}"));
        }
        true
    }

    /// Returns true if a QML engine holds this object. Each signal goes
    /// through this guard, because the unit tests use no engine.
    fn attached(&self) -> bool {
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

    /// Runs the pipeline for one frame. Returns true for a new frame.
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
        // The playback goes on in the finish glide. The HUD total is the
        // logbook time.
        let duration = player.state().duration();
        let finish = player.state().finish();
        // The figures are on the work time, which holds in a rest. The HUD
        // total is the logbook time; the clock has the rests in it.
        let work = player.state().work_time();
        let work_finish = player.state().work_finish();
        let locale = AppState::get().locale();
        self.rest_text = rest_bundle(
            player.state().resting(),
            player.state().rests().rests().len(),
            &locale,
        );
        let playing = player.state().playing();
        let mut stroke = player.stroke_pose();
        // The scene is on the travel of the athlete. The figures of the HUD
        // and the race gap are on the logged line (`sampled`).
        let position = player.position();
        let distance = position.value;
        // Water effects. A catch is a forward step of the stroke index during
        // playback.
        let budgets = quality_from_index(Some(self.effective_quality as u8)).budgets();
        let water_on = water::effects_on(
            sport,
            budgets.wake_entry_capacity_per_participant,
            self.reduce_motion,
            self.water_switched_off,
        );
        if moved && playing {
            self.water_catches = self.water_catches.wrapping_add(catch_transitions(
                self.water_last_stroke.as_ref(),
                Some(&stroke),
            ));
        }
        self.water_last_stroke = Some(stroke);
        let chosen_rate = player.state().speed().factor();
        let playback_rate = if playing { chosen_rate } else { 0.0 };
        let wake_budget = if water_on {
            budgets.wake_entry_capacity_per_participant
        } else {
            0
        };
        // The wake comes from the hull as the scene draws it: the mean
        // distance and the surge of the stroke. With reduced motion the
        // scene draws no surge.
        let hull_surge = if self.reduce_motion {
            rowplay_core::replay::monotone_curve::CurvePoint::default()
        } else {
            player.surge()
        };
        let hull_speed = position.slope + hull_surge.slope;
        let wake = water::wake_emission(
            water::scene_speed(
                hull_speed,
                playback_rate,
                race.course().lane_scale(distance, Lane::Live),
            ),
            wake_budget,
        );
        self.wake_trail = water::wake_trail(
            race.course(),
            distance,
            hull_surge.value,
            Lane::Live,
            wake_budget,
        );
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
            w[b::SPRAY_SPEED] = if sport == Sport::Rower {
                water::blade_entry_speed(hull_speed, stroke.stroke_seconds * stroke.drive_frac)
            } else {
                water::POLE_SPRAY_SPEED
            } as f32;
        }
        self.ghost_wake_trail.clear();
        if self.reduce_motion {
            stroke = reduced_motion(&stroke);
        }

        // The equipment below uses the posed result: the RowErg oar rotations
        // are the yaws that the solver gets with the arms, not `oar_sweep`.
        let rig = solve_rig_pose(sport, &stroke, distance, self.reduce_motion);
        let targets = rig_targets(&rig, &assets::embedded_grip_surfaces().bike);
        let posed = self
            .solver
            .as_ref()
            .map(|solver| pose_participant(solver, &rig, stroke.warped_phase, &mut self.frame));
        if self.corrective_probe {
            self.frame[frame::CORRECTIVES + SHOULDER_SHAPES.start
                ..frame::CORRECTIVES + SHOULDER_SHAPES.end]
                .fill(CORRECTIVE_PROBE_WEIGHT);
        }
        let live_oars = posed.and_then(|posed| posed.oars);
        let live_boat_roll = posed.map_or(0.0, |posed| posed.boat_roll);
        let live_poles = posed.and_then(|posed| posed.poles);

        let placement = race.course().place(distance, Lane::Live);
        let cues = AccentCues::from_graph(
            &sample_motion_graph(sport, &stroke),
            player.position().slope,
        );
        let accent = player.accents(cues, race.course(), Lane::Live, self.reduce_motion);

        let course_moved = distance != self.last_distance;
        self.last_distance = distance;
        // Read the course position of the ghost before the camera frames the
        // pair. A paused replay renders no subsequent pass to correct it.
        let ghost_distance = race.rival().map(|ghost| ghost.position().value);
        let ghost_at = ghost_distance
            .map(|d| race.course().place(d, Lane::Ghost))
            .filter(|at| at.x.is_finite() && at.z.is_finite());
        let ghost_placement = ghost_at.map(|at| (at.x, at.z));
        // The camera frames the pair only while the ghost is close along the
        // course (`camera::GHOST_FRAME_ENGAGE`). The SkiErg camera frames it
        // at any distance.
        let ghost_gap = ghost_distance.map_or(f64::INFINITY, |d| race.course().gap(distance, d));
        // The lag of the camera is along the lane of the live athlete
        // (`camera::chase_on`), thus the camera follows a bend.
        self.camera = chase_on(
            sport,
            CameraInput {
                focus_x: placement.x,
                focus_z: placement.z,
                tangent_x: placement.tx,
                tangent_z: placement.tz,
                normal_x: placement.nx,
                normal_z: placement.nz,
                speed: position.slope,
                playback_rate: chosen_rate,
                moved: course_moved,
                dt,
                playing,
                aspect: self.aspect,
                reduce_motion: self.reduce_motion,
                ghost_placement,
                ghost_gap,
                water_behind: race.course().water_behind(distance),
                along: distance,
                metre: race.course().lane_scale(distance, Lane::Live),
                ghost_tangent: ghost_at.map_or((0.0, 0.0), |at| (at.tx, at.tz)),
            },
            self.camera,
            race.course().lane_about(distance),
        );

        let unit = AppState::get().prefs().preferred_distance_unit;
        self.hud_text = hud_bundle(&hud_strings(&sampled, work_finish, unit, &locale));

        self.frame_seq += 1;
        let f = &mut self.frame;
        f[frame::SEQUENCE] = f32::from_bits(self.frame_seq as u32);
        f[frame::HUD_DISTANCE..=frame::HUD_PROGRESS].copy_from_slice(&hud_numbers(
            &sampled,
            position.slope,
            work_finish,
        ));
        // The chase view, or a camera of the capture walk.
        //
        // The close-up aims at the midpoint of the pelvis and the hands, in
        // the rig frame. The SkiErg has no rig targets and its surge is on the
        // rig group, thus its close-up aims at the surged chest.
        let closeup_aim = if let Some(targets) = targets {
            let contacts = targets.contacts;
            (contacts.pelvis + contacts.left_hand + contacts.right_hand) / 3.0
        } else {
            let pelvis = posed.map_or(DVec3::ZERO, |posed| posed.pelvis);
            DVec3::new(
                pelvis.x,
                pelvis.y + accent.bob + SKI_CLOSEUP_CHEST,
                pelvis.z + accent.surge,
            )
        };
        // On the velodrome the rig goes up the banking, and in a bend the
        // rider and the skier lean with their speed. The views of the rig
        // frame roll with the rig; the chase view only goes up with it, thus
        // its horizon stays level.
        let live_lean = race.course().lean(distance, Lane::Live, position.slope);
        let lifted = DVec3::new(0.0, placement.y, 0.0);
        let (camera_position, camera_aim, camera_fov) =
            if self.blade_camera && sport == Sport::Rower {
                blade_camera_view(&placement)
            } else if self.closeup_camera {
                on_banking(
                    &placement,
                    live_lean,
                    if sport == Sport::Skierg {
                        closeup_camera_view_from_aim(&placement, closeup_aim, CLOSEUP_DISTANCE)
                    } else {
                        closeup_camera_view(&placement, closeup_aim, CLOSEUP_DISTANCE)
                    },
                )
            } else {
                (
                    self.camera.position + lifted,
                    self.camera.aim + lifted,
                    self.camera.fov,
                )
            };
        write_vec3(f, frame::CAMERA_POSITION, camera_position);
        write_vec3(f, frame::CAMERA_AIM, camera_aim);
        f[frame::CAMERA_FOV] = camera_fov as f32;
        self.mirror_camera = if sport == Sport::Rower {
            mirror_view(camera_position, camera_aim, camera_fov, self.aspect).to_vec()
        } else {
            Vec::new()
        };
        f[frame::COURSE_X] = placement.x as f32;
        f[frame::COURSE_Z] = placement.z as f32;
        write_quat(f, frame::COURSE_YAW, yaw_rotation(placement.yaw));
        f[frame::ACCENT_BOB] = (accent.bob + placement.y) as f32;
        f[frame::ACCENT_SURGE] = accent.surge as f32;
        write_quat(
            f,
            frame::ACCENT_ROLL,
            accent_rotation(accent.roll + live_lean + live_boat_roll, accent.pitch),
        );
        for value in &mut f[frame::EQUIPMENT..frame::EQUIPMENT + frame::EQUIPMENT_COUNT] {
            *value = 0.0;
        }
        match rig {
            SportRigPose::Rower(rower) => {
                // Without a solver, `oar_sweep` is the fallback.
                write_rower_frame(f, &rower, live_oars);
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
                        // The pole draws its three leaves in its frame.
                        for leaf in 0..3 {
                            write_vec3(f, leaves_at + leaf * 3, pole_pos);
                        }
                    }
                }
            }
            SportRigPose::Bike(bike) => {
                write_bike_frame(f, &bike);
            }
        }
        self.playing = playing;
        self.progress = if duration > 0.0 {
            (time / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.finished = race_finished(time, finish);

        // The ghost: the same steps with the strokes of the rival.
        if let Some(race) = &self.race
            && let Some(ghost) = race.rival()
        {
            let g_position = ghost.position();
            let g_distance = g_position.value;
            // After its finish the ghost glides on the clock of the player,
            // and its wake fades with its speed.
            let g_surge = if self.reduce_motion {
                rowplay_core::replay::monotone_curve::CurvePoint::default()
            } else {
                ghost.surge()
            };
            let g_speed = g_position.slope + g_surge.slope;
            let g_wake = water::wake_emission(
                water::scene_speed(
                    g_speed,
                    playback_rate,
                    race.course().lane_scale(g_distance, Lane::Ghost),
                ),
                wake_budget,
            );
            self.water_frame[water::bundle::GHOST_WAKE_RATE] = g_wake.rate as f32;
            self.water_frame[water::bundle::GHOST_WAKE_LIFE_MS] = g_wake.life_ms as f32;
            self.ghost_wake_trail = water::wake_trail(
                race.course(),
                g_distance,
                g_surge.value,
                Lane::Ghost,
                wake_budget,
            );
            let mut g_stroke = ghost.stroke_pose();
            if self.reduce_motion {
                g_stroke = reduced_motion(&g_stroke);
            }

            let g_rig = solve_rig_pose(sport, &g_stroke, g_distance, self.reduce_motion);
            let g_posed = self.solver.as_ref().map(|solver| {
                pose_participant(solver, &g_rig, g_stroke.warped_phase, &mut self.ghost_frame)
            });
            let ghost_oars = g_posed.and_then(|posed| posed.oars);
            let ghost_boat_roll = g_posed.map_or(0.0, |posed| posed.boat_roll);
            let ghost_poles = g_posed.and_then(|posed| posed.poles);

            let g_placement = race.course().place(g_distance, Lane::Ghost);
            let g_cues = AccentCues::from_graph(
                &sample_motion_graph(sport, &g_stroke),
                ghost.position().slope,
            );
            let g_accent = ghost.accents(g_cues, race.course(), Lane::Ghost, self.reduce_motion);

            let gf = &mut self.ghost_frame;
            gf[frame::COURSE_X] = g_placement.x as f32;
            gf[frame::COURSE_Z] = g_placement.z as f32;
            write_quat(gf, frame::COURSE_YAW, yaw_rotation(g_placement.yaw));
            gf[frame::ACCENT_BOB] = (g_accent.bob + g_placement.y) as f32;
            gf[frame::ACCENT_SURGE] = g_accent.surge as f32;
            write_quat(
                gf,
                frame::ACCENT_ROLL,
                accent_rotation(
                    g_accent.roll
                        + race
                            .course()
                            .lean(g_distance, Lane::Ghost, g_position.slope)
                        + ghost_boat_roll,
                    g_accent.pitch,
                ),
            );

            for value in &mut gf[frame::EQUIPMENT..frame::EQUIPMENT + frame::EQUIPMENT_COUNT] {
                *value = 0.0;
            }
            match g_rig {
                SportRigPose::Rower(rower) => {
                    write_rower_frame(gf, &rower, ghost_oars);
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
                    write_bike_frame(gf, &bike);
                }
            }

            // "ahead|<metres>|<seconds>" or "behind|<metres>|<seconds>". QML
            // makes the text. A level race is ahead.
            // The seconds are the exact gap on the work time. In a rest and
            // in the finish glide the gap holds, with the other figures.
            use rowplay_core::replay::engine::sample_at;
            use rowplay_core::replay::race_gap::race_gap_seconds;
            use rowplay_viewmodel::replay::hud::race_gap_bundle;
            let (player_line, ghost_line) = (race.player().state().line(), ghost.state().line());
            let held = work;
            let seconds = race_gap_seconds(player_line, ghost_line, held);
            self.gap_text = race_gap_bundle(
                &sample_at(player_line, held),
                &sample_at(ghost_line, held),
                seconds,
                &locale,
            );

            // "win|<seconds>|<metres>", "lose|<seconds>|<metres>" or "tie". QML
            // makes the text. The verdict shows from the finish of the player,
            // in the finish glide too.
            if !race_finished(time, finish) {
                self.verdict_text.clear();
            } else if self.verdict_text.is_empty() {
                use rowplay_core::replay::race_result::{RaceOutcome, race_result};
                if let Some(workout) = self.workout_for_result() {
                    // The lines end at the logbook times.
                    let result =
                        race_result(race.player().state().line(), ghost.state().line(), &workout);
                    if let Some(result) = result {
                        let seconds = locale.number(result.time_margin.unwrap_or(0.0), 1);
                        let metres = result.distance_margin.unwrap_or(0.0);
                        self.verdict_text = match result.outcome {
                            RaceOutcome::PlayerWon => {
                                format!("win|{seconds}|{metres:.0}")
                            }
                            RaceOutcome::RivalWon => {
                                format!("lose|{seconds}|{metres:.0}")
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

/// Writes the BikeErg equipment: the crank, the wheels and the two pedals.
/// The dimensions come from the markers of the drawn bicycle.
fn write_bike_frame(frame: &mut [f32], bike: &rowplay_core::replay::rig_pose::BikeErgRigPose) {
    use rowplay_viewmodel::replay::athlete::Side;
    let fit = &assets::embedded_grip_surfaces().bike;
    write_quat(frame, frame::EQ_CRANK, crank_rotation(bike.crank_angle));
    write_quat(
        frame,
        frame::EQ_WHEEL,
        fit.wheel_rotation(bike.wheel_travel),
    );
    for (side, at) in [
        (Side::Left, frame::EQ_PEDAL_LEFT),
        (Side::Right, frame::EQ_PEDAL_RIGHT),
    ] {
        let (position, rotation) = fit.pedal(side, bike);
        write_vec3(frame, at, position);
        write_quat(frame, at + 3, rotation);
    }
}

fn write_quat(frame: &mut [f32], at: usize, q: DQuat) {
    frame[at..at + 4].copy_from_slice(&q.as_quat().to_array());
}

fn write_vec3(frame: &mut [f32], at: usize, v: DVec3) {
    frame[at..at + 3].copy_from_slice(&v.as_vec3().to_array());
}

// Manual registration keeps the `RowPlay` URI (docs/qt-bridges-notes.md).
impl QmlElement for ReplayBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Replay";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}

/// The labels of [`SPEEDS`], in the language of the UI.
fn speed_labels() -> Vec<String> {
    let locale = AppState::get().locale();
    SPEEDS.iter().map(|speed| speed.label(&locale)).collect()
}

/// Returns `{date}` and `{distance}` of the race verdict for a rival. The
/// distance uses no unit preference (`X.XX km` from 1 km, metres below),
/// because the verdict gives its margin in metres.
fn ghost_labels(
    workout: &rowplay_core::models::Workout,
    locale: &dyn Locale,
    home_timezone: Option<&str>,
) -> (String, String) {
    (
        rowplay_viewmodel::dates::fmt_date(&workout.date, locale, home_timezone),
        rowplay_core::formatting::fmt_distance(workout.distance, locale),
    )
}

#[cfg(test)]
mod tests {
    use rowplay_viewmodel::replay::camera::MIRROR_VIEW_LEN;
    use rowplay_viewmodel::replay::race::Playback;

    use super::*;

    /// Publishes the demo library, as the `Library` singleton does.
    fn seed_demo_library() {
        AppState::get().set_details(rowplay_core::demo::demo_details());
    }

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

    /// 600 ticks give one notification each. Without a QML engine, the test
    /// counts the notifications.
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
        // A paused tick gives no frame. A seek gives one frame.
        replay.pause();
        replay.tick(1.0 / 60.0);
        assert_eq!(replay.emit_count, 601);
        replay.seek(0.5);
        assert_eq!(replay.emit_count, 602);
        assert!((replay.progress - 0.5).abs() < 1e-9);
    }

    /// Playback that stops at the end must tell QML, because the tick
    /// animation of the scene runs only while `playing` is true.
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
        replay.tick(MAX_DT_SECONDS);
        assert_eq!(replay.playback_notify_count, before + 1);
    }

    /// A ghost load or dismissal while paused must push a frame.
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

    /// The mirror camera is the frame camera with a negative height. The
    /// frame stores `f32`, thus the tolerance is 1e-4 m.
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

    /// While paused, a new viewport aspect frames the chase camera again
    /// immediately. During playback, the next tick uses the new aspect.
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

    /// A ghost loaded while paused is in the camera frame immediately.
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
        // One more paused frame changes nothing.
        let framed = replay.camera.position;
        replay.dirty = true;
        replay.advance(0.0);
        assert_eq!(replay.camera.position, framed);
    }

    /// While paused, each new aspect moves the camera, not only an aspect
    /// across the narrow threshold.
    #[test]
    fn a_small_aspect_change_reframes_a_paused_ghost_pair() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.set_viewport(1500.0, 1000.0);
        replay.load_ghost(1002);
        let at_1_5 = replay.camera.position;
        // The two aspects are wide (the threshold is 1.25).
        replay.set_viewport(1300.0, 1000.0);
        let at_1_3 = replay.camera.position;
        assert_ne!(at_1_5, at_1_3, "the camera moved for the new aspect");
        let mut fresh = ReplayBackend::default();
        fresh.load_workout(1001);
        fresh.set_viewport(1300.0, 1000.0);
        fresh.load_ghost(1002);
        let placed_axes = fresh.camera.position.to_array();
        for (axis, (placed, resized)) in placed_axes.into_iter().zip(at_1_3.to_array()).enumerate()
        {
            assert!(
                (placed - resized).abs() < 1e-9,
                "axis {axis}: {placed} vs {resized}"
            );
        }
    }

    /// The diagnostics refresh must not use `replayChanged`, whose QML handler
    /// walks the full scene. A governor step must use it.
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
        // Frames far above the budget cause one step down.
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

    /// The skin has 53 joints: the 19 frame bones, the 32 grip helpers and
    /// the two shoulder helpers (ADR 0025).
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
        assert_eq!(replay.sky_colors["sun"], "#fff5cf", "the SkiErg sky's sun");
        assert_eq!(
            replay.dressing_colors["skierg"]["lamp"], "#fff2d1",
            "the SkiErg structures' lamp"
        );
        replay.load_workout(1004);
        assert_eq!(replay.sport_index, 2);
        assert_eq!(replay.hall_haze, "#dad4ca", "the BikeErg hall's light haze");

        replay.load_workout(424_242);
        assert_eq!(
            replay.workout_id, DEFAULT_WORKOUT_ID,
            "unknown ids fall back to the demo default"
        );
    }

    /// A rival that the race refuses shows nothing in QML. Demo 1003 is a
    /// SkiErg workout. 1001 and 1002 are rowing.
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

        // As for an unknown id, the current rival stays on the screen.
        replay.load_ghost(1002);
        let shown = replay.ghost_frame.clone();
        replay.load_ghost(1003);
        assert!(replay.has_ghost);
        assert_eq!(replay.ghost_id, 1002);
        assert_eq!(replay.ghost_frame, shown);
    }

    /// A workout change keeps the rival if `Race` keeps it. If not, the ghost
    /// data goes, as for a dismissal.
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

    /// A log out drops the workout and the ghost. The scene keeps its sport.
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
            "the rival's date and distance leave with the account"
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

    /// `load_workout` must solve the grip table of the sport, as `set_sport`
    /// does.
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

    /// The close-up aim follows the contact midpoint, thus it must move
    /// between the catch and the finish.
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
        let (_, catch_aim) = replay_state(0.49989);
        let (_, finish_aim) = replay_state(0.50221);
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
            let aim_budget = 1.2;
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

    /// The blade camera keeps the two blades in the view and above the HUD
    /// card at the four rower phase shots. The test projects the blades in
    /// the order of `ReplayScene.qml`: leaf position, hull roll, bob and
    /// surge, course placement.
    #[test]
    fn the_blade_camera_frames_both_blades_through_the_stroke() {
        use glam::{DVec3, Quat, Vec3};
        // The narrowest capture viewport (1200 × 752) has an aspect of 1.6.
        // The top edge of the HUD card is at NDC y = −0.67 there.
        const ASPECT: f64 = 1.5;
        seed_demo_library();
        for (phase, fraction) in [
            ("catch", 0.49989),
            ("middrive", 0.50104),
            ("finish", 0.50221),
            ("midrecovery", 0.50344),
        ] {
            let mut replay = ReplayBackend::default();
            replay.load_workout(1001);
            replay.seek(fraction);
            replay.set_blade_camera(true);
            let pack = replay.frame.clone();
            let vec3 = |at: usize| Vec3::from_slice(&pack[at..at + 3]).as_dvec3();
            let quat = |at: usize| Quat::from_slice(&pack[at..at + 4]).as_dquat();
            let eye = vec3(frame::CAMERA_POSITION);
            let aim = vec3(frame::CAMERA_AIM);
            let half = (f64::from(pack[frame::CAMERA_FOV]) / 2.0)
                .to_radians()
                .tan();
            let course_yaw = quat(frame::COURSE_YAW);
            let hull_roll = quat(frame::ACCENT_ROLL);
            let forward = (aim - eye).normalize_or_zero();
            let right = forward.cross(DVec3::Y).normalize_or_zero();
            let up = right.cross(forward);
            for (side, at) in [
                ("left", frame::EQ_BLADE_LEFT),
                ("right", frame::EQ_BLADE_RIGHT),
            ] {
                let rolled = hull_roll * vec3(at);
                let accented = DVec3::new(
                    rolled.x,
                    rolled.y + f64::from(pack[frame::ACCENT_BOB]),
                    rolled.z + f64::from(pack[frame::ACCENT_SURGE]),
                );
                let turned = course_yaw * accented;
                let world = DVec3::new(
                    f64::from(pack[frame::COURSE_X]) + turned.x,
                    turned.y,
                    f64::from(pack[frame::COURSE_Z]) + turned.z,
                );
                let offset = world - eye;
                let depth = offset.dot(forward);
                let screen_x = offset.dot(right) / (depth * half * ASPECT);
                let screen_y = offset.dot(up) / (depth * half);
                assert!(
                    depth > 1.0 && screen_x.abs() < 0.9 && screen_y > -0.6 && screen_y < 0.9,
                    "{phase}: the {side} blade projects to ({screen_x:.2}, {screen_y:.2}) at depth {depth:.2} m \
                     — outside the blade lens's view or under the HUD card"
                );
            }
            replay.set_blade_camera(false);
        }
    }

    /// The race gap crosses the bridge as data. Rust makes no English text.
    #[test]
    fn the_race_gap_crosses_the_bridge_as_data() {
        use rowplay_core::replay::race_gap::race_gap_seconds;
        use rowplay_viewmodel::replay::hud::race_gap_bundle;

        fn expected(replay: &ReplayBackend) -> (String, f64, f64, f64) {
            let race = replay.race.as_ref().expect("a workout is loaded");
            let ghost = race.rival().expect("a ghost is loaded");
            let (player_state, ghost_state) = (race.player().state(), ghost.state());
            let seconds = race_gap_seconds(
                player_state.line(),
                ghost_state.line(),
                player_state.work_time(),
            );
            let (player, ghost) = (player_state.current_frame(), ghost_state.current_frame());
            (
                race_gap_bundle(&player, &ghost, seconds, &AppState::get().locale()),
                player.d,
                ghost.d,
                seconds,
            )
        }

        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        // The pair starts level on the start line.
        assert_eq!(replay.gap_text, "ahead|0|0.0s");
        assert_eq!(replay.gap_text, expected(&replay).0);

        replay.play();
        for _ in 0..600 {
            replay.tick(1.0 / 60.0);
        }
        let (bundle, player, ghost, seconds) = expected(&replay);
        assert_eq!(
            replay.gap_text, bundle,
            "the player's frame first, the ghost's second"
        );
        let (side, _) = replay.gap_text.split_once('|').unwrap_or_default();
        let ahead = player > ghost || (player == ghost && seconds >= 0.0);
        assert_eq!(
            side,
            if ahead { "ahead" } else { "behind" },
            "player at {player} m, ghost at {ghost} m"
        );
        assert_eq!(
            seconds >= 0.0,
            ahead,
            "the seconds have the side of the metres"
        );

        // In the finish glide the gap holds at the finish of the player.
        let finish = replay
            .race
            .as_ref()
            .map(|race| race.player().state().finish())
            .expect("a workout is loaded");
        replay.seek(finish / replay.duration_seconds);
        replay.tick(0.0);
        let at_finish = replay.gap_text.clone();
        for _ in 0..240 {
            replay.tick(1.0 / 60.0);
        }
        assert_eq!(replay.gap_text, at_finish, "the gap moved in the glide");

        replay.load_ghost(-1);
        assert!(replay.gap_text.is_empty(), "no ghost, no gap");
    }

    /// A rival workout gives a ghost frame that advances with the player.
    #[test]
    fn ghost_advances_on_the_ghost_loop() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        assert!(replay.has_ghost);
        assert_eq!(replay.ghost_frame.len(), frame::LENGTH);
        replay.play();
        for _ in 0..60 {
            replay.tick(1.0 / 60.0);
        }
        assert!(
            replay.ghost_frame[frame::COURSE_X] != 0.0
                || replay.ghost_frame[frame::COURSE_Z] != 0.0,
            "ghost should be placed on the course loop"
        );
        assert!(!replay.gap_text.is_empty(), "gap text should be set");
        replay.load_ghost(-1);
        assert!(!replay.has_ghost);
        assert!(replay.ghost_frame.is_empty());
    }

    /// An interval workout: in a rest the HUD counts the rest down, and the
    /// clock, the distance and the gap hold. The ghost rests with the player.
    #[test]
    fn the_hud_counts_down_a_rest() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1005);
        replay.load_ghost(1001);
        assert!(replay.has_ghost, "a RowErg ghost");
        let rest = {
            let race = replay.race.as_ref().expect("a workout is loaded");
            race.player().state().rests().rests()[0]
        };
        let clock = |replay: &ReplayBackend| {
            let race = replay.race.as_ref().expect("a workout is loaded");
            race.player().state().rests().clock(rest.work)
        };
        let start = clock(&replay);
        replay.seek((start - 0.01) / replay.duration_seconds);
        assert!(replay.rest_text.is_empty(), "the rest starts after the rep");
        let (hud, gap) = (replay.hud_text.clone(), replay.gap_text.clone());
        for into in [1.0, 30.0, rest.seconds - 1.0] {
            replay.seek((start + into) / replay.duration_seconds);
            let parts: Vec<&str> = replay.rest_text.split('|').collect();
            assert_eq!(parts[..2], ["1", "3"], "{into}");
            assert_eq!(replay.hud_text, hud, "the HUD holds at {into}");
            assert_eq!(replay.gap_text, gap, "the gap holds at {into}");
        }
        replay.seek((start + rest.seconds + 1.0) / replay.duration_seconds);
        assert!(replay.rest_text.is_empty());
        assert_ne!(replay.hud_text, hud);
        let total = replay.hud_text.split('|').nth(1).map(str::to_owned);
        let logbook = rowplay_core::demo::mock_workout_detail(1005)
            .expect("demo 1005")
            .workout
            .time;
        let logbook = rowplay_core::formatting::fmt_time(logbook, false, &AppState::get().locale());
        assert_eq!(total, Some(logbook), "the HUD total");
    }

    /// The ghost uses the workout clock of the player, not a clock from the
    /// first stroke of either. The first strokes of the demo pair are at
    /// different times, thus an alignment on the first strokes would differ.
    #[test]
    fn the_ghost_runs_on_the_players_clock() {
        use rowplay_core::replay::engine::sample_at;
        use rowplay_core::replay::race_gap::race_gap_seconds;
        use rowplay_viewmodel::replay::hud::race_gap_bundle;

        fn assert_on_one_clock(replay: &ReplayBackend) {
            let race = replay.race.as_ref().expect("a workout is loaded");
            let state = race.player().state();
            let player = state.current_frame();
            let ghost = ghost_of(replay).expect("a ghost is loaded").state();
            // The ghost goes on in the finish glide of the player.
            let at = state.rests().work(state.time()).min(ghost.work_finish());
            let expected = sample_at(ghost.line(), at).d;
            assert!(
                (ghost.current_frame().d - expected).abs() < 1e-9,
                "at {:.2} s the ghost is at {:.1} m, its line says {expected:.1} m",
                state.time(),
                ghost.current_frame().d
            );
            // The gap on the bridge is the gap of the pair as sampled, held
            // at the finish of the player.
            let held = state.work_time();
            let seconds = race_gap_seconds(state.line(), ghost.line(), held);
            let pair = if state.time() <= state.finish() {
                (player, ghost.current_frame())
            } else {
                (sample_at(state.line(), held), sample_at(ghost.line(), held))
            };
            assert_eq!(
                replay.gap_text,
                race_gap_bundle(&pair.0, &pair.1, seconds, &AppState::get().locale()),
                "the gap does not come from the pair as sampled"
            );
        }

        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        replay.load_ghost(1002);
        let rival = ghost_of(&replay).map_or_default(|ghost| ghost.state().strokes().to_vec());
        let player_first = replay
            .race
            .as_ref()
            .map_or(f64::NAN, |race| race.player().state().strokes()[0].t);
        assert!(
            (player_first - rival[0].t).abs() > 0.1,
            "the pair must start at different stroke times: {player_first} and {}",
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
        assert_on_one_clock(&replay);
        let moved = [
            replay.ghost_frame[frame::COURSE_X],
            replay.ghost_frame[frame::COURSE_Z],
        ];
        assert!(
            (moved[0] - start[0]).hypot(moved[1] - start[1]) > 1.0,
            "the ghost left its start line: {start:?} → {moved:?}"
        );

        // After the end of a shorter rival, its figures stay at its finish.
        replay.pause();
        for fraction in [0.5, 0.1, 1.0] {
            replay.seek(fraction);
            assert_on_one_clock(&replay);
        }
    }

    /// The camera after a paused seek must be equal to a new camera at the
    /// same time.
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
            let [placed, sought] = [replay.camera, after_seek]
                .map(|camera| [camera.position.to_array(), camera.aim.to_array()].concat());
            for (axis, (placed, sought)) in placed.iter().zip(&sought).enumerate() {
                assert!(
                    (placed - sought).abs() < 1e-9,
                    "seek to {fraction}, camera component {axis}: {sought} after the seek, \
                     {placed} placed afresh"
                );
            }
        }
    }

    /// A seek in playback puts the camera at the rig in its first frame. The
    /// damping of the camera must not move it across the course.
    #[test]
    fn a_seek_in_playback_snaps_the_camera() {
        seed_demo_library();
        for workout in [1001, 1003] {
            let mut replay = ReplayBackend::default();
            replay.load_workout(workout);
            replay.play();
            for _ in 0..120 {
                replay.tick(1.0 / 60.0);
            }
            for fraction in [0.5, 0.25, 0.8] {
                let before = replay.camera.position;
                replay.seek(fraction);
                assert!(replay.playing, "the seek must not pause");
                let sought = replay.camera;
                assert!(before.distance(sought.position) > 1.0, "the camera moved");
                replay.camera.initialised = false;
                replay.dirty = true;
                replay.advance(0.0);
                assert!(
                    sought.position.distance(replay.camera.position) < 1e-9
                        && sought.aim.distance(replay.camera.aim) < 1e-9,
                    "{workout} at {fraction}: {sought:?} and {:?}",
                    replay.camera
                );
            }
        }
    }

    /// The verdict shows only at the finish (0.05 s or less from the end). A
    /// pause does not show it, and a seek back removes it.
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

    /// The workout is finished from its last row, while the playback goes on
    /// in the finish glide: the scene keeps the HUD on the screen there. A
    /// seek back takes the state away.
    #[test]
    fn the_workout_is_finished_in_the_glide_while_the_playback_goes_on() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        assert!(!replay.finished, "not on the start line");
        let finish = replay
            .race
            .as_ref()
            .expect("a race")
            .player()
            .state()
            .finish();
        let duration = replay.duration_seconds;
        assert!(duration > finish + 5.0, "{duration} {finish}");
        replay.seek((finish - 1.0) / duration);
        assert!(!replay.finished, "not 1 s before the last row");
        replay.play();
        let mut ticks = 0;
        while !replay.finished && ticks < 1000 {
            replay.tick(MAX_DT_SECONDS);
            ticks += 1;
        }
        assert!(replay.finished, "the last row finishes the workout");
        assert!(replay.playing, "the playback goes on in the glide");
        replay.seek(0.5);
        assert!(!replay.finished, "a seek back");
    }

    /// The spray of the rower has the speed of the blade at its entry, for
    /// the hull speed and the drive time of the frame. That of the skier
    /// has the constant of the pole.
    #[test]
    fn the_spray_has_the_speed_of_the_blade_entry_or_of_the_pole() {
        seed_demo_library();
        let mut replay = ReplayBackend::default();
        replay.load_workout(1001);
        let (mut least, mut most) = (f64::INFINITY, 0.0_f64);
        for share in [0.02, 0.1, 0.25, 0.5, 0.731, 0.9] {
            replay.seek(share);
            let player = replay.race.as_ref().expect("a race").player();
            let stroke = player.stroke_pose();
            let blade = water::blade_entry_speed(
                player.position().slope + player.surge().slope,
                stroke.stroke_seconds * stroke.drive_frac,
            );
            let sent = f64::from(replay.water_frame[water::bundle::SPRAY_SPEED]);
            assert!((sent - blade).abs() < 1e-5, "{share}: {sent} and {blade}");
            assert!((sent - water::POLE_SPRAY_SPEED).abs() > 0.01, "{share}");
            (least, most) = (least.min(sent), most.max(sent));
        }
        assert!(
            least > 1.0 && most < 9.0 && most - least > 0.1,
            "{least} {most}"
        );
        replay.load_workout(1003);
        replay.seek(0.5);
        assert_eq!(
            replay.water_frame[water::bundle::SPRAY_SPEED],
            water::POLE_SPRAY_SPEED as f32
        );
    }

    /// A new rival at the finish gets a new verdict from its strokes.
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

    /// The verdict names the rival session by its date and distance. Demo
    /// 1002 is the 5000 m workout of 24 May 2026.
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

        replay.load_ghost(1013);
        assert_eq!(replay.ghost_distance_text, "1.00 km");
        replay.load_ghost(-1);
        assert_eq!(replay.ghost_date_text, "");
        assert_eq!(replay.ghost_distance_text, "");
    }

    /// The distance of the rival is `X.XX km` from 1 km and metres below, for
    /// each preferred unit. The date uses the language.
    #[test]
    fn ghost_labels_format_like_the_web() {
        use rowplay_core::models::Workout;
        use rowplay_qtcore::QtLocale;
        let english = QtLocale::new("en");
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
            let (_, text) = ghost_labels(&workout(distance), &english, None);
            assert_eq!(text, expected, "{distance} m");
        }
        let detail_1002 = &rowplay_core::demo::demo_details()[1];
        assert_eq!(detail_1002.id(), 1002, "demo order changed");
        let (date_en, _) = ghost_labels(&detail_1002.workout, &english, None);
        let (date_de, _) = ghost_labels(&detail_1002.workout, &QtLocale::new("de"), None);
        assert_eq!(date_en, "May 24, 2026");
        assert_eq!(date_de, "24. Mai 2026");
        // The signature has no unit parameter.
        let _: fn(&Workout, &dyn Locale, Option<&str>) -> (String, String) = ghost_labels;
    }
}
